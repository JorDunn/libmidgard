//! A swatch that opens a color picker: [`color_picker`].
//!
//! `Picker` is the swatch button. While it is open it keeps the choice in its
//! widget state and shows `Popover`, an iced overlay whose parts are built
//! again from that state each time it changes.

mod hsv;
#[cfg(test)]
mod tests;
mod track;

use std::cell::Cell;

use iced::advanced::widget::operation::{Focusable, TextInput};
use iced::advanced::widget::{tree, Id, Operation, Tree};
use iced::advanced::{layout, mouse, overlay, renderer, Clipboard, Layout, Shell, Widget};
use iced::keyboard::{self, key::Named, Key};
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{button, column, container, row, scrollable, stack, text_input, Space};
use iced::{touch, Center, Element, Event, Fill, Length, Point, Rectangle, Size, Vector};
use midgard_theme::{Chrome, Color, Theme, TypeRole, PADDINGS};

use self::hsv::Hsv;
use self::track::{Look, Swatch, Track};
use super::focus::{focus_stop_at, WHOLE};
use super::{centered, focus_stop, keep_focus_in_view};
use crate::convert::{font, ColorExt};
use crate::icon::{icon, Icon};
use crate::style;

/// A swatch button that shows a color and opens a picker for it. The button
/// also shows the color as text, `#RRGGBBAA`, which stays readable when the
/// color itself is hard to see. A translucent color lies over a checker.
///
/// `on_change` gets each new color while the user chooses, not only the last
/// one. The app keeps the color: answer the message with a view that has the
/// new `color`. A view with another color puts the picker back to that one.
///
/// **The picker** is a popover with an area for saturation (across) and value
/// (up), a strip for the hue, a strip for the alpha, and a field for the hex
/// value, `#RRGGBB` or `#RRGGBBAA`. A text that does not parse is marked as
/// wrong and changes nothing. The picker opens under the button, or over it
/// where there is more room, never covers it, and scrolls where the window is
/// too low. It moves with the button when the page scrolls.
///
/// **Closing.** Enter accepts the color. Escape goes back to the color from
/// before the picker opened, and `on_change` gets that color if it changed: the
/// picker remembers it, so an app has nothing to restore. That holds also after
/// the app itself has shown another color in the meantime: the picker cannot
/// tell such a change from an app that adjusts the colors it gets. Both put the focus
/// back on the button. Enter does nothing while the hex text is wrong. A press
/// outside, a press on the button, and the Tab key past either end of the
/// picker also close it and keep the color. So does the button when it goes out
/// of view, because the page scrolls or the window becomes smaller: the color
/// is then the last one that `on_change` got, and the focus is nowhere.
///
/// **Keyboard.** Enter or Space on the button opens the picker, with the focus
/// on the area. The button, the area, the two strips and the field are stops in
/// iced's focus order, in the place of the button on the page. Do not wrap the
/// picker in a [`focus_stop`]. The Tab key is up to the app, as there.
///
/// | Key | Area | Strips |
/// |---|---|---|
/// | Left, Right | Saturation, 1 % | 1 % |
/// | Down, Up | Value, 1 % | 1 % |
/// | Page Down, Page Up | Value, 10 % | 10 % |
/// | Home, End | No saturation, all of it | The ends |
///
/// A grey, white or black has no hue. The picker keeps the last hue for them.
///
/// ```no_run
/// use midgard::theme::Color;
/// use midgard::{widget, Chrome, Theme};
///
/// #[derive(Clone)]
/// enum Message {
///     Accent(Color),
/// }
///
/// let t = Theme::default();
/// let accent = Color::rgb(168, 90, 40);
/// let _picker = widget::color_picker(&t, Chrome::Window, accent, Message::Accent);
/// ```
pub fn color_picker<'a, M: 'a>(
    t: &Theme,
    cx: Chrome,
    color: Color,
    on_change: impl Fn(Color) -> M + 'a,
) -> Element<'a, M> {
    let swatch = Swatch {
        look: Look::new(t, cx),
        color,
        size: t.sizes.hit_target_bar - 2.0 * t.sizes.pill_gap,
    };
    let code = TypeRole::Code;
    let value = iced::widget::text(hex(color))
        .font(font(t, code))
        .size(t.typography.role(code).size)
        .wrapping(iced::widget::text::Wrapping::None);
    let content = row![Element::new(swatch), value]
        .spacing(t.sizes.pill_gap)
        .align_y(Center);
    let button = button(centered(content))
        .height(t.sizes.hit_target_bar)
        .padding([0.0, PADDINGS.pill_button[1]])
        .style(style::button::rest(t, cx))
        .on_press(Act::Toggle);
    Element::new(Picker {
        theme: t.clone(),
        cx,
        color,
        button: focus_stop(t, cx, button, |key| {
            matches!(key, Named::Enter | Named::Space).then_some(Act::Toggle)
        }),
        content: None,
        on_change: Box::new(on_change),
    })
}

