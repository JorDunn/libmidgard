//! The docked panel: [`panel`], its [`PanelSpec`] and its [`Dock`].

use std::borrow::Cow;

use iced::advanced::widget::{tree, Operation, Tree};
use iced::advanced::{
    layout, mouse, overlay, renderer, Clipboard, Layout, Renderer as _, Shell, Widget,
};
use iced::widget::pane_grid::Line;
use iced::widget::{button, container, Column, Row};
use iced::{touch, window, Center, Element, Event, Fill, Length, Point, Rectangle, Size, Vector};
use midgard_theme::{Chrome, Sizes, Theme, TypeRole, PADDINGS};

use super::tab_bar::{one_line, Title};
use super::{centered, focus_frame};
use crate::convert::{font, ColorExt};
use crate::icon::{icon, Icon};
use crate::style;
use crate::style::pane_grid::Divider;

/// The edge of a window that a [`panel`] is docked to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dock {
    /// At the left of the content. The resize edge is on its right.
    Start,
    /// At the right of the content. The resize edge is on its left.
    End,
    /// Below the content. The resize edge is on its top.
    Bottom,
}

impl Dock {
    /// The size a panel opens at: `sizes.panel_side_default` wide at a side,
    /// `sizes.panel_bottom_default` tall at the bottom.
    pub fn default_size(self, sizes: &Sizes) -> f32 {
        match self {
            Dock::Start | Dock::End => sizes.panel_side_default,
            Dock::Bottom => sizes.panel_bottom_default,
        }
    }

    /// The minimum size of a panel: `sizes.panel_side_min` wide at a side,
    /// `sizes.panel_bottom_min` tall at the bottom. A drag never asks for
    /// less; a room too small for it draws the panel smaller (see [`panel`]).
    pub fn min_size(self, sizes: &Sizes) -> f32 {
        match self {
            Dock::Start | Dock::End => sizes.panel_side_min,
            Dock::Bottom => sizes.panel_bottom_min,
        }
    }
}

/// What a [`panel`] shows.
#[derive(Debug, Clone)]
pub struct PanelSpec<'a, M> {
    /// Where the panel is docked.
    pub dock: Dock,
    /// The title in the header. It stays on one line, and what does not fit
    /// ends in `…`.
    pub title: Cow<'a, str>,
    /// The width of a side panel or the height of a bottom panel, without the
    /// resize handle. The app owns it: start with [`Dock::default_size`] and
    /// keep what `on_resize` sends.
    pub size: f32,
    /// Whether the close button has the keyboard focus. iced buttons take no
    /// keyboard focus, so the consumer tracks it.
    pub close_focused: bool,
    /// Sent by the close button. A panel with `None` has no close button.
    pub on_close: Option<M>,
    /// The room to leave beside the panel and its handle, as far as the
    /// panel's minimum allows: width for a side panel, height for a bottom
    /// panel. `None` leaves the panel's own
    /// [minimum](Dock::min_size). It may be more than that, such as when a
    /// panel at the other side has to fit, or less, down to zero. See
    /// [`panel`].
    pub keep_beside: Option<f32>,
}

/// A panel docked inside an app window, at its side or along its bottom: a
/// header with a title and a close button, then `content`, and an edge that
/// resizes it.
///
/// Put a `Start` or `End` panel in a `row!` beside the window's content, and a
/// `Bottom` panel in a `column!` below it. The content is `Fill`; a side panel
/// is as tall as the row and a bottom panel as wide as the column.
///
/// **Look.** The panel is [`style::container::inset`](crate::style::container::inset):
/// `surface.sunken` at `radius.inset`. The title is drawn as a
/// [`section_label`](super::section_label), never in a serif face. The close
/// button shows `Icon::X`, fills on hover, and draws the focus ring when
/// [`PanelSpec::close_focused`] is set. `content` is inset from the edge far
/// enough to clear the round corners, and is clipped there. Put long content
/// in a `scrollable`. A panel is not a pane of a split view: it never dims.
///
/// **Size.** `size` is the width or the height of the panel itself. The resize
/// handle, `sizes.split_handle` wide, comes on top of it, on the side that
/// faces the content.
///
/// **Limits.** A drag keeps the size between [`Dock::min_size`] and what the
/// room leaves after the handle and [`PanelSpec::keep_beside`]. The room is
/// what the `row!` or `column!` offers the panel when it lays it out: all of
/// it, less what was laid out before the panel. A panel that does not fit is
/// drawn smaller and keeps `size`, so it grows back with the window.
///
/// **A window that is too narrow.** When the room cannot hold the minimum,
/// the handle and `keep_beside`, the panel stays at its minimum and what is
/// beside it gets less, down to nothing. When the room cannot even hold the
/// minimum and the handle, the panel is drawn under its minimum. So give the
/// window a minimum size.
///
/// **A panel at each side.** A `Start` panel is laid out first and does not
/// see the `End` panel. Give it the `End` panel to keep: that panel's size,
/// its handle and the content's own minimum. The `End` panel is offered what
/// the `Start` panel left, so it keeps the content's minimum only. Without
/// that, a wide `Start` panel leaves the content nothing and draws the `End`
/// panel under its minimum.
///
/// With it, a window that narrows takes room from the content down to its
/// minimum, then from the `Start` panel down to its minimum, then from the
/// `End` panel down to its minimum, then from the content again, and then
/// draws the `End` panel and at last the `Start` panel under their minimums.
/// A minimum window size of both panel minimums, both handles and the
/// content's minimum does not stop the panels from shrinking to their
/// minimums. It keeps the content at its minimum or more, and the panels from
/// being drawn under theirs.
///
/// **Resizing.** The edge is a hairline that fills on hover and more strongly
/// while it is dragged ([`style::pane_grid::divider`](crate::style::pane_grid::divider)),
/// and nothing moves. `on_resize` gets the new size while the pointer or a
/// finger drags the handle, already kept inside the limits. Store it and pass
/// it back as `size`. A drag starts from the size on screen. If the room
/// changes before the drag has sent a size, the drag starts again from the
/// size on screen then. After that it follows the pointer from there.
/// A move along the edge sends nothing, and neither does a drag in a room that
/// holds no size over the minimum, so the room alone never overwrites the
/// app's size. A press on the handle reaches nothing else, and the content
/// shows no hover while the handle is dragged.
///
/// **Hiding.** A hidden panel is one you leave out of the layout. iced keeps
/// the state of a widget, such as a scroll position, by its place among its
/// siblings, so put a `Space::new()` where the panel was. It takes no space.
///
/// **Keyboard.** The keys that close or resize a panel are the app's.
///
/// ```no_run
/// use iced::widget::{row, text, Space};
/// use iced::{Element, Fill};
/// use midgard::widget::{self, Dock, PanelSpec};
/// use midgard::{Chrome, Theme};
///
/// #[derive(Debug, Clone)]
/// enum Message {
///     ResizePlaces(f32),
///     ResizeDetails(f32),
///     Close(Dock),
/// }
///
/// /// The narrowest that the content between the panels may get.
/// const CONTENT_MIN: f32 = 320.0;
///
/// let t = Theme::default();
/// // The app keeps these.
/// let places = Dock::Start.default_size(&t.sizes);
/// let details = Dock::End.default_size(&t.sizes);
///
/// let start = PanelSpec {
///     dock: Dock::Start,
///     title: "Places".into(),
///     size: places,
///     close_focused: false,
///     on_close: Some(Message::Close(Dock::Start)),
///     // The end panel, its handle and the content. With the end panel
///     // hidden, this is `CONTENT_MIN` only.
///     keep_beside: Some(details + t.sizes.split_handle + CONTENT_MIN),
/// };
/// let end = PanelSpec {
///     dock: Dock::End,
///     title: "Details".into(),
///     size: details,
///     close_focused: false,
///     on_close: Some(Message::Close(Dock::End)),
///     keep_beside: Some(CONTENT_MIN),
/// };
/// let _window: Element<'_, Message> = row![
///     widget::panel(&t, Chrome::Window, start, Message::ResizePlaces, text("Home")),
///     Space::new().width(Fill).height(Fill),
///     widget::panel(&t, Chrome::Window, end, Message::ResizeDetails, text("2 MB")),
/// ]
/// .into();
/// // The smallest window that holds all of it.
/// let _min_width = Dock::Start.min_size(&t.sizes)
///     + Dock::End.min_size(&t.sizes)
///     + 2.0 * t.sizes.split_handle
///     + CONTENT_MIN;
/// ```
pub fn panel<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    spec: PanelSpec<'a, M>,
    on_resize: impl Fn(f32) -> M + 'a,
    content: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    let PanelSpec {
        dock,
        title,
        size,
        close_focused,
        on_close,
        keep_beside,
    } = spec;
    let sizes = t.sizes;
    let label_color = t.ground(cx).text.tertiary.into_iced();
    let title = Title {
        content: one_line(match super::section_label_text(t, &title) {
            Cow::Borrowed(_) => title,
            Cow::Owned(cased) => Cow::Owned(cased),
        }),
        font: font(t, TypeRole::Label),
        size: t.typography.role(TypeRole::Label).size,
        min_width: 0.0,
        max_width: f32::INFINITY,
    };
    // As tall as the close button and its focus frame, so a header is the same
    // height with and without the button.
    let header_height = sizes.hit_target_bar + 2.0 * style::container::focus_frame_padding(t);
    let title = container(Element::new(title))
        .width(Fill)
        .height(header_height)
        .align_y(Center)
        .padding([0.0, sizes.pill_gap])
        .style(move |_| container::Style {
            text_color: Some(label_color),
            ..container::Style::default()
        })
        .clip(true);
    let close = on_close.map(|message| close_button(t, cx, close_focused, message));
    let header = Row::new().push(title).extend(close).align_y(Center);
    let body = Column::new()
        .push(header)
        .push(container(content).width(Fill).height(Fill).clip(true))
        .spacing(sizes.gap_tight);
    // A rectangle stays inside a round corner when it is inset by this much of
    // the radius. A radius over half the smallest panel is drawn smaller.
    let radius = t.geometry.radius.inset.min(sizes.panel_bottom_min / 2.0);
    let corner = (radius * (1.0 - std::f32::consts::FRAC_1_SQRT_2)).ceil();
    let body = container(body)
        .width(Fill)
        .height(Fill)
        .padding(sizes.pill_gap.max(corner))
        .style(style::container::inset(t, cx))
        .clip(true);

    Element::new(Docked {
        dock,
        size,
        min: dock.min_size(&sizes),
        keep: keep_beside.unwrap_or(dock.min_size(&sizes)).max(0.0),
        handle: sizes.split_handle,
        lines: [Divider::Rest, Divider::Hovered, Divider::Picked]
            .map(|state| style::pane_grid::divider(t, cx, state)),
        on_resize: Box::new(on_resize),
        body: body.into(),
    })
}

