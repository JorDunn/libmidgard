//! What a row and a tile of a directory view share: the picture and the name.

use std::ffi::OsStr;
use std::path::Path;

use iced::widget::Row;
use iced::{Center, Element};
use midgard_theme::TypeRole;

use super::{DirectoryView, Part};
use crate::convert::{font, ColorExt};
use crate::icon::{icon, Icon};
use crate::overflow::{truncate, unit_budget};
use crate::widget::tab_bar::{one_line, Title};
use crate::widget::{thumbnail, DirectoryEntry, EntryKind, Thumbnail};

/// An entry that is built, and how it looks.
#[derive(Clone, Copy)]
pub(super) struct Item<'a> {
    pub(super) place: usize,
    pub(super) entry: &'a DirectoryEntry,
    pub(super) selected: bool,
    /// It has the keyboard cursor, and the view has the focus.
    pub(super) focused: bool,
}

impl Item<'_> {
    /// The color of its icons.
    fn tint<M>(self, view: &DirectoryView<'_, M>) -> iced::Color {
        let g = view.t.ground(view.cx);
        let tint = if self.selected {
            g.interaction.on_selection
        } else {
            g.text.primary
        };
        tint.into_iced()
    }
}

/// The thumbnail of an entry in a square with this `side`, or without one its
/// icon at the size `glyph`.
pub(super) fn picture<'a, M>(
    view: &DirectoryView<'a, M>,
    item: Item<'a>,
    side: f32,
    glyph: f32,
) -> Element<'a, Part> {
    let (t, cx) = (view.t, view.cx);
    match view.thumbnails.as_ref().and_then(|of| of(item.entry)) {
        Some(image) => {
            let image = Thumbnail::Ready(image.clone());
            thumbnail(t, cx, &image, [side, side], None)
        }
        None => icon(t, kind(item.entry), glyph, item.tint(view)).into(),
    }
}

/// The most characters of a name that are shaped. A name on Linux has 255
/// bytes at most, so this only cuts one that an app made up. [`truncate`]
/// counts a character without any width as nothing, and would keep them all.
const LONGEST_NAME: usize = 255;

/// The text for a name. Line breaks and control characters are spaces. Bytes
/// that are not UTF-8 are `U+FFFD`, and so are the controls that change the
/// direction of text: with `U+202E` in front, `gnp.exe` would read `exe.png`.
/// Letters of a script from right to left need none of them.
fn shown(name: &OsStr) -> String {
    let name = name.to_string_lossy();
    let mut rest = name.chars();
    let start: String = rest.by_ref().take(LONGEST_NAME).collect();
    let mut text = one_line(start.into()).replace(is_bidi_control, "\u{fffd}");
    if rest.next().is_some() {
        text.push('…');
    }
    text
}

/// Whether this is a character of Unicode's property `Bidi_Control`.
fn is_bidi_control(c: char) -> bool {
    matches!(
        c,
        '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
    )
}

/// The name of an entry on one line, cut to fit in `room`, with a mark after
/// it if it is a link.
///
/// The name can hold any bytes and be of any length, and the line is never
/// higher than that of a short one. `truncate` counts characters, so a name in
/// wide letters can still be too wide after it: [`Title`] measures that, and
/// cuts it again.
pub(super) fn name<'a, M>(
    view: &DirectoryView<'a, M>,
    item: Item<'a>,
    role: TypeRole,
    room: f32,
) -> Element<'a, Part> {
    let t = view.t;
    let size = t.typography.role(role).size;
    let mark = (item.entry.is_symlink).then(|| icon(t, Icon::Link, size, item.tint(view)));
    let gap = t.sizes.gap_tight;
    let room = room - if mark.is_some() { size + gap } else { 0.0 };
    let name = shown(&item.entry.name);
    let name = Title {
        content: truncate(&name, unit_budget(room, size)).into(),
        font: font(t, role),
        size,
        min_width: 0.0,
        max_width: room.max(0.0),
    };
    Row::new()
        .push(Element::new(name))
        .push(mark)
        .spacing(gap)
        .align_y(Center)
        .into()
}

/// The icon of an entry, from its kind and its extension.
fn kind(entry: &DirectoryEntry) -> Icon {
    match entry.kind {
        EntryKind::Directory => return Icon::Folder,
        EntryKind::Other => return Icon::FileQuestion,
        EntryKind::File => {}
    }
    let extension = Path::new(&entry.name).extension().unwrap_or_default();
    match extension.to_string_lossy().to_ascii_lowercase().as_str() {
        "avif" | "bmp" | "gif" | "heic" | "ico" | "jpeg" | "jpg" | "jxl" | "png" | "svg"
        | "tif" | "tiff" | "webp" | "xcf" => Icon::FileImage,
        "aac" | "flac" | "m4a" | "mid" | "mp3" | "oga" | "ogg" | "opus" | "wav" | "wma" => {
            Icon::FileAudio
        }
        "avi" | "m4v" | "mkv" | "mov" | "mp4" | "mpeg" | "mpg" | "ogv" | "webm" | "wmv" => {
            Icon::FileVideo
        }
        "7z" | "bz2" | "deb" | "gz" | "iso" | "rar" | "rpm" | "tar" | "tgz" | "xz" | "zip"
        | "zst" => Icon::FileArchive,
        "c" | "cpp" | "css" | "go" | "h" | "hpp" | "html" | "java" | "js" | "json" | "lua"
        | "php" | "py" | "rb" | "rs" | "sh" | "sql" | "ts" | "xml" => Icon::FileCode,
        "conf" | "desktop" | "ini" | "service" | "toml" | "yaml" | "yml" => Icon::FileCog,
        "csv" | "doc" | "docx" | "epub" | "log" | "md" | "odp" | "ods" | "odt" | "pdf" | "ppt"
        | "pptx" | "rtf" | "tex" | "txt" | "xls" | "xlsx" => Icon::FileText,
        _ => Icon::File,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_comes_from_the_kind_and_then_the_extension() {
        for (name, of, expected) in [
            ("photo.JPG", EntryKind::File, Icon::FileImage),
            ("photo.jpg", EntryKind::Directory, Icon::Folder),
            ("photo.jpg", EntryKind::Other, Icon::FileQuestion),
            ("backup.tar.gz", EntryKind::File, Icon::FileArchive),
            ("README", EntryKind::File, Icon::File),
            (".png", EntryKind::File, Icon::File),
        ] {
            assert_eq!(kind(&DirectoryEntry::new(name, of)), expected, "{name}");
        }
    }
}
