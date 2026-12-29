//! A button that opens a popover to choose something in: [`picker`].
//!
//! `Picker` is the button. While it is open it keeps the choice in its widget
//! state and shows `Popover`, an iced overlay whose parts are built again from
//! that state each time it changes. What there is to choose is a [`Choice`].

use std::cell::Cell;

use iced::advanced::widget::operation::{Focusable, TextInput};
use iced::advanced::widget::{tree, Id, Operation, Tree};
use iced::advanced::{layout, mouse, overlay, renderer, Clipboard, Layout, Shell, Widget};
use iced::keyboard::{self, key::Named, Key};
use iced::widget::Button;
use iced::{touch, Element, Event, Length, Point, Rectangle, Size, Vector};
use midgard_theme::{Chrome, Theme};

use super::focus_stop;

/// What a picker chooses. It lives in the widget state of the picker.
pub(super) trait Choice: 'static {
    /// What the app gives to each view.
    type Given;
    /// What the user does in the popover. Several can come before the app
    /// answers the first of them.
    type Act: 'static;
    /// What the app gets.
    type Value;

    fn new(given: &Self::Given) -> Self;

    /// Takes what the app gives, in each new view.
    fn show(&mut self, given: &Self::Given);

    /// Starts anew: the popover opens.
    fn open(&mut self);

    fn act(&mut self, act: Self::Act) -> Answer<Self::Value>;

    /// A key pressed anywhere in the popover, without a modifier, while its
    /// stop number `focus` has the focus. With `None` it goes on to that part.
    fn key(
        &mut self,
        key: Named,
        repeat: bool,
        focus: Option<usize>,
    ) -> Option<Answer<Self::Value>>;

    /// The height of the popover when it shows all that it can. The side of the
    /// button is chosen for this height, so that a popover that gets lower
    /// while the user works stays where it is. Zero for one that does not.
    fn full_height(&self, _t: &Theme) -> f32 {
        0.0
    }

    /// Takes the height that the popover may have, before each layout. Returns
    /// whether [`content`](Self::content) must be built again for it.
    fn fit(&mut self, _t: &Theme, _room: f32) -> bool {
        false
    }

    /// The rectangle that the popover hangs from, and the greatest width that
    /// it may have. `button` is where the button is in the window.
    fn hang_from(&self, _t: &Theme, button: Rectangle) -> (Rectangle, f32) {
        (button, f32::INFINITY)
    }

    /// The popover, while its stop number `focus` has the focus.
    fn content(&self, t: &Theme, cx: Chrome, focus: Option<usize>) -> Element<'static, Self::Act>;
}

/// What a picker does after an act or a key.
pub(super) struct Answer<V> {
    /// For the app.
    pub say: Option<V>,
    /// Close, with the focus back on the button.
    pub close: bool,
}

impl<V> Answer<V> {
    pub const STAY: Self = Self {
        say: None,
        close: false,
    };
}

/// The button, and the popover that it opens. This function
/// sets the `on_press` of `button`; Enter and Space press it too.
///
/// **Typing.** In the open popover, a key that types a character without Ctrl,
/// Alt or Super, Space included, does not reach the page. Space with no
/// modifier still presses the button while that has the focus.
///
/// **Closing.** Apart from the answers of the [`Choice`], a press outside, a
/// press on the button, and the Tab key past either end of the popover close
/// it; past the first part, the focus is then on the button. So does the button
/// when it goes out of view.
pub(super) fn picker<'a, C: Choice, M: 'a>(
    t: &Theme,
    cx: Chrome,
    given: C::Given,
    button: Button<'a, Toggle>,
    on_change: impl Fn(C::Value) -> M + 'a,
) -> Element<'a, M>
where
    C::Given: 'a,
{
    let button = button.on_press(Toggle);
    Element::new(Picker::<C, M> {
        theme: t.clone(),
        cx,
        given,
        button: focus_stop(t, cx, button, |key| {
            matches!(key, Named::Enter | Named::Space).then_some(Toggle)
        }),
        content: None,
        on_change: Box::new(on_change),
    })
}

