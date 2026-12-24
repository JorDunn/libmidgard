//! The files of one app's state: where they are, who may read them, and
//! moving a damaged database out of the way.

use std::ffi::OsStr;
use std::fs::{self, DirBuilder, File, OpenOptions, Permissions, TryLockError};
use std::io::{self, ErrorKind};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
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
#[derive(Debug)]
pub(super) struct Lock {
    _file: File,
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
        for path in with_companions(&self.database()) {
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
                Ok(()) => return Ok(Some(Lock { _file: file })),
                Err(TryLockError::WouldBlock) if Instant::now() < deadline => {
                    std::thread::sleep(RETRY);
                }
                Err(TryLockError::WouldBlock) => return Ok(None),
                Err(TryLockError::Error(source)) => return Err(error(source)),
            }
        }
    }

    /// Rename the database and its companions to the first free
    /// `state-damaged-<n>.db`. The caller holds the lock [`Hold::Alone`].
    pub(super) fn move_aside(&self) -> Result<PathBuf, StateError> {
        let from = self.database();
        let to = (1..)
            .map(|n| self.folder.join(format!("state-damaged-{n}.db")))
            .find(|to| with_companions(to).all(|path| fs::symlink_metadata(path).is_err()))
            .expect("there is always another number");
        // The database goes last. If this is interrupted, the next start finds
        // it damaged again and no companion is left for a new one.
        for (from, to) in with_companions(&from).zip(with_companions(&to)) {
            match fs::rename(&from, &to) {
                Err(e) if e.kind() != ErrorKind::NotFound => return Err(file_error(&from, e)),
                _ => {}
            }
        }
        Ok(to)
    }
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
