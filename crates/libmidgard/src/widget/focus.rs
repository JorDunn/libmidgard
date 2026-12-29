//! Keyboard focus for a page of controls: [`focus_stop`] and
//! [`keep_focus_in_view`].

use iced::advanced::widget::operation::scrollable::AbsoluteOffset;
use iced::advanced::widget::operation::{self, Focusable, Outcome, Scrollable};
use iced::advanced::widget::{tree, Id, Operation, Tree};
use iced::advanced::{
    layout, mouse, overlay, renderer, Clipboard, Layout, Renderer as _, Shell, Widget,
};
use iced::keyboard::{self, key::Named, Key};
use iced::widget::container;
use iced::{touch, window, Border, Element, Event, Length, Point, Rectangle, Size, Task, Vector};
use midgard_theme::{Chrome, Theme};

use crate::style;

/// Gives the keyboard focus to a control that has none in iced: a toggler, a
/// slider, a pick list, a [`segmented_row`](super::segmented_row) or a button.
/// The control becomes one stop in the order of the Tab key.
///
/// `on_key` gets the named keys that are pressed while the control has the
/// focus, and returns the message for the ones that the control uses. A key
/// without a message is left to the app, and so is a key with a modifier. A
/// held Enter or Space counts once; a held arrow key repeats. The place of the
/// pointer does not matter for a key: iced's slider by itself answers Up and
/// Down whenever the pointer is over it, and in a stop it does not. A press on
/// the control moves the focus to it, and a press elsewhere takes the focus
/// away.
///
/// Do not wrap a control that takes the focus itself, such as a text field, an
/// editor, a [`sidebar_list`](super::sidebar_list) or a
/// [`pick_list`](super::pick_list): it would be two stops. For a choice, use
/// that `pick_list`; iced's own gets a stop here, but no key opens its menu.
/// [`text_field`](super::text_field) lines up with stops by itself; put
/// [`stop_room`] round a text field of your own.
/// Do not wrap a control that is switched off either.
///
/// **The target** is at least `sizes.hit_target_bar` tall. A lower control,
/// such as a toggler, sits in the middle of it with `sizes.gap_tight` at each
/// end, and a press anywhere in the target is a press on the control.
///
/// **The focus ring** is `interaction.focus`. It goes round the outside of the
/// target in every theme, with clear space between them, because a theme such
/// as Classic has one color for `focus` and for a filled control
/// ([`style::button::active`], a selected [`style::button::list_row`]). The
/// space is `stroke.ring_offset`, or `stroke.ring` where the offset is not above
/// zero. This is an approved exception to the rule that a negative offset draws
/// the ring inside. The room for the space and the ring is always reserved, so
/// nothing moves, and the whole is that much larger than the target. The
/// corners are for a target with `radius.control`.
///
/// iced leaves the Tab key to the app: answer it with
/// `iced::widget::operation::focus_next()`, and Shift+Tab with
/// `focus_previous()`.
///
/// ```no_run
/// use iced::keyboard::key::Named;
/// use iced::widget::toggler;
/// use midgard::{style, widget, Chrome, Theme};
///
/// #[derive(Clone)]
/// enum Message {
///     NightLight(bool),
/// }
///
/// let (t, cx) = (Theme::default(), Chrome::Window);
/// let on = true;
/// let control = toggler(on)
///     .style(style::toggles::toggler(&t, cx))
///     .on_toggle(Message::NightLight);
/// let _stop = widget::focus_stop(&t, cx, control, move |key| match key {
///     Named::Enter | Named::Space => Some(Message::NightLight(!on)),
///     _ => None,
/// });
/// ```
pub fn focus_stop<'a, M: 'a>(
    t: &Theme,
    cx: Chrome,
    control: impl Into<Element<'a, M>>,
    on_key: impl Fn(Named) -> Option<M> + 'a,
) -> Element<'a, M> {
    focus_stop_at(t, cx, control, on_key, t.geometry.radius.control)
}

/// [`focus_stop`] for a target with corners of its own `radius`.
pub(super) fn focus_stop_at<'a, M: 'a>(
    t: &Theme,
    cx: Chrome,
    control: impl Into<Element<'a, M>>,
    on_key: impl Fn(Named) -> Option<M> + 'a,
    radius: f32,
) -> Element<'a, M> {
    let reserved = ring_reach(t);
    Element::new(Stop {
        control: control.into(),
        on_key: Box::new(on_key),
        reserved,
        min_height: t.sizes.hit_target_bar,
        gap: t.sizes.gap_tight,
        ring: style::focus_border(t, cx, radius + reserved),
        takes_press: true,
    })
}

