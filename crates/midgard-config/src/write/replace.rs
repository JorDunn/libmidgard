//! Putting a new text in a file's place, in one step.

use std::ffi::OsString;
use std::fs::{self, DirBuilder, File, OpenOptions, TryLockError};
use std::io::{self, ErrorKind, Write as _};
use std::os::unix::fs::DirBuilderExt as _;
use std::path::{Component, Path, PathBuf};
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
    /// Without any symbolic link in its path. It may not exist.
    file: PathBuf,
    folder: File,
}

impl Place {
    /// Lock the place that `file` leads to. Its folder is made if it is
    /// missing. Read the old content only after this.
    pub(super) fn lock(file: &Path) -> io::Result<Place> {
        let file = resolve(file)?.file;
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
        Ok(Place { file, folder })
    }

    /// The file itself, behind all links.
    pub(super) fn file(&self) -> &Path {
        &self.file
    }

    /// Put `content` in the place, with the permissions of the old file.
    pub(super) fn replace(&self, content: &[u8]) -> io::Result<()> {
        let permissions = match fs::metadata(&self.file) {
            Ok(old) if !old.is_file() => {
                return Err(io::Error::new(ErrorKind::InvalidInput, "not a plain file"));
            }
            // Renaming would work all the same, against the user's wish.
            Ok(old) if old.permissions().readonly() => {
                let message = "the file is read-only";
                return Err(io::Error::new(ErrorKind::PermissionDenied, message));
            }
            Ok(old) => Some(old.permissions()),
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => return Err(e),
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
pub(super) fn resolve(path: &Path) -> io::Result<Resolved> {
    let mut file = PathBuf::new();
    let mut links = Vec::new();
    let mut rest = path.to_path_buf();
    loop {
        let mut parts = rest.components();
        let Some(part) = parts.next() else {
            return Ok(Resolved { file, links });
        };
        let after = parts.as_path().to_path_buf();
        match part {
            Component::CurDir => {}
            // `file` has no links, so its parent is the real one.
            Component::ParentDir => {
                file.pop();
            }
            // The root takes the place of all before it.
            _ => file.push(part),
        }
        let is_name = matches!(part, Component::Normal(_));
        rest = after;
        if !is_name {
            continue;
        }
        match fs::read_link(&file) {
            Ok(target) => {
                links.push(file.clone());
                if links.len() > MAX_LINKS {
                    let message = "too many symbolic links";
                    return Err(io::Error::new(ErrorKind::InvalidInput, message));
                }
                // Relative to the folder of the link.
                file.pop();
                rest = target.join(rest);
            }
            Err(e) => match e.kind() {
                // Not a link, or not there.
                ErrorKind::InvalidInput | ErrorKind::NotFound | ErrorKind::NotADirectory => {}
                _ => return Err(e),
            },
        }
    }
}
