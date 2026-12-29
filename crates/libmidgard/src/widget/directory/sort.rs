//! The order of a directory: [`Sort`].
//!
//! Lifted from `src/core/fs/sort.rs`, and `SortKey` from `src/config.rs`, of
//! `MidgardDesktop/skidbladnir` at commit `536d6cc` (`MIT OR Apache-2.0`).
//! Later fixes there do not reach this copy by themselves.

use std::cmp::Ordering;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use super::{DirectoryEntry, EntryKind};

/// What a directory is sorted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum SortKey {
    /// The name, byte by byte, with a run of digits as a number: `img2` comes
    /// before `img10`, and `Z` before `a`.
    #[default]
    Name,
    /// The size in bytes.
    Size,
    /// The time of the last change. An entry without one counts as the oldest.
    Modified,
    /// The extension, in upper or lower case alike.
    Type,
}

/// The order of a directory. The default is by name, `a` first.
///
/// Directories come first in every order. Entries that are equal by the key
/// are in the order of their names, whatever the direction.
///
/// ```
/// use midgard::widget::{Sort, SortKey};
///
/// let mut latest_first = Sort::new(SortKey::Modified);
/// latest_first.descending = true;
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct Sort {
    /// What to sort by.
    pub key: SortKey,
    /// The largest, latest or last first.
    pub descending: bool,
}

impl Sort {
    /// The order by `key`, the smallest, oldest or first in front. Set the
    /// other fields after it.
    pub fn new(key: SortKey) -> Self {
        Self {
            key,
            descending: false,
        }
    }

    pub(super) fn compare(self, a: &DirectoryEntry, b: &DirectoryEntry) -> Ordering {
        let after_directories = |entry: &DirectoryEntry| entry.kind != EntryKind::Directory;
        let by_name = || natural(a.name.as_bytes(), b.name.as_bytes());
        // A directory has no size and no extension to show.
        let both_directories = !after_directories(a) && !after_directories(b);
        let by_key = match self.key {
            SortKey::Name => by_name(),
            SortKey::Modified => a.modified.cmp(&b.modified),
            SortKey::Size | SortKey::Type if both_directories => Ordering::Equal,
            SortKey::Size => a.size.cmp(&b.size),
            SortKey::Type => extension(a).cmp(extension(b)),
        };
        let by_key = if self.descending {
            by_key.reverse()
        } else {
            by_key
        };
        after_directories(a)
            .cmp(&after_directories(b))
            .then(by_key)
            .then_with(by_name)
    }
}

/// Compares byte by byte, but runs of ASCII digits by their value. Of two runs
/// with one value, the one with fewer zeros in front comes first.
fn natural(mut a: &[u8], mut b: &[u8]) -> Ordering {
    loop {
        let (Some((&first_a, rest_a)), Some((&first_b, rest_b))) =
            (a.split_first(), b.split_first())
        else {
            return a.len().cmp(&b.len());
        };
        if first_a.is_ascii_digit() && first_b.is_ascii_digit() {
            let (run_a, after_a) = digits(a);
            let (run_b, after_b) = digits(b);
            let (value_a, value_b) = (value(run_a), value(run_b));
            // Without zeros in front, the longer run is the larger number.
            let order = (value_a.len().cmp(&value_b.len()))
                .then_with(|| value_a.cmp(value_b))
                .then_with(|| run_a.len().cmp(&run_b.len()));
            if order != Ordering::Equal {
                return order;
            }
            (a, b) = (after_a, after_b);
        } else if first_a == first_b {
            (a, b) = (rest_a, rest_b);
        } else {
            return first_a.cmp(&first_b);
        }
    }
}

/// The run of digits at the start, and the rest.
fn digits(bytes: &[u8]) -> (&[u8], &[u8]) {
    bytes.split_at(bytes.iter().take_while(|b| b.is_ascii_digit()).count())
}

/// The run without its zeros in front.
fn value(run: &[u8]) -> &[u8] {
    let zeros = run.iter().take_while(|b| **b == b'0').count();
    &run[zeros..]
}