/// Puts round a control the room that [`focus_stop`] keeps for its ring, and
/// draws nothing.
///
/// Use it for a text field of your own that stands at the end of a row
/// ([`text_field`](super::text_field) has the room): the field takes the
/// focus itself and so has no stop, and without this room it would be wider
/// than a pick list in a stop beside it. In a field with a unit or step buttons,
/// put it round the text field only; a button in its own stop has the room.
/// A control keeps its width, so one that fills still fills.
///
/// The edges line up for controls that are `sizes.field_height` tall. A stop
/// keeps more room at the ends of a lower control (see [`focus_stop`]).
///
/// ```no_run
/// use iced::widget::text_input;
/// use midgard::{style, widget, Chrome, Theme};
///
/// #[derive(Clone)]
/// enum Message {
///     Name(String),
/// }
///
/// let (t, cx) = (Theme::default(), Chrome::Window);
/// let field = text_input("Name", "")
///     .style(style::text_input::rest(&t, cx))
///     .on_input(Message::Name);
/// let _control = widget::stop_room(&t, field);
/// ```
pub fn stop_room<'a, M: 'a>(t: &Theme, control: impl Into<Element<'a, M>>) -> Element<'a, M> {
    container(control).padding(ring_reach(t)).into()
}

/// The clear space between a control and a focus ring that is outside it in
/// every theme: `stroke.ring_offset`, or the width of the ring where the theme
/// draws rings inside. A theme can have one color for `focus` and for the fill
/// of the control, so a ring that touched the fill would not show.
pub(super) fn ring_gap(t: &Theme) -> f32 {
    let stroke = t.geometry.stroke;
    if stroke.ring_offset > 0.0 {
        stroke.ring_offset
    } else {
        stroke.ring
    }
}

/// How far the outer edge of such a ring is from its control.
pub(super) fn ring_reach(t: &Theme) -> f32 {
    ring_gap(t) + t.geometry.stroke.ring
}

/// A [`focus_stop`] for a `button` that has a fixed place, such as the close
/// button of a window header. Enter or Space sends `on_press`. The target is
/// the button and `reserved` space for the ring on each side, at least
/// `min_height` tall, with no other space round it. A press with the pointer
/// takes the focus from the button and does not give it: the ring of a press
/// that was let go elsewhere would let the next Enter press it.
pub(crate) fn button_stop<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    button: impl Into<Element<'a, M>>,
    on_press: M,
    reserved: f32,
    min_height: f32,
) -> Element<'a, M> {
    Element::new(Stop {
        control: button.into(),
        on_key: Box::new(move |key| {
            matches!(key, Named::Enter | Named::Space).then(|| on_press.clone())
        }),
        reserved,
        min_height,
        gap: 0.0,
        ring: style::focus_border(t, cx, t.geometry.radius.control + reserved),
        takes_press: false,
    })
}

/// A control with the keyboard focus that iced does not give it.
struct Stop<'a, M> {
    control: Element<'a, M>,
    on_key: Box<dyn Fn(Named) -> Option<M> + 'a>,
    /// The space round the target for a ring outside it. Zero, in a
    /// [`button_stop`] only, puts the ring inside.
    reserved: f32,
    /// The least height of the target.
    min_height: f32,
    /// The space at each end of a control that is lower than the target.
    gap: f32,
    ring: Border,
    /// A press on the control moves the focus to it.
    takes_press: bool,
}

#[derive(Default)]
struct Focus(bool);

impl Focusable for Focus {
    fn is_focused(&self) -> bool {
        self.0
    }

    fn focus(&mut self) {
        self.0 = true;
    }

    fn unfocus(&mut self) {
        self.0 = false;
    }
}

/// The pointer as the control sees it: anywhere in the target is on the
/// control.
fn aim(cursor: mouse::Cursor, target: Rectangle, control: Rectangle) -> mouse::Cursor {
    let Some(at) = cursor.position_over(target) else {
        return cursor;
    };
    // The far edges are not part of a rectangle.
    let clamp = |v: f32, start: f32, length: f32| v.min(start + length - 0.5).max(start);
    mouse::Cursor::Available(Point::new(
        clamp(at.x, control.x, control.width),
        clamp(at.y, control.y, control.height),
    ))
}

/// The pointer that a control may see with `event`: none with a key. A key
/// belongs to the focused control, but iced's slider answers Up and Down
/// wherever the focus is, as long as the pointer is over it.
pub(super) fn pointer_for(event: &Event, cursor: mouse::Cursor) -> mouse::Cursor {
    match event {
        Event::Keyboard(_) => mouse::Cursor::Unavailable,
        _ => cursor,
    }
}

impl<M> Widget<M, iced::Theme, iced::Renderer> for Stop<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Focus>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Focus::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.control)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.control));
    }

    fn size(&self) -> Size<Length> {
        let width = self.control.as_widget().size().width;
        let fills = width.is_fill();
        Size::new(if fills { width } else { Length::Shrink }, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let mut lay_out = |ends: f32| {
            let space = Size::new(2.0 * (self.reserved + ends), 2.0 * self.reserved);
            let limits = limits.loose().shrink(space);
            self.control
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &limits)
        };
        let mut control = lay_out(0.0);
        let mut ends = 0.0;
        // Low enough for clear space above and below: keep it at the ends too.
        if control.size().height + 2.0 * self.gap <= self.min_height {
            ends = self.gap;
            control = lay_out(ends);
        }
        let size = control.size();
        let height = size.height.max(self.min_height);
        let at = Point::new(
            self.reserved + ends,
            self.reserved + (height - size.height) / 2.0,
        );
        layout::Node::with_children(
            Size::new(
                size.width + 2.0 * (self.reserved + ends),
                height + 2.0 * self.reserved,
            ),
            vec![control.move_to(at)],
        )
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.focusable(None, layout.bounds(), tree.state.downcast_mut::<Focus>());
        operation.traverse(&mut |operation| {
            self.control.as_widget_mut().operate(
                &mut tree.children[0],
                layout.child(0),
                renderer,
                operation,
            );
        });
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        let control = layout.child(0);
        self.control.as_widget_mut().update(
            &mut tree.children[0],
            event,
            control,
            aim(
                pointer_for(event, cursor),
                layout.bounds(),
                control.bounds(),
            ),
            renderer,
            clipboard,
            shell,
            viewport,
        );

        let focus = tree.state.downcast_mut::<Focus>();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. }) => {
                let pressed = self.takes_press && cursor.is_over(layout.bounds());
                if focus.0 != pressed {
                    focus.0 = pressed;
                    shell.request_redraw();
                }
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(key),
                modifiers,
                repeat,
                ..
            }) if focus.0 && modifiers.is_empty() && !shell.is_event_captured() => {
                if let Some(message) = (self.on_key)(*key) {
                    if !(*repeat && matches!(key, Named::Enter | Named::Space)) {
                        shell.publish(message);
                    }
                    shell.capture_event();
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let control = layout.child(0);
        self.control.as_widget().mouse_interaction(
            &tree.children[0],
            control,
            aim(cursor, layout.bounds(), control.bounds()),
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let control = layout.child(0);
        self.control.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            control,
            aim(cursor, layout.bounds(), control.bounds()),
            viewport,
        );
        if tree.state.downcast_ref::<Focus>().0 {
            // A layer of its own, or an icon in the control could cover the ring.
            renderer.with_layer(*viewport, |renderer| {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: layout.bounds(),
                        border: self.ring,
                        ..renderer::Quad::default()
                    },
                    iced::Color::TRANSPARENT,
                );
            });
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, iced::Theme, iced::Renderer>> {
        self.control.as_widget_mut().overlay(
            &mut tree.children[0],
            layout.child(0),
            renderer,
            viewport,
            translation,
        )
    }
}

