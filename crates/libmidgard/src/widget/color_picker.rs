//! A swatch that opens a color picker: [`color_picker`].
//!
//! The button and the popover come from [`picker`](super::picker); this module
//! has the color that they choose and the parts that choose it.

mod hsv;
#[cfg(test)]
mod tests;
mod track;

use iced::keyboard::key::Named;
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{button, column, container, row, scrollable, stack, text_input, Space};
use iced::{Center, Element, Fill};
use midgard_theme::{Chrome, Color, Theme, TypeRole, PADDINGS};

use self::hsv::Hsv;
use self::track::{Look, Swatch, Track};
use super::focus::{focus_stop_at, ring_reach, WHOLE};
use super::picker::{picker, Answer, Choice};
use super::{centered, keep_focus_in_view};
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
/// tell such a change from an app that adjusts the colors it gets. Both put the
/// focus back on the button. Enter does nothing while the hex text is wrong. A
/// press outside, a press on the button, and the Tab key past either end of the
/// picker also close it and keep the color; Shift+Tab on the area leaves the
/// focus on the button. So does the button when it goes out of view, because
/// the page scrolls or the window becomes smaller: the color is then the last
/// one that `on_change` got, and the focus is nowhere.
///
/// **Keyboard.** Enter or Space on the button opens the picker, with the focus
/// on the area. The button, the area, the two strips and the field are stops in
/// iced's focus order, in the place of the button on the page. Do not wrap the
/// picker in a [`focus_stop`]. The Tab key is up to the app, as there.
///
/// **Typing** goes to the hex field while that has the focus. On the area and
/// the strips a letter, digit, sign or space does nothing. In the open picker,
/// no key that types a character without Ctrl, Alt or Super reaches the page.
///
/// A page that scrolls needs [`keep_focus_in_view`]. Without it, Enter on a
/// focused button that is already out of view opens a picker that is never
/// drawn and closes at the next event, so the focus is lost. No color changes.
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
        .style(style::button::rest(t, cx));
    picker::<Shades, M>(t, cx, color, button, on_change)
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
    /// The place in a part, across and down, from 0 to 1.
    Point(Part, f32, f32),
    /// A step to the right and up, from -1 to 1.
    Step(Part, f32, f32),
    Type(String),
}

/// The color of a picker.
struct Shades {
    color: Color,
    /// Shows `color` always, and remembers the hue that a grey does not have.
    hsv: Hsv,
    /// The text of the hex field. It is `color` or it is wrong.
    text: String,
    /// The color when the picker opened.
    before: (Color, Hsv),
}

impl Shades {
    /// Takes a color from outside the parts.
    fn take(&mut self, color: Color) {
        if color != self.color {
            self.color = color;
            self.hsv = Hsv::of(color, self.hsv);
            self.text = hex(color);
        }
    }

    fn is_wrong(&self) -> bool {
        Color::parse_hex(self.text.trim()).is_err()
    }

    /// The user chose by eye.
    fn chose(&mut self, alpha: u8) {
        self.color = self.hsv.color(alpha);
        self.text = hex(self.color);
    }
}

impl Choice for Shades {
    type Given = Color;
    type Act = Act;
    type Value = Color;

    fn new(color: &Color) -> Self {
        let (color, hsv) = (*color, Hsv::of(*color, Hsv::default()));
        Self {
            color,
            hsv,
            text: hex(color),
            before: (color, hsv),
        }
    }

    fn show(&mut self, color: &Color) {
        self.take(*color);
    }

    fn open(&mut self) {
        self.text = hex(self.color);
        self.before = (self.color, self.hsv);
    }

    fn act(&mut self, act: Act) -> Answer<Color> {
        let old = self.color;
        match act {
            Act::Type(text) => {
                if let Ok(color) = Color::parse_hex(text.trim()) {
                    self.take(color);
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
        Answer {
            say: (self.color != old).then_some(self.color),
            close: false,
        }
    }

    fn key(&mut self, key: Named, repeat: bool, _focus: Option<usize>) -> Option<Answer<Color>> {
        match key {
            Named::Escape => {
                let (color, hsv) = self.before;
                let changed = color != self.color;
                self.take(color);
                self.hsv = hsv;
                Some(Answer {
                    say: changed.then_some(color),
                    close: true,
                })
            }
            // The Enter that opened the picker may still be down.
            Named::Enter => Some(Answer {
                say: None,
                close: !(repeat || self.is_wrong()),
            }),
            _ => None,
        }
    }

    fn content(&self, t: &Theme, cx: Chrome, focus: Option<usize>) -> Element<'static, Act> {
        content(t, cx, self, focus)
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
fn content(t: &Theme, cx: Chrome, state: &Shades, focus: Option<usize>) -> Element<'static, Act> {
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
        container(field).padding([0.0, ring_reach(t)]),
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
