//! The state of a view of a directory: [`Directory`].
//! [`directory_list`](super::directory_list) and
//! [`directory_grid`](super::directory_grid) draw it.
//!
//! Lifted from `src/ui/dirview/{listing,selection,cursor,pointer,keys}.rs` of
//! `MidgardDesktop/skidbladnir` at commit `536d6cc` (`MIT OR Apache-2.0`).
//! Later fixes there do not reach this copy by themselves.

mod entry;
mod sort;
#[cfg(test)]
mod tests;
mod type_ahead;

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::ops::Range;
use std::os::unix::ffi::OsStrExt as _;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

pub use entry::{DirectoryEntry, EntryKind};
pub use sort::{Sort, SortKey};
use type_ahead::TypeAhead;

/// How many entries of a [`Directory`] can be selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SelectionMode {
    /// One at most.
    Single,
    /// Any number. Ctrl and a click adds an entry or takes it out, and Shift
    /// with a click or a key that moves the cursor selects a range. A click
    /// with both does what it does with Ctrl alone.
    Multiple,
}

/// Something that the user did in a view of a directory. The app gives it to
/// [`Directory::perform`] and has no need to look inside.
#[derive(Debug, Clone, PartialEq)]
pub struct DirectoryAction(pub(super) Act);

/// What [`Directory::perform`] leaves to the app.
///
/// It is not [`Copy`], so that a later event can hold a name.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DirectoryEvent {
    /// A double-click on an entry, or Enter: open or accept what is
    /// [selected](Directory::selected), which is one entry or more.
    Activated,
}

/// The inside of a [`DirectoryAction`]. Entries go by name, because the
/// directory can change before the app handles the message.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Act {
    Click {
        name: OsString,
        toggle: bool,
        extend: bool,
    },
    DoubleClick(OsString),
    Enter,
    Move {
        motion: Motion,
        extend: bool,
    },
    Type(String, Instant),
    /// A press on the head of a column.
    SortBy(SortKey),
    /// The view now shows these entries, by their place.
    InView {
        epoch: u64,
        places: Range<usize>,
    },
}

/// A move of the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Motion {
    First,
    Last,
    Next,
    Previous,
    /// Down by a number of rows, or up if it is negative.
    Rows {
        by: isize,
        columns: usize,
    },
}

/// Decides whether an entry shows.
type Filter = Arc<dyn Fn(&DirectoryEntry) -> bool + Send + Sync>;

/// A directory as [`directory_list`](super::directory_list) and
/// [`directory_grid`](super::directory_grid) show it: its entries, their
/// order, the selection and the cursor. The app keeps one for each view.
///
/// **The app lists the directory**, on a thread of its own, and nothing here
/// reads or watches a file. A new `Directory` is loading. When the entries are
/// there, call [`set_entries`](Self::set_entries), or
/// [`set_error`](Self::set_error) if they cannot be read. For another
/// directory, call [`start_loading`](Self::start_loading) first. To refresh
/// this one, call `set_entries` alone.
///
/// **The user's part** comes as a [`DirectoryAction`] in the message of the
/// view. Give each one to [`perform`](Self::perform). The answer says when the
/// user wants to open or accept what is selected. The view itself opens
/// nothing.
///
/// **The selection** goes by name. It stays through another order and a
/// refresh. An entry that is gone, or that no longer shows, is not selected any
/// more, so an app never accepts a file that the user cannot see. If the cursor
/// was on it, the cursor goes to the entry that took its place, and does not
/// select that.
///
/// Dot files are hidden until [`set_show_hidden`](Self::set_show_hidden).
///
/// ```
/// use midgard::widget::{
///     Directory, DirectoryAction, DirectoryEntry, DirectoryEvent, EntryKind, SelectionMode,
/// };
///
/// enum Message {
///     Listed(Result<Vec<DirectoryEntry>, String>),
///     Files(DirectoryAction),
/// }
///
/// fn update(files: &mut Directory, message: Message) {
///     match message {
///         Message::Listed(Ok(entries)) => files.set_entries(entries),
///         Message::Listed(Err(error)) => files.set_error(error),
///         Message::Files(action) => {
///             if files.perform(action) == Some(DirectoryEvent::Activated) {
///                 for entry in files.selected() {
///                     // Open the directory, or accept the file.
///                     # let _ = entry;
///                 }
///             }
///         }
///     }
/// }
///
/// let mut files = Directory::new(SelectionMode::Single);
/// let entries = vec![DirectoryEntry::new("Music", EntryKind::Directory)];
/// update(&mut files, Message::Listed(Ok(entries)));
/// assert_eq!(files.entries().len(), 1);
/// ```
#[derive(Clone)]
pub struct Directory {
    mode: SelectionMode,
    content: Content,
    /// All the entries, as the app gave them.
    entries: Vec<DirectoryEntry>,
    /// Whether each of `entries` is selected. Only a shown one is.
    selected: Vec<bool>,
    /// The entries that show, in their order, as indices of `entries`. A
    /// "place" is an index of this.
    shown: Vec<usize>,
    sort: Sort,
    show_hidden: bool,
    filter: Option<Filter>,
    /// The place of the keyboard cursor.
    cursor: Option<usize>,
    /// The place where a range starts.
    anchor: Option<usize>,
    typed: TypeAhead,
    /// Another number for each directory. A view then starts at the top.
    epoch: u64,
    /// Another number when a view has to scroll to the cursor.
    moves: u64,
    /// The places that a view shows.
    in_view: Range<usize>,
}

