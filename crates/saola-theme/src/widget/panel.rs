//! The docked panel: [`panel`], its [`PanelSpec`] and its [`Dock`].

use std::borrow::Cow;

use iced::advanced::widget::{tree, Operation, Tree};
use iced::advanced::{
    layout, mouse, overlay, renderer, Clipboard, Layout, Renderer as _, Shell, Widget,
};
use iced::widget::pane_grid::Line;
use iced::widget::{button, container, Column, Row};
use iced::{touch, window, Center, Element, Event, Fill, Length, Point, Rectangle, Size, Vector};
use saola_tokens::{Chrome, Sizes, Theme, TypeRole, PADDINGS};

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

    /// The smallest size of a panel: `sizes.panel_side_min` wide at a side,
    /// `sizes.panel_bottom_min` tall at the bottom.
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
/// faces the content. The panel is never smaller than [`Dock::min_size`], and
/// never so large that less than that same minimum is left of the room beside
/// it. A panel that does not fit is drawn smaller and keeps `size`, so it grows
/// back with the window. When the room cannot hold both minimums, the panel
/// keeps its own. The limit sees only what is laid out before the panel: with
/// panels at both sides, a wide `Start` panel can leave no room for the content
/// beside the `End` panel. Give the window a minimum size that holds its
/// panels.
///
/// **Resizing.** The edge is a hairline that fills on hover and more strongly
/// while it is dragged ([`style::pane_grid::divider`](crate::style::pane_grid::divider)),
/// and nothing moves. `on_resize` gets the new size while the pointer or a
/// finger drags the handle, already kept inside the limits. Store it and pass
/// it back as `size`. A press on the handle reaches nothing else.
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
/// use saola_theme::widget::{self, Dock, PanelSpec};
/// use saola_theme::{Chrome, Theme};
///
/// #[derive(Debug, Clone)]
/// enum Message {
///     Resize(f32),
///     Close,
/// }
///
/// let t = Theme::default();
/// let open = true;
/// let size = Dock::Start.default_size(&t.sizes);
/// let places: Element<'_, Message> = if open {
///     let spec = PanelSpec {
///         dock: Dock::Start,
///         title: "Places".into(),
///         size,
///         close_focused: false,
///         on_close: Some(Message::Close),
///     };
///     widget::panel(&t, Chrome::Window, spec, Message::Resize, text("Home"))
/// } else {
///     Space::new().into()
/// };
/// let _window = row![places, Space::new().width(Fill).height(Fill)];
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
    let radius = t.geometry.radius.control;
    let bare = style::button::bare(t, cx);
    // Where the offset is above zero the frame draws the ring outside.
    let ring = (focused && t.geometry.stroke.ring_offset <= 0.0)
        .then(|| style::focus_border(t, cx, radius));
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
        .style(move |theme, status| {
            let mut look = bare(theme, status);
            if let Some(ring) = ring {
                look.border = ring;
            }
            look
        })
        .on_press(on_close);
    focus_frame(t, cx, focused, close)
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
    /// Where the pointer was at the press, along the axis of the size.
    anchor: f32,
    /// The size that was on screen at the press.
    start: f32,
    /// The size that was sent last.
    sent: f32,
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
                self.move_to(state, Pointer::Mouse, cursor.land().position(), shell)
            }
            Event::Touch(touch::Event::FingerMoved { id, position }) => {
                self.move_to(state, Pointer::Finger(id), Some(position), shell)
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
            let body = layout.child(0).bounds();
            let start = match self.dock {
                Dock::Start | Dock::End => body.width,
                Dock::Bottom => body.height,
            };
            state.drag = Some(Drag {
                pointer,
                dock: self.dock,
                anchor: self.along(at),
                start,
                sent: start,
            });
        }
        true
    }

    fn move_to(
        &self,
        state: &mut State,
        pointer: Pointer,
        at: Option<Point>,
        shell: &mut Shell<'_, M>,
    ) -> bool {
        let max = state.max;
        let Some(drag) = state.drag.as_mut().filter(|drag| drag.pointer == pointer) else {
            return false;
        };
        if let Some(at) = at {
            // Measured from the press, so a pointer that ran past a limit has
            // to come back to the edge before the edge moves again.
            let moved = self.along(at) - drag.anchor;
            let grown = match self.dock {
                Dock::Start => moved,
                Dock::End | Dock::Bottom => -moved,
            };
            let size = (drag.start + grown).max(self.min).min(max);
            if size != drag.sent {
                drag.sent = size;
                shell.publish((self.on_resize)(size));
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
        // The content beside the panel keeps as much as the panel's minimum.
        let max = (room - self.handle - self.min).max(self.min);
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
            let cursor = if starts {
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
    use saola_tokens::Color;

    use crate::style::every_theme_and_chrome;

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Msg {
        Resize(f32),
        Close,
        Content,
        Other,
    }

    const ROOM: Size = Size::new(800.0, 600.0);
    const DOCKS: [Dock; 3] = [Dock::Start, Dock::End, Dock::Bottom];
    const LONG: &str = "A panel with a very long title that no header could ever show in full";

    fn spec(dock: Dock, size: f32) -> PanelSpec<'static, Msg> {
        PanelSpec {
            dock,
            title: "Places".into(),
            size,
            close_focused: false,
            on_close: Some(Msg::Close),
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
            // Content that a fixed size pushes past the panel, under the
            // handle.
            let wide = button(Space::new())
                .width(2000.0)
                .height(2000.0)
                .on_press(Msg::Content);
            let docked = panel(&t, Chrome::Window, spec(dock, size), Msg::Resize, wide);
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

    #[test]
    fn content_is_pressed_on_the_panel_and_not_off_it() {
        let t = Theme::default();
        let wide = button(Space::new())
            .width(2000.0)
            .height(2000.0)
            .on_press(Msg::Content);
        let row = panel(
            &t,
            Chrome::Window,
            spec(Dock::Bottom, 220.0),
            Msg::Resize,
            wide,
        );
        let mut view = View::of(row, ROOM);
        for (at, want) in [
            (Point::new(400.0, 200.0), vec![Msg::Content]),
            (Point::new(400.0, 400.0), vec![]),
        ] {
            view.press(at);
            assert_eq!(view.release(at), want, "{at:?}");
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

    #[test]
    fn a_long_title_is_cut_and_moves_nothing() {
        for (t, cx) in every_theme_and_chrome() {
            for dock in DOCKS {
                let size = dock.min_size(&t.sizes);
                let short = View::new(&t, cx, spec(dock, size));
                let mut long = spec(dock, size);
                long.title = LONG.repeat(3).into();
                let long = View::new(&t, cx, long);
                assert_eq!(long.size(), short.size());
                assert_eq!(long.header(), short.header(), "{dock:?}");
                let (_, close) = long.header();
                let close = close.expect("a close button");
                assert!(close.width > 0.0);
                assert!(close.x + close.width <= long.body().x + long.body().width);
                // One line: the title's box is as tall as the header.
                let height = |view: &View| view.header().0.height;
                assert_eq!(height(&long), height(&short));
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
