//! The files of one app's state: where they are, who may read them, and
//! moving a damaged database out of the way.

use std::cell::RefCell;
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

/// An app's state folder, for one call of `open`. It exists and is private.
pub(super) struct Files {
    folder: PathBuf,
    /// The finished moves that this call tells the user about, oldest first.
    reports: RefCell<Vec<Report>>,
}

/// A damaged database that was moved aside, and that this process reports.
struct Report {
    number: u32,
    moved_to: PathBuf,
    /// The moved file, locked until the report is given. It tells the other
    /// processes that this one is alive and will do it. `None` if the file
    /// could not be locked: the user hears of it twice rather than never.
    _claim: Option<File>,
}

/// Holds `state.lock` until it is dropped.
///
/// The file is empty, except while a damaged database is moved and until that
/// was reported: then it holds a [`Note`]. The note never causes a move of a
/// database: see [`Files::interrupted_move`].
#[derive(Debug)]
pub(super) struct Lock {
    file: File,
}

/// What `state.lock` says about a move.
#[derive(Clone, Copy, PartialEq)]
struct Note {
    /// The number of the new name.
    number: u32,
    /// Whether the move is done, and only the report is owed. Without this, it
    /// may not have begun or not have ended: a move is several renames, and the
    /// next start brings the rest of the files to the same name.
    done: bool,
}

/// The second line of the note, once the move is done. Version 2.1.0 does not
/// know it. It then takes the whole note for none.
const DONE: &str = "done\n";

impl Lock {
    fn noted(&self) -> io::Result<Option<Note>> {
        let mut text = [0; 32];
        let length = self.file.read_at(&mut text, 0)?;
        let text = std::str::from_utf8(&text[..length]).unwrap_or_default();
        // Without the line end, the note was cut short and no file was moved.
        let Some((number, rest)) = text.split_once('\n') else {
            return Ok(None);
        };
        Ok(number.parse().ok().map(|number| Note {
            number,
            done: rest == DONE,
        }))
    }

    fn note(&self, number: u32) -> io::Result<()> {
        // Written over an earlier note, so a full disk cannot lose that one.
        let note = format!("{number}\n");
        self.file.write_all_at(note.as_bytes(), 0)?;
        self.file.set_len(note.len() as u64)?;
        self.file.sync_all()
    }

    /// Add to the note of this number that the move is done.
    fn note_done(&self, number: u32) -> io::Result<()> {
        let end = format!("{number}\n").len() as u64;
        self.file.write_all_at(DONE.as_bytes(), end)?;
        self.file.set_len(end + DONE.len() as u64)?;
        self.file.sync_all()
    }

    /// Remove a note, if there is one, that means nothing any more.
    fn clear(&self) -> io::Result<()> {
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
            Ok(folder) => Ok(Files {
                folder,
                reports: RefCell::default(),
            }),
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

    /// The number of a move that was interrupted.
    ///
    /// The database is renamed first, so while it is in its place there is
    /// nothing to finish, whatever the note says. Only companions of a
    /// database that is gone can be left.
    pub(super) fn interrupted_move(&self, lock: &Lock) -> Result<Option<u32>, StateError> {
        let find = || {
            let Some(Note {
                number,
                done: false,
            }) = lock.noted()?
            else {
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
            Ok(begun.then_some(number))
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
        self.finish_move(lock, number)
    }

    /// Rename what is still in its place. This process then reports the move,
    /// and the note stays until [`Files::reported`].
    pub(super) fn finish_move(&self, lock: &Lock, number: u32) -> Result<PathBuf, StateError> {
        let to = self.damaged(number);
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
        let moved_to = self.moved_to(number);
        // Before the note says so: whoever reads it must find the lock.
        let claim = File::open(&moved_to)
            .and_then(|file| file.try_lock().map(|()| file).map_err(Into::into));
        self.reports.borrow_mut().push(Report {
            number,
            moved_to: moved_to.clone(),
            _claim: claim.ok(),
        });
        // The user must hear of the move, so a failure here does not matter
        // more than that. The next start then finishes the move again.
        let _ = lock.note_done(number);
        Ok(moved_to)
    }

    /// Take over the report of a finished move, if the process that owed it has
    /// died. Any other note is an old one and is removed: this comes after
    /// [`Files::interrupted_move`].
    pub(super) fn take_over_report(&self, lock: &Lock) -> io::Result<()> {
        let note = lock.noted()?;
        let Some(Note { number, done: true }) = note else {
            return lock.clear();
        };
        if self.reports.borrow().iter().any(|r| r.number == number) {
            return Ok(());
        }
        let moved_to = self.moved_to(number);
        let claim = match File::open(&moved_to) {
            Ok(file) => match file.try_lock() {
                Ok(()) => Some(file),
                // Another process is about to report it.
                Err(TryLockError::WouldBlock) => return Ok(()),
                Err(TryLockError::Error(_)) => None,
            },
            // The user has taken the file away.
            Err(e) if e.kind() == ErrorKind::NotFound => return lock.clear(),
            Err(_) => None,
        };
        // Whoever had the lock may have reported it since the first look.
        if lock.noted()? == note {
            self.reports.borrow_mut().push(Report {
                number,
                moved_to,
                _claim: claim,
            });
        }
        Ok(())
    }

    /// Where the databases are that this process reports, oldest first.
    pub(super) fn reports(&self) -> Vec<PathBuf> {
        let reports = self.reports.borrow();
        reports.iter().map(|r| r.moved_to.clone()).collect()
    }

    /// Remove the note of a move that this process reports. This is the last
    /// thing that `open` does. `lock` is the one of the open database, if any.
    ///
    /// If it fails, the next start says the same again.
    pub(super) fn reported(&self, lock: Option<&Lock>) {
        let reports = self.reports.borrow();
        if reports.is_empty() {
            return;
        }
        let own;
        let lock = match lock {
            Some(lock) => lock,
            // Not without a lock: another process may be writing its own note.
            None => match self.lock(Hold::Shared, Duration::ZERO) {
                Ok(Some(lock)) => {
                    own = lock;
                    &own
                }
                _ => return,
            },
        };
        if let Ok(Some(note)) = lock.noted() {
            if reports.iter().any(|r| r.number == note.number) {
                // Not synced: that takes time, in which the process could die
                // with the note gone and the user not told. After a power
                // failure the note may be back, and the user hears it twice.
                let _ = lock.file.set_len(0);
            }
        }
    }

    /// The name to report for a finished move.
    fn moved_to(&self, number: u32) -> PathBuf {
        let to = self.damaged(number);
        // Only the `-wal` file may have been left.
        let wal = companion(&to, "-wal");
        match exists(&to) {
            Ok(false) => wal,
            _ => to,
        }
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
