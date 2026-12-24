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
/// next start bring the rest of the files to the same name. The note never
/// causes a move of a database: see [`Files::interrupted_move`].
#[derive(Debug)]
pub(super) struct Lock {
    file: File,
}

impl Lock {
    /// The number of a move that may not have ended.
    fn noted(&self) -> io::Result<Option<u32>> {
        let mut text = [0; 16];
        let length = self.file.read_at(&mut text, 0)?;
        let text = std::str::from_utf8(&text[..length]).unwrap_or_default();
        // Without the line end, the note was cut short and no file was moved.
        Ok(text.strip_suffix('\n').and_then(|n| n.parse().ok()))
    }

    fn note(&self, number: u32) -> io::Result<()> {
        // Written over an earlier note, so a full disk cannot lose that one.
        let note = format!("{number}\n");
        self.file.write_all_at(note.as_bytes(), 0)?;
        self.file.set_len(note.len() as u64)?;
        self.file.sync_all()
    }

    /// Remove a note, if there is one, before a new database is made.
    pub(super) fn clear(&self) -> io::Result<()> {
        if self.file.metadata()?.len() == 0 {
            return Ok(());
        }
        self.file.set_len(0)?;
        self.file.sync_all()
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

    /// Read every file of the database to its end, without SQLite.
    ///
    /// SQLite reports some failed reads as damage. What cannot be read here is
    /// an error, and then nothing may be moved. `state.lock` is held
    /// [`Hold::Alone`]: closing a file gives up the locks that SQLite holds on
    /// it anywhere in this process.
    pub(super) fn read_all(&self) -> Result<(), StateError> {
        for path in with_companions(&self.database()) {
            read_to_end(&path).map_err(|source| file_error(&path, source))?;
        }
        Ok(())
    }

    /// The new name of a database whose move was interrupted.
    ///
    /// The database is renamed first, so while it is in its place there is
    /// nothing to finish, whatever the note says. Only companions of a
    /// database that is gone can be left.
    pub(super) fn interrupted_move(&self, lock: &Lock) -> Result<Option<PathBuf>, StateError> {
        let find = || {
            let Some(number) = lock.noted()? else {
                return Ok(None);
            };
            if exists(&self.database())? {
                return Ok(None);
            }
            let to = self.damaged(number);
            let mut begun = false;
            for (from, to) in with_companions(&self.database()).zip(with_companions(&to)) {
                if exists(&to)? {
                    begun = true;
                    if exists(&from)? {
                        // They are not from the same move.
                        return Ok(None);
                    }
                }
            }
            Ok(begun.then_some(to))
        };
        find().map_err(|source| file_error(&self.folder.join("state.lock"), source))
    }

    /// Rename the database and its companions to the next free
    /// `state-damaged-<n>.db`. `lock` is held [`Hold::Alone`]. Nothing is ever
    /// overwritten.
    pub(super) fn move_aside(&self, lock: &Lock) -> Result<PathBuf, StateError> {
        let mut number = 1;
        while self.is_taken(number)? {
            number += 1;
        }
        lock.note(number)
            .map_err(|source| file_error(&self.folder.join("state.lock"), source))?;
        self.finish_move(lock, self.damaged(number))
    }

    /// Rename what is still in its place, and remove the note.
    pub(super) fn finish_move(&self, lock: &Lock, to: PathBuf) -> Result<PathBuf, StateError> {
        for (from, to) in with_companions(&self.database()).zip(with_companions(&to)) {
            match fs::rename(&from, &to) {
                // Each name is on the disk before the next one changes, so a
                // power failure cannot leave the database without its `-wal`.
                Ok(()) => File::open(&self.folder)
                    .and_then(|folder| folder.sync_all())
                    .map_err(|source| file_error(&self.folder, source))?,
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(source) => return Err(file_error(&from, source)),
            }
        }
        // The move is done, and the user must hear of it. If the note stays,
        // the next start only says so again.
        let _ = lock.clear();
        // Only the `-wal` file may have been left.
        let wal = with_companions(&to).nth(1);
        Ok(match exists(&to) {
            Ok(false) => wal.unwrap_or(to),
            _ => to,
        })
    }

    fn is_taken(&self, number: u32) -> Result<bool, StateError> {
        for path in with_companions(&self.damaged(number)) {
            if exists(&path).map_err(|source| file_error(&path, source))? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn damaged(&self, number: u32) -> PathBuf {
        self.folder.join(format!("state-damaged-{number}.db"))
    }
}

/// Whether there is something of this name. A failure to find out is an error:
/// taking it for "no" could hide a database.
fn exists(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

/// Read a file, if it exists, only to see that this works.
fn read_to_end(path: &Path) -> io::Result<()> {
    let found = match fs::symlink_metadata(path) {
        Ok(found) => found,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    if !found.is_file() {
        // SQLite follows a link and keeps the other files next to its target,
        // where this function does not look.
        let message = "it seems damaged, but it is not a plain file, so it was not moved aside";
        return Err(io::Error::new(ErrorKind::InvalidInput, message));
    }
    let read = io::copy(&mut File::open(path)?, &mut io::sink())?;
    if read != found.len() {
        let message = "the file could not be read to its end";
        return Err(io::Error::new(ErrorKind::UnexpectedEof, message));
    }
    Ok(())
}

/// A database, then its companions.
fn with_companions(database: &Path) -> impl Iterator<Item = PathBuf> + '_ {
    [""].iter()
        .chain(&COMPANIONS)
        .map(|suffix| companion(database, suffix))
}

pub(super) fn companion(database: &Path, suffix: &str) -> PathBuf {
    let mut path = database.as_os_str().to_owned();
    path.push(suffix);
    path.into()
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
