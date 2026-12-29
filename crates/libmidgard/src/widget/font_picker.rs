//! A button that shows a font family and opens a list of them:
//! [`font_picker`].
//!
//! The button and the popover come from [`picker`](super::picker); this module
//! has the search. The rows are in [`list`].

mod list;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;

use iced::keyboard::key::Named;
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{button, column, container, row, scrollable, stack, Id, Space};
use iced::{Center, Element, Fill};
use midgard_theme::{Chrome, Theme, TypeRole, PADDINGS};

use self::list::{Follow, List, Seen};
use super::picker::{picker, Answer, Choice};
use super::tab_bar::{one_line, Title};
use super::{centered, empty_state_row, search_field};
use crate::convert::{font, ui_font, ColorExt};
use crate::fonts::FontFamilies;
use crate::icon::{icon, Icon};
use crate::style;

/// A button that shows a font family, and opens a list of the installed ones
/// that can be searched.
///
/// `current` is the family that the app uses now, by its name. `families` is
/// the list from [`FontFamilies::installed`], or `None` until the app has it.
/// `on_choose` gets the name of the family that the user chooses, also when it
/// is the current one. The app keeps the family: answer the message with a view
/// that has the new `current`.
///
/// **A missing family.** When `current` is not in `families`, the button still
/// shows it, after an icon and the words "Not installed:". Without a list
/// nothing is called missing.
///
/// **The list** is a popover with a search field over the families. A family
/// fits the search when its name has every word of it, in any order and case.
/// The current family has a check mark. The list opens at that family, and
/// under the button, or over it where there is more room for all the families.
/// It is as tall as the matches need, up to the room in the window, and stays on
/// its side of the button while the user searches. Only the rows in view are
/// built. In a window too low for the search field and one row, the popover
/// scrolls as a whole. With the button in the middle of a window under about
/// 240 high there is not even room for all of the search field: its ring is
/// cut, and after the highlight has moved the field is out of view until the
/// user types.
///
/// **Keyboard.** Enter or Space on the button opens the list, with the focus on
/// the search field. Up and Down move the highlight by one family, and Page Up
/// and Page Down by ten; so does the pointer. Enter chooses the highlighted
/// family, and does nothing when there is none. When the wheel or a low window
/// has put that family partly or wholly out of view, the first Enter only
/// brings it back. Escape closes the list and changes nothing. Both put the
/// focus back on the button. What the user types goes to the search field while
/// that has the focus. Tab goes from the field to its clear button, while that
/// shows, and Enter or Space there clears the search and chooses nothing. A
/// letter, digit or sign typed on the clear button does nothing. In the open
/// list, no key that types a character without Ctrl, Alt or Super reaches the
/// page.
///
/// **Closing.** A press outside, a press on the button, and the Tab key past
/// either end of the popover also close the list and change nothing. So does
/// the button when it goes out of view. Shift+Tab on the search field leaves
/// the focus on the button.
///
/// The button, the search field and its clear button are stops in iced's focus
/// order. Do not wrap
/// the picker in a [`focus_stop`](super::focus_stop). The Tab key is up to the
/// app, as there.
///
/// ```no_run
/// use midgard::fonts::FontFamilies;
/// use midgard::{widget, Chrome, Theme};
///
/// #[derive(Clone)]
/// enum Message {
///     UiFont(String),
/// }
///
/// let t = Theme::default();
/// // From `FontFamilies::installed()`, kept in the app's state.
/// let fonts: Option<FontFamilies> = None;
/// let _picker =
///     widget::font_picker(&t, Chrome::Window, "Inter", fonts.as_ref(), Message::UiFont);
/// ```
pub fn font_picker<'a, M: 'a>(
    t: &Theme,
    cx: Chrome,
    current: &str,
    families: Option<&FontFamilies>,
    on_choose: impl Fn(String) -> M + 'a,
) -> Element<'a, M> {
    let missing = families.is_some_and(|families| !families.contains(current));
    let ink = t.ground(cx).control.rest_text.into_iced();
    let (glyph, gap) = (t.sizes.icon_row, t.sizes.pill_gap);
    let name = Title {
        content: one_line(current.to_owned().into()),
        font: ui_font(t),
        size: t.typography.role(TypeRole::Body).size,
        min_width: 0.0,
        max_width: t.sizes.pill_max_width,
    };
    let mut words = row![].spacing(gap).align_y(Center);
    if missing {
        // Before the name, so that a long name cannot push it out. In the
        // color of the button's text: a control takes no status color.
        let secondary = TypeRole::Secondary;
        let mark = iced::widget::text("Not installed:")
            .font(font(t, secondary))
            .size(t.typography.role(secondary).size)
            .wrapping(iced::widget::text::Wrapping::None);
        words = words.push(icon(t, Icon::Info, glyph, ink)).push(mark);
    }
    let words = container(centered(words.push(Element::new(name))))
        // For the chevron, which lies over it: a long name leaves no room after
        // itself.
        .padding(iced::Padding::ZERO.right(gap + glyph));
    let chevron = container(icon(t, Icon::ChevronDown, glyph, ink))
        .width(Fill)
        .height(Fill)
        .align_x(iced::Right)
        .align_y(Center);
    let button = button(stack![words, chevron])
        .height(t.sizes.hit_target_bar)
        .padding([0.0, PADDINGS.pill_button[1]])
        .style(style::button::rest(t, cx));
    let given = Given {
        current: current.to_owned(),
        families: families.cloned(),
    };
    picker::<Search, M>(t, cx, given, button, on_choose)
}