/// [`icon_button`](super::icon_button) without a label, with the focus ring it
/// does not have.
fn close_button<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    focused: bool,
    on_close: M,
) -> Element<'a, M> {
    let sizes = t.sizes;
    let glyph = icon(
        t,
        Icon::X,
        sizes.icon_row,
        t.ground(cx).text.secondary.into_iced(),
    );
    let close = button(centered(glyph))
        .width(sizes.icon_row + 2.0 * PADDINGS.icon_button[1])
        .height(sizes.hit_target_bar)
        .padding([0.0, PADDINGS.icon_button[1]])
        .style(close_style(t, cx, focused))
        .on_press(on_close);
    focus_frame(t, cx, focused, close)
}

/// The style of the close button: [`style::button::bare`], with the focus ring
/// inside it where `stroke.ring_offset` leaves no room for one outside.
fn close_style(
    t: &Theme,
    cx: Chrome,
    focused: bool,
) -> impl Fn(&iced::Theme, button::Status) -> button::Style + Clone {
    let bare = style::button::bare(t, cx);
    // Where the offset is above zero the frame draws the ring outside.
    let ring = (focused && t.geometry.stroke.ring_offset <= 0.0)
        .then(|| style::focus_border(t, cx, t.geometry.radius.control));
    move |theme, status| {
        let mut look = bare(theme, status);
        if let Some(mut ring) = ring {
            // On the button's own fill, when a hover or press gives it one.
            if let Some(iced::Background::Color(fill)) = look.background {
                ring = style::ring_over(ring, fill);
            }
            look.border = ring;
        }
        look
    }
}

/// What is dragging the handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pointer {
    Mouse,
    Finger(touch::Finger),
}

/// A drag of the handle.
#[derive(Debug, Clone, Copy)]
struct Drag {
    pointer: Pointer,
    dock: Dock,
    /// Where the drag is measured from, along the axis of the size: the
    /// press, or where the pointer was when the drag started again.
    anchor: f32,
    /// The size that was on screen there.
    start: f32,
    /// The largest size that the room held there.
    max: f32,
    /// The size that was sent last, if the drag has sent one.
    sent: Option<f32>,
    /// Where the pointer was last, along the same axis.
    last: f32,
}

#[derive(Debug, Default)]
struct State {
    drag: Option<Drag>,
    /// The largest size that the last layout had room for.
    max: f32,
    /// How the handle was drawn last.
    drawn: Option<Divider>,
}

/// The panel and its handle.
struct Docked<'a, M> {
    dock: Dock,
    size: f32,
    min: f32,
    /// The room to leave beside the panel and its handle.
    keep: f32,
    handle: f32,
    /// The line at rest, and the fills of a hovered and a dragged handle.
    lines: [Line; 3],
    on_resize: Box<dyn Fn(f32) -> M + 'a>,
    body: Element<'a, M>,
}

impl<M> Docked<'_, M> {
    /// The coordinate of `point` that the size follows.
    fn along(&self, point: Point) -> f32 {
        match self.dock {
            Dock::Start | Dock::End => point.x,
            Dock::Bottom => point.y,
        }
    }

    /// The size on screen, without the handle.
    fn shown(&self, layout: Layout<'_>) -> f32 {
        let body = layout.child(0).bounds();
        match self.dock {
            Dock::Start | Dock::End => body.width,
            Dock::Bottom => body.height,
        }
    }

    /// The handle of a panel with `bounds`: the side that faces the content.
    fn handle_bounds(&self, bounds: Rectangle) -> Rectangle {
        let width = self.handle.min(bounds.width);
        let height = self.handle.min(bounds.height);
        match self.dock {
            Dock::Start => Rectangle {
                x: bounds.x + bounds.width - width,
                width,
                ..bounds
            },
            Dock::End => Rectangle { width, ..bounds },
            Dock::Bottom => Rectangle { height, ..bounds },
        }
    }

    fn state_of_handle(&self, state: &State, bounds: Rectangle, cursor: mouse::Cursor) -> Divider {
        if state.drag.is_some() {
            Divider::Picked
        } else if cursor.is_over(self.handle_bounds(bounds)) {
            Divider::Hovered
        } else {
            Divider::Rest
        }
    }

    /// Starts, moves and ends a drag. Returns whether the event was the
    /// handle's, so the content must not see it.
    fn drag(
        &self,
        state: &mut State,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        shell: &mut Shell<'_, M>,
    ) -> bool {
        let handle = self.handle_bounds(layout.bounds());
        match *event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => self.press(
                state,
                Pointer::Mouse,
                cursor.position(),
                handle,
                layout,
                cursor,
            ),
            Event::Touch(touch::Event::FingerPressed { id, position }) => self.press(
                state,
                Pointer::Finger(id),
                Some(position),
                handle,
                layout,
                cursor,
            ),
            // A parent that scrolls moves the cursor, and not the position in
            // the event, so a mouse drag reads the cursor at both ends. It
            // lands the cursor, because a layer above may cover the pointer
            // during the drag.
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let at = cursor.land().position();
                self.move_to(state, Pointer::Mouse, at, layout, shell)
            }
            Event::Touch(touch::Event::FingerMoved { id, position }) => {
                self.move_to(state, Pointer::Finger(id), Some(position), layout, shell)
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                end(state, Pointer::Mouse)
            }
            Event::Touch(
                touch::Event::FingerLifted { id, .. } | touch::Event::FingerLost { id, .. },
            ) => end(state, Pointer::Finger(id)),
            _ => false,
        }
    }

    fn press(
        &self,
        state: &mut State,
        pointer: Pointer,
        at: Option<Point>,
        handle: Rectangle,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) -> bool {
        // A second press of the same pointer means that its release was lost.
        end(state, pointer);
        if !cursor.is_over(handle) {
            return false;
        }
        if let (None, Some(at)) = (state.drag, at) {
            let start = self.shown(layout);
            state.drag = Some(Drag {
                pointer,
                dock: self.dock,
                anchor: self.along(at),
                start,
                max: state.max,
                sent: None,
                last: self.along(at),
            });
        }
        true
    }

    fn move_to(
        &self,
        state: &mut State,
        pointer: Pointer,
        at: Option<Point>,
        layout: Layout<'_>,
        shell: &mut Shell<'_, M>,
    ) -> bool {
        let max = state.max;
        let Some(drag) = state.drag.as_mut().filter(|drag| drag.pointer == pointer) else {
            return false;
        };
        // Until the drag has sent a size, the app's size is not the drag's: a
        // room that changes may squeeze it or let it grow. The drag starts
        // again from the screen, so that the edge does not jump and a squeezed
        // size does not replace the app's. Later changes of the room can come
        // from the drag itself, such as beside a panel that keeps this one,
        // and the app may apply a size late, so the drag then goes on.
        if drag.sent.is_none() && drag.max != max {
            drag.max = max;
            drag.start = self.shown(layout);
            drag.anchor = drag.last;
        }
        // Only a move along the axis asks for a size, and only where there is
        // more than one to have. A room that holds no more than the minimum
        // must not overwrite the size that the app keeps.
        let along = at.map(|at| self.along(at));
        if let Some(along) = along.filter(|along| *along != drag.last) {
            drag.last = along;
            if max > self.min {
                // Measured from the anchor, so a pointer that ran past a limit
                // has to come back to the edge before the edge moves again.
                let moved = along - drag.anchor;
                let grown = match self.dock {
                    Dock::Start => moved,
                    Dock::End | Dock::Bottom => -moved,
                };
                let size = (drag.start + grown).max(self.min).min(max);
                if size != drag.sent.unwrap_or(drag.start) {
                    drag.sent = Some(size);
                    shell.publish((self.on_resize)(size));
                }
            }
        }
        true
    }
}