/// A press on the button of a picker.
#[derive(Debug, Clone)]
pub(super) struct Toggle;

struct Picker<'a, C: Choice, M> {
    theme: Theme,
    cx: Chrome,
    given: C::Given,
    button: Element<'a, Toggle>,
    /// The popover, for the state that it was built from. It stays from event
    /// to event and to the drawing: iced's text field keeps its look in itself,
    /// and a new one looks disabled until the next frame.
    content: Option<Element<'static, C::Act>>,
    on_change: Box<dyn Fn(C::Value) -> M + 'a>,
}

pub(super) struct State<C> {
    pub(super) choice: C,
    /// The part of the button that the page has just drawn, from the corner of
    /// the button. Only the drawing knows what every scrollable round the
    /// button hides.
    drawn: Cell<Option<Rectangle>>,
    pub(super) open: Option<Open>,
}

/// What is there only while the picker is open.
pub(super) struct Open {
    /// The part of the popover with the focus, if the button does not have it.
    focus: Option<usize>,
    /// The last part with the focus.
    last: usize,
    pub(super) tree: Tree,
    /// The layout of the parts, once there is one.
    pub(super) node: Option<layout::Node>,
    /// The part of the button in view, as in [`State::drawn`]. With none, the
    /// popover does not show and the next event closes it.
    in_view: Cell<Option<Rectangle>>,
}

impl<C: Choice> State<C> {
    fn toggle(&mut self) {
        if self.open.take().is_some() {
            return;
        }
        self.choice.open();
        self.drawn.set(None);
        self.open = Some(Open {
            focus: None,
            last: 0,
            tree: Tree::empty(),
            node: None,
            // Until the first frame.
            in_view: Cell::new(Some(Rectangle::with_size(Size::INFINITE))),
        });
    }
}

/// The popover of an open picker, built if it is not there.
fn built<'b, C: Choice>(
    kept: &'b mut Option<Element<'static, C::Act>>,
    t: &Theme,
    cx: Chrome,
    state: &mut State<C>,
) -> Option<&'b mut Element<'static, C::Act>> {
    let focus = state.open.as_ref()?.focus;
    if kept.is_none() {
        let new = state.choice.content(t, cx, focus);
        state.open.as_mut()?.tree.diff(&new);
        *kept = Some(new);
    }
    kept.as_mut()
}

/// Finds the focus among some widgets, and moves it if `want` says so.
#[derive(Default)]
struct Stops {
    want: Option<usize>,
    next: usize,
    focused: Option<usize>,
}

/// Takes the focus from every stop.
const NOWHERE: usize = usize::MAX;

impl Operation for Stops {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        match self.want {
            Some(want) if want == self.next => state.focus(),
            Some(_) => state.unfocus(),
            None => {}
        }
        if state.is_focused() {
            self.focused = Some(self.next);
        }
        self.next += 1;
    }
}

/// Which stop of `element` has the focus, after it went to `want`.
fn stop<A>(
    element: &mut Element<'_, A>,
    tree: &mut Tree,
    layout: Layout<'_>,
    renderer: &iced::Renderer,
    want: Option<usize>,
) -> Option<usize> {
    let mut stops = Stops {
        want,
        ..Stops::default()
    };
    element
        .as_widget_mut()
        .operate(tree, layout, renderer, &mut stops);
    stops.focused
}

/// Gives an operation of the page the parts of the popover, in the place of
/// the button. The page must not scroll to where the popover is, or scroll the
/// popover.
struct InPlace<'a> {
    page: &'a mut dyn Operation,
    button: Rectangle,
}

impl Operation for InPlace<'_> {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        let button = self.button;
        self.page
            .traverse(&mut |page| operate(&mut InPlace { page, button }));
    }

    fn focusable(&mut self, id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        self.page.focusable(id, self.button, state);
    }

    fn text_input(&mut self, id: Option<&Id>, _bounds: Rectangle, state: &mut dyn TextInput) {
        self.page.text_input(id, self.button, state);
    }
}