/// Keeps the focused control of a scrolling page in view, whatever the control
/// is: iced's scrollable does not follow the focus.
///
/// `page` is the scrollable, or anything that holds it. When the focus moves
/// to a control that is out of view, the page scrolls just far enough to show
/// it, and all of its [`settings_row`](super::settings_row) if that fits. A
/// focused control also comes back when it answers a key. One that was in view
/// stays in view when the window changes size or the page changes round it.
/// The wheel and the scrollbar can still move it out of view, and a press with
/// the pointer scrolls nothing. Only vertical scrolling follows, and in
/// scrollables inside each other all of them do.
///
/// It works for every widget that takes part in iced's focus order. The Tab
/// key is up to the app: see [`focus_stop`]. As there, no control in the page
/// gets a key because the pointer is over it, so **a slider without
/// [`focus_stop`] answers no key in here**.
///
/// **To show something other than the focused control**, such as an error
/// message under a control, give it a `container` with an id and return
/// [`show_in_view`] with that id. Do not scroll to it with an operation of your
/// own that reads how far the page is scrolled: this wrapper can scroll while
/// that operation looks, and its position is then old.
///
/// For that, the page sees no pointer while it handles a keyboard event. An
/// iced `mouse_area` in the page under the pointer therefore sends `on_exit`
/// for a key, also one that nothing uses, and `on_enter` at the next event.
///
/// ```no_run
/// use iced::widget::{column, scrollable};
/// use midgard::widget;
///
/// # type Message = ();
/// let rows = column![/* the settings */];
/// let _page: iced::Element<'_, Message> =
///     widget::keep_focus_in_view(scrollable(rows).width(iced::Fill));
/// ```
pub fn keep_focus_in_view<'a, M: 'a>(page: impl Into<Element<'a, M>>) -> Element<'a, M> {
    Element::new(KeepInView { page: page.into() })
}

/// Scrolls the container with this `id` into view, such as an error message
/// under a control, on a page that is wrapped in [`keep_focus_in_view`] or on
/// any other scrollable.
///
/// Give the container the same id, with `container(message).id("name-error")`,
/// and return this task from the update that shows the message. The page
/// scrolls just far enough to show all of the container. It never yields a
/// message.
///
/// The focused control stays in view too, with all of its
/// [`settings_row`](super::settings_row), where it is in the same scrollable and
/// both fit. Where they do not fit, the named container wins. A container that
/// is taller than the page fills it. When the same update also moves the focus,
/// run that task first: `focus.chain(show_in_view(id))`.
///
/// Only vertical scrolling follows. Nothing happens when no container has the
/// id.
///
/// ```no_run
/// use iced::widget::{container, operation, text};
/// use midgard::widget;
///
/// # type Message = ();
/// let error = container(text("This name is in use.")).id("name-error");
/// # let _page: iced::Element<'_, Message> = error.into();
/// // In `update`, when the save fails:
/// let _task: iced::Task<Message> =
///     operation::focus("name").chain(widget::show_in_view("name-error"));
/// ```
pub fn show_in_view<M: Send + 'static>(id: impl Into<Id>) -> Task<M> {
    iced::advanced::widget::operate(Show(id.into()))
}

/// The operation of [`show_in_view`]. Its own pass only walks the page, so that
/// [`keep_focus_in_view`] follows the focus first: a page that scrolls after the
/// next pass has read how far it is scrolled would leave that pass with an old
/// position.
struct Show(Id);

impl<T> Operation<T> for Show {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        operate(self);
    }

    fn finish(&self) -> Outcome<T> {
        Outcome::Chain(Box::new(FindFocus {
            wanted: Some(self.0.clone()),
            ..FindFocus::default()
        }))
    }
}

/// Reports the bounds of a settings row to [`keep_focus_in_view`], through
/// [`Operation::custom`], before the row's control.
pub(super) struct RowMark;

/// The id of a container that [`keep_focus_in_view`] shows all of, if it fits,
/// when the focus is in it: a frame with a focus ring round a control.
pub(super) const WHOLE: Id = Id::new("midgard whole in view");

/// The page. A widget cannot scroll the scrollable that it is in, so this one,
/// on the outside, does it with an [`Operation`].
struct KeepInView<'a, M> {
    page: Element<'a, M>,
}

/// What [`KeepInView`] last saw of its page.
#[derive(Default)]
struct Last {
    size: Size,
    resized: bool,
    /// Which control had the focus, as in [`Found::id`], and its bounds.
    focused: Option<(usize, Rectangle)>,
    in_view: bool,
}

/// When [`KeepInView::follow`] scrolls.
#[derive(Clone, Copy, PartialEq)]
enum Follow {
    Never,
    /// If the focus moved, or something moved a control that was in view.
    Change,
    Always,
}

