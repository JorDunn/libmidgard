//! A directory on the screen: [`directory_list`] and [`directory_grid`], two
//! looks of one widget, [`DirectoryView`].
//!
//! The view measures itself in `layout`, so it builds the rows there, and
//! only those near the screen. It keeps the focus and how far it is scrolled;
//! the rest is in the [`Directory`] of the app.
//!
//! Lifted from `src/ui/dirview/{list,grid,keys,pointer}.rs` of
//! `MidgardDesktop/skidbladnir` at commit `536d6cc` (`MIT OR Apache-2.0`).
//! Later fixes there do not reach this copy by themselves.

mod format;
mod geometry;
mod grid;
mod item;
mod items;
mod list;
#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::ffi::OsString;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::ops::Range;
use std::time::{Duration, Instant, SystemTime};

use iced::advanced::widget::operation::scrollable::AbsoluteOffset;
use iced::advanced::widget::operation::{Focusable, Scrollable};
use iced::advanced::widget::{tree, Operation, Tree};
use iced::advanced::{layout, mouse, renderer, Clipboard, Layout, Renderer as _, Shell, Widget};
use iced::keyboard::{self, key::Named, Key, Modifiers};
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{column, container, scrollable, space, Id};
use iced::{touch, Element, Event, Fill, Length, Rectangle, Size, Vector};
use midgard_theme::{Chrome, Theme};

use self::geometry::Geometry;
use self::item::Item;
use self::items::Items;
use super::directory::{Act, Motion};
use super::focus::pointer_for;
use super::{empty_state, Directory, DirectoryAction, DirectoryEntry, SortKey, ThumbnailImage};
use crate::style;

/// Two clicks on an entry within this time are a double-click, as in iced.
const DOUBLE_CLICK: Duration = Duration::from_millis(300);

/// The height of a view whose parent sets no limit, in rows. Without one, all
/// the entries would be on the screen.
const ROWS_WITHOUT_LIMIT: f32 = 10.0;

/// A directory as a list: a row for each entry with its name, size and date,
/// under heads that sort by their column.
///
/// The app keeps the [`Directory`], and gives each action of `on_action` to
/// [`Directory::perform`]. It says when the user opens or accepts something.
/// While the directory loads, is empty or has an error, the view shows
/// [`empty_state`](super::empty_state) with the words for it.
///
/// **Size.** The view fills its room. Give it a limited height: it scrolls by
/// itself, and builds only the rows near the screen, so a directory can have
/// 100,000 entries. A row is `sizes.list_row` tall whatever its name holds.
///
/// **Names.** A name that does not fit ends in `…`, and so does one of more than
/// 255 characters. Some names do not show as they are, and two of them can look
/// the same:
///
/// - a control character or a line break shows as a space;
/// - a character that sets the direction of text (`U+061C`, `U+200E`, `U+200F`,
///   `U+202A` to `U+202E` and `U+2066` to `U+2069`) shows as `U+FFFD`, `�`.
///   Otherwise `gnp.exe` with `U+202E` before it would read `exe.png`. Names in
///   scripts from right to left show as usual;
/// - bytes that are not UTF-8 show as `U+FFFD` too.
///
/// Other characters without a width, such as `U+200B`, stay and do not show.
/// This changes only what is drawn: [`Directory::selected`] has the real name.
///
/// **Dates** are in UTC unless the app gives [`dates`](DirectoryView::dates).
/// The app's own can also write a time before 1970, which without it shows as
/// nothing, as an unknown one does.
///
/// **Pointer.** A click selects an entry, and a double-click activates it. For
/// Ctrl and Shift see [`SelectionMode`](super::SelectionMode). A press on a head
/// sorts by it, and another turns the order round. Rows are for a pointer:
/// because of how iced buttons work, a finger drag that starts on one does not
/// scroll. A finger has the scrollbar.
///
/// **Keyboard.** The view is one stop in the focus order of iced, also while
/// it is empty, so the focus stays when the user opens a directory. A press in
/// the view gives it the focus, and one outside takes it away. The Tab key is
/// up to the app, as for [`sidebar_list`](super::sidebar_list), and so is an
/// `id` of its own for each view, for `iced::widget::operation::focus`. With the
/// focus:
///
/// - Up, Down, Page Up, Page Down, Home and End move the cursor and select
///   what is there. In a grid Up and Down go by a row of tiles, and Left and
///   Right by one tile. If the last row is short, Down from a tile with none
///   under it goes to the last tile. In the last row, Down stays where it is.
///   With Shift they select a range;
/// - Enter activates what is selected. With nothing selected it is left to the
///   app;
/// - letters go to the next name that starts with them.
///
/// All other keys are left to the app, and so are these with another modifier.
/// The heads take no focus: for a key that sorts, call
/// [`Directory::set_sort`].
///
/// **The focus ring** is on the entry with the cursor
/// ([`row_cursor_ring`](super::row_cursor_ring)), or round the inside of the
/// view while there is no cursor.
///
/// ```no_run
/// use std::collections::HashMap;
/// use std::ffi::OsString;
///
/// use midgard::widget::{self, Directory, DirectoryAction, SelectionMode, ThumbnailImage};
/// use midgard::{Chrome, Theme};
///
/// #[derive(Clone)]
/// enum Message {
///     Files(DirectoryAction),
/// }
///
/// let t = Theme::default();
/// let files = Directory::new(SelectionMode::Single);
/// let images: HashMap<OsString, ThumbnailImage> = HashMap::new();
/// let _list: iced::Element<'_, Message> =
///     widget::directory_list(&t, Chrome::Window, "files", &files, Message::Files)
///         .thumbnails(|entry| images.get(&entry.name))
///         .into();
/// ```
pub fn directory_list<'a, M>(
    t: &'a Theme,
    cx: Chrome,
    id: impl Into<Id>,
    directory: &'a Directory,
    on_action: impl Fn(DirectoryAction) -> M + 'a,
) -> DirectoryView<'a, M> {
    DirectoryView::new(Look::List, t, cx, id.into(), directory, Box::new(on_action))
}