/// What a [`Directory`] has to show.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Content {
    Loading,
    Error(String),
    Entries,
}

impl fmt::Debug for Directory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Directory")
            .field("mode", &self.mode)
            .field("content", &self.content)
            .field("entries", &self.entries.len())
            .field("shown", &self.shown.len())
            .field("sort", &self.sort)
            .field("cursor", &self.cursor)
            .finish_non_exhaustive()
    }
}

impl Directory {
    /// A directory that is loading, by name, with no filter.
    pub fn new(mode: SelectionMode) -> Self {
        Self {
            mode,
            content: Content::Loading,
            entries: Vec::new(),
            selected: Vec::new(),
            shown: Vec::new(),
            sort: Sort::default(),
            show_hidden: false,
            filter: None,
            cursor: None,
            anchor: None,
            typed: TypeAhead::default(),
            epoch: next_epoch(),
            moves: 0,
            in_view: 0..0,
        }
    }

    /// Goes to another directory: drops the entries and the selection, and
    /// shows that it is loading. The order, the filter and whether dot files
    /// show stay.
    pub fn start_loading(&mut self) {
        self.clear(Content::Loading);
    }

    /// Shows these entries, in any order. For the directory that already
    /// shows this is a refresh, which keeps the selection, the cursor and how
    /// far the view is scrolled.
    ///
    /// It sorts them all: for a directory of 100,000 entries that takes
    /// longer than a frame.
    pub fn set_entries(&mut self, entries: impl IntoIterator<Item = DirectoryEntry>) {
        let marks = self.marks();
        let selected: HashSet<OsString> = self.selected().map(|e| e.name.clone()).collect();
        self.content = Content::Entries;
        self.entries = entries.into_iter().collect();
        self.selected = (self.entries.iter())
            .map(|entry| selected.contains(&entry.name))
            .collect();
        self.arrange(marks);
    }

    /// Shows this message in the place of the entries, and drops them and the
    /// selection.
    pub fn set_error(&mut self, message: impl Into<String>) {
        self.clear(Content::Error(message.into()));
    }

