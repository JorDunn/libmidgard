//! A SQLite database for an app's own history or searchable data (feature
//! `state`).
//!
//! Each app has one database, `~/.local/state/midgard/<app>/state.db`. This
//! module opens it, upgrades its tables and reports errors. The tables belong
//! to the app. Settings do not go here: the user edits those in `config.toml`.
//!
//! ```no_run
//! use midgard_config::state::{self, Upgrade};
//!
//! /// Only ever add to the end of this list.
//! const UPGRADES: &[Upgrade] = &[
//!     |tx| tx.execute_batch("CREATE TABLE visit (path TEXT PRIMARY KEY, count INTEGER NOT NULL)"),
//!     |tx| tx.execute_batch("ALTER TABLE visit ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0"),
//! ];
//!
//! let opened = state::open("files", UPGRADES);
//! if let Some(error) = &opened.error {
//!     eprintln!("{error}");
//! }
//! // `None`: carry on without saved state.
//! if let Some(db) = &opened.database {
//!     db.execute(
//!         "INSERT INTO visit (path, count) VALUES (?1, 1)
//!          ON CONFLICT (path) DO UPDATE SET count = count + 1",
//!         ["/home/ada"],
//!     )?;
//! }
//! # Ok::<(), midgard_config::state::rusqlite::Error>(())
//! ```
//!
//! A [`Database`] is a [`rusqlite::Connection`]. Use the [`rusqlite`] that
//! this module exports: Cargo allows only one version of it in an app.
//!
//! # Keep database calls off the UI thread
//!
//! Every call can wait: for the disk, or up to five seconds for another
//! process that is writing. [`open`] also reads the whole file to check it.
//! On the UI thread, that freezes the window. Give the database to a thread
//! of its own and send it work:
//!
//! ```
//! use std::sync::mpsc;
//! use std::thread;
//!
//! use midgard_config::state::{self, Upgrade};
//!
//! const UPGRADES: &[Upgrade] =
//!     &[|tx| tx.execute_batch("CREATE TABLE search (text TEXT NOT NULL)")];
//!
//! enum Job {
//!     Remember(String),
//!     Recent(mpsc::Sender<Vec<String>>),
//! }
//!
//! # let dir = std::env::temp_dir().join(format!("midgard-state-doc-{}", std::process::id()));
//! # let state_dir = dir.clone();
//! let (jobs, inbox) = mpsc::channel::<Job>();
//! let worker = thread::spawn(move || {
//!     // Open it here too, not on the UI thread.
//! #   let opened = state::open_in(state_dir, "launcher", UPGRADES);
//! #   #[cfg(any())]
//!     let opened = state::open("launcher", UPGRADES);
//!     if let Some(error) = &opened.error {
//!         eprintln!("{error}");
//!     }
//!     // Without a database, the jobs are dropped and the app still works.
//!     let Some(db) = opened.database else { return };
//!     for job in inbox {
//!         let result = match job {
//!             Job::Remember(text) => db
//!                 .execute("INSERT INTO search (text) VALUES (?1)", [text])
//!                 .map(|_| ()),
//!             Job::Recent(reply) => db
//!                 .prepare("SELECT text FROM search ORDER BY rowid DESC LIMIT 10")
//!                 .and_then(|mut query| query.query_map([], |row| row.get(0))?.collect())
//!                 .map(|recent| {
//!                     let _ = reply.send(recent);
//!                 }),
//!         };
//!         if let Err(error) = result {
//!             eprintln!("{error}");
//!         }
//!     }
//! });
//!
//! // On the UI thread: this never waits.
//! let _ = jobs.send(Job::Remember("terminal".into()));
//! # let (reply, recent) = mpsc::channel();
//! # let _ = jobs.send(Job::Recent(reply));
//! # assert_eq!(recent.recv().unwrap(), ["terminal"]);
//! # drop(jobs);
//! # worker.join().unwrap();
//! # std::fs::remove_dir_all(dir).unwrap();
//! ```
//!
//! In an iced app, reply through a channel that a `Subscription` or a `Task`
//! reads, not with a blocking `recv`. In async code, tokio's `spawn_blocking`
//! serves for a single call.
//!
//! # Errors never stop an app
//!
//! [`open`] always returns. [`Opened::database`] is `None` when there is no
//! usable database, and [`Opened::error`] says why.
//!
//! - **Damaged.** The file is moved to `state-damaged-1.db` (or the next free
//!   number) in the same folder, with SQLite's files that belong to it, and
//!   the app gets a new database. Nothing deletes the old one. Damage is a
//!   file that is not a database, a broken structure inside it, or a `-wal`
//!   file whose database is empty or gone. A failed read, a full disk, a
//!   missing permission, too little memory or a lock never moves the file, and
//!   neither does anything that could be one of these. Damage that appears
//!   while the app runs shows as an error from its queries, and the next start
//!   replaces the file.
//! - **Not readable or not writable.** The file stays as it is.
//! - **From a newer version of the app.** The file stays as it is.
//! - **A failed upgrade.** All changes of this start are undone.
//!
//! # Several processes
//!
//! Two processes of an app can use the database at once. It is in WAL mode,
//! and a write waits up to five seconds for another one. Read and then write
//! inside one [`transaction`](rusqlite::Connection::transaction); here it
//! takes the write lock when it starts, so nobody changes the rows in between.
//! For a transaction that only reads, use `transaction_with_behavior` with
//! `Deferred`.
//!
//! # Where the files are
//!
//! In `<app>/` in the Midgard state folder: `$MIDGARD_STATE_DIR`, else
//! `$XDG_STATE_HOME/midgard`, else `~/.local/state/midgard`. State can be
//! private, so the app's folder gets mode 0700 and the files of the database
//! 0600, also when they exist with a wider mode. `state.lock` in the folder
//! tells processes of the app that a database is in use, and notes a move that
//! is under way, so that the next start can finish it. Do not delete it while
//! the app runs.
//!
//! # Limits
//!
//! - An upgrade list that was reordered or edited cannot be noticed: the file
//!   holds only the number of upgrades it has had. A list that became shorter
//!   makes the file look newer than the app.
//! - The check at each [`open`] reads the whole file: under 0.1 seconds for
//!   100 MB that the system has in memory, longer from a slow disk. It does
//!   not compare indexes with their tables.
//! - An app with its own collations or functions registers them after
//!   [`open`]. If a table needs one, the check at the start cannot run and is
//!   left out: the database opens, and damage shows only in the app's queries.
//!   An upgrade step that needs one registers it first.
//! - State on a network file system is not safe with two machines at once.
//! - Another program that has the file open, such as the `sqlite3` tool, does
//!   not take part in `state.lock`. Close it before you start an app whose
//!   database is damaged.
//!
//! # Building
//!
//! SQLite is compiled from source into the app. That needs a C compiler
//! (`cc`) and makes the first build slower. The system does not need SQLite.