/// A directory as a grid of tiles, with as many columns as the width holds. A
/// tile is `sizes.grid_tile` wide, with a picture and the name of an entry.
///
/// It is [`directory_list`] in another look, with the same keys and the same
/// [`Directory`]. When a view with the same `id` changes from one to the other
/// in its place, it keeps the focus and the entries in view.
pub fn directory_grid<'a, M>(
    t: &'a Theme,
    cx: Chrome,
    id: impl Into<Id>,
    directory: &'a Directory,
    on_action: impl Fn(DirectoryAction) -> M + 'a,
) -> DirectoryView<'a, M> {
    DirectoryView::new(Look::Grid, t, cx, id.into(), directory, Box::new(on_action))
}

/// The view that [`directory_list`] and [`directory_grid`] make. Turn it into
/// an [`Element`] when its options are set.
pub struct DirectoryView<'a, M> {
    look: Look,
    t: &'a Theme,
    cx: Chrome,
    id: Id,
    directory: &'a Directory,
    on_action: Box<dyn Fn(DirectoryAction) -> M + 'a>,
    thumbnails: Option<Box<Thumbnails<'a>>>,
    dates: Option<Box<dyn Fn(SystemTime) -> String + 'a>>,
    /// What shows, built in `layout`.
    content: Element<'a, Part>,
}

type Thumbnails<'a> = dyn Fn(&DirectoryEntry) -> Option<&'a ThumbnailImage> + 'a;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Look {
    List,
    Grid,
}

/// The part of the view that was pressed.
#[derive(Debug, Clone, Copy)]
enum Part {
    /// The entry at this place.
    Item(usize),
    /// The head of this column.
    Head(SortKey),
}

impl<'a, M> DirectoryView<'a, M> {
    fn new(
        look: Look,
        t: &'a Theme,
        cx: Chrome,
        id: Id,
        directory: &'a Directory,
        on_action: Box<dyn Fn(DirectoryAction) -> M + 'a>,
    ) -> Self {
        Self {
            look,
            t,
            cx,
            id,
            directory,
            on_action,
            thumbnails: None,
            dates: None,
            content: space().into(),
        }
    }