    /// The entries that show, in their order.
    pub fn entries(&self) -> impl ExactSizeIterator<Item = &DirectoryEntry> + '_ {
        self.shown.iter().map(|&index| &self.entries[index])
    }

    /// The selected entries, in their order. All of them show.
    pub fn selected(&self) -> impl Iterator<Item = &DirectoryEntry> + '_ {
        let selected = self.shown.iter().filter(|&&index| self.selected[index]);
        selected.map(|&index| &self.entries[index])
    }

    /// Selects this entry only, moves the cursor to it and scrolls to it.
    /// Without such an entry, or if it does not show, this does nothing and
    /// returns `false`.
    pub fn select(&mut self, name: impl AsRef<OsStr>) -> bool {
        let place = self.place_of(name.as_ref());
        if let Some(place) = place {
            self.select_only(place);
            self.moves += 1;
        }
        place.is_some()
    }

    /// The order.
    pub fn sort(&self) -> Sort {
        self.sort
    }

    /// Changes the order. A press on the head of a column does this too.
    pub fn set_sort(&mut self, sort: Sort) {
        self.change(|directory| directory.sort = sort);
    }

    /// Whether dot files show.
    pub fn show_hidden(&self) -> bool {
        self.show_hidden
    }

    /// Shows or hides the entries whose name starts with a dot.
    pub fn set_show_hidden(&mut self, show: bool) {
        self.change(|directory| directory.show_hidden = show);
    }

    /// Shows only the entries for which `filter` is true, until
    /// [`clear_filter`](Self::clear_filter). It gets the directories too: keep
    /// them, or the user cannot open them. Dot files stay hidden whatever it
    /// says.
    ///
    /// It runs when the entries, the order or the filter change, for each
    /// entry. If its answer can change by itself, set it again.
    ///
    /// ```
    /// use midgard::widget::{Directory, EntryKind, SelectionMode};
    ///
    /// let mut files = Directory::new(SelectionMode::Single);
    /// files.set_filter(|entry| {
    ///     let is_png = entry.name.to_string_lossy().ends_with(".png");
    ///     entry.kind == EntryKind::Directory || is_png
    /// });
    /// ```
    pub fn set_filter(&mut self, filter: impl Fn(&DirectoryEntry) -> bool + Send + Sync + 'static) {
        self.change(|directory| directory.filter = Some(Arc::new(filter)));
    }

    /// Takes the filter away.
    pub fn clear_filter(&mut self) {
        self.change(|directory| directory.filter = None);
    }

    /// The entries on the screen or near it, for an app that loads
    /// thumbnails: look here after each [`perform`](Self::perform) and
    /// [`set_entries`](Self::set_entries), and load those that are missing.
    ///
    /// It is empty unless the view has
    /// [`thumbnails`](super::DirectoryView::thumbnails), and until its first
    /// frame. With two views of one directory, it is of the one that moved
    /// last.
    pub fn in_view(&self) -> impl Iterator<Item = &DirectoryEntry> + '_ {
        let Range { start, end } = self.in_view;
        self.entries().skip(start).take(end.saturating_sub(start))
    }

    /// Does what the user asked for, and returns what is left for the app.
    #[must_use = "the app opens or accepts what is activated"]
    pub fn perform(&mut self, action: DirectoryAction) -> Option<DirectoryEvent> {
        // Anything but a letter ends the search.
        let mut typed = std::mem::take(&mut self.typed);
        match action.0 {
            Act::Click {
                name,
                toggle,
                extend,
            } => {
                let place = self.place_of(&name)?;
                let many = self.mode == SelectionMode::Multiple;
                if many && toggle {
                    let index = self.shown[place];
                    self.selected[index] = !self.selected[index];
                    self.cursor = Some(place);
                    self.anchor = Some(place);
                } else {
                    self.go_to(place, extend);
                }
            }
            Act::DoubleClick(name) => {
                let place = self.place_of(&name)?;
                self.select_only(place);
                return Some(DirectoryEvent::Activated);
            }
            Act::Enter => {
                return self.has_selection().then_some(DirectoryEvent::Activated);
            }
            Act::Move { motion, extend } => {
                let place = self.after(motion)?;
                self.go_to(place, extend);
                self.moves += 1;
            }
            Act::SortBy(key) => {
                let descending = self.sort.key == key && !self.sort.descending;
                self.set_sort(Sort { key, descending });
            }
            Act::Type(text, at) => {
                let names: Vec<_> = self.entries().map(|entry| entry.name.as_os_str()).collect();
                let found = typed.feed(&text, at, &names, self.cursor);
                self.typed = typed;
                self.select_only(found?);
                self.moves += 1;
            }
            Act::InView { epoch, places } => {
                // Not something that the user did.
                self.typed = typed;
                if epoch == self.epoch {
                    self.in_view = places;
                }
            }
        }
        None
    }

    /// The words for a directory with nothing to show.
    pub(super) fn notice(&self) -> Option<&str> {
        match &self.content {
            Content::Loading => Some("Loading…"),
            Content::Error(message) => Some(message),
            Content::Entries if self.entries.is_empty() => Some("This folder is empty"),
            Content::Entries if self.shown.is_empty() => Some("No items to show"),
            Content::Entries => None,
        }
    }

    /// The entry at a place, and whether it is selected.
    pub(super) fn at(&self, place: usize) -> Option<(&DirectoryEntry, bool)> {
        let index = *self.shown.get(place)?;
        Some((&self.entries[index], self.selected[index]))
    }

    pub(super) fn len(&self) -> usize {
        self.shown.len()
    }

    pub(super) fn cursor(&self) -> Option<usize> {
        self.cursor
    }

    pub(super) fn epoch(&self) -> u64 {
        self.epoch
    }

    pub(super) fn moves(&self) -> u64 {
        self.moves
    }

    pub(super) fn has_selection(&self) -> bool {
        self.selected.contains(&true)
    }

    /// Whether a key at `now` goes on with a search by name.
    pub(super) fn is_searching(&self, now: Instant) -> bool {
        self.typed.is_running(now)
    }

    fn clear(&mut self, content: Content) {
        self.content = content;
        self.entries.clear();
        self.selected.clear();
        self.shown.clear();
        self.cursor = None;
        self.anchor = None;
        self.typed = TypeAhead::default();
        self.epoch = next_epoch();
        self.in_view = 0..0;
    }

    /// Changes what shows or its order, and keeps the cursor on its entry.
    fn change(&mut self, change: impl FnOnce(&mut Self)) {
        let marks = self.marks();
        change(self);
        self.arrange(marks);
    }

    /// The names at the cursor and at the start of a range.
    fn marks(&self) -> [Option<OsString>; 2] {
        [self.cursor, self.anchor].map(|place| {
            let (entry, _) = self.at(place?)?;
            Some(entry.name.clone())
        })
    }

    /// Works out what shows, and puts the marks back.
    fn arrange(&mut self, [cursor, anchor]: [Option<OsString>; 2]) {
        let shows = |entry: &DirectoryEntry| {
            (self.show_hidden || !entry.name.as_bytes().starts_with(b"."))
                && self.filter.as_ref().is_none_or(|filter| filter(entry))
        };
        let (mut shown, mut selected) = (Vec::new(), vec![false; self.entries.len()]);
        for (index, entry) in self.entries.iter().enumerate() {
            if shows(entry) {
                shown.push(index);
                selected[index] = self.selected[index];
            }
        }
        shown.sort_by(|&a, &b| self.sort.compare(&self.entries[a], &self.entries[b]));
        self.shown = shown;
        self.selected = selected;
        let old = self.cursor;
        // Without its entry, the cursor stays as near as it can.
        let near = || Some(old?.min(self.len().checked_sub(1)?));
        self.cursor = (cursor.and_then(|name| self.place_of(&name))).or_else(near);
        self.anchor = anchor.and_then(|name| self.place_of(&name));
    }

    fn place_of(&self, name: &OsStr) -> Option<usize> {
        self.entries().position(|entry| entry.name == name)
    }

    fn select_only(&mut self, place: usize) {
        self.selected.fill(false);
        self.selected[self.shown[place]] = true;
        self.cursor = Some(place);
        self.anchor = Some(place);
    }

    /// Moves the cursor and selects what is there, or with `extend` all from
    /// the start of the range.
    fn go_to(&mut self, place: usize, extend: bool) {
        if !extend || self.mode == SelectionMode::Single {
            self.select_only(place);
            return;
        }
        let anchor = self.anchor.or(self.cursor).unwrap_or(place);
        self.selected.fill(false);
        for &index in &self.shown[anchor.min(place)..=anchor.max(place)] {
            self.selected[index] = true;
        }
        self.cursor = Some(place);
        self.anchor = Some(anchor);
    }

    /// The place where a move ends. Without a cursor, a step goes to the
    /// first entry.
    fn after(&self, motion: Motion) -> Option<usize> {
        let last = self.len().checked_sub(1)?;
        let step = |to: &dyn Fn(usize) -> usize| self.cursor.map_or(0, to);
        Some(match motion {
            Motion::First => 0,
            Motion::Last => last,
            Motion::Previous => step(&|from| from.saturating_sub(1)),
            Motion::Next => step(&|from| (from + 1).min(last)),
            Motion::Rows { by, columns } => step(&|from| {
                let columns = columns.max(1);
                let row = (from / columns).saturating_add_signed(by);
                let row = row.min(last / columns);
                // The last row can be short.
                (row * columns + from % columns).min(last)
            }),
        })
    }
}

fn next_epoch() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}