use std::io;
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub use rusqlite;
use rusqlite::{Connection, Transaction};

mod error;
mod files;
mod schema;

pub use error::StateError;
use files::{file_error, Files, Hold, Lock};

/// How long to wait for another process that holds a lock.
const WAIT: Duration = Duration::from_secs(5);

/// One step that changes an app's tables. See [`open`] for the rules.
pub type Upgrade = fn(&Transaction<'_>) -> rusqlite::Result<()>;

/// What [`open`] found.
#[derive(Debug)]
#[non_exhaustive]
pub struct Opened {
    /// The app's database. `None` means: run without saved state.
    pub database: Option<Database>,
    /// What went wrong, to show the user. There can be an error next to a
    /// database: a [`StateError::Damaged`] file that a new one replaced. Show
    /// it: later starts do not report it again.
    pub error: Option<StateError>,
}

/// An app's open database. Use it as a [`rusqlite::Connection`].
#[derive(Debug)]
pub struct Database {
    // Fields drop in order: the connection closes before the lock is given up.
    connection: Connection,
    /// Tells other processes that the file is in use, so that none of them
    /// moves it aside. When SQLite closes a file that was moved, it deletes
    /// the `-wal` file of the new one that took its place.
    _in_use: Lock,
}

impl Deref for Database {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        &self.connection
    }
}