    /// Shows the image that `image` has for an entry in the place of its icon.
    ///
    /// The app keeps the images, and decodes them off the thread that draws,
    /// for a box of `sizes.grid_tile` ([`ThumbnailImage::pixels_for`]). With
    /// this option, [`Directory::in_view`] says which entries need one. `image`
    /// is called for each entry that is built, so it only looks one up.
    pub fn thumbnails(
        mut self,
        image: impl Fn(&DirectoryEntry) -> Option<&'a ThumbnailImage> + 'a,
    ) -> Self {
        self.thumbnails = Some(Box::new(image));
        self
    }

    /// Writes the dates of a list with `write`, such as in the time zone and
    /// the language of the user. Without it they are in UTC, as
    /// `2026-08-10 09:41`, because `libmidgard` does not know the time zone, and
    /// a time before 1970 shows as nothing.
    /// The column has room for about 22 characters.
    pub fn dates(mut self, write: impl Fn(SystemTime) -> String + 'a) -> Self {
        self.dates = Some(Box::new(write));
        self
    }

    fn date(&self, time: SystemTime) -> String {
        match &self.dates {
            Some(write) => write(time),
            None => format::date(time),
        }
    }

    /// The height of the heads over the rows.
    fn head_height(&self) -> f32 {
        match self.look {
            Look::List => self.t.sizes.list_row,
            Look::Grid => 0.0,
        }
    }

    /// The items in a part of this size, and the width that they have there:
    /// less than all of it if there is a scrollbar beside them.
    fn geometry(&self, body: Size) -> (Geometry, f32) {
        let sizes = &self.t.sizes;
        let of = |width| match self.look {
            Look::List => Geometry::list(width, sizes.list_row),
            Look::Grid => Geometry::grid(width, grid::tile_size(self.t), sizes.grid_tile_gap),
        };
        let whole = of(body.width);
        if whole.height(self.directory.len()) <= body.height {
            return (whole, body.width);
        }
        let width = (body.width - sizes.progress_girth - sizes.gap_tight).max(0.0);
        (of(width), width)
    }

    /// The heads, and the items of `built` in a part that scrolls.
    fn build(&self, on: &Screen, built: Range<usize>, focused: bool) -> Element<'a, Part> {
        let cursor = self.directory.cursor().filter(|_| focused);
        let first = built.start;
        let items = built.filter_map(|place| {
            let (entry, selected) = self.directory.at(place)?;
            let item = Item {
                place,
                entry,
                selected,
                focused: cursor == Some(place),
            };
            let element = match self.look {
                Look::List => list::entry(self, item, on.width),
                Look::Grid => grid::entry(self, item),
            };
            let mut key = DefaultHasher::new();
            entry.name.hash(&mut key);
            Some((key.finish(), element))
        });
        let items = Element::new(Items {
            geometry: on.geometry,
            size: Size::new(on.width, on.geometry.height(self.directory.len())),
            first,
            built: items.collect(),
        });
        let rail = self.t.sizes.progress_girth;
        let bar = Scrollbar::new().width(rail).scroller_width(rail);
        let body = scrollable(items)
            .direction(Direction::Vertical(bar))
            .width(Fill)
            .height(Fill)
            .style(style::scrollable::rest(self.t, self.cx));
        let head = match self.look {
            Look::List => list::head(self, on.width),
            Look::Grid => space().into(),
        };
        column![head, body].into()
    }

    /// The action for a key while the view has the focus, if it is one of the
    /// view's.
    fn answer(&self, state: &State, event: &keyboard::Event, now: Instant) -> Option<Act> {
        let keyboard::Event::KeyPressed {
            key,
            modifiers,
            text,
            ..
        } = event
        else {
            return None;
        };
        let shown = state.shown.as_ref()?;
        let extend = *modifiers == Modifiers::SHIFT;
        if !modifiers.is_empty() && !extend {
            return None;
        }
        let columns = shown.on.geometry.columns;
        let rows = |by| Some(Motion::Rows { by, columns });
        let page = (shown.on.view / shown.on.geometry.pitch()).max(1.0) as isize;
        let is_grid = self.look == Look::Grid;
        let motion = match key {
            Key::Named(Named::ArrowUp) => rows(-1),
            Key::Named(Named::ArrowDown) => rows(1),
            Key::Named(Named::PageUp) => rows(-page),
            Key::Named(Named::PageDown) => rows(page),
            Key::Named(Named::ArrowLeft) if is_grid => Some(Motion::Previous),
            Key::Named(Named::ArrowRight) if is_grid => Some(Motion::Next),
            Key::Named(Named::Home) => Some(Motion::First),
            Key::Named(Named::End) => Some(Motion::Last),
            // With nothing to activate, a dialog can use the key.
            Key::Named(Named::Enter) => {
                let selects = state.selects || self.directory.has_selection();
                let enter = !extend && selects;
                return enter.then_some(Act::Enter);
            }
            _ => None,
        };
        if let Some(motion) = motion {
            return Some(Act::Move { motion, extend });
        }
        let text = text.as_ref()?;
        let is_name = !text.is_empty() && !text.contains(char::is_control);
        // A space can be in a name, but does not start a search.
        let starts = !text.trim().is_empty() || self.directory.is_searching(now);
        (is_name && starts).then(|| Act::Type(text.to_string(), now))
    }
}