impl<M> KeepInView<'_, M> {
    /// Scrolls to the focused control if `when` says so. Returns whether it
    /// scrolled.
    fn follow(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        when: Follow,
    ) -> bool {
        let last = tree.state.downcast_mut::<Last>();
        let (tree, layout) = (&mut tree.children[0], layout.child(0));
        let page = self.page.as_widget_mut();
        let mut find = FindFocus::default();
        page.operate(
            tree,
            layout,
            renderer,
            &mut operation::black_box::<(), ()>(&mut find),
        );

        let focused = find.found.as_ref().map(|f| (f.id, f.bounds));
        let id = |focused: Option<(usize, Rectangle)>| focused.map(|(id, _)| id);
        let went = id(focused) != id(last.focused);
        let shifted = std::mem::take(&mut last.resized) || focused != last.focused;
        last.focused = focused;

        let steps = find.steps();
        let scroll = !steps.is_empty()
            && match when {
                Follow::Never => false,
                Follow::Change => went || (shifted && last.in_view),
                Follow::Always => true,
            };
        last.in_view = scroll || steps.is_empty();
        if scroll {
            let mut by = ScrollBy { steps, next: 0 };
            page.operate(
                tree,
                layout,
                renderer,
                &mut operation::black_box::<(), ()>(&mut by),
            );
        }
        scroll
    }
}

/// Finds the focused control and the scrollables round it, and, for
/// [`show_in_view`], a container by its id.
#[derive(Default)]
struct FindFocus {
    /// Each scrollable's bounds and how far its content is moved.
    views: Vec<(Rectangle, Vector)>,
    /// The scrollable whose content comes next.
    entering: Option<usize>,
    /// The scrollables round the current widget, the outer one first.
    path: Vec<usize>,
    /// The last settings row or [`WHOLE`] container.
    row: Option<Rectangle>,
    found: Option<Found>,
    /// The id of a container to show.
    wanted: Option<Id>,
    /// That container's bounds, and the scrollables round it.
    target: Option<(Rectangle, Vec<usize>)>,
}

struct Found {
    /// The address of the control's state, only to tell controls apart. iced
    /// keeps the state in one place while the control lives. The place in the
    /// focus order would not do: it changes when a control before this one
    /// comes or goes.
    id: usize,
    bounds: Rectangle,
    row: Option<Rectangle>,
    path: Vec<usize>,
}

impl FindFocus {
    /// The scrollables that must move to show the focused control, and how far
    /// down.
    fn steps(&self) -> Vec<(usize, f32)> {
        self.found.as_ref().map_or_else(Vec::new, |found| {
            // All of the row, if the row fits.
            self.steps_to(&found.path, found.bounds, [found.row])
        })
    }

    /// The same for the wanted container, together with the focused control if
    /// they fit.
    fn steps_to_wanted(&self) -> Vec<(usize, f32)> {
        let Some((target, path)) = &self.target else {
            return Vec::new();
        };
        let focused = self.found.as_ref().filter(|found| found.path == *path);
        let row = focused.and_then(|found| found.row);
        let control = focused.map(|found| found.bounds);
        let both = [row, control].map(|b| b.map(|b| b.union(target)));
        self.steps_to(path, *target, both)
    }

    /// Shows the first of `wider` that fits the innermost scrollable, or else
    /// `least`, in all of the scrollables of `path`.
    fn steps_to(
        &self,
        path: &[usize],
        least: Rectangle,
        wider: impl IntoIterator<Item = Option<Rectangle>>,
    ) -> Vec<(usize, f32)> {
        let mut steps = Vec::new();
        let Some(&inner) = path.last() else {
            return steps;
        };
        let height = self.views[inner].0.height;
        let fits = |r: &Rectangle| r.height <= height;
        let mut target = wider.into_iter().flatten().find(fits).unwrap_or(least);
        for &i in path.iter().rev() {
            let (view, moved) = self.views[i];
            target = target - moved;
            let step = step(view, target);
            if step != 0.0 {
                steps.push((i, step));
                target.y -= step;
            }
        }
        steps
    }
}

/// The least distance to scroll down to show `target` in `view`. One that is
/// too tall fills the view.
pub(super) fn step(view: Rectangle, target: Rectangle) -> f32 {
    let above = target.y - view.y;
    let below = above + target.height - view.height;
    let step = if above < 0.0 {
        above.max(below).min(0.0)
    } else {
        below.min(above).max(0.0)
    };
    // iced moves the content by whole pixels, so less than half of one is
    // rounding, and a step must not end just short of the control.
    if step.abs() < 0.5 {
        0.0
    } else {
        step.abs().ceil().copysign(step)
    }
}

impl<T> Operation<T> for FindFocus {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        // A scrollable reports itself just before its content.
        let entered = self.entering.take();
        self.path.extend(entered);
        operate(self);
        if entered.is_some() {
            self.path.pop();
        }
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id == Some(&WHOLE) {
            self.row = Some(bounds);
        }
        if id.is_some() && id == self.wanted.as_ref() {
            self.target = Some((bounds, self.path.clone()));
        }
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        _content_bounds: Rectangle,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        self.entering = Some(self.views.len());
        self.views.push((bounds, translation));
    }

    fn focusable(&mut self, _id: Option<&Id>, bounds: Rectangle, state: &mut dyn Focusable) {
        if state.is_focused() {
            self.found = Some(Found {
                id: std::ptr::from_mut(state).cast::<()>() as usize,
                bounds,
                row: self.row.filter(|row| row.contains(bounds.center())),
                path: self.path.clone(),
            });
        }
    }

    fn custom(&mut self, _id: Option<&Id>, bounds: Rectangle, state: &mut dyn std::any::Any) {
        if state.is::<RowMark>() {
            self.row = Some(bounds);
        }
    }

    /// Only [`show_in_view`] runs this as a whole operation: it scrolls next.
    fn finish(&self) -> Outcome<T> {
        let steps = self.steps_to_wanted();
        if steps.is_empty() {
            Outcome::None
        } else {
            Outcome::Chain(Box::new(ScrollBy { steps, next: 0 }))
        }
    }
}

/// Scrolls the scrollables, numbered in the order of [`FindFocus::views`],
/// down by these distances.
struct ScrollBy {
    steps: Vec<(usize, f32)>,
    next: usize,
}

