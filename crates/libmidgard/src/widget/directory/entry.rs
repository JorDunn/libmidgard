//! One entry of a directory: [`DirectoryEntry`].
//!
//! Lifted from `src/core/fs/entry.rs` of `MidgardDesktop/skidbladnir` at
//! commit `536d6cc` (`MIT OR Apache-2.0`). Later fixes there do not reach this
//! copy by themselves.

use std::ffi::OsString;
use std::time::SystemTime;

/// What a [`DirectoryEntry`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum EntryKind {
    /// A regular file.
    File,
    /// A directory. It sorts before the rest, and shows no size.
    Directory,
    /// Something else, such as a socket or a device.
    Other,
}

/// An entry that the app gives to a [`Directory`](super::Directory).
///
/// ```
/// use midgard::widget::{DirectoryEntry, EntryKind};
///
/// let mut entry = DirectoryEntry::new("notes.txt", EntryKind::File);
/// entry.size = 2048;
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct DirectoryEntry {
    /// The name in its directory, in any bytes. No two entries of a directory
    /// have the same one. For how a view shows it, see
    /// [`directory_list`](crate::widget::directory_list).
    pub name: OsString,
    /// What it is. For a symbolic link this is up to the app: with the kind of
    /// what it points to, a link to a directory sorts and looks like one.
    pub kind: EntryKind,
    /// The size in bytes. It is not used for a directory.
    pub size: u64,
    /// When it was last changed, if that is known.
    pub modified: Option<SystemTime>,
    /// Whether it is a symbolic link. A link has a mark beside its name.
    pub is_symlink: bool,
}

impl DirectoryEntry {
    /// An entry of zero bytes with no time, that is not a link. Set the other
    /// fields after it.
    pub fn new(name: impl Into<OsString>, kind: EntryKind) -> Self {
        Self {
            name: name.into(),
            kind,
            size: 0,
            modified: None,
            is_symlink: false,
        }
    }
}