/// How many rows Page Up and Page Down move.
const PAGE: usize = 10;

#[derive(Clone)]
struct Given {
    current: String,
    families: Option<FontFamilies>,
}

/// What the user does in the list. A row is counted among the matches.
#[derive(Debug, Clone, PartialEq)]
enum Act {
    Type(String),
    /// The pointer is on a row.
    Point(usize),
    Choose(usize),
}

/// The search in the families.
struct Search {
    given: Given,
    query: String,
    /// The families that fit the query, by their place in the list.
    matches: Rc<[usize]>,
    /// The highlighted match.
    cursor: Option<usize>,
    /// Counts the moves of the highlight that the list scrolls after. The
    /// pointer does not count: its row is in view.
    moves: u64,
    /// The popover shows the rows, not the search field, where it is too low
    /// for both.
    to_rows: bool,
    /// How much of the highlighted row the last frame showed. `None` until the
    /// first frame after a change that brings the row into view.
    seen: Rc<Cell<Option<Seen>>>,
    /// An Enter has tried to bring the row into view.
    tried: bool,
    /// The height that the popover may have.
    room: f32,
}

/// The height of the popover without its rows.
fn frame_height(t: &Theme) -> f32 {
    2.0 * t.sizes.popover_padding + t.sizes.list_row + t.sizes.gap_tight
}

impl Search {
    /// Fits the matches to the query. The highlight starts at the first match,
    /// or at the current family when there is no query.
    fn find(&mut self) {
        let Given { current, families } = &self.given;
        let found = families.as_ref().map(|list| list.search(&self.query));
        self.matches = found.unwrap_or_default().into();
        self.cursor = if self.query.trim().is_empty() {
            // Then every family is a match, in its own place.
            families.as_ref().and_then(|list| list.position(current))
        } else {
            (!self.matches.is_empty()).then_some(0)
        };
        self.follow(false);
    }

    /// The highlight moved: the list scrolls to it.
    fn follow(&mut self, to_rows: bool) {
        self.moves += 1;
        self.to_rows = to_rows;
        self.tried = false;
        self.seen.set(None);
    }

    /// The height of the rows: of the matches, up to the room, but at least of
    /// one row.
    fn rows_height(&self, t: &Theme) -> f32 {
        let row = t.sizes.list_row_touch;
        // Whole pixels, or rounding could show a scrollbar with nothing to
        // scroll.
        let room = (self.room - frame_height(t)).floor();
        (self.matches.len() as f32 * row).min(room).max(row)
    }

    /// Chooses the highlighted family, if the user can see it.
    fn enter(&mut self) -> Answer<String> {
        let in_view = match self.seen.get() {
            None | Some(Seen::Whole) => true,
            // No more of it fits.
            Some(Seen::Part) => self.tried,
            Some(Seen::Hidden) => false,
        };
        if in_view || self.cursor.is_none() {
            return self.choose(self.cursor);
        }
        self.moves += 1;
        self.to_rows = true;
        self.tried = true;
        Answer::STAY
    }

    fn move_to(&mut self, row: impl FnOnce(usize) -> usize) {
        if let Some(last) = self.matches.len().checked_sub(1) {
            self.cursor = Some(self.cursor.map_or(0, row).min(last));
            self.follow(true);
        }
    }

    fn choose(&self, row: Option<usize>) -> Answer<String> {
        let family = row.and_then(|row| self.matches.get(row));
        match (family, &self.given.families) {
            (Some(family), Some(families)) => Answer {
                say: Some(families.name(*family).to_owned()),
                close: true,
            },
            _ => Answer::STAY,
        }
    }
}

