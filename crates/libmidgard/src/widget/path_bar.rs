//! The path bar of a file browser: [`path_bar`].
//!
//! Lifted from `src/ui/breadcrumbs.rs` of `MidgardDesktop/skidbladnir` at
//! commit `536d6cc` (`MIT OR Apache-2.0`). Later fixes there do not reach this
//! copy by themselves.

use std::path::{Path, PathBuf};

use iced::widget::{container, Id};
use iced::{Center, Element, Fill};
use midgard_theme::{Chrome, Theme};

use super::focus::ring_reach;
use super::shown_name::shown;
use super::{breadcrumb, text_field};

/// Where the user is, as a [`breadcrumb`] of directories, or as a field with
/// the path as text.
///
/// **The trail** (`edit` is `None`) has a crumb for the root and for each
/// directory of `path`. A press of a crumb sends `on_open` with that
/// directory. The last one is where the user is, and cannot be pressed. A
/// trail that does not fit scrolls sideways and keeps its end in view. `path`
/// is a local path, taken as it is: `..` is a crumb of its own. The crumbs are
/// for a pointer; with the keyboard, open the field.
///
/// **Names** are drawn as the directory views draw them. No name can turn its
/// letters round: a character that sets the direction of text shows as
/// `U+FFFD`, as bytes that are not UTF-8 do, and names in scripts from right
/// to left show as usual. A control character shows as a space, and a name of
/// more than 255 characters is cut. Only the drawing changes: the path that is
/// sent is the real one.
///
/// **The field** (`edit` is `Some`, with its text) is a
/// [`text_field`](super::text_field). `on_input` gets the new text after each
/// change, and Enter sends `on_submit`. The app keeps the text, and turns it
/// into a path. `id` is for `iced::widget::operation::focus`, and no two bars
/// of a window can have the same one.
///
/// The app decides when the field shows. For Ctrl+L, set the text, then return
/// `focus(id)`. iced's field takes Escape to drop the focus; leaving the field
/// is up to the app. A path that is not UTF-8 cannot be text: if the app fills
/// the field with `to_string_lossy`, take an unchanged text to mean the path it
/// came from.
///
/// The field draws the app's text as it is, so a character that sets the
/// direction of text still turns the letters round there: what the user reads
/// can differ from the path. An app that fills the field from a name it does
/// not trust can look for such characters and tell the user. If it replaces
/// them in the text, take an unchanged text to mean the path it came from, as
/// above.
///
/// The bar fills the width, and is as high with the field as with the trail, so
/// nothing moves when they change places. The scroll bar of a long trail is
/// under the names, inside that height.
///
/// ```no_run
/// use std::path::{Path, PathBuf};
///
/// use iced::widget::Id;
/// use midgard::{widget, Chrome, Theme};
///
/// #[derive(Clone)]
/// enum Message {
///     Open(PathBuf),
///     PathText(String),
///     PathSubmit,
/// }
///
/// let t = Theme::default();
/// let edit: Option<String> = None;
/// let _bar = widget::path_bar(
///     &t,
///     Chrome::Window,
///     Path::new("/home/kari/Music"),
///     edit.as_deref(),
///     Id::new("path"),
///     Message::Open,
///     Message::PathText,
///     Message::PathSubmit,
/// );
/// ```
#[allow(clippy::too_many_arguments)]
pub fn path_bar<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    path: &Path,
    edit: Option<&str>,
    id: Id,
    on_open: impl Fn(PathBuf) -> M,
    on_input: impl Fn(String) -> M + 'a,
    on_submit: M,
) -> Element<'a, M> {
    let side = ring_reach(t);
    // The height that `text_field` has with the room round it.
    let height = t.sizes.field_height.max(t.sizes.hit_target_bar) + 2.0 * side;
    let inside = match edit {
        Some(text) => text_field(t, cx, "Path", text, on_input, Some(on_submit), id),
        None => {
            let mut crumbs: Vec<_> = segments(path)
                .into_iter()
                .map(|(label, directory)| (label, Some(on_open(directory))))
                .collect();
            if let Some((_, current)) = crumbs.last_mut() {
                *current = None;
            }
            // In line with the edge of the field.
            container(breadcrumb(t, cx, crumbs, Fill))
                .padding([0.0, side])
                .into()
        }
    };
    container(inside)
        .width(Fill)
        .height(height)
        .align_y(Center)
        .into()
}

/// The crumbs of `path`, the root first: each with its label and directory.
fn segments(path: &Path) -> Vec<(String, PathBuf)> {
    let mut segments: Vec<_> = path
        .ancestors()
        .filter_map(|directory| {
            // The root for the root, and `..` for a parent reference.
            let name = directory.components().next_back()?.as_os_str();
            Some((shown(name), directory.to_path_buf()))
        })
        .collect();
    segments.reverse();
    segments
}

#[cfg(test)]
mod tests;
