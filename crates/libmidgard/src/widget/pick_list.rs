//! A field that shows one of a few choices and opens a menu of them:
//! [`pick_list`].
//!
//! The field and the popover come from [`picker`](super::picker); this module
//! has the menu.

mod frame;
#[cfg(test)]
mod tests;

use std::borrow::Borrow;
use std::cell::Cell;
use std::rc::Rc;

use iced::keyboard::key::Named;
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{button, column, container, row, scrollable};
use iced::{Border, Center, Element, Fill, Rectangle};
use midgard_theme::{Chrome, Theme, TypeRole, PADDINGS};

use self::frame::Frame;
use super::focus::ring_reach;
use super::picker::{picker, Answer, Choice};
use super::tab_bar::{one_line, Title};
use super::{centered, empty_state_row};
use crate::convert::font;
use crate::icon::{icon, Icon};
use crate::style;

/// A field that shows one of a few choices, and opens a menu of them.
///
/// `selected` is the choice that the app has now, or `None`, and then the field
/// shows `placeholder`, which can be empty. `on_select` gets the choice that
/// the user makes, also when it is the current one. The app keeps the choice:
/// answer the message with a view that has the new `selected`.
///
/// It takes the place of iced's `pick_list` with
/// [`style::pick_list`](crate::style::pick_list), which answers no key and
/// does not shorten a long label. The field is `sizes.field_height` tall and
/// fills the width; put it in a container for another width. It cannot be
/// switched off.
///
/// **Labels** are what `to_string` gives, on one line each. One that does not
/// fit ends in "…", in the field and in the menu.
///
/// **The menu** is as wide as the field, and opens under it, or over it where
/// there is more room for all the choices. It is as tall as they need, up to
/// the room in the window, and then it scrolls. It opens at the current choice,
/// which is highlighted; with none, nothing is. The open menu has the focus
/// ring. An empty list says "No choices".
///
/// **Keyboard.** Enter or Space on the field opens the menu. Up and Down move
/// the highlight by one choice, Page Up and Page Down by ten, Home and End to
/// an end; so does the pointer. Enter or Space chooses the highlighted choice,
/// and does nothing when there is none. When the wheel has put that choice
/// partly or wholly out of view, the first press only brings it back. Escape
/// closes the menu and changes nothing. Both put the focus back on the field.
/// No other key without a modifier reaches the page while the menu is open,
/// Tab apart; a letter or sign typed with Shift does not either. While the menu
/// is closed, the arrow keys change nothing and are left to the app.
///
/// **New choices** in an open menu leave the highlight on the choice with the
/// same label. When that one is gone, it goes to the current choice.
///
/// **Closing.** A press outside, a press on the field and the Tab key also
/// close the menu and change nothing. So does the field when it goes out of
/// view. Shift+Tab leaves the focus on the field.
///
/// The field is a stop in iced's focus order. Do not wrap it in a
/// [`focus_stop`](super::focus_stop). The Tab key is up to the app, as there.
///
/// ```no_run
/// use midgard::{widget, Chrome, Theme};
///
/// #[derive(Clone)]
/// enum Message {
///     Mode(&'static str),
/// }
///
/// let t = Theme::default();
/// let _modes = widget::pick_list(
///     &t,
///     Chrome::Window,
///     ["Light", "Dark", "Auto"],
///     Some("Dark"),
///     "Choose a mode",
///     Message::Mode,
/// );
/// ```
pub fn pick_list<'a, T, M>(
    t: &Theme,
    cx: Chrome,
    options: impl Borrow<[T]> + 'a,
    selected: Option<T>,
    placeholder: &str,
    on_select: impl Fn(T) -> M + 'a,
) -> Element<'a, M>
where
    T: ToString + PartialEq + Clone + 'a,
    M: 'a,
{
    let all: &[T] = options.borrow();
    let given = Given {
        labels: all.iter().map(|o| label(o.to_string())).collect(),
        selected: all.iter().position(|o| selected.as_ref() == Some(o)),
    };
    let shown = selected.map(|choice| label(choice.to_string()));
    let field = field(t, cx, shown, label(placeholder.to_owned()));
    picker::<Menu, M>(t, cx, given, field, move |place| {
        on_select(options.borrow()[place].clone())
    })
}

/// A label on one line.
fn label(text: String) -> String {
    one_line(text.into()).into_owned()
}

/// Between the rows and the top and bottom of the menu: clear of its round
/// corners, where the scrollbar would stick out of them.
fn ends(t: &Theme) -> f32 {
    ring_reach(t).max(t.geometry.radius.popover / 2.0)
}