/// Lets `element` answer an event. What it asks of `shell` goes on, and what it
/// says comes back.
#[allow(clippy::too_many_arguments)]
fn update<A, M>(
    element: &mut Element<'_, A>,
    tree: &mut Tree,
    event: &Event,
    layout: Layout<'_>,
    cursor: mouse::Cursor,
    renderer: &iced::Renderer,
    clipboard: &mut dyn Clipboard,
    shell: &mut Shell<'_, M>,
    viewport: &Rectangle,
) -> Vec<A> {
    let mut acts = Vec::new();
    let mut inner = Shell::new(&mut acts);
    element.as_widget_mut().update(
        tree, event, layout, cursor, renderer, clipboard, &mut inner, viewport,
    );
    if inner.is_event_captured() {
        shell.capture_event();
    }
    if inner.is_layout_invalid() {
        shell.invalidate_layout();
    }
    if inner.are_widgets_invalid() {
        shell.invalidate_widgets();
    }
    shell.request_redraw_at(inner.redraw_request());
    shell.request_input_method(inner.input_method());
    acts
}

impl<C: Choice, M> Widget<M, iced::Theme, iced::Renderer> for Picker<'_, C, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State<C>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            choice: C::new(&self.given),
            drawn: Cell::new(None),
            open: None,
        })
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.button)]
    }

    fn diff(&self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<State<C>>();
        state.choice.show(&self.given);
        tree.diff_children(std::slice::from_ref(&self.button));
    }

    fn size(&self) -> Size<Length> {
        self.button.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.button
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        let button = &mut tree.children[0];
        self.button
            .as_widget_mut()
            .operate(button, layout, renderer, operation);

        let state = tree.state.downcast_mut::<State<C>>();
        let Some(content) = built(&mut self.content, &self.theme, self.cx, state) else {
            return;
        };
        let Some(Open {
            focus,
            last,
            tree,
            node: Some(node),
            ..
        }) = &mut state.open
        else {
            return;
        };
        let parts = Layout::new(node);
        content.as_widget_mut().operate(
            tree,
            parts,
            renderer,
            &mut InPlace {
                page: operation,
                button: layout.bounds(),
            },
        );
        // The operation may have moved the focus, also to another control.
        let now = stop(content, tree, parts, renderer, None);
        // From a part to anywhere outside, the button included.
        let left = focus.is_some() && now.is_none();
        let moved = *focus != now;
        *focus = now;
        *last = now.unwrap_or(*last);
        if moved {
            self.content = None;
        }
        // The button may have the focus while the popover is open, but only
        // when no part had it before.
        if left || now.is_none() && stop(&mut self.button, button, layout, renderer, None).is_none()
        {
            state.open = None;
        }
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
        let button = &mut tree.children[0];
        let acts = update(
            &mut self.button,
            button,
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        let state = tree.state.downcast_mut::<State<C>>();
        for Toggle in acts {
            state.toggle();
            self.content = None;
            if state.open.is_some() {
                // The popover takes the focus when it has a layout.
                stop(&mut self.button, button, layout, renderer, Some(NOWHERE));
            }
            shell.invalidate_layout();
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
        self.button.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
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
        let bounds = layout.bounds();
        let corner = Vector::new(bounds.x, bounds.y);
        let seen = bounds.intersection(viewport).map(|seen| seen - corner);
        tree.state.downcast_ref::<State<C>>().drawn.set(seen);
        self.button.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        _renderer: &iced::Renderer,
        _viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, iced::Theme, iced::Renderer>> {
        let state = tree.state.downcast_mut::<State<C>>();
        built(&mut self.content, &self.theme, self.cx, state)?;
        Some(overlay::Element::new(Box::new(Popover {
            content: &mut self.content,
            state,
            button: &mut self.button,
            button_tree: &mut tree.children[0],
            button_layout: layout,
            theme: &self.theme,
            cx: self.cx,
            anchor: layout.bounds() + translation,
            gap: self.theme.sizes.gap_tight,
            margin: self.theme.sizes.island_gap,
            on_change: &*self.on_change,
        })))
    }
}

/// Whether `event` is a key that types a character, without Ctrl, Alt or
/// Super.
fn types_a_character(event: &Event) -> bool {
    matches!(
        event,
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Character(_) | Key::Named(Named::Space),
            modifiers,
            ..
        }) if modifiers.difference(keyboard::Modifiers::SHIFT).is_empty()
    )
}

