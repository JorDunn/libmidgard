//! The places of a file browser: Home, the XDG user directories and the GTK
//! bookmarks, as plain data. [`places_sidebar`](super::places_sidebar) draws
//! them.
//!
//! Lifted from `src/core/places.rs` of `MidgardDesktop/skidbladnir` at commit
//! `536d6cc` (`MIT OR Apache-2.0`). Later fixes there do not reach this copy
//! by themselves.

use std::ffi::OsString;
use std::io::Read as _;
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
use std::path::{Path, PathBuf};

use midgard_theme::open_without_waiting;
use midgard_theme::paths::Env;

/// What a [`Place`] is. It picks the icon in the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PlaceKind {
    /// The home directory.
    Home,
    /// `XDG_DESKTOP_DIR`.
    Desktop,
    /// `XDG_DOWNLOAD_DIR`.
    Downloads,
    /// `XDG_DOCUMENTS_DIR`.
    Documents,
    /// `XDG_MUSIC_DIR`.
    Music,
    /// `XDG_PICTURES_DIR`.
    Pictures,
    /// `XDG_VIDEOS_DIR`.
    Videos,
    /// A line of the GTK bookmarks file.
    Bookmark,
}

/// A directory that the user goes to often.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Place {
    /// The name of the place. Bytes of a name that are not UTF-8 are `U+FFFD`
    /// here; `path` keeps them. It can hold characters that set the direction
    /// of text: [`places_sidebar`](super::places_sidebar) draws those as
    /// `U+FFFD`, and an app that draws the label itself must see to them.
    pub label: String,
    /// The directory, which is always an absolute path.
    pub path: PathBuf,
    /// What the place is.
    pub kind: PlaceKind,
}

/// The most that is read of one of the files. A longer file is left out
/// whole, because a line cut in two could name another directory.
const FILE_LIMIT: u64 = 1 << 20;

/// The places, from the home directory and the contents of the two files:
/// Home, then the user directories of `user_dirs` (`user-dirs.dirs`), then the
/// bookmarks of `bookmarks` (`gtk-3.0/bookmarks`). Pass an empty slice for a
/// file that there is none of. If `home` is not an absolute path, Home and the
/// user directories in it are left out.
///
/// It reads no file and no environment variable. It does not check that a
/// directory exists, and it keeps two places of the same directory.
///
/// **User directories** come in this order, whatever the file's: Desktop,
/// Downloads, Documents, Music, Pictures, Videos. A value is a quoted absolute
/// path, or starts with `$HOME`. One that is the home directory is off, as
/// `xdg-user-dirs` has it. Templates and the public folder are not listed.
///
/// **Bookmarks** keep the order of the file. A line is a `file:` URI of this
/// machine, percent-encoded, then a space and a label if it has one. Without a
/// label, the place is named after the directory. Other lines are skipped.
///
/// The files may hold any bytes. A line that cannot be read is skipped.
pub fn places(home: &Path, user_dirs: &[u8], bookmarks: &[u8]) -> Vec<Place> {
    let mut list = Vec::new();
    if home.is_absolute() {
        list.push(Place {
            label: "Home".to_owned(),
            path: home.to_path_buf(),
            kind: PlaceKind::Home,
        });
    }
    list.extend(user_directories(home, user_dirs));
    list.extend(bookmarks.split(|&b| b == b'\n').filter_map(bookmark));
    list
}

/// [`places`] with the two files of this user, for an app: pass
/// [`Env::from_process`].
///
/// The files are `user-dirs.dirs` and `gtk-3.0/bookmarks` in
/// `$XDG_CONFIG_HOME`, or in `~/.config` when that is unset or empty. A file
/// that is missing, cannot be read, is a named pipe or is over 1 MiB counts as
/// empty. With no `HOME`, or one that is not an absolute path, the list is
/// empty.
///
/// It reads the files each time: call it at the start of the app and keep the
/// list, not in `view`.
///
/// ```no_run
/// use midgard::theme::paths::Env;
/// use midgard::widget;
///
/// let places = widget::read_places(&Env::from_process());
/// ```
pub fn read_places(env: &Env) -> Vec<Place> {
    let set = |v: &Option<OsString>| v.clone().filter(|v| !v.is_empty());
    let home = set(&env.home).map(PathBuf::from);
    let Some(home) = home.filter(|home| home.is_absolute()) else {
        return Vec::new();
    };
    let config = set(&env.xdg_config_home).map_or_else(|| home.join(".config"), PathBuf::from);
    places(
        &home,
        &read(&config.join("user-dirs.dirs")),
        &read(&config.join("gtk-3.0/bookmarks")),
    )
}