/// How many choices Page Up and Page Down move.
const PAGE: usize = 10;

/// A label that ends in "…" where it does not fit.
fn title<'a, A: 'a>(t: &Theme, content: String) -> Element<'a, A> {
    Element::new(Title {
        content: content.into(),
        font: font(t, TypeRole::Body),
        size: t.typography.role(TypeRole::Body).size,
        min_width: 0.0,
        max_width: f32::INFINITY,
    })
}

/// The closed field: a button with the look of
/// [`style::pick_list::field`]. Its focus ring is the one of its stop.
fn field<'a, A: 'a>(
    t: &Theme,
    cx: Chrome,
    selected: Option<String>,
    placeholder: String,
) -> button::Button<'a, A> {
    use iced::widget::pick_list::Status;

    let look = style::pick_list::field(t, cx);
    let rest = look(&iced::Theme::Dark, Status::Active);
    let glyph = t.sizes.icon_row;
    let words: Element<'a, A> = match selected {
        Some(choice) => title(t, choice),
        None => container(title(t, placeholder))
            .style(move |_| container::Style {
                text_color: Some(rest.placeholder_color),
                ..container::Style::default()
            })
            .into(),
    };
    let chevron = icon(t, Icon::ChevronDown, glyph, rest.handle_color);
    let content = row![container(words).width(Fill), chevron]
        .spacing(t.sizes.pill_gap)
        .align_y(Center);
    button(centered(content))
        .width(Fill)
        .height(t.sizes.field_height)
        .padding([0.0, PADDINGS.pill_button[1]])
        .style(move |theme, status| {
            let status = match status {
                button::Status::Hovered | button::Status::Pressed => Status::Hovered,
                button::Status::Active | button::Status::Disabled => Status::Active,
            };
            let style = look(theme, status);
            button::Style {
                background: Some(style.background),
                text_color: style.text_color,
                border: style.border,
                ..button::Style::default()
            }
        })
}

#[derive(Clone)]
pub(super) struct Given {
    labels: Vec<String>,
    selected: Option<usize>,
}

/// What the user does in the menu with the pointer.
#[derive(Debug, Clone, Copy)]
pub(super) enum Act {
    Point(usize),
    Choose(usize),
}

/// What the menu is made of.
pub(super) struct Menu {
    given: Given,
    /// The highlighted choice.
    pub(super) cursor: Option<usize>,
    /// Counts the moves of the highlight that the menu scrolls after. The
    /// pointer does not count: its row is in view.
    moves: u64,
    /// Whether the last frame showed all of the highlighted row.
    pub(super) seen: Rc<Cell<bool>>,
    /// A press of Enter or Space has tried to bring the row into view.
    tried: bool,
}

impl Menu {
    /// The highlight moved: the menu scrolls to it.
    fn follow(&mut self) {
        self.moves += 1;
        self.tried = false;
        self.seen.set(true);
    }

    /// Moves the highlight to the row that `to` gives for the present one.
    fn move_to(&mut self, to: impl FnOnce(Option<usize>) -> usize) {
        if let Some(last) = self.given.labels.len().checked_sub(1) {
            self.cursor = Some(to(self.cursor).min(last));
            self.follow();
        }
    }

    /// Chooses the highlighted row, if the user can see it.
    fn enter(&mut self) -> Answer<usize> {
        match self.cursor {
            Some(row) if self.seen.get() || self.tried => Answer {
                say: Some(row),
                close: true,
            },
            Some(_) => {
                self.follow();
                self.tried = true;
                Answer::STAY
            }
            None => Answer::STAY,
        }
    }
}

impl Choice for Menu {
    type Given = Given;
    type Act = Act;
    type Value = usize;

    fn new(given: &Given) -> Self {
        Self {
            given: given.clone(),
            cursor: None,
            moves: 0,
            seen: Rc::default(),
            tried: false,
        }
    }

    /// The highlight stays on its choice, which is known by its label and, for
    /// equal labels, by how many of them are before it.
    fn show(&mut self, given: &Given) {
        let old = &self.given.labels;
        let kept = self.cursor.and_then(|row| {
            let label = old.get(row)?;
            let before = old[..row].iter().filter(|l| *l == label).count();
            let same = given.labels.iter().enumerate();
            let mut same = same.filter(|(_, l)| *l == label);
            same.nth(before).map(|(row, _)| row)
        });
        let now = kept.or(given.selected);
        let moved = now != self.cursor;
        self.given = given.clone();
        self.cursor = now;
        // After a row that was in view, not after one that the user left.
        if moved && self.seen.get() {
            self.follow();
        } else if moved {
            self.tried = false;
        }
    }