/// Always with the alpha, so that the button keeps its width.
fn hex(Color { r, g, b, a }: Color) -> String {
    format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
}

/// A part of the picker that chooses by eye.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Part {
    Shade,
    Hue,
    Alpha,
}

/// The place of the hex field in the focus order of the popover.
const FIELD: usize = 3;

/// What the user does in the picker. Never an absolute color: several events
/// can come before the app shows the first of them.
#[derive(Debug, Clone)]
enum Act {
    Toggle,
    /// The place in a part, across and down, from 0 to 1.
    Point(Part, f32, f32),
    /// A step to the right and up, from -1 to 1.
    Step(Part, f32, f32),
    Type(String),
}

struct Picker<'a, M> {
    theme: Theme,
    cx: Chrome,
    color: Color,
    button: Element<'a, Act>,
    /// The popover, for the state that it was built from. It stays from event
    /// to event and to the drawing: iced's text field keeps its look in itself,
    /// and a new one looks disabled until the next frame.
    content: Option<Element<'static, Act>>,
    on_change: Box<dyn Fn(Color) -> M + 'a>,
}

struct State {
    color: Color,
    /// Shows `color` always, and remembers the hue that a grey does not have.
    hsv: Hsv,
    /// The text of the hex field. It is `color` or it is wrong.
    text: String,
    /// The part of the button that the page has just drawn, from the corner of
    /// the button. Only the drawing knows what every scrollable round the
    /// button hides.
    drawn: Cell<Option<Rectangle>>,
    open: Option<Open>,
}

/// What is there only while the picker is open.
struct Open {
    before: (Color, Hsv),
    /// The part of the popover with the focus, if the button does not have it.
    focus: Option<usize>,
    /// The last part with the focus.
    last: usize,
    tree: Tree,
    /// The layout of the parts, once there is one.
    node: Option<layout::Node>,
    /// The part of the button in view, as in [`State::drawn`]. With none, the
    /// popover does not show and the next event closes it.
    in_view: Cell<Option<Rectangle>>,
}

impl State {
    fn new(color: Color) -> Self {
        Self {
            color,
            hsv: Hsv::of(color, Hsv::default()),
            text: hex(color),
            drawn: Cell::new(None),
            open: None,
        }
    }

    /// Takes a color from outside the parts.
    fn show(&mut self, color: Color) {
        if color != self.color {
            self.color = color;
            self.hsv = Hsv::of(color, self.hsv);
            self.text = hex(color);
        }
    }

    fn is_wrong(&self) -> bool {
        Color::parse_hex(self.text.trim()).is_err()
    }

    fn open(&mut self) {
        self.text = hex(self.color);
        self.drawn.set(None);
        self.open = Some(Open {
            before: (self.color, self.hsv),
            focus: None,
            last: 0,
            tree: Tree::empty(),
            node: None,
            // Until the first frame.
            in_view: Cell::new(Some(Rectangle::with_size(Size::INFINITE))),
        });
    }

    /// Does what the user did. Returns whether the color changed.
    fn act(&mut self, act: Act) -> bool {
        let old = self.color;
        match act {
            Act::Toggle if self.open.is_some() => self.open = None,
            Act::Toggle => self.open(),
            Act::Type(text) => {
                if let Ok(color) = Color::parse_hex(text.trim()) {
                    self.show(color);
                }
                self.text = text;
            }
            Act::Point(part, x, y) => match part {
                Part::Shade => {
                    self.hsv.s = x;
                    self.hsv.v = 1.0 - y;
                    self.chose(old.a);
                }
                Part::Hue => {
                    self.hsv.h = x;
                    self.chose(old.a);
                }
                Part::Alpha => self.chose((x * 255.0).round() as u8),
            },
            Act::Step(part, x, y) => {
                let step = |v: f32, by: f32| (v + by).clamp(0.0, 1.0);
                match part {
                    Part::Shade => {
                        self.hsv.s = step(self.hsv.s, x);
                        self.hsv.v = step(self.hsv.v, y);
                        self.chose(old.a);
                    }
                    Part::Hue => {
                        self.hsv.h = step(self.hsv.h, x + y);
                        self.chose(old.a);
                    }
                    Part::Alpha => {
                        // From one whole percent to another, or rounding could
                        // make a step up differ from the step back down.
                        let now = (f32::from(old.a) / 2.55).round() / 100.0;
                        let percent = (step(now, x + y) * 100.0).round();
                        self.chose((percent * 2.55).round() as u8);
                    }
                }
            }
        }
        self.color != old
    }