impl DerefMut for Database {
    fn deref_mut(&mut self) -> &mut Connection {
        &mut self.connection
    }
}

/// Open the database of `app`, and make or upgrade it first if needed.
///
/// `app` is the name of its folder, such as `"files"`: no slash, not empty and
/// not `..`.
///
/// `upgrades` are all the steps from an empty database to the tables this
/// version of the app uses, oldest first. The file remembers how many it has
/// had, and only the later ones run, all in one transaction. If one fails or
/// the app is killed, the database is as it was before this call. For that:
///
/// - Never change, remove or reorder a step that was released. Add a new one.
/// - A step must not begin, commit or roll back.
///
/// Foreign keys are enforced, but not while the upgrades run, so a step can
/// replace a table that others refer to. Each step is checked at its end.
///
/// This call waits for the disk and for other processes; keep it off the UI
/// thread (see the [module docs](self)).
pub fn open(app: &str, upgrades: &[Upgrade]) -> Opened {
    match midgard_theme::paths::state_dir() {
        Some(dir) => open_in(dir, app, upgrades),
        None => Opened {
            database: None,
            error: Some(StateError::NoFolder),
        },
    }
}

/// Like [`open`], with `dir` as the Midgard state folder. For an app's own
/// tests.
pub fn open_in(dir: impl AsRef<Path>, app: &str, upgrades: &[Upgrade]) -> Opened {
    open_with(dir.as_ref(), app, upgrades, WAIT)
}

fn open_with(dir: &Path, app: &str, upgrades: &[Upgrade], wait: Duration) -> Opened {
    let mut moved_to = None;
    let result = Files::prepare(dir, app).and_then(|files| {
        let first = open_files(&files, upgrades, wait);
        if !matches!(first, Err(StateError::Damaged { .. })) {
            return first;
        }
        moved_to = replace_damaged(&files, upgrades.len(), wait)?;
        open_files(&files, upgrades, wait)
    });
    let (database, error) = match result {
        Ok(database) => (Some(database), None),
        Err(error) => (None, Some(error)),
    };
    let error = match moved_to {
        // Always tell the user, whatever happened after it.
        Some(to) => Some(StateError::Damaged {
            path: to.with_file_name("state.db"),
            moved_to: Some(to),
            then: error.map(Box::new),
        }),
        None => error,
    };
    Opened { database, error }
}

fn open_files(files: &Files, upgrades: &[Upgrade], wait: Duration) -> Result<Database, StateError> {
    let path = files.database();
    let lock = files.lock(Hold::Shared, wait)?.ok_or_else(|| {
        let message = "another process is replacing a damaged database";
        file_error(&path, io::Error::new(io::ErrorKind::TimedOut, message))
    })?;
    if lock.begun().map_err(|e| file_error(&path, e))?.is_some() {
        // A move was interrupted: a mover at work would not share the lock.
        return Err(StateError::Damaged {
            path,
            moved_to: None,
            then: None,
        });
    }
    files.make_private()?;
    let mut connection = schema::inspect(&path, upgrades.len(), wait)?;
    // Again for a new file. Nothing is in it yet, and SQLite gives its other
    // files the same mode.
    files.make_private()?;
    schema::prepare(&mut connection, &path, upgrades, wait)?;
    Ok(Database {
        connection,
        _in_use: lock,
    })
}

/// Move the damaged database aside. `None` if another process of the app did
/// that first.
fn replace_damaged(
    files: &Files,
    known: usize,
    wait: Duration,
) -> Result<Option<PathBuf>, StateError> {
    let path = files.database();
    let Some(alone) = files.lock(Hold::Alone, wait)? else {
        return Err(StateError::Damaged {
            path,
            moved_to: None,
            then: None,
        });
    };
    if alone.begun().map_err(|e| file_error(&path, e))?.is_some() {
        return files.move_aside(&alone).map(Some);
    }
    // Look again now that nobody else can: the file may be a new one.
    match schema::inspect(&path, known, wait) {
        Err(StateError::Damaged { .. }) => files.move_aside(&alone).map(Some),
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests;