    fn holds_characters(&self) -> bool {
        true
    }

    fn open(&mut self) {
        self.cursor = self.given.selected;
        self.follow();
    }

    fn act(&mut self, act: Act) -> Answer<usize> {
        match act {
            Act::Point(row) if Some(row) == self.cursor => Answer::STAY,
            Act::Point(row) => {
                self.cursor = Some(row);
                self.tried = false;
                self.seen.set(true);
                Answer::STAY
            }
            Act::Choose(row) => Answer {
                say: Some(row),
                close: true,
            },
        }
    }

    fn key(&mut self, key: Named, repeat: bool, _focus: Option<usize>) -> Option<Answer<usize>> {
        let last = self.given.labels.len().saturating_sub(1);
        match key {
            Named::ArrowUp => self.move_to(|row| row.map_or(last, |row| row.saturating_sub(1))),
            Named::ArrowDown => self.move_to(|row| row.map_or(0, |row| row + 1)),
            Named::PageUp => self.move_to(|row| row.map_or(last, |row| row.saturating_sub(PAGE))),
            Named::PageDown => self.move_to(|row| row.map_or(0, |row| row + PAGE)),
            Named::Home => self.move_to(|_| 0),
            Named::End => self.move_to(|_| last),
            // The press that opened the menu may still be down.
            Named::Enter | Named::Space if !repeat => return Some(self.enter()),
            Named::Escape => {
                return Some(Answer {
                    say: None,
                    close: true,
                })
            }
            // The app's: it moves the focus, and that closes the menu.
            Named::Tab => return None,
            // Or the page would scroll under the menu.
            _ => {}
        }
        Some(Answer::STAY)
    }

    fn full_height(&self, t: &Theme) -> f32 {
        let rows = self.given.labels.len().max(1) as f32;
        2.0 * ends(t) + rows * t.sizes.list_row
    }

    fn hang_from(&self, t: &Theme, button: Rectangle) -> (Rectangle, f32) {
        // Under the field, not under the room that its stop keeps.
        let field = button.shrink(ring_reach(t));
        (field, field.width)
    }

    fn content(&self, t: &Theme, cx: Chrome, _focus: Option<usize>) -> Element<'static, Act> {
        let look = style::pick_list::menu(t, cx)(&iced::Theme::Dark);
        // Clear space between the highlight and the ring round the menu, as
        // round every control.
        let pad = ring_reach(t);
        let side = (PADDINGS.pill_button[1] - pad).max(t.sizes.gap_tight);
        let height = t.sizes.list_row;
        let rows = self.given.labels.iter().enumerate().map(|(row, label)| {
            let highlighted = self.cursor == Some(row);
            let style = button::Style {
                background: highlighted.then_some(look.selected_background),
                text_color: if highlighted {
                    look.selected_text_color
                } else {
                    look.text_color
                },
                border: Border {
                    radius: look.border.radius,
                    ..Border::default()
                },
                ..button::Style::default()
            };
            button(centered(title(t, label.clone())))
                .width(Fill)
                .height(height)
                .padding([0.0, side])
                .on_press(Act::Choose(row))
                .style(move |_, _| style)
                .into()
        });
        let rows: Element<'static, Act> = if self.given.labels.is_empty() {
            container(empty_state_row(t, cx, "No choices"))
                .padding([0.0, side])
                .into()
        } else {
            let rail = t.sizes.progress_girth;
            let bar = Scrollbar::new().width(rail).scroller_width(rail);
            scrollable(column(rows))
                .direction(Direction::Vertical(bar.spacing(t.sizes.gap_tight)))
                .width(Fill)
                .style(style::scrollable::rest(t, cx))
                .into()
        };
        let menu = container(rows)
            .width(Fill)
            .padding([ends(t), pad])
            .style(move |_| container::Style {
                background: Some(look.background),
                text_color: Some(look.text_color),
                border: look.border,
                shadow: look.shadow,
                ..container::Style::default()
            });
        let radius = t.geometry.radius.popover;
        Element::new(Frame {
            menu: menu.into(),
            ring: style::focus_border(t, cx, radius),
            rows: self.given.labels.len(),
            row: self.cursor,
            row_height: height,
            moves: self.moves,
            seen: self.seen.clone(),
        })
    }
}