    /// The user chose by eye.
    fn chose(&mut self, alpha: u8) {
        self.color = self.hsv.color(alpha);
        self.text = hex(self.color);
    }
}

/// The keys of a part.
fn step(part: Part, key: Named) -> Option<Act> {
    let (x, y) = match key {
        Named::ArrowLeft => (-0.01, 0.0),
        Named::ArrowRight => (0.01, 0.0),
        Named::ArrowDown => (0.0, -0.01),
        Named::ArrowUp => (0.0, 0.01),
        Named::PageDown => (0.0, -0.1),
        Named::PageUp => (0.0, 0.1),
        Named::Home => (-1.0, 0.0),
        Named::End => (1.0, 0.0),
        _ => return None,
    };
    Some(Act::Step(part, x, y))
}

/// The popover and its parts.
fn content(t: &Theme, cx: Chrome, state: &State, focus: Option<usize>) -> Element<'static, Act> {
    let gap = t.sizes.gap_tight;
    let radius = t.geometry.radius;
    let look = Look::new(t, cx);
    let part = |part: Part, pad: f32, ring: f32| {
        let track = Track {
            part,
            look,
            hsv: state.hsv,
            alpha: state.color.a,
            pad,
        };
        focus_stop_at(t, cx, track, move |key| step(part, key), ring)
    };

    let wrong = state.is_wrong();
    let code = TypeRole::Code;
    let size = t.typography.role(code).size;
    let line = (size * 1.4).ceil();
    let glyph = t.sizes.icon_row;
    let pad_y = ((t.sizes.list_row - line) / 2.0).max(0.0);
    let pad_x = PADDINGS.strip[1];
    let field = text_input("#RRGGBBAA", &state.text)
        .on_input(Act::Type)
        .font(font(t, code))
        .size(size)
        .line_height(iced::Pixels(line))
        .padding(iced::Padding::from([pad_y, pad_x]).right(pad_x + glyph + gap));
    let field = if wrong {
        field.style(style::text_input::rejected(t, cx))
    } else {
        field.style(style::text_input::rest(t, cx))
    };
    // Not by the color of the ring alone: a theme can have one color for the
    // focus and for danger.
    let mark: Element<'_, Act> = if wrong {
        let danger = t.ground(cx).status.danger.into_iced();
        container(icon(t, Icon::Info, glyph, danger))
            .width(Fill)
            .height(Fill)
            .align_x(iced::Right)
            .align_y(Center)
            .padding([0.0, pad_x])
            .into()
    } else {
        Space::new().into()
    };
    // A wrong field has a danger ring of its own, so the focus goes round it.
    let ring = if wrong && focus == Some(FIELD) {
        style::focus_border(t, cx, radius.control + gap)
    } else {
        style::border_none(radius.control)
    };
    let field = container(stack![field, mark])
        // The popover scrolls to all of the ring, not only to the field.
        .id(WHOLE)
        .padding(gap)
        .style(move |_| container::Style {
            border: ring,
            ..container::Style::default()
        });

    let parts = column![
        part(Part::Shade, gap, radius.tile + gap),
        part(Part::Hue, 0.0, radius.control),
        part(Part::Alpha, 0.0, radius.control),
        container(field).padding([0.0, style::container::focus_frame_padding(t)]),
    ]
    .spacing(gap);
    let rail = t.sizes.progress_girth;
    let bar = Scrollbar::new().width(rail).scroller_width(rail);
    let list = scrollable(parts)
        .direction(Direction::Vertical(bar.spacing(gap)))
        .style(style::scrollable::rest(t, cx));
    container(keep_focus_in_view(list))
        .width(t.sizes.menu_width)
        .padding(t.sizes.popover_padding)
        .style(style::container::popover(t, cx))
        .into()
}