/// The stop of the clear button, after the search field.
const CLEAR: usize = 1;

impl Choice for Search {
    type Given = Given;
    type Act = Act;
    type Value = String;

    fn new(given: &Given) -> Self {
        Self {
            given: given.clone(),
            query: String::new(),
            matches: Rc::default(),
            cursor: None,
            moves: 0,
            to_rows: false,
            seen: Rc::default(),
            tried: false,
            room: f32::INFINITY,
        }
    }

    fn show(&mut self, given: &Given) {
        let other_list = self.given.families != given.families;
        self.given = given.clone();
        if other_list {
            self.find();
        }
    }

    fn open(&mut self) {
        self.query.clear();
        self.find();
    }

    fn act(&mut self, act: Act) -> Answer<String> {
        match act {
            Act::Type(query) => {
                self.query = query;
                self.find();
            }
            Act::Point(row) => {
                self.cursor = Some(row);
                self.tried = false;
                self.seen.set(None);
            }
            Act::Choose(row) => return self.choose(Some(row)),
        }
        Answer::STAY
    }

    fn key(&mut self, key: Named, repeat: bool, focus: Option<usize>) -> Option<Answer<String>> {
        match key {
            Named::ArrowUp => self.move_to(|row| row.saturating_sub(1)),
            Named::ArrowDown => self.move_to(|row| row + 1),
            Named::PageUp => self.move_to(|row| row.saturating_sub(PAGE)),
            Named::PageDown => self.move_to(|row| row + PAGE),
            // The clear button of the search field takes its own Enter.
            Named::Enter if focus == Some(CLEAR) => return None,
            // The Enter that opened the list may still be down.
            Named::Enter if !repeat => return Some(self.enter()),
            Named::Enter => {}
            Named::Escape => {
                return Some(Answer {
                    say: None,
                    close: true,
                })
            }
            _ => return None,
        }
        Some(Answer::STAY)
    }

    fn full_height(&self, t: &Theme) -> f32 {
        // Until the list is there, take the side with more room: most systems
        // have more fonts than fit anywhere.
        let Some(families) = &self.given.families else {
            return f32::INFINITY;
        };
        frame_height(t) + families.names().len().max(1) as f32 * t.sizes.list_row_touch
    }

    fn fit(&mut self, t: &Theme, room: f32) -> bool {
        let before = self.rows_height(t);
        self.room = room;
        self.rows_height(t) != before
    }

    fn content(&self, t: &Theme, cx: Chrome, _focus: Option<usize>) -> Element<'static, Act> {
        let field = search_field(
            t,
            cx,
            Icon::Search,
            "Search fonts",
            &self.query,
            Act::Type,
            Act::Type(String::new()),
            Id::unique(),
        );
        let families = self.given.families.as_ref();
        let count = families.map_or(0, |families| families.names().len());
        let message = match families {
            None => Some("Looking for fonts…"),
            Some(_) if count == 0 => Some("No fonts found"),
            Some(_) if self.matches.is_empty() => Some("No matching fonts"),
            Some(_) => None,
        };
        let rail = t.sizes.progress_girth;
        let scrolling = |page: Element<'static, Act>| {
            let bar = Scrollbar::new().width(rail).scroller_width(rail);
            scrollable(page)
                .direction(Direction::Vertical(bar.spacing(t.sizes.gap_tight)))
                .width(Fill)
                .style(style::scrollable::rest(t, cx))
        };
        let rows: Element<'static, Act> = match (message, families) {
            (Some(message), _) => container(empty_state_row(t, cx, message))
                .padding([0.0, PADDINGS.strip[1]])
                .into(),
            (None, Some(families)) => {
                let list = List::new(
                    t,
                    cx,
                    families.clone(),
                    self.matches.clone(),
                    self.cursor,
                    families.position(&self.given.current),
                    self.seen.clone(),
                );
                scrolling(Element::new(list)).into()
            }
            (None, None) => Space::new().into(),
        };
        let rows = container(rows).height(self.rows_height(t));
        // This scrolls only in a window too low for the field and one row.
        let page = scrolling(column![field, rows].spacing(t.sizes.gap_tight).into());
        let popover = container(page)
            .width(t.sizes.popover_width)
            .padding(t.sizes.popover_padding)
            .style(style::container::popover(t, cx));
        Element::new(Follow {
            popover: popover.into(),
            row: self.cursor.unwrap_or(0),
            row_height: t.sizes.list_row_touch,
            moves: self.moves,
            to_rows: self.to_rows,
            seen: self.seen.clone(),
        })
    }
}