/// Whether this is Enter again because the user still holds it. It must not
/// go on in the directory that the first one opened, or in the app.
fn is_held_enter(event: &keyboard::Event) -> bool {
    matches!(
        event,
        keyboard::Event::KeyPressed {
            key: Key::Named(Named::Enter),
            repeat: true,
            ..
        }
    )
}

/// The room for the items and where they are in it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Screen {
    geometry: Geometry,
    /// The width for the items.
    width: f32,
    /// The height of the part that scrolls.
    view: f32,
}

/// What the last layout showed.
#[derive(Debug, Clone, PartialEq)]
struct Shown {
    on: Screen,
    /// The entries that were built.
    built: Range<usize>,
    /// Whether it had the focus.
    focused: bool,
    cursor: Option<usize>,
}

/// Where the user left the view. Each change of the columns rounds to a row, so
/// from one size to the next the first items would move away.
#[derive(Debug, Clone, Copy)]
struct Anchor {
    geometry: Geometry,
    offset: f32,
    /// The number of entries it is for.
    len: usize,
    /// The offset that the last layout made of it. At another one, the user has
    /// scrolled.
    now: f32,
}

/// What a view keeps for itself.
#[derive(Default)]
struct State {
    focused: bool,
    modifiers: Modifiers,
    /// How far it is scrolled.
    offset: f32,
    /// `None` while there is a notice.
    shown: Option<Shown>,
    /// The directory and the move of the cursor that it has scrolled for.
    followed: (u64, u64),
    /// The entry of the last click, for a double-click.
    clicked: Option<(OsString, Instant)>,
    /// Whether the app has an action to do that selects an entry, so that
    /// `directory` does not say yet what Enter is for.
    selects: bool,
    /// Where the scrolling comes from after a change of size.
    anchor: Option<Anchor>,
    /// What the app was told to be in view, and of which directory.
    told: Option<(u64, Range<usize>)>,
}

impl Focusable for State {
    fn is_focused(&self) -> bool {
        self.focused
    }

    fn focus(&mut self) {
        self.focused = true;
    }

    fn unfocus(&mut self) {
        self.focused = false;
    }
}

impl State {
    /// Whether all that is on the screen is built, with the focus as it is.
    fn is_up_to_date(&self, len: usize) -> bool {
        self.shown.as_ref().is_none_or(|shown| {
            let on = shown.on.geometry.on_screen(self.offset, shown.on.view, len);
            self.focused == shown.focused
                && (on.is_empty() || (shown.built.start <= on.start && on.end <= shown.built.end))
        })
    }

