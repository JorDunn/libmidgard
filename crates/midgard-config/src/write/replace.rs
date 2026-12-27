//! Putting a new text in a file's place, in one step.

use std::ffi::{OsStr, OsString};
use std::fs::{self, DirBuilder, File, Metadata, OpenOptions, TryLockError};
use std::io::{self, ErrorKind, Write as _};
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Linux itself gives up after 40 links.
const MAX_LINKS: usize = 40;

/// How long to wait for other saves. One takes milliseconds.
const LOCK_WAIT: Duration = Duration::from_secs(5);
const RETRY: Duration = Duration::from_millis(5);

/// The place of a file that is about to be replaced. No other save can replace
/// it until this is dropped.
///
/// The lock is on the folder, so no lock file is left next to the user's
/// settings.
#[derive(Debug)]
pub(super) struct Place {
    /// The path that the apps open.
    path: PathBuf,
    /// Without any symbolic link in its path. It may not exist.
    file: PathBuf,
    folder: File,
}

impl Place {
    /// Lock the place that `path` leads to. Its folder is made if it is
    /// missing. Read the old content only after this.
    pub(super) fn lock(path: &Path) -> io::Result<Place> {
        let file = resolve(path)?.file;
        let folder = file
            .parent()
            .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "the path has no folder"))?;
        // The mode is the one that the XDG base directory specification asks
        // for. It does not change a folder that exists.
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(folder)?;
        let folder = File::open(folder)?;
        let deadline = Instant::now() + LOCK_WAIT;
        loop {
            match folder.try_lock() {
                Ok(()) => break,
                Err(TryLockError::WouldBlock) if Instant::now() < deadline => {
                    std::thread::sleep(RETRY);
                }
                Err(TryLockError::WouldBlock) => {
                    let message = "another program keeps the folder locked";
                    return Err(io::Error::new(ErrorKind::TimedOut, message));
                }
                // This file system has no such locks. A save without one is
                // better than none; `Edit::save` documents it.
                Err(TryLockError::Error(_)) => break,
            }
        }
        Ok(Place {
            path: path.to_path_buf(),
            file,
            folder,
        })
    }

    /// The file itself, behind all links.
    pub(super) fn file(&self) -> &Path {
        &self.file
    }

    /// Put `content` in the place, with the permissions of the old file.
    /// `was_there` says whether the content comes from an old file here.
    pub(super) fn replace(&self, content: &[u8], was_there: bool) -> io::Result<()> {
        let old = self.old_file()?;
        // Else `content` lacks what is in the old file, which would be lost.
        if old.is_some() != was_there {
            let message = "the file appeared or went away during the save";
            return Err(io::Error::other(message));
        }
        let permissions = match old {
            Some(old) if !old.is_file() => {
                return Err(io::Error::new(ErrorKind::InvalidInput, "not a plain file"));
            }
            // Renaming would work all the same, against the user's wish.
            Some(old) if old.permissions().readonly() => {
                let message = "the file is read-only";
                return Err(io::Error::new(ErrorKind::PermissionDenied, message));
            }
            old => old.map(|old| old.permissions()),
        };
        let (new, mut file) = self.create_beside()?;
        let written = (|| {
            if let Some(permissions) = permissions {
                file.set_permissions(permissions)?;
            }
            file.write_all(content)?;
            // Before the rename: a power failure must not leave an empty file
            // under the real name.
            file.sync_all()?;
            fs::rename(&new, &self.file)
        })();
        if written.is_err() {
            let _ = fs::remove_file(&new);
            return written;
        }
        // The new file is in place, so a failure here is no failed save.
        let _ = self.folder.sync_all();
        Ok(())
    }

    /// The file that will be replaced, if there is one. An error if the system
    /// does not find the same one at the path that the apps open. This does not
    /// rely on [`resolve`], and also sees a link that changed since.
    fn old_file(&self) -> io::Result<Option<Metadata>> {
        let found = |file: io::Result<Metadata>| match file {
            Ok(file) => Ok(Some(file)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        };
        let opened = found(fs::metadata(&self.path))?;
        let replaced = found(fs::symlink_metadata(&self.file))?;
        let id = |file: &Metadata| (file.dev(), file.ino());
        if opened.as_ref().map(id) != replaced.as_ref().map(id) {
            let message = format!("it does not lead to {}", self.file.display());
            return Err(io::Error::other(message));
        }
        Ok(replaced)
    }

    /// A new, empty file in the same folder, because a rename cannot cross
    /// file systems.
    fn create_beside(&self) -> io::Result<(PathBuf, File)> {
        let mut number = 0;
        loop {
            let mut name = OsString::from(".");
            name.push(self.file.file_name().unwrap_or_default());
            name.push(format!(".{}-{number}.tmp", std::process::id()));
            let path = self.file.with_file_name(name);
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => return Ok((path, file)),
                // Left by a process of the same number that was killed.
                Err(e) if e.kind() == ErrorKind::AlreadyExists && number < 100 => number += 1,
                Err(e) => return Err(e),
            }
        }
    }
}

