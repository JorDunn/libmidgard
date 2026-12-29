//! The sidebar of a file browser: [`places_sidebar`].
//!
//! Lifted from `src/ui/sidebar.rs` of `MidgardDesktop/skidbladnir` at commit
//! `536d6cc` (`MIT OR Apache-2.0`). Later fixes there do not reach this copy
//! by themselves.

use std::borrow::Cow;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use iced::widget::Id;
use iced::Element;
use midgard_theme::{Chrome, Theme};

use super::places::{Place, PlaceKind};
use super::shown_name::shown;
use super::{sidebar_list, SidebarEntry};
use crate::icon::Icon;

/// A row of the app's own in a [`places_sidebar`], such as Trash or a drive.
/// Make one with [`PlacesRow::new`].
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct PlacesRow<'a, M> {
    /// The title. [`places_sidebar`] draws it as it draws the name of a place.
    pub title: Cow<'a, str>,
    /// The icon before the title.
    pub icon: Option<Icon>,
    /// Whether this row is where the user is.
    pub current: bool,
    /// What the row sends when it is chosen.
    pub on_press: M,
}

impl<'a, M> PlacesRow<'a, M> {
    /// A row without an icon that is not `current`. Set the other fields after
    /// it.
    pub fn new(title: impl Into<Cow<'a, str>>, on_press: M) -> Self {
        Self {
            title: title.into(),
            icon: None,
            current: false,
            on_press,
        }
    }
}

/// The [`sidebar_list`](super::sidebar_list) of a file browser: an entry for
/// each place, then the app's own `rows`.
///
/// A choice of a place sends `on_open` with its directory, and a choice of a
/// row sends its `on_press`. The marked entry is the first row that is
/// `current`, or else the first place whose directory is `current`. Paths are
/// compared as text, part by part: links are not followed.
///
/// **Labels and titles**, of places and of rows, can come from anywhere, such
/// as the bookmarks file or the label of a drive. None can turn its letters
/// round: a character that sets the direction of text shows as `U+FFFD`, and
/// names in scripts from right to left show as usual. A control character
/// shows as a space, and a text of more than 255 characters is cut. Only the
/// drawing changes: [`Place::label`] and the paths stay as they are.
///
/// Size, look, keys, the focus ring and scrolling are those of
/// [`sidebar_list`](super::sidebar_list): one stop for the Tab key, the arrows,
/// Home and End move, and Enter or Space chooses. Give each sidebar in a
/// window its own `id`.
///
/// ```no_run
/// use std::path::{Path, PathBuf};
///
/// use midgard::theme::paths::Env;
/// use midgard::widget::{self, PlacesRow};
/// use midgard::{Chrome, Icon, Theme};
///
/// #[derive(Clone)]
/// enum Message {
///     Open(PathBuf),
///     OpenTrash,
/// }
///
/// let t = Theme::default();
/// // An app reads the places once, and keeps them.
/// let places = widget::read_places(&Env::from_process());
/// let mut trash = PlacesRow::new("Trash", Message::OpenTrash);
/// trash.icon = Some(Icon::Trash2);
/// let _sidebar = widget::places_sidebar(
///     &t,
///     Chrome::Window,
///     "places",
///     &places,
///     [trash],
///     Path::new("/home/kari"),
///     Message::Open,
/// );
/// ```
pub fn places_sidebar<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    id: impl Into<Id>,
    places: &[Place],
    rows: impl IntoIterator<Item = PlacesRow<'a, M>>,
    current: &Path,
    on_open: impl Fn(PathBuf) -> M + 'a,
) -> Element<'a, M> {
    let mut entries: Vec<SidebarEntry<'a>> = places
        .iter()
        .map(|place| SidebarEntry {
            title: title(&place.label),
            icon: Some(icon(place.kind)),
        })
        .collect();
    let paths: Vec<PathBuf> = places.iter().map(|place| place.path.clone()).collect();
    let mut messages = Vec::new();
    let mut current_row = None;
    for row in rows {
        if row.current && current_row.is_none() {
            current_row = Some(entries.len());
        }
        entries.push(SidebarEntry {
            title: title(&row.title),
            icon: row.icon,
        });
        messages.push(row.on_press);
    }
    let selected = current_row.or_else(|| paths.iter().position(|path| path == current));
    sidebar_list(t, cx, id, entries, selected, move |index| {
        match paths.get(index) {
            Some(path) => on_open(path.clone()),
            // The list sends the index of an entry only.
            None => messages[index - paths.len()].clone(),
        }
    })
}

/// The title of an entry, as it is drawn.
fn title<'a>(name: &str) -> Cow<'a, str> {
    shown(OsStr::new(name)).into()
}

/// The icon of a place.
fn icon(kind: PlaceKind) -> Icon {
    match kind {
        PlaceKind::Home => Icon::House,
        PlaceKind::Desktop => Icon::Monitor,
        PlaceKind::Downloads => Icon::Download,
        PlaceKind::Documents => Icon::FileText,
        PlaceKind::Music => Icon::Music,
        PlaceKind::Pictures => Icon::Image,
        PlaceKind::Videos => Icon::Film,
        PlaceKind::Bookmark => Icon::Bookmark,
    }
}

#[cfg(test)]
mod tests;