impl<T> Operation<T> for ScrollBy {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        _translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        if let Some((_, y)) = self.steps.iter().find(|(i, _)| *i == self.next) {
            state.scroll_by(AbsoluteOffset { x: 0.0, y: *y }, bounds, content_bounds);
        }
        self.next += 1;
    }
}

impl<M> Widget<M, iced::Theme, iced::Renderer> for KeepInView<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Last>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Last::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.page)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.page));
    }

    fn size(&self) -> Size<Length> {
        self.page.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let page = self
            .page
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        let size = page.size();
        let last = tree.state.downcast_mut::<Last>();
        last.resized |= last.size != size;
        last.size = size;
        layout::Node::with_children(size, vec![page])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.page.as_widget_mut().operate(
            &mut tree.children[0],
            layout.child(0),
            renderer,
            operation,
        );
        // The operation may have moved the focus.
        self.follow(tree, layout, renderer, Follow::Change);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        self.page.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout.child(0),
            pointer_for(event, cursor),
            renderer,
            clipboard,
            shell,
            viewport,
        );
        let when = match event {
            // The press may have moved the focus. If the page scrolled now, the
            // button would come up over something else.
            Event::Mouse(mouse::Event::ButtonPressed(_))
            | Event::Touch(touch::Event::FingerPressed { .. }) => Follow::Never,
            Event::Keyboard(keyboard::Event::KeyPressed { .. }) if shell.is_event_captured() => {
                Follow::Always
            }
            Event::Window(window::Event::RedrawRequested(_)) => Follow::Change,
            _ => return,
        };
        if self.follow(tree, layout, renderer, when) {
            shell.request_redraw();
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.page.as_widget().mouse_interaction(
            &tree.children[0],
            layout.child(0),
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.page.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout.child(0),
            cursor,
            viewport,
        );
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, iced::Theme, iced::Renderer>> {
        self.page.as_widget_mut().overlay(
            &mut tree.children[0],
            layout.child(0),
            renderer,
            viewport,
            translation,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use iced::advanced::widget::operation::focusable;
    use iced::keyboard::Modifiers;
    use iced::widget::{button, column, scrollable, slider, text_input, toggler, Space};
    use iced::Fill;
    use Named::{ArrowDown, ArrowRight, ArrowUp, Enter};

    use crate::convert::ColorExt;
    use crate::style::every_theme_and_chrome;
    use crate::widget::testing::App;

    #[derive(Debug, Clone, PartialEq)]
    enum Msg {
        Toggle(bool),
        Slide(f32),
        Key(Named),
        Typed(usize),
    }

    fn switch(t: &Theme, cx: Chrome) -> Element<'static, Msg> {
        toggler(true)
            .size(28)
            .style(style::toggles::toggler(t, cx))
            .on_toggle(Msg::Toggle)
            .into()
    }

    fn volume(t: &Theme, cx: Chrome) -> Element<'static, Msg> {
        slider(0.0..=10.0, 5.0, Msg::Slide)
            .style(style::slider::rest(t, cx))
            .into()
    }

    fn keyed(t: &Theme, cx: Chrome, control: Element<'static, Msg>) -> Element<'static, Msg> {
        focus_stop(t, cx, control, |key| match key {
            Named::Tab => None,
            key => Some(Msg::Key(key)),
        })
    }

    fn field(i: usize) -> Element<'static, Msg> {
        text_input("", "")
            .id(format!("field {i}"))
            // Whole pixels, for the tests that look at them.
            .line_height(iced::Pixels(20.0))
            .on_input(move |_| Msg::Typed(i))
            .into()
    }

    /// A field, a toggler, a slider and a field, one under the other.
    fn stops(t: &Theme, cx: Chrome) -> App<Msg> {
        let page = column![
            field(0),
            keyed(t, cx, switch(t, cx)),
            keyed(t, cx, volume(t, cx)),
            field(1),
        ];
        App::new(Size::new(200.0, 300.0), page)
    }

    #[test]
    fn tab_goes_from_control_to_control_in_order() {
        let mut app = stops(&Theme::default(), Chrome::Window);
        assert_eq!(app.stops(), (None, 4));
        for i in 0..4 {
            app.tab();
            assert_eq!(app.stops(), (Some(i), 4));
        }
        app.shift_tab();
        app.shift_tab();
        assert_eq!(app.stops(), (Some(1), 4));
    }

    #[test]
    fn keys_reach_the_focused_control_only() {
        let mut app = stops(&Theme::default(), Chrome::Window);
        assert_eq!(app.press(Enter), []);
        assert!(!app.captured);
        app.tab();
        app.tab();
        assert_eq!(app.press(Enter), [Msg::Key(Enter)]);
        assert!(app.captured);
        assert_eq!(app.press(Named::Tab), []);
        assert!(!app.captured, "a key without a message is the app's");
        assert_eq!(app.press_with(Enter, Modifiers::CTRL, false), []);
        assert!(!app.captured, "a key with a modifier is the app's");
    }

    #[test]
    fn a_key_goes_to_the_focus_and_not_to_a_slider_under_the_pointer() {
        let (t, cx) = (Theme::default(), Chrome::Window);
        let mut app = App::new(
            Size::new(200.0, 300.0),
            column![
                keyed(&t, cx, switch(&t, cx)),
                keyed(&t, cx, volume(&t, cx)),
                keyed(&t, cx, switch(&t, cx)),
            ],
        );
        let slider = app.seen().stops[1];
        // On the slider, and on the space of its target above it.
        let above = Point::new(slider.center_x(), slider.y + 6.0);
        for at in [Some(slider.center()), Some(above)] {
            app.operate(focusable::unfocus::<()>());
            let none = Modifiers::empty();
            for key in [ArrowUp, ArrowDown] {
                assert_eq!(app.press_at(key, none, false, at), []);
                assert!(!app.captured);
            }
            for stop in 0..3 {
                app.tab();
                assert_eq!(app.stops().0, Some(stop));
                for key in [ArrowUp, ArrowDown] {
                    let got = app.press_at(key, none, false, at);
                    assert_eq!(got, [Msg::Key(key)], "stop {stop}");
                    // The app's own shortcut.
                    let got = app.press_at(key, Modifiers::CTRL, false, at);
                    assert_eq!(got, [], "stop {stop}");
                    assert!(!app.captured);
                }
            }
        }
    }

    #[test]
    fn a_page_keeps_keys_from_a_bare_slider_under_the_pointer() {
        let (t, cx) = (Theme::default(), Chrome::Window);
        let rows = column![volume(&t, cx), keyed(&t, cx, switch(&t, cx)), field(0)];
        let mut app = App::new(ROOM, keep_focus_in_view(scrollable(rows)));
        let at = Some(Point::new(100.0, 8.0));
        let press = |app: &mut App<Msg>| app.press_at(ArrowDown, Modifiers::empty(), false, at);
        assert_eq!(press(&mut app), []);
        app.tab();
        assert_eq!(press(&mut app), [Msg::Key(ArrowDown)]);
        app.tab();
        assert_eq!(press(&mut app), []);
    }

    #[test]
    fn the_wheel_with_ctrl_goes_to_the_control_under_the_pointer() {
        let mut app = stops(&Theme::default(), Chrome::Window);
        app.tab();
        app.tab();
        let at = Some(app.seen().stops[2].center());
        let delta = mouse::ScrollDelta::Lines { x: 0.0, y: 1.0 };
        let turn = Event::Mouse(mouse::Event::WheelScrolled { delta });
        assert_eq!(app.send(turn.clone(), at), []);
        app.hold(Modifiers::CTRL);
        assert_eq!(app.send(turn, at), [Msg::Slide(6.0)]);
        assert_eq!(app.stops().0, Some(1), "the focus stays");
    }

    #[test]
    fn a_held_enter_counts_once_and_a_held_arrow_repeats() {
        let mut app = stops(&Theme::default(), Chrome::Window);
        app.tab();
        app.tab();
        for key in [Enter, Named::Space] {
            assert_eq!(app.press_with(key, Modifiers::empty(), true), []);
            assert!(app.captured);
        }
        let held = app.press_with(ArrowRight, Modifiers::empty(), true);
        assert_eq!(held, [Msg::Key(ArrowRight)]);
    }

    #[test]
    fn a_press_moves_the_focus_to_the_control_or_away() {
        let mut app = stops(&Theme::default(), Chrome::Window);
        let bounds = app.seen().stops;
        assert_eq!(app.click(bounds[1].center()), [Msg::Toggle(false)]);
        assert_eq!(app.stops().0, Some(1));
        app.click(bounds[2].center());
        assert_eq!(app.stops().0, Some(2));
        app.click(Point::new(100.0, 290.0));
        assert_eq!(app.stops().0, None);
    }

    #[test]
    fn the_whole_target_presses_the_control() {
        for (t, cx) in every_theme_and_chrome() {
            let mut app = stops(&t, cx);
            let target = app.seen().stops[1];
            assert!(target.height >= t.sizes.hit_target_bar);
            let corner = Point::new(target.x + 1.0, target.y + 1.0);
            assert_eq!(app.click(corner), [Msg::Toggle(false)]);
            assert_eq!(app.tap(corner), [Msg::Toggle(false)]);
        }
    }

    #[test]
    fn a_ring_shows_whole_round_the_focused_control_and_moves_nothing() {
        for (t, cx) in every_theme_and_chrome() {
            let g = t.ground(cx);
            let focus = g.interaction.focus.into_iced().into_rgba8();
            let base = g.surface.base.into_iced();
            let ring = t.geometry.stroke.ring;
            assert!(ring >= 2.0);
            let mut app = stops(&t, cx);
            let before = app.seen().stops;
            for stop in [1, 2] {
                app.operate(focusable::unfocus::<()>());
                let sides = |app: &mut App<Msg>| {
                    let shot = app.draw(base, None);
                    let b = before[stop];
                    let c = b.center();
                    // The ring, and the clear space inside it.
                    [0.5, ring + 0.5].map(|d| {
                        [
                            Point::new(c.x, b.y + d),
                            Point::new(c.x, b.y + b.height - d),
                            Point::new(b.x + d, c.y),
                            Point::new(b.x + b.width - d, c.y),
                        ]
                        .map(|p| shot.at(p))
                    })
                };
                let bare = base.into_rgba8();
                assert_eq!(sides(&mut app), [[bare; 4]; 2], "{} {cx:?}", t.name);
                app.operate(focusable::focus::<()>("field 0".into()));
                (0..stop).for_each(|_| app.tab());
                assert_eq!(sides(&mut app), [[focus; 4], [bare; 4]], "{}", t.name);
                assert_eq!(app.seen().stops, before);
            }
        }
    }

    /// In Classic, the focus, active and selection colors are the same.
    #[test]
    fn the_ring_is_outside_a_filled_control_with_the_ground_between_them() {
        for (t, cx) in every_theme_and_chrome() {
            let g = t.ground(cx);
            let pixel = |color: midgard_theme::Color| color.into_iced().into_rgba8();
            let base = g.surface.base;
            let (ring, gap) = (t.geometry.stroke.ring, ring_gap(&t));
            assert!(ring >= 2.0 && gap >= 2.0);
            // Whole pixels, and no text over the places that the test looks at.
            let size = Size::new(120.0, 40.0);
            let filled = || {
                button(Space::new())
                    .width(size.width)
                    .height(size.height)
                    .on_press(Msg::Toggle(true))
            };
            let controls: [(&str, Element<'static, Msg>, _); 2] = [
                (
                    "active button",
                    filled().style(style::button::active(&t, cx)).into(),
                    g.interaction.active,
                ),
                (
                    "selected row",
                    filled()
                        .style(style::button::list_row(&t, cx, true, false))
                        .into(),
                    g.interaction.selection,
                ),
            ];
            for (name, control, fill) in controls {
                let label = format!("{name}, {} {:?} {cx:?}", t.name, t.mode);
                let mut app = App::new(ROOM, column![keyed(&t, cx, control)].padding(10));
                let stop = app.seen().stops[0];
                assert_eq!(stop.size(), size.expand([2.0 * (gap + ring); 2]), "{label}");

                // From the outer edge of the stop inward, on each side.
                let side = |app: &mut App<Msg>, depth: f32| {
                    let shot = app.draw(base.into_iced(), None);
                    let (c, d) = (stop.center(), depth + 0.5);
                    [
                        Point::new(c.x, stop.y + d),
                        Point::new(c.x, stop.y + stop.height - d),
                        Point::new(stop.x + d, c.y),
                        Point::new(stop.x + stop.width - d, c.y),
                    ]
                    .map(|p| shot.at(p))
                };
                for (focused, color) in [(false, base), (true, g.interaction.focus)] {
                    if focused {
                        app.tab();
                    }
                    for (depth, want) in [
                        (0.0, color),
                        (ring - 1.0, color),
                        (ring, base),
                        (ring + gap - 1.0, base),
                        (ring + gap, fill),
                    ] {
                        let got = side(&mut app, depth);
                        assert_eq!(got, [pixel(want); 4], "{label}, {depth} deep");
                    }
                    assert_eq!(
                        app.seen().stops[0],
                        stop,
                        "{label}: the focus moves nothing"
                    );
                }
            }
        }
    }

    const ROOM: Size = Size::new(200.0, 200.0);

    /// Twenty controls that scroll, of three kinds, `gap` apart.
    fn page(gap: f32) -> Element<'static, Msg> {
        let (t, cx) = (Theme::default(), Chrome::Window);
        let rows = (0..20).map(|i| match i % 3 {
            0 => field(i),
            1 => keyed(&t, cx, switch(&t, cx)),
            _ => keyed(&t, cx, volume(&t, cx)),
        });
        keep_focus_in_view(
            scrollable(column(rows).spacing(gap))
                .width(Fill)
                .height(Fill),
        )
    }

    fn offset(app: &mut App<Msg>) -> f32 {
        app.seen().scrolls[0].1
    }

    /// Whether the whole of stop `i` is on screen.
    fn in_view(app: &mut App<Msg>, i: usize) -> bool {
        let seen = app.seen();
        let (view, offset) = seen.scrolls[0];
        let (top, height) = (seen.stops[i].y - offset, seen.stops[i].height);
        top >= view.y - 0.5 && top + height <= view.y + view.height + 0.5
    }

    #[test]
    fn the_page_scrolls_with_the_focus_both_ways() {
        let mut app = App::new(ROOM, page(8.0));
        assert!(!in_view(&mut app, 19));
        for i in 0..20 {
            app.tab();
            assert_eq!(app.stops().0, Some(i));
            assert!(in_view(&mut app, i), "down to {i}");
        }
        for i in (0..19).rev() {
            app.shift_tab();
            assert!(in_view(&mut app, i), "up to {i}");
        }
        assert_eq!(offset(&mut app), 0.0);
        app.operate(focusable::focus::<()>("field 18".into()));
        assert!(in_view(&mut app, 18));
    }

    #[test]
    fn a_control_in_view_scrolls_nothing() {
        let mut app = App::new(ROOM, page(8.0));
        app.tab();
        app.tab();
        app.press(ArrowDown);
        app.redraw();
        assert_eq!(offset(&mut app), 0.0);
    }

    #[test]
    fn the_wheel_moves_the_focused_control_out_and_a_key_brings_it_back() {
        let mut app = App::new(ROOM, page(8.0));
        app.tab();
        app.tab();
        app.wheel(Point::new(100.0, 100.0), -400.0);
        app.redraw();
        assert_eq!(offset(&mut app), 400.0);
        // The app's own key, then one that the control answers.
        app.press(Named::Tab);
        assert_eq!(offset(&mut app), 400.0);
        app.press(ArrowDown);
        assert!(in_view(&mut app, 1));
    }

    #[test]
    fn a_press_does_not_scroll_the_control_from_under_the_pointer() {
        let mut app = App::new(ROOM, page(8.0));
        let toggle = app.seen().stops[1];
        // The toggler shows at the top by its lower half.
        let cut = toggle.y + toggle.height / 2.0;
        app.wheel(Point::new(100.0, 100.0), -cut);
        let at = Point::new(toggle.center_x(), toggle.height / 2.0 - 3.0);
        assert_eq!(app.click(at), [Msg::Toggle(false)]);
        assert_eq!(app.stops().0, Some(1));
        assert_eq!(offset(&mut app), cut);
    }

    #[test]
    fn a_control_in_view_stays_in_view_when_the_page_changes_round_it() {
        let mut app = App::new(ROOM, page(8.0));
        (0..4).for_each(|_| app.tab());
        assert_eq!(offset(&mut app), 0.0);
        app.resize(Size::new(200.0, 100.0));
        assert!(in_view(&mut app, 3), "a lower window");
        app.show(page(60.0));
        assert!(in_view(&mut app, 3), "more space above");
        // One that the user scrolled away stays away.
        app.wheel(Point::new(100.0, 50.0), -600.0);
        let away = offset(&mut app);
        app.show(page(61.0));
        assert_eq!(offset(&mut app), away);
    }

    #[test]
    fn without_a_focus_nothing_scrolls() {
        let mut app = App::new(ROOM, page(8.0));
        app.wheel(Point::new(100.0, 100.0), -150.0);
        app.resize(Size::new(200.0, 120.0));
        app.press(ArrowDown);
        assert_eq!(offset(&mut app), 150.0);
    }

    /// Twelve rows of 40 px in a page, `above` from its top, with a message
    /// under row `under`.
    fn form(above: f32, under: Option<usize>, message: f32) -> Element<'static, Msg> {
        let mut rows = column![Space::new().height(above)];
        for i in 0..12 {
            rows = rows.push(container(field(i)).height(40));
            if under == Some(i) {
                let space = Space::new().width(Fill).height(message);
                rows = rows.push(container(space).id("message"));
            }
        }
        scrollable(rows).width(Fill).height(Fill).into()
    }

    /// The top and bottom of the message on screen, and the page's height.
    fn message_at(app: &mut App<Msg>) -> (f32, f32, f32) {
        let mut find = FindFocus {
            wanted: Some("message".into()),
            ..FindFocus::default()
        };
        app.element.as_widget_mut().operate(
            &mut app.tree,
            Layout::new(&app.node),
            &app.renderer,
            &mut operation::black_box::<(), ()>(&mut find),
        );
        let (bounds, path) = find.target.expect("the message");
        let (view, moved) = find.views[path[0]];
        let top = bounds.y - moved.y - view.y;
        (top, top + bounds.height, view.height)
    }

    fn shows_message(app: &mut App<Msg>) -> bool {
        let (top, bottom, height) = message_at(app);
        top >= -0.5 && bottom <= height + 0.5
    }

    fn show_message(app: &mut App<Msg>) {
        app.operate::<()>(Show("message".into()));
    }

    fn focus_field(app: &mut App<Msg>, i: usize) {
        app.operate(focusable::focus::<()>(format!("field {i}").into()));
    }

    #[test]
    fn a_message_shows_when_the_focus_moves_in_the_same_update() {
        // A row near the lower edge, and one far below it.
        for row in [4, 9] {
            let mut app = App::new(ROOM, keep_focus_in_view(form(0.0, None, 30.0)));
            app.rebuild(keep_focus_in_view(form(0.0, Some(row), 30.0)));
            focus_field(&mut app, row);
            show_message(&mut app);
            app.redraw();
            let at = message_at(&mut app);
            assert!(shows_message(&mut app), "row {row}: {at:?}");
            assert!(in_view(&mut app, row), "row {row}");
        }
    }

    #[test]
    fn a_message_shows_when_the_page_has_yet_to_follow_the_focus() {
        for row in [4, 9] {
            let mut app = App::new(ROOM, keep_focus_in_view(form(0.0, None, 30.0)));
            focus_field(&mut app, row);
            // Something above moves the control down before the next frame.
            app.rebuild(keep_focus_in_view(form(300.0, Some(row), 30.0)));
            show_message(&mut app);
            let at = message_at(&mut app);
            assert!(shows_message(&mut app), "row {row}: {at:?}");
            assert!(in_view(&mut app, row), "row {row}");
        }
    }

    #[test]
    fn a_message_shows_on_a_page_without_a_focus_or_a_wrapper() {
        for wrapped in [false, true] {
            let page = form(0.0, Some(9), 30.0);
            let page = if wrapped {
                keep_focus_in_view(page)
            } else {
                page
            };
            let mut app = App::new(ROOM, page);
            show_message(&mut app);
            app.redraw();
            let (_, bottom, height) = message_at(&mut app);
            assert!(shows_message(&mut app), "{bottom} of {height}");
            assert!(height - bottom < 1.0, "no further than needed");
        }
    }

    #[test]
    fn a_message_wins_where_it_does_not_fit_with_the_focus() {
        let mut app = App::new(ROOM, keep_focus_in_view(form(0.0, Some(1), 190.0)));
        focus_field(&mut app, 1);
        show_message(&mut app);
        let at = message_at(&mut app);
        assert!(shows_message(&mut app), "{at:?}");
        app.redraw();
        assert!(shows_message(&mut app), "the next frame leaves it");
    }

    #[test]
    fn a_message_brings_back_all_of_the_row_of_the_focus() {
        let row = column![Space::new().height(60), field(0)];
        let message = Space::new().width(Fill).height(30);
        let rows = column![
            Space::new().height(300),
            container(row).id(WHOLE),
            container(message).id("message"),
            Space::new().height(600),
        ];
        let mut app = App::new(ROOM, keep_focus_in_view(scrollable(rows).height(Fill)));
        focus_field(&mut app, 0);
        app.wheel(Point::new(100.0, 100.0), -300.0);
        show_message(&mut app);
        assert!(offset(&mut app) <= 300.0, "the top of the row");
        assert!(shows_message(&mut app), "{:?}", message_at(&mut app));
    }

    #[test]
    fn a_name_that_is_not_there_scrolls_nothing() {
        let mut app = App::new(ROOM, keep_focus_in_view(form(0.0, Some(9), 30.0)));
        app.operate::<()>(Show("other".into()));
        assert_eq!(offset(&mut app), 0.0);
    }

    #[test]
    fn scrollables_inside_each_other_all_follow() {
        let inner = scrollable(column![
            Space::new().height(300),
            field(1),
            Space::new().height(300),
        ])
        .height(150);
        let beside = scrollable(Space::new().height(900)).height(50);
        let outer = scrollable(column![
            field(0),
            Space::new().height(400),
            beside,
            inner,
            Space::new().height(300),
        ])
        .height(Fill);
        let mut app: App<Msg> = App::new(ROOM, keep_focus_in_view(outer));
        app.tab();
        app.tab();
        let seen = app.seen();
        let [(view, outer), (_, beside), (list, inner)] = seen.scrolls[..] else {
            panic!("three scrollables: {:?}", seen.scrolls);
        };
        assert_eq!(beside, 0.0);
        let field = seen.stops[1];
        let in_list = field.y - inner;
        assert!(in_list >= list.y && in_list + field.height <= list.y + list.height);
        let on_page = in_list - outer;
        assert!(on_page >= view.y && on_page + field.height <= view.y + view.height);
    }
}