/// The popover of an open picker, built if it is not there.
fn built<'b>(
    kept: &'b mut Option<Element<'static, Act>>,
    t: &Theme,
    cx: Chrome,
    state: &mut State,
) -> Option<&'b mut Element<'static, Act>> {
    let focus = state.open.as_ref()?.focus;
    if kept.is_none() {
        let new = content(t, cx, state, focus);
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
fn stop(
    element: &mut Element<'_, Act>,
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
fn update<M>(
    element: &mut Element<'_, Act>,
    tree: &mut Tree,
    event: &Event,
    layout: Layout<'_>,
    cursor: mouse::Cursor,
    renderer: &iced::Renderer,
    clipboard: &mut dyn Clipboard,
    shell: &mut Shell<'_, M>,
    viewport: &Rectangle,
) -> Vec<Act> {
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

impl<M> Widget<M, iced::Theme, iced::Renderer> for Picker<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::new(self.color))
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.button)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.state.downcast_mut::<State>().show(self.color);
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

        let state = tree.state.downcast_mut::<State>();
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
        let moved = *focus != now;
        *focus = now;
        *last = now.unwrap_or(*last);
        if moved {
            self.content = None;
        }
        if now.is_none() && stop(&mut self.button, button, layout, renderer, None).is_none() {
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
        let state = tree.state.downcast_mut::<State>();
        for act in acts {
            state.act(act);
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
        tree.state.downcast_ref::<State>().drawn.set(seen);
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
        let state = tree.state.downcast_mut::<State>();
        built(&mut self.content, &self.theme, self.cx, state)?;
        Some(overlay::Element::new(Box::new(Popover {
            content: &mut self.content,
            state,
            button: &mut self.button,
            button_tree: &mut tree.children[0],
            button_layout: layout,
            anchor: layout.bounds() + translation,
            gap: self.theme.sizes.gap_tight,
            margin: self.theme.sizes.island_gap,
            on_change: &*self.on_change,
        })))
    }
}

/// The open picker.
struct Popover<'a, 'b, M> {
    content: &'b mut Option<Element<'static, Act>>,
    state: &'b mut State,
    button: &'b mut Element<'a, Act>,
    button_tree: &'b mut Tree,
    button_layout: Layout<'b>,
    /// Where the button is in the window.
    anchor: Rectangle,
    /// Between the button and the popover.
    gap: f32,
    /// The least space at the edges of the window.
    margin: f32,
    on_change: &'b (dyn Fn(Color) -> M + 'b),
}

impl<M> Popover<'_, '_, M> {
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
}

impl<M> overlay::Overlay<M, iced::Theme, iced::Renderer> for Popover<'_, '_, M> {
    /// The node is the whole window, or iced would cut the shadow off. Its
    /// child is the popover.
    fn layout(&mut self, renderer: &iced::Renderer, window: Size) -> layout::Node {
        let (Some(open), Some(content)) = (&mut self.state.open, self.content.as_mut()) else {
            return layout::Node::new(window);
        };
        let top = self.anchor.y - self.gap;
        let bottom = self.anchor.y + self.anchor.height + self.gap;
        let above = (top - self.margin).max(0.0);
        let below = (window.height - self.margin - bottom).max(0.0);
        let most = Size::new(
            (window.width - 2.0 * self.margin).max(0.0),
            above.max(below),
        );
        let node = content.as_widget_mut().layout(
            &mut open.tree,
            renderer,
            &layout::Limits::new(Size::ZERO, most),
        );
        let Size { width, height } = node.size();
        // Down, unless it only fits above, or fits nowhere and has more room
        // there.
        let y = if height <= below || below >= above {
            bottom
        } else {
            top - height
        };
        let right = window.width - self.margin - width;
        let x = self.anchor.x.min(right).max(self.margin);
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
        let wrong = self.state.is_wrong();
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
                key: Key::Named(key @ (Named::Enter | Named::Escape)),
                modifiers,
                repeat,
                ..
            }) if modifiers.is_empty() => {
                if *key == Named::Escape {
                    let (color, hsv) = open.before;
                    if color != self.state.color {
                        shell.publish((self.on_change)(color));
                    }
                    self.state.show(color);
                    self.state.hsv = hsv;
                    self.close(renderer, shell);
                } else if wrong || *repeat {
                    // The Enter that opened the picker may still be down.
                    shell.capture_event();
                } else {
                    self.close(renderer, shell);
                }
                return;
            }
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
            if self.state.act(act) {
                shell.publish((self.on_change)(self.state.color));
            }
        }
        if stale {
            // iced asks for the overlay again, and the parts are built then.
            *self.content = None;
            shell.invalidate_layout();
            shell.request_redraw();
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