    /// Where to scroll to in a new layout, as its `now`.
    fn next_anchor(&self, directory: &Directory, on: &Screen) -> Anchor {
        let len = directory.len();
        let same_directory = self.followed.0 == directory.epoch();
        let old = self.shown.as_ref().filter(|_| same_directory);
        let at = |geometry, offset| Anchor {
            geometry,
            offset,
            len,
            now: offset,
        };
        let mut anchor = old.map_or(at(on.geometry, 0.0), |old| {
            let kept = self.anchor.filter(|a| a.now == self.offset && a.len == len);
            kept.unwrap_or(at(old.on.geometry, self.offset))
        });
        let mut offset = match old {
            Some(old) if old.on != *on => on.geometry.carry(&anchor.geometry, anchor.offset),
            _ => anchor.now,
        };
        let mut moved = false;
        if let Some(cursor) = directory.cursor() {
            let had_cursor_in_view = old.is_some_and(|old| {
                let Screen { geometry, view, .. } = old.on;
                let on_screen = geometry.on_screen(self.offset, view, usize::MAX);
                old.on != *on && old.cursor.is_some_and(|c| on_screen.contains(&c))
            });
            moved = self.followed != (directory.epoch(), directory.moves());
            if moved || had_cursor_in_view {
                offset = on.geometry.reveal(cursor, offset, on.view);
            }
        }
        let most = on.geometry.height(directory.len()) - on.view;
        // iced scrolls to whole pixels.
        let offset = offset.min(most).max(0.0).round();
        if moved {
            return at(on.geometry, offset);
        }
        anchor.now = offset;
        anchor
    }

    /// The action for a click. A second one on the same entry in time is a
    /// double-click, and a third one starts again.
    fn click(&mut self, name: OsString, now: Instant) -> Act {
        let (toggle, extend) = (self.modifiers.control(), self.modifiers.shift());
        let last = self.clicked.take();
        if toggle || extend {
            return Act::Click {
                name,
                toggle,
                extend,
            };
        }
        let is_second = last.is_some_and(|(last, at)| {
            last == name && now.saturating_duration_since(at) <= DOUBLE_CLICK
        });
        if is_second {
            return Act::DoubleClick(name);
        }
        self.clicked = Some((name.clone(), now));
        Act::Click {
            name,
            toggle,
            extend,
        }
    }
}

/// Reads how far the first scrollable inside is scrolled, after scrolling it
/// to `to`.
struct Scroll {
    to: Option<f32>,
    offset: Option<f32>,
}

impl Operation for Scroll {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        if self.offset.is_none() {
            operate(self);
        }
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        _bounds: Rectangle,
        _content_bounds: Rectangle,
        translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        if self.offset.is_some() {
            return;
        }
        self.offset = Some(translation.y);
        if let Some(y) = self.to.filter(|to| *to != translation.y) {
            state.scroll_to(AbsoluteOffset {
                x: None,
                y: Some(y),
            });
            self.offset = Some(y);
        }
    }
}

impl<'a, M> DirectoryView<'a, M> {
    /// Notes how far the content is scrolled, after scrolling it to `to`.
    fn scroll(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        to: Option<f32>,
    ) {
        let mut scroll = Scroll { to, offset: None };
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, &mut scroll);
        tree.state.downcast_mut::<State>().offset = scroll.offset.unwrap_or(0.0);
    }
}

