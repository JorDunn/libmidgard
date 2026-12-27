//! Putting a new text in a file's place, in one step.

use std::ffi::OsString;
use std::fs::{self, DirBuilder, File, OpenOptions, TryLockError};
use std::io::{self, ErrorKind, Write as _};
use std::os::unix::fs::DirBuilderExt as _;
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
    /// Not a symbolic link. It may not exist.
    file: PathBuf,
    folder: File,
}

impl Place {
    /// Lock the place that `file` leads to. Its folder is made if it is
    /// missing. Read the old content only after this.
    pub(super) fn lock(file: &Path) -> io::Result<Place> {
        let file = follow_links(file)?;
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

/// Where the symbolic links at `path` lead. Unlike `fs::canonicalize`, this
/// also works when nothing is there yet.
fn follow_links(path: &Path) -> io::Result<PathBuf> {
    let mut path = path.to_path_buf();
    for _ in 0..=MAX_LINKS {
        match fs::read_link(&path) {
            // Relative to the folder of the link.
            Ok(target) => path = path.parent().unwrap_or(Path::new("")).join(target),
            Err(e) => match e.kind() {
                // Not a link, or not there.
                ErrorKind::InvalidInput | ErrorKind::NotFound | ErrorKind::NotADirectory => {
                    return Ok(path);
                }
                _ => return Err(e),
            },
        }
    }
    let message = "too many symbolic links";
    Err(io::Error::new(ErrorKind::InvalidInput, message))
}