/// Whether `event` is Space with no modifier, which presses a focused button.
fn is_plain_space(event: &Event) -> bool {
    matches!(
        event,
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(Named::Space),
            modifiers,
            ..
        }) if modifiers.is_empty()
    )
}

/// The open picker.
struct Popover<'a, 'b, C: Choice, M> {
    content: &'b mut Option<Element<'static, C::Act>>,
    state: &'b mut State<C>,
    button: &'b mut Element<'a, Toggle>,
    button_tree: &'b mut Tree,
    button_layout: Layout<'b>,
    theme: &'b Theme,
    cx: Chrome,
    /// Where the button is in the window.
    anchor: Rectangle,
    /// Between the button and the popover.
    gap: f32,
    /// The least space at the edges of the window.
    margin: f32,
    on_change: &'b (dyn Fn(C::Value) -> M + 'b),
}

impl<C: Choice, M> Popover<'_, '_, C, M> {
    /// Closes the picker and puts the focus back on the button.
    fn close(&mut self, renderer: &iced::Renderer, shell: &mut Shell<'_, M>) {
        self.state.open = None;
        stop(
            self.button,
            self.button_tree,
            self.button_layout,
            renderer,
            Some(0),
        );
        shell.capture_event();
        shell.request_redraw();
    }

    /// Does what the choice answered. Returns whether the picker closed.
    fn follow(
        &mut self,
        answer: Answer<C::Value>,
        renderer: &iced::Renderer,
        shell: &mut Shell<'_, M>,
    ) -> bool {
        if let Some(value) = answer.say {
            shell.publish((self.on_change)(value));
        }
        if answer.close {
            self.close(renderer, shell);
        }
        answer.close
    }

    /// Has the parts built again: iced asks for the overlay after this.
    fn renew(&mut self, shell: &mut Shell<'_, M>) {
        *self.content = None;
        shell.invalidate_layout();
        shell.request_redraw();
    }
}

