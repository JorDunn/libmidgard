//! Which folders to watch, and for which names in them.
//!
//! Folders are watched, not files, because an editor that saves by renaming a
//! new file into place replaces the file a watch would be on.
//!
//! The folder above each of them is watched too, for that one folder's name,
//! as `midgard::live` does. A folder's own watch reports its deletion only
//! when no process uses it any more, and a shell may still be in it. The
//! folder above reports it at once.

use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use inotify::{Event, EventMask, Inotify, WatchDescriptor, WatchMask, Watches};

/// A limit on the paths looked at for one file, so that symbolic links that
/// go in circles end. Linux itself gives up after 40 links.
const MAX_STEPS: usize = 64;

/// The ways the thing behind a name changes: saved in place, renamed onto,
/// made, linked, deleted, moved away, or made readable. And the folder itself
/// deleted or moved.
///
/// `MASK_ADD` is for [`Folders::arm`], which places a watch again where there
/// is one. Without it the kernel empties the old mask before it fills in the
/// new one, and an event in that moment is lost.
fn mask() -> WatchMask {
    WatchMask::CLOSE_WRITE
        | WatchMask::MOVED_TO
        | WatchMask::MOVED_FROM
        | WatchMask::CREATE
        | WatchMask::DELETE
        | WatchMask::ATTRIB
        | WatchMask::DELETE_SELF
        | WatchMask::MOVE_SELF
        | WatchMask::ONLYDIR
        | WatchMask::MASK_ADD
}

pub(super) struct Folders {
    files: Vec<PathBuf>,
    watches: Watches,
    /// The names that matter in each watched folder.
    names: HashMap<WatchDescriptor, HashSet<OsString>>,
}

impl Folders {
    pub(super) fn new(inotify: &Inotify, files: Vec<PathBuf>) -> Folders {
        Folders {
            files,
            watches: inotify.watches(),
            names: HashMap::new(),
        }
    }

    /// Watch the folders that matter now, and no others.
    ///
    /// A folder can appear, already filled, after the look at the disk and
    /// before the watch on its parent. So this looks again after placing the
    /// watches, until a look finds nothing new. From then on, every change
    /// gives an event.
    pub(super) fn arm(&mut self) -> io::Result<()> {
        loop {
            let mut found: HashMap<WatchDescriptor, HashSet<OsString>> = HashMap::new();
            // Whether any folder is watched that can show a file itself.
            let mut followed = false;
            let mut vanished = false;
            let mut refused = None;
            for Place {
                folder,
                name,
                above,
            } in places(&self.files)
            {
                match self.watches.add(&folder, mask()) {
                    Ok(watch) => {
                        followed |= !above;
                        found.entry(watch).or_default().insert(name);
                    }
                    Err(e) => match e.kind() {
                        // Deleted since the look.
                        ErrorKind::NotFound | ErrorKind::NotADirectory => vanished = true,
                        // Without a folder above, its files are still seen.
                        _ if above => {}
                        ErrorKind::PermissionDenied => refused = Some(e),
                        _ => return Err(e),
                    },
                }
            }
            for old in self.names.keys().filter(|old| !found.contains_key(old)) {
                // Fails when the folder is gone, and its watch with it.
                let _ = self.watches.remove(old.clone());
            }
            let settled = !vanished && found == self.names;
            self.names = found;
            if settled {
                if !followed {
                    let nothing = || io::Error::new(ErrorKind::NotFound, "no folder to watch");
                    return Err(refused.unwrap_or_else(nothing));
                }
                return Ok(());
            }
        }
    }

    /// Whether `event` can change which file is read, or what is in it.
    pub(super) fn concerns(&self, event: &Event<&OsStr>) -> bool {
        // The queue was full: anything may have happened.
        if event.mask.contains(EventMask::Q_OVERFLOW) {
            return true;
        }
        let Some(names) = self.names.get(&event.wd) else {
            return false;
        };
        match event.name {
            Some(name) => names.contains(name),
            None => event
                .mask
                .intersects(EventMask::DELETE_SELF | EventMask::MOVE_SELF | EventMask::UNMOUNT),
        }
    }
}

/// A folder to watch, and a name that matters in it.
struct Place {
    folder: PathBuf,
    name: OsString,
    /// Watched only to see the folder below it deleted or made.
    above: bool,
}

/// Every folder and name in it that decides what `files` lead to.
fn places(files: &[PathBuf]) -> Vec<Place> {
    let mut places = Vec::new();
    for file in files {
        follow(file, &mut HashSet::new(), &mut places);
    }
    places
}

fn follow(path: &Path, seen: &mut HashSet<PathBuf>, places: &mut Vec<Place>) {
    if seen.len() == MAX_STEPS || !seen.insert(path.to_path_buf()) {
        return;
    }
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
        return;
    };
    if folder.is_dir() {
        places.push(Place {
            folder: folder.to_path_buf(),
            name: name.to_os_string(),
            above: false,
        });
        if let (Some(over), Some(name)) = (folder.parent(), folder.file_name()) {
            places.push(Place {
                folder: over.to_path_buf(),
                name: name.to_os_string(),
                above: true,
            });
        }
        if folder.is_symlink() {
            follow(folder, seen, places);
        }
    } else {
        // Wait for the folder in the nearest one above it that exists.
        follow(folder, seen, places);
    }
    if let Ok(target) = path.read_link() {
        follow(&folder.join(target), seen, places);
    }
}

#[cfg(test)]
mod tests;