/// The bytes of the extension in lower case, or none.
fn extension(entry: &DirectoryEntry) -> impl Iterator<Item = u8> + '_ {
    let extension = Path::new(&entry.name).extension();
    let bytes = extension.map_or(&[][..], |extension| extension.as_bytes());
    bytes.iter().map(u8::to_ascii_lowercase)
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::time::{Duration, UNIX_EPOCH};

    use super::*;

    fn file(name: &str, size: u64, modified: u64) -> DirectoryEntry {
        let mut entry = DirectoryEntry::new(name, EntryKind::File);
        entry.size = size;
        entry.modified = Some(UNIX_EPOCH + Duration::from_secs(modified));
        entry
    }

    /// The names of a fixed directory in this order.
    fn sorted(key: SortKey, descending: bool) -> Vec<String> {
        let mut unknown = file("c.txt", 20, 0);
        unknown.modified = None;
        let mut large = DirectoryEntry::new("sub.zip", EntryKind::Directory);
        large.size = 9000;
        let mut entries = [
            file("b10.PNG", 30, 300),
            file("b2.txt", 10, 200),
            unknown,
            file("a.png", 10, 100),
            large,
            DirectoryEntry::new("dir", EntryKind::Directory),
        ];
        entries.sort_by(|a, b| Sort { key, descending }.compare(a, b));
        let name = |entry: &DirectoryEntry| entry.name.to_string_lossy().into_owned();
        entries.iter().map(name).collect()
    }

    #[test]
    fn each_key_sorts_in_both_directions_with_directories_first() {
        for (key, up, down) in [
            (
                SortKey::Name,
                ["dir", "sub.zip", "a.png", "b2.txt", "b10.PNG", "c.txt"],
                ["sub.zip", "dir", "c.txt", "b10.PNG", "b2.txt", "a.png"],
            ),
            (
                SortKey::Size,
                ["dir", "sub.zip", "a.png", "b2.txt", "c.txt", "b10.PNG"],
                ["dir", "sub.zip", "b10.PNG", "c.txt", "a.png", "b2.txt"],
            ),
            (
                SortKey::Modified,
                ["dir", "sub.zip", "c.txt", "a.png", "b2.txt", "b10.PNG"],
                ["dir", "sub.zip", "b10.PNG", "b2.txt", "a.png", "c.txt"],
            ),
            (
                SortKey::Type,
                ["dir", "sub.zip", "a.png", "b10.PNG", "b2.txt", "c.txt"],
                ["dir", "sub.zip", "b2.txt", "c.txt", "a.png", "b10.PNG"],
            ),
        ] {
            assert_eq!(sorted(key, false), up, "{key:?}, ascending");
            assert_eq!(sorted(key, true), down, "{key:?}, descending");
        }
    }

    #[test]
    fn runs_of_digits_compare_as_numbers_of_any_length() {
        let in_order: [&[u8]; 11] = [
            b"",
            b"a",
            b"a0",
            b"a000",
            b"a1",
            b"a01",
            b"a2b",
            b"a10",
            b"a99999999999999999999999999999998",
            b"a99999999999999999999999999999999",
            b"ab",
        ];
        for (i, a) in in_order.iter().enumerate() {
            for (j, b) in in_order.iter().enumerate() {
                let (a_text, b_text) = (a.escape_ascii(), b.escape_ascii());
                assert_eq!(natural(a, b), i.cmp(&j), "{a_text} and {b_text}");
            }
        }
    }

    #[test]
    fn names_that_are_not_utf_8_sort_by_their_bytes() {
        let entry = |bytes| DirectoryEntry::new(OsStr::from_bytes(bytes), EntryKind::File);
        let (low, high) = (entry(b"\xfe"), entry(b"\xff"));
        assert_eq!(low.name.to_string_lossy(), high.name.to_string_lossy());
        assert_eq!(Sort::default().compare(&low, &high), Ordering::Less);
    }
}
