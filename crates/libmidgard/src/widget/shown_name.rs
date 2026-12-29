//! How the widgets of a file browser draw a name that they did not write: the
//! directory views, [`path_bar`](super::path_bar) and
//! [`places_sidebar`](super::places_sidebar).

use std::ffi::OsStr;

use super::tab_bar::one_line;

/// The most characters of a name that are shaped. A name on Linux has 255
/// bytes at most, so this only cuts one that an app made up, or a label of the
/// bookmarks file. [`truncate`](crate::overflow::truncate) counts a character
/// without any width as nothing, and would keep them all.
const LONGEST_NAME: usize = 255;

/// The text for a name. Line breaks and control characters are spaces. Bytes
/// that are not UTF-8 are `U+FFFD`, and so are the controls that change the
/// direction of text: with `U+202E` in front, `gnp.exe` would read `exe.png`.
/// Letters of a script from right to left need none of them.
pub(super) fn shown(name: &OsStr) -> String {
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