/// The file that `file` leads to, which may not exist yet. An error if
/// replacing it could change what one of the `kept` folders shows: when it is
/// in one, or is reached through one, or when a file there is a link to it.
/// The files there are found by listing the folder, and also by `name`, for a
/// file that the apps open by name: that works in a folder that can be entered
/// but not listed.
///
/// A kept folder with the same path as `own`, the folder in which the file may
/// be changed, does not count.
///
/// `refusal` is the message of that error, about the folder.
pub(super) fn resolve_outside<'a>(
    file: &Path,
    own: Option<&Path>,
    kept: impl Iterator<Item = &'a Path>,
    name: Option<&OsStr>,
    refusal: impl Fn(&Path) -> String,
) -> io::Result<PathBuf> {
    let way = resolve(file)?;
    for path in kept.filter(|path| Some(*path) != own) {
        // An app cannot open what is behind a path that cannot be followed.
        let Ok(folder) = resolve(path) else {
            continue;
        };
        let is_in_folder = |path: &PathBuf| path.starts_with(&folder.file);
        let entries = fs::read_dir(&folder.file).into_iter().flatten().flatten();
        let named = name.map(|name| folder.file.join(name));
        let mut files = entries
            .map(|entry| entry.path())
            .chain(named)
            .filter_map(|path| resolve(&path).ok());
        if way.links.iter().any(is_in_folder)
            || is_in_folder(&way.file)
            || files.any(|file| file.file == way.file)
        {
            return Err(io::Error::new(ErrorKind::PermissionDenied, refusal(path)));
        }
    }
    Ok(way.file)
}

/// An error if `target`, where the path leads now, is not `locked`, the file
/// whose place was locked.
pub(super) fn check_unchanged(locked: &Path, target: &Path) -> io::Result<()> {
    if locked == target {
        return Ok(());
    }
    let message = "a symbolic link on the way to it changed during the save";
    Err(io::Error::other(message))
}

/// Where a path leads.
pub(super) struct Resolved {
    /// The file without any symbolic link in its path. It may not exist.
    pub(super) file: PathBuf,
    /// Every link on the way, those in place of a folder too. The path of each
    /// one has no other link in it.
    pub(super) links: Vec<PathBuf>,
}

/// Follow all symbolic links in `path`, which is absolute. Unlike
/// `fs::canonicalize`, this also works when nothing is there yet, and it says
/// what is on the way.
///
/// A file or folder that a save can make may be missing. A path that would not
/// lead to the file even then is an error, as it is for the system: one with
/// `..` after what is not a folder, or with a `/` or `/.` after a file name.
pub(super) fn resolve(path: &Path) -> io::Result<Resolved> {
    let mut file = PathBuf::new();
    let mut links = Vec::new();
    // The names that are still to come, the next one last. Not
    // `Path::components`, which drops a `/` at the end and most `.`.
    let mut rest = Vec::new();
    push_names(&mut rest, path);
    // Whether the path so far ends in `/` or `/.`.
    let mut ends_as_folder = false;
    while let Some(name) = rest.pop() {
        match name.as_bytes() {
            b"" | b"." => {
                ends_as_folder = true;
                continue;
            }
            b".." => {
                check_folder(&file)?;
                // `file` has no links, so its parent is the real one.
                file.pop();
                continue;
            }
            // The root takes the place of all before it.
            _ => file.push(&name),
        }
        ends_as_folder = false;
        match fs::read_link(&file) {
            Ok(target) => {
                links.push(file.clone());
                if links.len() > MAX_LINKS {
                    let message = "too many symbolic links";
                    return Err(io::Error::new(ErrorKind::InvalidInput, message));
                }
                // Relative to the folder of the link.
                file.pop();
                push_names(&mut rest, &target);
            }
            // Not a link, or not there.
            Err(e) if matches!(e.kind(), ErrorKind::InvalidInput | ErrorKind::NotFound) => {}
            Err(e) => return Err(e),
        }
    }
    if ends_as_folder {
        check_folder(&file)?;
    }
    Ok(Resolved { file, links })
}

/// Put the names in `path` before the ones in `rest`. The first one of an
/// absolute path is `/`, and there is an empty one after a `/` at the end.
fn push_names(rest: &mut Vec<OsString>, path: &Path) {
    let path = path.as_os_str().as_bytes();
    let (root, names) = match path.strip_prefix(b"/") {
        Some(names) => (Some(OsString::from("/")), names),
        None => (None, path),
    };
    let names = names.split(|byte| *byte == b'/');
    rest.extend(names.rev().map(|name| OsStr::from_bytes(name).to_owned()));
    rest.extend(root);
}

/// `path` has no links.
fn check_folder(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(found) if found.is_dir() => return Ok(()),
        Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let message = format!("{} is on the way, and is not a folder", path.display());
    Err(io::Error::new(ErrorKind::NotADirectory, message))
}

#[cfg(test)]
mod tests;