impl<M> Widget<M, iced::Theme, iced::Renderer> for DirectoryView<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn diff(&self, tree: &mut Tree) {
        // A new view comes after the app has handled the messages of the last.
        tree.state.downcast_mut::<State>().selects = false;
        // `layout` does the content, when it is built.
    }

    fn size(&self) -> Size<Length> {
        Size::new(Fill, Fill)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let mut size = limits.max();
        if !size.width.is_finite() {
            size.width = self.t.sizes.window_sidebar;
        }
        if !size.height.is_finite() {
            size.height = ROWS_WITHOUT_LIMIT * self.t.sizes.list_row;
        }

        let state = tree.state.downcast_mut::<State>();
        let followed = (self.directory.epoch(), self.directory.moves());
        let mut offset = None;
        if let Some(notice) = self.directory.notice() {
            // The message of an app can be of any length.
            let notice = empty_state(self.t, self.cx, notice);
            self.content = container(notice).clip(true).into();
            state.shown = None;
        } else {
            let body = Size::new(size.width, (size.height - self.head_height()).max(0.0));
            let (geometry, width) = self.geometry(body);
            let on = Screen {
                geometry,
                width,
                view: body.height,
            };
            let anchor = state.next_anchor(self.directory, &on);
            let to = anchor.now;
            state.anchor = Some(anchor);
            let built = geometry.near_screen(to, on.view, self.directory.len());
            self.content = self.build(&on, built.clone(), state.focused);
            state.shown = Some(Shown {
                on,
                built,
                focused: state.focused,
                cursor: self.directory.cursor(),
            });
            offset = Some(to);
        }
        state.followed = followed;

        tree.diff_children(std::slice::from_ref(&self.content));
        let node = self.content.as_widget_mut().layout(
            &mut tree.children[0],
            renderer,
            &layout::Limits::new(Size::ZERO, size),
        );
        self.scroll(tree, Layout::new(&node), renderer, offset);
        layout::Node::with_children(size, vec![node])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        let state = tree.state.downcast_mut::<State>();
        operation.focusable(Some(&self.id), layout.bounds(), state);
        operation.traverse(&mut |operation| {
            self.content.as_widget_mut().operate(
                &mut tree.children[0],
                layout.child(0),
                renderer,
                operation,
            );
        });
        self.scroll(tree, layout.child(0), renderer, None);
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
        let mut pressed = Vec::new();
        let mut parts = Shell::new(&mut pressed);
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout.child(0),
            pointer_for(event, cursor),
            renderer,
            clipboard,
            &mut parts,
            viewport,
        );
        self.scroll(tree, layout.child(0), renderer, None);

        let now = Instant::now();
        let state = tree.state.downcast_mut::<State>();
        let publish = |act| (self.on_action)(DirectoryAction(act));
        {
            let state = RefCell::new(&mut *state);
            shell.merge(parts, |part| {
                publish(match part {
                    Part::Head(key) => Act::SortBy(key),
                    Part::Item(place) => {
                        let entry = self.directory.at(place);
                        let name = entry.map(|(entry, _)| entry.name.clone());
                        let mut state = state.borrow_mut();
                        state.selects = true;
                        // Only an entry can be pressed.
                        state.click(name.unwrap_or_default(), now)
                    }
                })
            });
        }

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. }) => {
                state.focused = cursor.is_over(layout.bounds());
            }
            Event::Keyboard(event) => {
                if let keyboard::Event::ModifiersChanged(modifiers)
                | keyboard::Event::KeyPressed { modifiers, .. } = event
                {
                    state.modifiers = *modifiers;
                }
                if state.focused && !shell.is_event_captured() {
                    if is_held_enter(event) {
                        shell.capture_event();
                    } else if let Some(act) = self.answer(state, event, now) {
                        state.selects = true;
                        shell.publish(publish(act));
                        shell.capture_event();
                    }
                }
            }
            _ => {}
        }

        if let Some(shown) = state.shown.as_ref().filter(|_| self.thumbnails.is_some()) {
            let (epoch, places) = (self.directory.epoch(), shown.built.clone());
            let in_view = Some((epoch, places.clone()));
            if state.told != in_view {
                state.told = in_view;
                shell.publish(publish(Act::InView { epoch, places }));
            }
        }
        if !state.is_up_to_date(self.directory.len()) {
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
        self.content.as_widget().mouse_interaction(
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
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout.child(0),
            cursor,
            viewport,
        );
        let focused = tree.state.downcast_ref::<State>().focused;
        if focused && self.directory.cursor().is_none() {
            // A layer of its own, or a row could cover the ring.
            renderer.with_layer(*viewport, |renderer| {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: layout.bounds(),
                        border: style::focus_border(self.t, self.cx, self.t.geometry.radius.row),
                        ..renderer::Quad::default()
                    },
                    iced::Color::TRANSPARENT,
                );
            });
        }
    }
}

impl<'a, M: 'a> From<DirectoryView<'a, M>> for Element<'a, M> {
    fn from(view: DirectoryView<'a, M>) -> Self {
        Element::new(view)
    }
}