impl<C: Choice, M> overlay::Overlay<M, iced::Theme, iced::Renderer> for Popover<'_, '_, C, M> {
    /// The node is the whole window, or iced would cut the shadow off. Its
    /// child is the popover.
    fn layout(&mut self, renderer: &iced::Renderer, window: Size) -> layout::Node {
        let (anchor, widest) = self.state.choice.hang_from(self.theme, self.anchor);
        let top = anchor.y - self.gap;
        let bottom = anchor.y + anchor.height + self.gap;
        let above = (top - self.margin).max(0.0);
        let below = (window.height - self.margin - bottom).max(0.0);
        // One that is as wide as what it hangs from lines up with it, also
        // closer to the edge of the window than a popover of its own width.
        let side = if widest.is_finite() { 0.0 } else { self.margin };
        let most = Size::new(
            (window.width - 2.0 * side).max(0.0).min(widest),
            above.max(below),
        );
        if self.state.choice.fit(self.theme, most.height) {
            *self.content = None;
        }
        let full = self.state.choice.full_height(self.theme);
        let content = built(self.content, self.theme, self.cx, self.state);
        let (Some(content), Some(open)) = (content, &mut self.state.open) else {
            return layout::Node::new(window);
        };
        let node = content.as_widget_mut().layout(
            &mut open.tree,
            renderer,
            &layout::Limits::new(Size::ZERO, most),
        );
        let Size { width, height } = node.size();
        // Down, unless it only fits above, or fits nowhere and has more room
        // there.
        let y = if height.max(full) <= below || below >= above {
            bottom
        } else {
            top - height
        };
        let right = window.width - side - width;
        let x = anchor.x.min(right).max(side);
        // Whole pixels, or the focus ring would be soft.
        let node = node.move_to(Point::new(x.round(), y.round()));

        let parts = Layout::new(&node);
        if open.node.is_none() {
            let first = Some(open.last);
            open.focus = stop(content, &mut open.tree, parts, renderer, first);
        }
        open.node = Some(node.clone());
        layout::Node::with_children(window, vec![node])
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
    ) {
        // An event before this one may have closed the picker.
        let (Some(open), Some(content)) = (&mut self.state.open, self.content.as_mut()) else {
            return;
        };
        let Some(in_view) = open.in_view.get() else {
            // The page has moved the button away. The event is the page's.
            self.state.open = None;
            shell.request_redraw();
            return;
        };
        let layout = layout.child(0);
        let mut pressed = false;
        match event {
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(key),
                modifiers,
                repeat,
                ..
            }) if modifiers.is_empty() => {
                if let Some(answer) = self.state.choice.key(*key, *repeat, open.focus) {
                    shell.capture_event();
                    if !self.follow(answer, renderer, shell) {
                        self.renew(shell);
                    }
                    return;
                }
            }
            // The app's. iced's text field would let go of the focus.
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(Named::Escape),
                ..
            }) => return,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. }) => {
                pressed = cursor.is_over(layout.bounds());
                if !pressed {
                    let corner = Vector::new(self.anchor.x, self.anchor.y);
                    let button = self.anchor.intersection(&(in_view + corner));
                    if button.is_some_and(|button| cursor.is_over(button)) {
                        // The button closes the picker itself, if it is let go
                        // there. It takes the focus at once.
                        let nowhere = Some(NOWHERE);
                        open.focus = stop(content, &mut open.tree, layout, renderer, nowhere);
                        *self.content = None;
                        shell.invalidate_layout();
                    } else {
                        // Any other control gets the press as if there were no
                        // picker.
                        self.state.open = None;
                    }
                    shell.request_redraw();
                    return;
                }
            }
            _ => {}
        }

        let acts = update(
            content,
            &mut open.tree,
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            &layout.bounds(),
        );
        // The app would take it for a shortcut of its own, also from a part
        // that has no use for it. Space is left to a button with the focus,
        // which it presses.
        if types_a_character(event) {
            let presses_the_button = is_plain_space(event)
                && stop(
                    self.button,
                    self.button_tree,
                    self.button_layout,
                    renderer,
                    None,
                )
                .is_some();
            if !presses_the_button {
                shell.capture_event();
            }
        }
        let now = stop(content, &mut open.tree, layout, renderer, None);
        let mut stale = open.focus != now;
        open.focus = now;
        if pressed {
            shell.capture_event();
            if now.is_none() {
                // A press beside the parts keeps the focus where it was.
                let last = Some(open.last);
                open.focus = stop(content, &mut open.tree, layout, renderer, last);
            }
            stop(
                self.button,
                self.button_tree,
                self.button_layout,
                renderer,
                Some(NOWHERE),
            );
        }
        open.last = open.focus.unwrap_or(open.last);
        for act in acts {
            stale = true;
            let answer = self.state.choice.act(act);
            if self.follow(answer, renderer, shell) {
                return;
            }
        }
        if stale {
            self.renew(shell);
        }
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let (Some(open), Some(content)) = (&self.state.open, self.content.as_ref()) else {
            return mouse::Interaction::None;
        };
        if open.in_view.get().is_none() {
            return mouse::Interaction::None;
        }
        let layout = layout.child(0);
        let inside = content.as_widget().mouse_interaction(
            &open.tree,
            layout,
            cursor,
            &layout.bounds(),
            renderer,
        );
        // With `None` over the popover, iced gives the pointer to the page.
        if inside == mouse::Interaction::None && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Idle
        } else {
            inside
        }
    }

    fn draw(
        &self,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        let (Some(open), Some(content)) = (&self.state.open, self.content.as_ref()) else {
            return;
        };
        // iced draws the page first, and the button with it if it is in view.
        open.in_view.set(self.state.drawn.take());
        if open.in_view.get().is_none() {
            return;
        }
        let layout = layout.child(0);
        content.as_widget().draw(
            &open.tree,
            renderer,
            theme,
            style,
            layout,
            cursor,
            &layout.bounds(),
        );
    }
}