/// The bytes of the file at `path`, or none where [`read_places`] says so.
fn read(path: &Path) -> Vec<u8> {
    let mut bytes = Vec::new();
    let read = open_without_waiting(path)
        .and_then(|file| file.take(FILE_LIMIT + 1).read_to_end(&mut bytes));
    if read.is_err() || bytes.len() as u64 > FILE_LIMIT {
        return Vec::new();
    }
    bytes
}

/// The places of `user-dirs.dirs`, in the order of the list.
fn user_directories(home: &Path, text: &[u8]) -> impl Iterator<Item = Place> {
    let mut dirs = [
        ("XDG_DESKTOP_DIR", "Desktop", PlaceKind::Desktop, None),
        ("XDG_DOWNLOAD_DIR", "Downloads", PlaceKind::Downloads, None),
        ("XDG_DOCUMENTS_DIR", "Documents", PlaceKind::Documents, None),
        ("XDG_MUSIC_DIR", "Music", PlaceKind::Music, None),
        ("XDG_PICTURES_DIR", "Pictures", PlaceKind::Pictures, None),
        ("XDG_VIDEOS_DIR", "Videos", PlaceKind::Videos, None),
    ];
    // A comment has no key that is in the table.
    for line in text.split(|&b| b == b'\n') {
        let Some(equals) = line.iter().position(|&b| b == b'=') else {
            continue;
        };
        let key = line[..equals].trim_ascii();
        let Some(dir) = dirs.iter_mut().find(|dir| dir.0.as_bytes() == key) else {
            continue;
        };
        // As in a shell, a later line replaces an earlier one.
        if let Some(path) = user_directory(home, line[equals + 1..].trim_ascii()) {
            dir.3 = Some(path);
        }
    }
    let home = home.to_path_buf();
    dirs.into_iter().filter_map(move |(_, label, kind, path)| {
        let path = path.filter(|path| *path != home)?;
        let label = label.to_owned();
        Some(Place { label, path, kind })
    })
}

/// The directory of a quoted value, such as `"$HOME/Music"`.
fn user_directory(home: &Path, value: &[u8]) -> Option<PathBuf> {
    let quoted = value.strip_prefix(b"\"")?;
    let (start, quoted) = match quoted.strip_prefix(b"$HOME") {
        // Not `$HOMEWORK`, which is another variable.
        Some(rest) if home.is_absolute() && matches!(rest.first(), Some(b'/' | b'"')) => {
            (home.as_os_str().as_bytes(), rest)
        }
        _ => (&[][..], quoted),
    };
    let mut path = start.to_vec();
    let mut bytes = quoted.iter();
    loop {
        match *bytes.next()? {
            b'"' => break,
            b'\\' => path.push(*bytes.next()?),
            byte => path.push(byte),
        }
    }
    absolute(path)
}

/// The place of one line of the bookmarks file.
fn bookmark(line: &[u8]) -> Option<Place> {
    let line = line.trim_ascii();
    let (uri, label) = match line.iter().position(|&b| b == b' ') {
        Some(space) => (&line[..space], line[space + 1..].trim_ascii()),
        None => (line, &[][..]),
    };
    let rest = uri.strip_prefix(b"file://")?;
    // Another host's name leaves a path that does not start at the root.
    let rest = match rest.strip_prefix(b"localhost") {
        Some(path) if path.starts_with(b"/") => path,
        _ => rest,
    };
    let path = absolute(percent_decode(rest))?;
    let label = if label.is_empty() {
        let name = path.file_name().unwrap_or(path.as_os_str());
        name.to_string_lossy().into_owned()
    } else {
        String::from_utf8_lossy(label).into_owned()
    };
    Some(Place {
        label,
        path,
        kind: PlaceKind::Bookmark,
    })
}

/// `bytes` as a path, if it starts at the root and the system can open it.
fn absolute(bytes: Vec<u8>) -> Option<PathBuf> {
    let usable = bytes.starts_with(b"/") && !bytes.contains(&0);
    usable.then(|| OsString::from_vec(bytes).into())
}

/// `input` with each `%XX` as its byte. A `%` without two hex digits stays.
fn percent_decode(mut input: &[u8]) -> Vec<u8> {
    let hex = |b: u8| char::from(b).to_digit(16);
    let mut out = Vec::with_capacity(input.len());
    while let [first, rest @ ..] = input {
        if let [b'%', high, low, after @ ..] = input {
            if let (Some(high), Some(low)) = (hex(*high), hex(*low)) {
                // Two hex digits fit a byte.
                out.push((high * 16 + low) as u8);
                input = after;
                continue;
            }
        }
        out.push(*first);
        input = rest;
    }
    out
}

#[cfg(test)]
mod tests;