/// Ends the drag of `pointer`, and says whether there was one.
fn end(state: &mut State, pointer: Pointer) -> bool {
    let ended = state.drag.is_some_and(|drag| drag.pointer == pointer);
    if ended {
        state.drag = None;
    }
    ended
}

/// The cursor the content gets: none where the pointer is off the panel, so
/// content that was clipped away cannot be pressed.
fn inside(cursor: mouse::Cursor, body: Rectangle) -> mouse::Cursor {
    if cursor.is_over(body) {
        cursor
    } else {
        cursor.levitate()
    }
}

impl<M> Widget<M, iced::Theme, iced::Renderer> for Docked<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.body)]
    }

    fn diff(&self, tree: &mut Tree) {
        // A panel that took the place of another one does not take its drag.
        let state = tree.state.downcast_mut::<State>();
        if state.drag.is_some_and(|drag| drag.dock != self.dock) {
            state.drag = None;
        }
        tree.diff_children(&[&self.body]);
    }

    fn size(&self) -> Size<Length> {
        match self.dock {
            Dock::Start | Dock::End => Size::new(Length::Shrink, Fill),
            Dock::Bottom => Size::new(Fill, Length::Shrink),
        }
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let room = match self.dock {
            Dock::Start | Dock::End => limits.max().width,
            Dock::Bottom => limits.max().height,
        };
        let max = (room - self.handle - self.keep).max(self.min);
        tree.state.downcast_mut::<State>().max = max;
        let extent = self
            .size
            .max(self.min)
            .min(max)
            .min((room - self.handle).max(0.0));
        let (width, height) = match self.dock {
            Dock::Start | Dock::End => (Length::Fixed(extent), Fill),
            Dock::Bottom => (Fill, Length::Fixed(extent)),
        };
        let limits = limits.width(width).height(height);
        let body = self
            .body
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, &limits);
        let size = body.size();
        let handle = self.handle.min(room);
        let (size, offset) = match self.dock {
            Dock::Start => (Size::new(size.width + handle, size.height), Vector::ZERO),
            Dock::End => (
                Size::new(size.width + handle, size.height),
                Vector::new(handle, 0.0),
            ),
            Dock::Bottom => (
                Size::new(size.width, size.height + handle),
                Vector::new(0.0, handle),
            ),
        };
        layout::Node::with_children(size, vec![body.translate(offset)])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.body.as_widget_mut().operate(
            &mut tree.children[0],
            layout.child(0),
            renderer,
            operation,
        );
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
        let state = tree.state.downcast_mut::<State>();
        let was_dragging = state.drag.is_some();
        // The handle goes first: what it takes, nothing else sees.
        if self.drag(state, event, layout, cursor, shell) {
            shell.capture_event();
            if was_dragging != state.drag.is_some() {
                shell.request_redraw();
            }
        } else {
            let body = layout.child(0);
            // Only what starts something is kept from content off the panel. A
            // slider that is being dragged still follows the pointer out.
            let starts = matches!(
                event,
                Event::Mouse(mouse::Event::ButtonPressed(_) | mouse::Event::WheelScrolled { .. })
                    | Event::Touch(touch::Event::FingerPressed { .. })
            );
            // A button takes its hover from the cursor of the redraw, so the
            // cursor is kept from the content there while the handle is dragged.
            let redraw = matches!(event, Event::Window(window::Event::RedrawRequested(_)));
            let cursor = if was_dragging && redraw {
                cursor.levitate()
            } else if starts {
                inside(cursor, body.bounds())
            } else {
                cursor
            };
            self.body.as_widget_mut().update(
                &mut tree.children[0],
                event,
                body,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }

        let state = tree.state.downcast_mut::<State>();
        let now = self.state_of_handle(state, layout.bounds(), cursor);
        if let Event::Window(window::Event::RedrawRequested(_)) = event {
            state.drawn = Some(now);
        } else if state.drawn.is_some_and(|drawn| drawn != now) {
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
        let state = tree.state.downcast_ref::<State>();
        if self.state_of_handle(state, layout.bounds(), cursor) != Divider::Rest {
            return match self.dock {
                Dock::Start | Dock::End => mouse::Interaction::ResizingHorizontally,
                Dock::Bottom => mouse::Interaction::ResizingVertically,
            };
        }
        let body = layout.child(0);
        self.body.as_widget().mouse_interaction(
            &tree.children[0],
            body,
            inside(cursor, body.bounds()),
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
        let state = tree.state.downcast_ref::<State>();
        let body = layout.child(0);
        if let Some(clipped) = body.bounds().intersection(viewport) {
            // No hover in the content while the handle is dragged.
            let cursor = if state.drag.is_some() {
                cursor.levitate()
            } else {
                inside(cursor, body.bounds())
            };
            self.body.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                body,
                cursor,
                &clipped,
            );
        }

        let handle = self.handle_bounds(layout.bounds());
        let [rest, hovered, picked] = self.lines;
        // The middle of the handle, on the same pixel as the split view's line.
        let middle = |at: f32| (at + (self.handle - rest.width) / 2.0).round();
        let line = match self.dock {
            Dock::Start | Dock::End => Rectangle {
                x: middle(handle.x),
                width: rest.width,
                ..handle
            },
            Dock::Bottom => Rectangle {
                y: middle(handle.y),
                height: rest.width,
                ..handle
            },
        };
        let mut fill = |bounds, color: iced::Color| {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    ..renderer::Quad::default()
                },
                color,
            );
        };
        fill(line, rest.color);
        match self.state_of_handle(state, layout.bounds(), cursor) {
            Divider::Rest => {}
            Divider::Hovered => fill(handle, hovered.color),
            Divider::Picked => fill(handle, picked.color),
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
        self.body.as_widget_mut().overlay(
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

    use iced::advanced::clipboard;
    use iced::advanced::renderer::Headless;
    use iced::widget::{stack, Space};
    use midgard_theme::Color;

    use crate::style::every_theme_and_chrome;

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Msg {
        Resize(f32),
        Close,
        ResizeEnd(f32),
        Content,
        Moved,
        Other,
    }

    /// A translucent ring goes over the hover or press fill of the button,
    /// and stays as it is at rest, where the button has none.
    #[test]
    fn the_close_ring_is_tinted_over_the_fill_of_the_button() {
        use iced::widget::button::Status;
        for (mut t, cx) in every_theme_and_chrome() {
            t.geometry.stroke.ring_offset = 0.0;
            let g = match cx {
                Chrome::Shell => &mut t.shell,
                Chrome::Window => &mut t.window,
            };
            let focus = g.interaction.focus.with_alpha(40);
            g.interaction.focus = focus;
            let (subtle, strong) = (g.fill.subtle, g.fill.default);
            let style = close_style(&t, cx, true);
            let th = iced::Theme::Dark;
            let rest = style(&th, Status::Active).border;
            assert_eq!(rest.color, focus.into_iced());
            assert_eq!(rest.width, t.geometry.stroke.ring);
            for (status, fill) in [(Status::Hovered, subtle), (Status::Pressed, strong)] {
                let got = style(&th, status).border.color;
                let want = focus.over(fill).into_iced();
                assert!((got.a - want.a).abs() <= 1.0 / 255.0, "{got:?} {want:?}");
                assert!((got.r - want.r).abs() <= 1.0 / 255.0, "{got:?} {want:?}");
            }

            // A ring in the color of the fill is still drawn.
            let g = match cx {
                Chrome::Shell => &mut t.shell,
                Chrome::Window => &mut t.window,
            };
            g.fill.subtle = focus;
            let ring = close_style(&t, cx, true)(&th, Status::Hovered).border;
            assert_eq!(ring.width, t.geometry.stroke.ring);
            assert!(ring.color.a > focus.into_iced().a, "{ring:?}");
        }
    }

    const ROOM: Size = Size::new(800.0, 600.0);
    const DOCKS: [Dock; 3] = [Dock::Start, Dock::End, Dock::Bottom];

    fn spec(dock: Dock, size: f32) -> PanelSpec<'static, Msg> {
        PanelSpec {
            dock,
            title: "Places".into(),
            size,
            close_focused: false,
            on_close: Some(Msg::Close),
            keep_beside: None,
        }
    }

    fn filler() -> Element<'static, Msg> {
        button(Space::new().width(Fill).height(Fill))
            .width(Fill)
            .height(Fill)
            .padding(0)
            .style(|_, _| button::Style::default())
            .on_press(Msg::Content)
            .into()
    }

    /// A laid-out element over the software renderer. A panel on its own sits
    /// at the top left of the room.
    struct View {
        element: Element<'static, Msg>,
        tree: Tree,
        node: layout::Node,
        renderer: iced::Renderer,
        room: Size,
    }

    impl View {
        fn new(t: &Theme, cx: Chrome, spec: PanelSpec<'static, Msg>) -> Self {
            Self::of(panel(t, cx, spec, Msg::Resize, filler()), ROOM)
        }

        fn plain(dock: Dock, size: f32) -> Self {
            Self::new(&Theme::default(), Chrome::Window, spec(dock, size))
        }

        fn of(mut element: Element<'static, Msg>, room: Size) -> Self {
            let renderer = iced::futures::executor::block_on(<iced::Renderer as Headless>::new(
                iced::Font::DEFAULT,
                iced::Pixels(16.0),
                Some("tiny-skia"),
            ))
            .expect("the software renderer needs no display");
            let mut tree = Tree::new(element.as_widget());
            let limits = layout::Limits::new(Size::ZERO, room);
            let node = element
                .as_widget_mut()
                .layout(&mut tree, &renderer, &limits);
            Self {
                element,
                tree,
                node,
                renderer,
                room,
            }
        }

        /// Takes a new element and keeps the widget state, as a new `view`
        /// of an app does.
        fn show(&mut self, mut element: Element<'static, Msg>) {
            self.tree.diff(element.as_widget());
            let limits = layout::Limits::new(Size::ZERO, self.room);
            self.node = element
                .as_widget_mut()
                .layout(&mut self.tree, &self.renderer, &limits);
            self.element = element;
        }

        fn resized(&mut self, dock: Dock, size: f32) {
            self.show(panel(
                &Theme::default(),
                Chrome::Window,
                spec(dock, size),
                Msg::Resize,
                filler(),
            ));
        }

        fn send(&mut self, event: Event, cursor: mouse::Cursor) -> (Vec<Msg>, bool) {
            let mut messages = Vec::new();
            let mut shell = Shell::new(&mut messages);
            self.element.as_widget_mut().update(
                &mut self.tree,
                &event,
                Layout::new(&self.node),
                cursor,
                &self.renderer,
                &mut clipboard::Null,
                &mut shell,
                &Rectangle::with_size(self.room),
            );
            let captured = shell.is_event_captured();
            (messages, captured)
        }

        fn mouse(&mut self, event: mouse::Event, at: Point) -> Vec<Msg> {
            self.send(Event::Mouse(event), mouse::Cursor::Available(at))
                .0
        }

        fn press(&mut self, at: Point) -> Vec<Msg> {
            self.mouse(mouse::Event::ButtonPressed(mouse::Button::Left), at)
        }

        fn move_to(&mut self, at: Point) -> Vec<Msg> {
            self.mouse(mouse::Event::CursorMoved { position: at }, at)
        }

        fn release(&mut self, at: Point) -> Vec<Msg> {
            self.mouse(mouse::Event::ButtonReleased(mouse::Button::Left), at)
        }

        fn touch(&mut self, event: touch::Event) -> (Vec<Msg>, bool) {
            let (touch::Event::FingerPressed { position, .. }
            | touch::Event::FingerMoved { position, .. }
            | touch::Event::FingerLifted { position, .. }
            | touch::Event::FingerLost { position, .. }) = event;
            self.send(Event::Touch(event), mouse::Cursor::Available(position))
        }

        fn interaction(&self, at: Point) -> mouse::Interaction {
            self.element.as_widget().mouse_interaction(
                &self.tree,
                Layout::new(&self.node),
                mouse::Cursor::Available(at),
                &Rectangle::with_size(self.room),
                &self.renderer,
            )
        }

        fn size(&self) -> Size {
            self.node.size()
        }

        /// The panel without its handle.
        fn body(&self) -> Rectangle {
            self.node.children()[0].bounds()
        }

        /// The rectangles of the title and of the close button.
        fn header(&self) -> (Rectangle, Option<Rectangle>) {
            let body = &self.node.children()[0];
            let column = &body.children()[0];
            let header = &column.children()[0];
            let origin = Vector::new(body.bounds().x, body.bounds().y)
                + Vector::new(column.bounds().x, column.bounds().y)
                + Vector::new(header.bounds().x, header.bounds().y);
            let title = header.children()[0].bounds() + origin;
            let close = header.children().get(1).map(|n| n.bounds() + origin);
            (title, close)
        }

        fn draw(&mut self, ground: Color, at: Option<Point>) -> Shot {
            let cursor = at.map_or(mouse::Cursor::Unavailable, mouse::Cursor::Available);
            // Buttons take their status from the redraw event.
            self.send(
                Event::Window(window::Event::RedrawRequested(std::time::Instant::now())),
                cursor,
            );
            self.renderer.reset(Rectangle::with_size(self.room));
            self.element.as_widget().draw(
                &self.tree,
                &mut self.renderer,
                &iced::Theme::Dark,
                &renderer::Style {
                    text_color: iced::Color::WHITE,
                },
                Layout::new(&self.node),
                cursor,
                &Rectangle::with_size(self.room),
            );
            let size = Size::new(self.room.width as u32, self.room.height as u32);
            Shot {
                pixels: self.renderer.screenshot(size, 1.0, ground.into_iced()),
                width: size.width as usize,
            }
        }
    }

    struct Shot {
        pixels: Vec<u8>,
        width: usize,
    }

    impl Shot {
        fn at(&self, x: f32, y: f32) -> [u8; 4] {
            let i = (y as usize * self.width + x as usize) * 4;
            self.pixels[i..i + 4].try_into().expect("four channels")
        }
    }

    fn close_to(pixel: [u8; 4], color: Color) -> bool {
        [color.r, color.g, color.b]
            .iter()
            .zip(pixel)
            .all(|(want, got)| want.abs_diff(got) <= 2)
    }

    /// A point of the handle of a panel of `size`, `into` px from its first
    /// edge. The handle of a panel on its own starts after the body of a
    /// `Start` panel, and at zero for the others.
    fn handle(dock: Dock, size: f32, into: f32) -> Point {
        match dock {
            Dock::Start => Point::new(size + into, 300.0),
            Dock::End => Point::new(into, 300.0),
            Dock::Bottom => Point::new(400.0, into),
        }
    }

    /// `from`, moved so that the panel grows by `by`.
    fn grow(dock: Dock, from: Point, by: f32) -> Point {
        match dock {
            Dock::Start => from + Vector::new(by, 0.0),
            Dock::End => from - Vector::new(by, 0.0),
            Dock::Bottom => from - Vector::new(0.0, by),
        }
    }

    #[test]
    fn each_dock_takes_its_size_and_the_handle() {
        for (t, cx) in every_theme_and_chrome() {
            for dock in DOCKS {
                let size = dock.default_size(&t.sizes);
                let view = View::new(&t, cx, spec(dock, size));
                let (whole, body) = match dock {
                    Dock::Start => (
                        Size::new(size + 8.0, ROOM.height),
                        Rectangle::new(Point::ORIGIN, Size::new(size, ROOM.height)),
                    ),
                    Dock::End => (
                        Size::new(size + 8.0, ROOM.height),
                        Rectangle::new(Point::new(8.0, 0.0), Size::new(size, ROOM.height)),
                    ),
                    Dock::Bottom => (
                        Size::new(ROOM.width, size + 8.0),
                        Rectangle::new(Point::new(0.0, 8.0), Size::new(ROOM.width, size)),
                    ),
                };
                assert_eq!((view.size(), view.body()), (whole, body), "{dock:?}");
            }
        }
        let sizes = Theme::default().sizes;
        assert_eq!(Dock::End.default_size(&sizes), 240.0);
        assert_eq!(Dock::End.min_size(&sizes), 180.0);
        assert_eq!(Dock::Bottom.default_size(&sizes), 220.0);
        assert_eq!(Dock::Bottom.min_size(&sizes), 120.0);
    }

    #[test]
    fn a_size_is_kept_between_the_minimum_and_the_room() {
        for (dock, min, room) in [
            (Dock::Start, 180.0, ROOM.width),
            (Dock::End, 180.0, ROOM.width),
            (Dock::Bottom, 120.0, ROOM.height),
        ] {
            let along = |view: &View| match dock {
                Dock::Bottom => view.body().height,
                _ => view.body().width,
            };
            assert_eq!(along(&View::plain(dock, 10.0)), min);
            assert_eq!(along(&View::plain(dock, f32::NAN)), min);
            // The content keeps as much as the panel's minimum.
            assert_eq!(along(&View::plain(dock, 5000.0)), room - 8.0 - min);

            // Too little room for both: the panel keeps its minimum, and then
            // takes all there is.
            for (room, want) in [(min + 50.0, min), (min - 50.0, min - 58.0)] {
                let element = panel(
                    &Theme::default(),
                    Chrome::Window,
                    spec(dock, 5000.0),
                    Msg::Resize,
                    filler(),
                );
                let view = View::of(element, Size::new(room, room));
                assert_eq!(along(&view), want, "{dock:?} {room}");
                assert!(view.size().width <= room && view.size().height <= room);
            }
        }
    }

    #[test]
    fn a_drag_starts_off_the_line_and_stops_at_both_limits() {
        for dock in DOCKS {
            let sizes = Theme::default().sizes;
            let (start, min) = (dock.default_size(&sizes), dock.min_size(&sizes));
            let room = match dock {
                Dock::Bottom => ROOM.height,
                _ => ROOM.width,
            };
            let max = room - 8.0 - min;
            for into in [0.5, 4.0, 7.5] {
                let from = handle(dock, start, into);
                let mut view = View::plain(dock, start);
                assert_eq!(view.press(from), [], "{dock:?}");
                // No jump: a move of nothing sends nothing.
                assert_eq!(view.move_to(from), []);
                let at = |view: &mut View, by: f32| {
                    let got = view.move_to(grow(dock, from, by));
                    if let [Msg::Resize(size)] = got[..] {
                        view.resized(dock, size);
                    }
                    got
                };
                assert_eq!(at(&mut view, 10.0), [Msg::Resize(start + 10.0)]);
                assert_eq!(at(&mut view, -1000.0), [Msg::Resize(min)]);
                assert_eq!(at(&mut view, -900.0), []);
                // Back towards the edge: nothing until the pointer is there.
                assert_eq!(at(&mut view, min - start - 1.0), []);
                assert_eq!(at(&mut view, min - start + 5.0), [Msg::Resize(min + 5.0)]);
                assert_eq!(at(&mut view, 2000.0), [Msg::Resize(max)]);
                assert_eq!(at(&mut view, max - start + 3.0), []);
                assert_eq!(at(&mut view, max - start - 3.0), [Msg::Resize(max - 3.0)]);
            }
        }
    }

    #[test]
    fn a_drag_starts_from_the_size_on_screen() {
        // The app still has 100, under the minimum, and 5000, over the room.
        for (size, shown, by, want) in [(100.0, 180.0, 10.0, 190.0), (5000.0, 612.0, -10.0, 602.0)]
        {
            let mut view = View::plain(Dock::Start, size);
            let from = handle(Dock::Start, shown, 2.0);
            view.press(from);
            assert_eq!(
                view.move_to(grow(Dock::Start, from, by)),
                [Msg::Resize(want)]
            );
        }
    }

    #[test]
    fn a_drag_goes_on_off_the_handle_and_ends_on_release_anywhere() {
        let mut view = View::plain(Dock::Start, 240.0);
        view.press(handle(Dock::Start, 240.0, 4.0));
        // Far off the panel, and off the room.
        let out = Point::new(344.0, -500.0);
        assert_eq!(view.move_to(out), [Msg::Resize(340.0)]);
        // A layer above the panel covers the pointer.
        let covered = mouse::Cursor::Levitating(Point::new(354.0, 10.0));
        let moved = Event::Mouse(mouse::Event::CursorMoved {
            position: Point::new(354.0, 10.0),
        });
        assert_eq!(view.send(moved, covered), (vec![Msg::Resize(350.0)], true));
        assert_eq!(view.release(out), []);
        assert_eq!(view.move_to(Point::new(500.0, 300.0)), []);

        // A release that was lost ends at the next press.
        view.press(handle(Dock::Start, 240.0, 4.0));
        view.press(Point::new(100.0, 300.0));
        assert_eq!(view.move_to(Point::new(500.0, 300.0)), []);
    }

    #[test]
    fn a_finger_drags_until_it_lifts_or_is_lost() {
        let id = touch::Finger(1);
        let other = touch::Finger(2);
        for lost in [false, true] {
            let position = handle(Dock::Start, 240.0, 6.0);
            let mut view = View::plain(Dock::Start, 240.0);
            let got = view.touch(touch::Event::FingerPressed { id, position });
            assert_eq!(got, (vec![], true));
            // Another finger neither moves nor ends the drag.
            let far = position + Vector::new(200.0, 0.0);
            let moved = touch::Event::FingerMoved {
                id: other,
                position: far,
            };
            assert_eq!(view.touch(moved).0, []);
            view.touch(touch::Event::FingerLifted {
                id: other,
                position: far,
            });
            let to = position + Vector::new(20.0, 0.0);
            // The position in the event counts, wherever the cursor is.
            let moved = Event::Touch(touch::Event::FingerMoved { id, position: to });
            assert_eq!(
                view.send(moved, mouse::Cursor::Unavailable),
                (vec![Msg::Resize(260.0)], true)
            );
            let position = Point::new(700.0, -20.0);
            view.touch(if lost {
                touch::Event::FingerLost { id, position }
            } else {
                touch::Event::FingerLifted { id, position }
            });
            let moved = touch::Event::FingerMoved { id, position: far };
            assert_eq!(view.touch(moved).0, []);
        }
    }

    #[test]
    fn a_press_on_the_handle_reaches_nothing_else() {
        for dock in DOCKS {
            let t = Theme::default();
            let size = dock.default_size(&t.sizes);
            // Content that runs past the panel, under the handle of a `Start`
            // one.
            let docked = panel(
                &t,
                Chrome::Window,
                spec(dock, size),
                Msg::Resize,
                Element::new(Oversize),
            );
            let mut view = View::of(stack![filler().map(|_| Msg::Other), docked].into(), ROOM);
            let at = handle(dock, size, 4.0);
            let mut got = view.press(at);
            got.extend(view.release(at));
            assert_eq!(got, [], "{dock:?}");
            let id = touch::Finger(0);
            let mut got = view
                .touch(touch::Event::FingerPressed { id, position: at })
                .0;
            got.extend(
                view.touch(touch::Event::FingerLifted { id, position: at })
                    .0,
            );
            assert_eq!(got, [], "{dock:?}");
        }
        // The same stack does pass a press off the panel.
        let docked = View::plain(Dock::Start, 240.0).element;
        let mut view = View::of(stack![filler().map(|_| Msg::Other), docked].into(), ROOM);
        let beside = Point::new(500.0, 300.0);
        view.press(beside);
        assert_eq!(view.release(beside), [Msg::Other]);
    }

    /// Content that is 2000 px each way whatever room it gets, as iced's
    /// own widgets never are. It takes every press on it.
    struct Oversize;

    impl Widget<Msg, iced::Theme, iced::Renderer> for Oversize {
        fn size(&self) -> Size<Length> {
            Size::new(Fill, Fill)
        }

        fn layout(
            &mut self,
            _tree: &mut Tree,
            _renderer: &iced::Renderer,
            _limits: &layout::Limits,
        ) -> layout::Node {
            layout::Node::new(Size::new(2000.0, 2000.0))
        }

        fn update(
            &mut self,
            _tree: &mut Tree,
            event: &Event,
            layout: Layout<'_>,
            cursor: mouse::Cursor,
            _renderer: &iced::Renderer,
            _clipboard: &mut dyn Clipboard,
            shell: &mut Shell<'_, Msg>,
            _viewport: &Rectangle,
        ) {
            match event {
                Event::Mouse(
                    mouse::Event::ButtonPressed(_) | mouse::Event::WheelScrolled { .. },
                )
                | Event::Touch(touch::Event::FingerPressed { .. })
                    if cursor.is_over(layout.bounds()) =>
                {
                    shell.publish(Msg::Content);
                    shell.capture_event();
                }
                // As a slider that is being dragged does.
                Event::Mouse(mouse::Event::CursorMoved { .. }) if cursor.position().is_some() => {
                    shell.publish(Msg::Moved);
                }
                _ => {}
            }
        }

        fn mouse_interaction(
            &self,
            _tree: &Tree,
            layout: Layout<'_>,
            cursor: mouse::Cursor,
            _viewport: &Rectangle,
            _renderer: &iced::Renderer,
        ) -> mouse::Interaction {
            if cursor.is_over(layout.bounds()) {
                mouse::Interaction::Pointer
            } else {
                mouse::Interaction::None
            }
        }

        fn draw(
            &self,
            _tree: &Tree,
            _renderer: &mut iced::Renderer,
            _theme: &iced::Theme,
            _style: &renderer::Style,
            _layout: Layout<'_>,
            _cursor: mouse::Cursor,
            _viewport: &Rectangle,
        ) {
        }
    }

    #[test]
    fn content_past_the_panel_cannot_be_pressed() {
        let t = Theme::default();
        let docked = panel(
            &t,
            Chrome::Window,
            spec(Dock::Bottom, 220.0),
            Msg::Resize,
            Element::new(Oversize),
        );
        let mut view = View::of(docked, ROOM);
        let on = Point::new(400.0, 200.0);
        let off = Point::new(400.0, 400.0);
        let id = touch::Finger(0);
        let delta = mouse::ScrollDelta::Lines { x: 0.0, y: 1.0 };
        for (at, want) in [(on, vec![Msg::Content]), (off, vec![])] {
            assert_eq!(view.press(at), want, "{at:?}");
            let wheel = mouse::Event::WheelScrolled { delta };
            assert_eq!(view.mouse(wheel, at), want, "{at:?}");
            let tap = touch::Event::FingerPressed { id, position: at };
            assert_eq!(view.touch(tap).0, want, "{at:?}");
        }
        assert_eq!(view.interaction(on), mouse::Interaction::Pointer);
        assert_eq!(view.interaction(off), mouse::Interaction::None);
        // What is already going on still follows the pointer out.
        assert_eq!(view.move_to(off), [Msg::Moved]);
    }

    #[test]
    fn a_drag_does_not_pass_to_a_panel_at_another_dock() {
        let mut view = View::plain(Dock::Start, 240.0);
        view.press(handle(Dock::Start, 240.0, 4.0));
        view.resized(Dock::End, 240.0);
        assert_eq!(view.move_to(Point::new(500.0, 300.0)), []);
    }

    #[test]
    fn a_room_with_one_size_sends_none() {
        for dock in DOCKS {
            let min = dock.min_size(&Theme::default().sizes);
            // Under the minimum and the handle, and just over them.
            for room in [min - 30.0, min + 30.0] {
                let element = panel(
                    &Theme::default(),
                    Chrome::Window,
                    spec(dock, 400.0),
                    Msg::Resize,
                    filler(),
                );
                let mut view = View::of(element, Size::new(room, room));
                let shown = match dock {
                    Dock::Bottom => view.body().height,
                    _ => view.body().width,
                };
                // Inside the smallest of these rooms.
                let from = match dock {
                    Dock::Start => Point::new(shown + 4.0, 50.0),
                    Dock::End => Point::new(4.0, 50.0),
                    Dock::Bottom => Point::new(50.0, 4.0),
                };
                view.press(from);
                let dragging = view.tree.state.downcast_ref::<State>().drag.is_some();
                assert!(dragging, "{dock:?} {room}");
                for by in [0.0, 5.0, -5.0, 200.0, -200.0] {
                    let to = grow(dock, from, by);
                    assert_eq!(view.move_to(to), [], "{dock:?} {room} {by}");
                }
            }
        }
    }

    #[test]
    fn a_move_across_the_axis_sends_nothing() {
        for dock in DOCKS {
            let size = dock.default_size(&Theme::default().sizes);
            let mut view = View::plain(dock, size);
            let from = handle(dock, size, 4.0);
            view.press(from);
            // The window shrinks under the drag, to a room for less than
            // `size` and more than the minimum.
            let room = size - 20.0 + 8.0 + dock.min_size(&Theme::default().sizes);
            view.room = Size::new(room, room);
            view.resized(dock, size);
            let across = match dock {
                Dock::Bottom => from + Vector::new(30.0, 0.0),
                _ => from + Vector::new(0.0, 30.0),
            };
            assert_eq!(view.move_to(across), [], "{dock:?}");
        }
    }

    #[test]
    fn a_squeezed_panel_does_not_jump_when_the_window_grows_in_a_drag() {
        for dock in DOCKS {
            let min = dock.min_size(&Theme::default().sizes);
            // A room with space for a panel of 220, not the 400 of the app.
            let narrow = match dock {
                Dock::Bottom => Size::new(ROOM.width, 220.0 + 8.0 + min),
                _ => Size::new(220.0 + 8.0 + min, ROOM.height),
            };
            let shown = |view: &View| match dock {
                Dock::Bottom => view.body().height,
                _ => view.body().width,
            };
            let mut view = View::plain(dock, 400.0);
            view.room = narrow;
            view.resized(dock, 400.0);
            assert_eq!(shown(&view), 220.0, "{dock:?}");

            let from = handle(dock, 220.0, 4.0);
            view.press(from);
            // Out past the limit of the room and back to the press point.
            assert_eq!(view.move_to(grow(dock, from, 100.0)), [], "{dock:?}");
            assert_eq!(view.move_to(from), [], "{dock:?}");
            assert_eq!(view.move_to(grow(dock, from, 100.0)), [], "{dock:?}");

            view.room = ROOM;
            view.resized(dock, 400.0);
            assert_eq!(shown(&view), 400.0, "{dock:?}");
            // From the size on screen now, and from where the pointer is.
            let to = grow(dock, from, 101.0);
            assert_eq!(view.move_to(to), [Msg::Resize(401.0)], "{dock:?}");
        }
    }

    #[test]
    fn a_window_that_shrinks_in_a_drag_leaves_the_size_of_the_app() {
        let mut view = View::plain(Dock::Start, 400.0);
        let from = handle(Dock::Start, 400.0, 4.0);
        view.press(from);
        view.room = Size::new(408.0 + 20.0, ROOM.height);
        view.resized(Dock::Start, 400.0);
        assert_eq!(view.body().width, 240.0);
        assert_eq!(view.move_to(grow(Dock::Start, from, 1.0)), []);
        assert_eq!(
            view.move_to(grow(Dock::Start, from, -4.0)),
            [Msg::Resize(236.0)]
        );
    }

    #[test]
    fn a_room_that_comes_to_hold_more_than_one_size_starts_the_drag_again() {
        let mut view = View::plain(Dock::Start, 400.0);
        view.room = Size::new(210.0, ROOM.height);
        view.resized(Dock::Start, 400.0);
        let from = handle(Dock::Start, view.body().width, 4.0);
        view.press(from);
        assert_eq!(view.move_to(grow(Dock::Start, from, 50.0)), []);
        view.room = ROOM;
        view.resized(Dock::Start, 400.0);
        assert_eq!(
            view.move_to(grow(Dock::Start, from, 51.0)),
            [Msg::Resize(401.0)]
        );
    }

    #[test]
    fn a_drag_back_to_the_press_point_sends_the_size_at_the_press() {
        for dock in DOCKS {
            let size = dock.default_size(&Theme::default().sizes);
            let mut view = View::plain(dock, size);
            let from = handle(dock, size, 4.0);
            view.press(from);
            let out = grow(dock, from, 30.0);
            assert_eq!(view.move_to(out), [Msg::Resize(size + 30.0)], "{dock:?}");
            view.resized(dock, size + 30.0);
            assert_eq!(view.move_to(from), [Msg::Resize(size)], "{dock:?}");
        }
    }

    const HOVER: Color = Color::rgb(255, 0, 0);

    /// Content that fills with [`HOVER`] under the pointer, and reads the
    /// pointer as it draws. An iced `button` reads it at the redraw instead.
    struct HoverAtDraw;

    impl Widget<Msg, iced::Theme, iced::Renderer> for HoverAtDraw {
        fn size(&self) -> Size<Length> {
            Size::new(Fill, Fill)
        }

        fn layout(
            &mut self,
            _tree: &mut Tree,
            _renderer: &iced::Renderer,
            limits: &layout::Limits,
        ) -> layout::Node {
            layout::Node::new(limits.max())
        }

        fn draw(
            &self,
            _tree: &Tree,
            renderer: &mut iced::Renderer,
            _theme: &iced::Theme,
            _style: &renderer::Style,
            layout: Layout<'_>,
            cursor: mouse::Cursor,
            _viewport: &Rectangle,
        ) {
            if cursor.is_over(layout.bounds()) {
                let quad = renderer::Quad {
                    bounds: layout.bounds(),
                    ..renderer::Quad::default()
                };
                renderer.fill_quad(quad, HOVER.into_iced());
            }
        }
    }

    #[test]
    fn the_content_shows_no_hover_while_the_handle_is_dragged() {
        let t = Theme::default();
        let hovering_button = button(Space::new().width(Fill).height(Fill))
            .width(Fill)
            .height(Fill)
            .padding(0)
            .style(|_, status| button::Style {
                background: (status == button::Status::Hovered).then(|| HOVER.into_iced().into()),
                ..button::Style::default()
            })
            .on_press(Msg::Content);
        for content in [hovering_button.into(), Element::new(HoverAtDraw)] {
            let docked = panel(
                &t,
                Chrome::Window,
                spec(Dock::Start, 240.0),
                Msg::Resize,
                content,
            );
            let mut view = View::of(docked, ROOM);
            let over = Point::new(100.0, 300.0);
            let ground = t.ground(Chrome::Window).surface.base;
            let shows_hover = |view: &mut View| {
                let shot = view.draw(ground, Some(over));
                close_to(shot.at(over.x, over.y), HOVER)
            };
            assert!(shows_hover(&mut view));
            view.press(handle(Dock::Start, 240.0, 4.0));
            view.move_to(over);
            assert!(!shows_hover(&mut view));
            view.release(over);
            assert!(shows_hover(&mut view));
        }
    }

    /// The content's minimum in the rows with a panel at each side.
    const CONTENT: f32 = 200.0;

    /// A row with a panel at each side of its content, set up as the docs of
    /// [`panel`] say.
    fn both_sides(start: f32, end: f32) -> Element<'static, Msg> {
        let t = Theme::default();
        let mut left = spec(Dock::Start, start);
        left.keep_beside = Some(end + t.sizes.split_handle + CONTENT);
        let mut right = spec(Dock::End, end);
        right.keep_beside = Some(CONTENT);
        iced::widget::row![
            panel(&t, Chrome::Window, left, Msg::Resize, filler()),
            Space::new().width(Fill).height(Fill),
            panel(&t, Chrome::Window, right, Msg::ResizeEnd, filler()),
        ]
        .into()
    }

    /// The widths of the start panel with its handle, the content, and the
    /// end panel with its handle.
    fn widths(view: &View) -> Vec<f32> {
        view.node
            .children()
            .iter()
            .map(|n| n.size().width)
            .collect()
    }

    #[test]
    fn a_drag_beside_another_panel_leaves_it_and_the_content_their_room() {
        let mut view = View::of(both_sides(240.0, 240.0), ROOM);
        assert_eq!(widths(&view), [248.0, 304.0, 248.0]);

        let from = Point::new(244.0, 300.0);
        view.press(from);
        let far = Point::new(2000.0, 300.0);
        assert_eq!(view.move_to(far), [Msg::Resize(344.0)]);
        view.show(both_sides(344.0, 240.0));
        assert_eq!(widths(&view), [352.0, CONTENT, 248.0]);
        view.release(far);

        view.show(both_sides(240.0, 240.0));
        view.press(Point::new(556.0, 300.0));
        let far = Point::new(-2000.0, 300.0);
        assert_eq!(view.move_to(far), [Msg::ResizeEnd(344.0)]);
        view.show(both_sides(240.0, 344.0));
        assert_eq!(widths(&view), [248.0, CONTENT, 352.0]);
    }

    /// Drags the handle at `from` in the row of [`both_sides`], `step` px
    /// along for each size in `want`. The app takes each size `late` moves
    /// after it was sent.
    fn drag_in_a_row(
        dock: Dock,
        (start, end): (f32, f32),
        room: f32,
        (from, step): (f32, f32),
        want: &[f32],
    ) {
        for late in 0..3 {
            let mut view = View::of(both_sides(start, end), Size::new(room, 300.0));
            let from = Point::new(from, 150.0);
            view.press(from);
            let mut sent = Vec::new();
            for i in 1..=want.len() {
                for message in view.move_to(from + Vector::new(step * i as f32, 0.0)) {
                    let (Msg::Resize(size) | Msg::ResizeEnd(size)) = message else {
                        panic!("{message:?}");
                    };
                    sent.push(size);
                }
                if let Some(&size) = sent.len().checked_sub(late + 1).map(|at| &sent[at]) {
                    view.show(match dock {
                        Dock::Start => both_sides(size, end),
                        _ => both_sides(start, size),
                    });
                }
            }
            assert_eq!(sent, want, "{dock:?} {late} late");
        }
    }

    #[test]
    fn a_drag_in_a_row_follows_the_pointer_when_the_app_is_late() {
        let inward = [235.0, 230.0, 225.0, 220.0, 215.0, 210.0];
        // The start panel is squeezed, so each size that the app takes for the
        // end panel changes the room of the end panel.
        drag_in_a_row(Dock::End, (300.0, 240.0), 700.0, (456.0, 5.0), &inward);
        // Both are squeezed, and the start panel is at its minimum.
        let squeezed = [299.0, 294.0, 289.0, 284.0, 279.0, 274.0];
        drag_in_a_row(Dock::End, (300.0, 400.0), 700.0, (392.0, 5.0), &squeezed);
        // The start panel: squeezed to 244, and then not squeezed.
        let from_244 = [239.0, 234.0, 229.0, 224.0, 219.0, 214.0];
        drag_in_a_row(Dock::Start, (300.0, 240.0), 700.0, (248.0, -5.0), &from_244);
        let outward = [245.0, 250.0, 255.0, 260.0, 265.0, 270.0];
        drag_in_a_row(Dock::Start, (240.0, 240.0), 800.0, (244.0, 5.0), &outward);
    }

    #[test]
    fn a_window_that_grows_before_the_app_takes_a_size_keeps_the_drag() {
        let mut view = View::plain(Dock::Start, 400.0);
        view.room = Size::new(408.0, ROOM.height);
        view.resized(Dock::Start, 400.0);
        let from = handle(Dock::Start, 220.0, 4.0);
        view.press(from);
        let to = grow(Dock::Start, from, -5.0);
        assert_eq!(view.move_to(to), [Msg::Resize(215.0)]);
        // The app still has 400, which now fits.
        view.room = ROOM;
        view.resized(Dock::Start, 400.0);
        let to = grow(Dock::Start, from, -10.0);
        assert_eq!(view.move_to(to), [Msg::Resize(210.0)]);
    }

    #[test]
    fn a_drag_that_has_sent_nothing_starts_again_at_each_change_of_the_room() {
        let mut view = View::plain(Dock::Start, 400.0);
        view.room = Size::new(408.0, ROOM.height);
        view.resized(Dock::Start, 400.0);
        let from = handle(Dock::Start, 220.0, 4.0);
        view.press(from);
        let out = grow(Dock::Start, from, 50.0);
        assert_eq!(view.move_to(out), []);
        for room in [ROOM.width, 408.0] {
            view.room = Size::new(room, ROOM.height);
            view.resized(Dock::Start, 400.0);
            assert_eq!(view.move_to(out), [], "{room}");
        }
        let to = grow(Dock::Start, from, 45.0);
        assert_eq!(view.move_to(to), [Msg::Resize(215.0)]);
    }

    /// Pins what the docs say about a window that is too narrow.
    #[test]
    fn a_narrow_row_takes_room_in_the_order_that_the_docs_give() {
        for (room, want) in [
            (650.0, [202.0, CONTENT, 248.0]),
            (600.0, [188.0, CONTENT, 212.0]),
            (576.0, [188.0, CONTENT, 188.0]),
            (500.0, [188.0, 124.0, 188.0]),
            (360.0, [188.0, 0.0, 172.0]),
            (150.0, [150.0, 0.0, 0.0]),
        ] {
            let view = View::of(both_sides(240.0, 240.0), Size::new(room, 300.0));
            assert_eq!(widths(&view), want, "{room}");
        }
    }

    #[test]
    fn the_pointer_shows_a_resize_cursor_over_the_handle_and_in_a_drag() {
        for dock in DOCKS {
            let size = dock.default_size(&Theme::default().sizes);
            let want = match dock {
                Dock::Bottom => mouse::Interaction::ResizingVertically,
                _ => mouse::Interaction::ResizingHorizontally,
            };
            let mut view = View::plain(dock, size);
            let at = handle(dock, size, 4.0);
            let off = grow(dock, at, -60.0);
            assert_eq!(view.interaction(at), want);
            assert_ne!(view.interaction(off), want);
            view.press(at);
            assert_eq!(view.interaction(off), want);
            view.release(off);
            assert_ne!(view.interaction(off), want);
        }
    }

    #[test]
    fn the_edge_is_a_line_at_rest_and_a_filled_handle_and_nothing_moves() {
        for (t, cx) in every_theme_and_chrome() {
            for dock in DOCKS {
                let name = format!("{} {:?} {cx:?} {dock:?}", t.name, t.mode);
                let g = t.ground(cx);
                let base = g.surface.base;
                let line = g.rule.hairline.over(base);
                let size = dock.default_size(&t.sizes);
                let mut view = View::new(&t, cx, spec(dock, size));
                let before = (view.size(), view.body(), view.header());

                // The eight pixels of the handle, across its middle.
                let pixels = |shot: &Shot| -> Vec<[u8; 4]> {
                    (0..8)
                        .map(|i| {
                            let p = handle(dock, size, i as f32);
                            shot.at(p.x, p.y)
                        })
                        .collect()
                };
                let over = handle(dock, size, 2.0);
                let rest = pixels(&view.draw(base, None));
                let hover = pixels(&view.draw(base, Some(over)));
                view.press(over);
                let dragged = pixels(&view.draw(base, Some(grow(dock, over, -40.0))));
                for (scan, fill) in [
                    (rest, None),
                    (hover, Some(g.fill.default)),
                    (dragged, Some(g.fill.strong)),
                ] {
                    for (i, pixel) in scan.into_iter().enumerate() {
                        let under = if i == 4 { line } else { base };
                        let want = fill.map_or(under, |fill| fill.over(under));
                        assert!(close_to(pixel, want), "{name} at {i}: {pixel:?}");
                    }
                }
                assert_eq!((view.size(), view.body(), view.header()), before, "{name}");
                // Nor when the app's next view comes in during the drag.
                view.show(panel(&t, cx, spec(dock, size), Msg::Resize, filler()));
                assert_eq!((view.size(), view.body(), view.header()), before, "{name}");
            }
        }
    }

    /// The first and last row with ink in `area`, per column, left to right.
    fn ink(shot: &Shot, area: Rectangle, ground: [u8; 4]) -> Vec<(usize, usize)> {
        let drawn = |x: usize, y: usize| {
            let pixel = shot.at(x as f32, y as f32);
            (0..3).any(|i| pixel[i].abs_diff(ground[i]) > 12)
        };
        let rows = area.y as usize..(area.y + area.height) as usize;
        (area.x as usize..(area.x + area.width) as usize)
            .filter_map(|x| {
                let top = rows.clone().find(|y| drawn(x, *y))?;
                let bottom = rows.clone().rev().find(|y| drawn(x, *y))?;
                Some((top, bottom))
            })
            .collect()
    }

    /// The number of rows from the highest to the lowest ink.
    fn tall(columns: &[(usize, usize)]) -> usize {
        let top = columns.iter().map(|c| c.0).min().expect("ink");
        let bottom = columns.iter().map(|c| c.1).max().expect("ink");
        bottom - top + 1
    }

    #[test]
    fn a_long_title_is_cut_and_moves_nothing() {
        // Capitals as tall as the line, so that the dots of `…` stand out.
        let long_title = "MMMM ".repeat(30);
        for (t, cx) in every_theme_and_chrome() {
            for dock in DOCKS {
                let name = format!("{} {:?} {cx:?} {dock:?}", t.name, t.mode);
                let size = dock.min_size(&t.sizes);
                let short = View::new(&t, cx, spec(dock, size));
                let mut long = spec(dock, size);
                long.title = long_title.clone().into();
                let mut long = View::new(&t, cx, long);
                assert_eq!(long.size(), short.size());
                assert_eq!(long.header(), short.header(), "{name}");
                let (title, close) = long.header();
                let close = close.expect("a close button");
                assert!(close.width > 0.0);
                assert!(close.x + close.width <= long.body().x + long.body().width);

                let base = t.ground(cx).surface.base;
                let shot = long.draw(base, None);
                let ground = shot.at(title.x + 1.0, title.y + 1.0);
                let columns = ink(&shot, title, ground);
                // One line.
                let line = t.typography.role(TypeRole::Label).size * 1.3;
                assert!(tall(&columns) as f32 <= line, "{name}: {}", tall(&columns));
                // It ends low, in the dots, and not in a clipped letter.
                let end = &columns[columns.len() - 3..];
                assert!(tall(end) * 3 <= tall(&columns), "{name}: {end:?}");
            }
        }
    }

    #[test]
    fn without_on_close_there_is_no_button_and_the_header_keeps_its_height() {
        for (t, cx) in every_theme_and_chrome() {
            let mut open = spec(Dock::Start, 240.0);
            open.on_close = None;
            let open = View::new(&t, cx, open);
            let closable = View::new(&t, cx, spec(Dock::Start, 240.0));
            assert_eq!(open.header().1, None);
            assert_eq!(open.header().0.height, closable.header().0.height);
        }
    }

    #[test]
    fn the_close_button_closes_fills_on_hover_and_shows_focus() {
        for (t, cx) in every_theme_and_chrome() {
            let name = format!("{} {:?} {cx:?}", t.name, t.mode);
            let g = t.ground(cx);
            let ground = g.surface.base;
            let inset = g.surface.sunken.over(ground);
            let mut view = View::new(&t, cx, spec(Dock::Start, 240.0));
            let button = view.header().1.expect("a close button");
            // With a focus frame the button lies inside it.
            let frame = style::container::focus_frame_padding(&t);
            let inner = Point::new(button.x + frame + 4.0, button.center_y());
            let rest = view.draw(ground, None);
            assert!(close_to(rest.at(inner.x, inner.y), inset), "{name}");
            let hover = view.draw(ground, Some(inner));
            let filled = g.fill.subtle.over(inset);
            assert!(close_to(hover.at(inner.x, inner.y), filled), "{name}");

            view.press(button.center());
            assert_eq!(view.release(button.center()), [Msg::Close], "{name}");

            let mut focused = spec(Dock::Start, 240.0);
            focused.close_focused = true;
            let mut focused = View::new(&t, cx, focused);
            assert_eq!(focused.header(), view.header(), "{name}");
            let shot = focused.draw(ground, None);
            let ring = g.interaction.focus.over(inset);
            // The ring's top edge: the frame's where it is outset, else the
            // button's own.
            let height = t.sizes.hit_target_bar + 2.0 * frame;
            let top = button.center_y() - height / 2.0;
            assert!(close_to(shot.at(button.center_x(), top), ring), "{name}");
            assert!(!close_to(rest.at(button.center_x(), top), ring), "{name}");
        }
    }

    #[test]
    fn the_header_font_is_never_a_serif() {
        for (t, _) in every_theme_and_chrome() {
            let iced::font::Family::Name(name) = font(&t, TypeRole::Label).family else {
                panic!("a named family");
            };
            assert!(!name.contains("Serif"), "{}: {name}", t.name);
        }
    }

    #[test]
    fn the_content_clears_the_round_corners() {
        for (t, cx) in every_theme_and_chrome() {
            let view = View::new(&t, cx, spec(Dock::Start, 240.0));
            let body = &view.node.children()[0];
            let inset = body.children()[0].bounds().x;
            let radius = t.geometry.radius.inset;
            assert!(inset >= radius * (1.0 - std::f32::consts::FRAC_1_SQRT_2));
            assert_eq!(inset, t.sizes.pill_gap);
        }
    }
}
