//! The files of one app's state: where they are, who may read them, and
//! moving a damaged database out of the way.

use std::ffi::OsStr;
use std::fs::{self, DirBuilder, File, OpenOptions, Permissions, TryLockError};
use std::io::{self, ErrorKind};
use std::os::unix::fs::{DirBuilderExt, FileExt, OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::StateError;

/// The files SQLite keeps next to a database. They belong to it: SQLite would
/// apply them to a new database of the same name.
const COMPANIONS: [&str; 3] = ["-wal", "-shm", "-journal"];

/// How often to try a lock again.
const RETRY: Duration = Duration::from_millis(10);

/// An app's state folder. It exists and is private.
pub(super) struct Files {
    folder: PathBuf,
}

/// Holds `state.lock` until it is dropped.
///
/// The file is empty, except while a damaged database is moved: then it holds
/// the number of the new name. A move is several renames, and this lets the
/// next start finish one that was interrupted.
#[derive(Debug)]
pub(super) struct Lock {
    file: File,
}

impl Lock {
    /// The number of a move that has begun and not ended.
    pub(super) fn begun(&self) -> io::Result<Option<u32>> {
        let mut text = [0; 16];
        let length = self.file.read_at(&mut text, 0)?;
        let text = std::str::from_utf8(&text[..length]).unwrap_or_default();
        // Without the line end, the note was cut short and no file was moved.
        Ok(text.strip_suffix('\n').and_then(|n| n.parse().ok()))
    }

    fn begin(&self, number: u32) -> io::Result<()> {
        // Written over an earlier note, so a full disk cannot lose that one.
        let note = format!("{number}\n");
        self.file.write_all_at(note.as_bytes(), 0)?;
        self.file.set_len(note.len() as u64)?;
        self.file.sync_all()
    }

    fn end(&self) -> io::Result<()> {
        self.file.set_len(0)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Hold {
    /// The database is open. Many can hold this.
    Shared,
    /// The database can be moved: nobody has it open.
    Alone,
}

impl Files {
    pub(super) fn prepare(dir: &Path, app: &str) -> Result<Files, StateError> {
        if !is_folder_name(app) {
            return Err(StateError::AppName { name: app.into() });
        }
        let folder = dir.join(app);
        let make = || {
            // A relative folder must not move when the app changes directory.
            let folder = std::path::absolute(&folder)?;
            DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&folder)?;
            make_private(&folder)?;
            Ok(folder)
        };
        match make() {
            Ok(folder) => Ok(Files { folder }),
            Err(source) => Err(file_error(&folder, source)),
        }
    }

    pub(super) fn database(&self) -> PathBuf {
        self.folder.join("state.db")
    }

    /// Take rights away from other users on every file that exists. This must
    /// not open the files: closing one gives up the locks that SQLite holds on
    /// it anywhere in this process.
    pub(super) fn make_private(&self) -> Result<(), StateError> {
        let lock = self.folder.join("state.lock");
        for path in with_companions(&self.database()).chain([lock]) {
            match make_private(&path) {
                Err(e) if e.kind() != ErrorKind::NotFound => return Err(file_error(&path, e)),
                _ => {}
            }
        }
        Ok(())
    }

    /// Lock `state.lock`. `None` if others still hold it after `wait`.
    pub(super) fn lock(&self, hold: Hold, wait: Duration) -> Result<Option<Lock>, StateError> {
        let path = self.folder.join("state.lock");
        let error = |source| file_error(&path, source);
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(&path)
            .map_err(error)?;
        let deadline = Instant::now() + wait;
        loop {
            let tried = match hold {
                Hold::Shared => file.try_lock_shared(),
                Hold::Alone => file.try_lock(),
            };
            match tried {
                Ok(()) => return Ok(Some(Lock { file })),
                Err(TryLockError::WouldBlock) if Instant::now() < deadline => {
                    std::thread::sleep(RETRY);
                }
                Err(TryLockError::WouldBlock) => return Ok(None),
                Err(TryLockError::Error(source)) => return Err(error(source)),
            }
        }
    }

    /// Rename the database and its companions to `state-damaged-<n>.db`, or
    /// finish the move that `lock` says was interrupted. `lock` is held
    /// [`Hold::Alone`]. Nothing is ever overwritten.
    pub(super) fn move_aside(&self, lock: &Lock) -> Result<PathBuf, StateError> {
        let database = self.database();
        let lock_error = |source| file_error(&self.folder.join("state.lock"), source);
        let begun = lock.begun().map_err(lock_error)?;
        let resumed = begun.filter(|n| {
            // Files of both names mean that something else made one of them.
            with_companions(&database)
                .zip(with_companions(&self.damaged(*n)))
                .all(|(from, to)| !exists(&from) || !exists(&to))
        });
        let number = resumed.unwrap_or_else(|| {
            (1..)
                .find(|n| !with_companions(&self.damaged(*n)).any(|to| exists(&to)))
                .expect("there is always another number")
        });
        let to = self.damaged(number);
        lock.begin(number).map_err(lock_error)?;
        let mut moved = resumed.is_some();
        for (from, to) in with_companions(&database).zip(with_companions(&to)) {
            match fs::rename(&from, &to) {
                Ok(()) => moved = true,
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(e) => {
                    if !moved {
                        // Nothing to finish: the next start looks again.
                        let _ = lock.end();
                    }
                    return Err(file_error(&from, e));
                }
            }
        }
        lock.end().map_err(lock_error)?;
        // Only the `-wal` file may have been left.
        let wal = with_companions(&to).next().filter(|_| !exists(&to));
        Ok(wal.unwrap_or(to))
    }

    fn damaged(&self, number: u32) -> PathBuf {
        self.folder.join(format!("state-damaged-{number}.db"))
    }
}

fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// The companions of a database, then the database.
fn with_companions(database: &Path) -> impl Iterator<Item = PathBuf> + '_ {
    COMPANIONS.iter().chain([&""]).map(|suffix| {
        let mut path = database.as_os_str().to_owned();
        path.push(suffix);
        path.into()
    })
}

fn is_folder_name(name: &str) -> bool {
    let mut parts = Path::new(name).components();
    // The comparison also refuses "a/", whose only part is "a".
    let one = matches!(parts.next(), Some(Component::Normal(part)) if part == OsStr::new(name));
    one && parts.next().is_none() && !name.contains('\0')
}

fn make_private(path: &Path) -> io::Result<()> {
    let mode = fs::metadata(path)?.permissions().mode();
    if mode & 0o077 != 0 {
        fs::set_permissions(path, Permissions::from_mode(mode & 0o700))?;
    }
    Ok(())
}

pub(super) fn file_error(path: &Path, source: io::Error) -> StateError {
    StateError::File {
        path: path.into(),
        source: Arc::new(source),
    }
}
