//! Checking a database and running the app's upgrades.

use std::ffi::c_int;
use std::io::{self, ErrorKind, Read};
use std::os::unix::fs::FileTypeExt as _;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use midgard_theme::open_without_waiting;
use rusqlite::config::DbConfig;
use rusqlite::{ffi, Connection, ErrorCode, Transaction, TransactionBehavior};

use super::files::{companion, file_error};
use super::{StateError, Upgrade};

/// Open the file and check it, without a change to it. `known` is the number
/// of upgrades the app has.
pub(super) fn inspect(path: &Path, known: usize, wait: Duration) -> Result<Connection, StateError> {
    let error = |source| sql_error(path, source);
    if has_lost_its_database(path).map_err(|source| file_error(path, source))? {
        return Err(damaged(path));
    }
    refuse_pipe_as_journal(path).map_err(|source| file_error(path, source))?;
    let conn = Connection::open(path).map_err(error)?;
    conn.busy_timeout(wait).map_err(error)?;
    // Closing would otherwise write a `-wal` file that is left into the
    // database, also into a damaged or a newer one.
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)
        .map_err(error)?;
    // First, because a newer SQLite may have written things this one would
    // call damage.
    let looked = version(&conn, path, known).and_then(|_| check(&conn, path));
    if let Err(StateError::Damaged { .. }) = looked {
        if let Some(code) = failed_call(&conn) {
            let message = io::Error::from_raw_os_error(code).to_string();
            return Err(error(failure(ffi::SQLITE_IOERR_READ, &message)));
        }
        if has_unused_journal(path).map_err(|source| file_error(path, source))? {
            let message = "the -journal file could not be used";
            return Err(error(failure(ffi::SQLITE_IOERR_READ, message)));
        }
    }
    looked.map(|()| conn)
}

/// The system's error for the last call that failed on the database or its
/// `-wal` file.
///
/// SQLite's own code does not tell: it turns a read that failed with `EIO`
/// into `SQLITE_CORRUPT`, on the idea that a broken disk breaks the file.
fn failed_call(conn: &Connection) -> Option<c_int> {
    let mut found: c_int = 0;
    let mut journal: *mut ffi::sqlite3_file = std::ptr::null_mut();
    // SAFETY: the handle is open for as long as `conn` lives, each operation
    // gets a pointer of the type that SQLite documents for it, and SQLite owns
    // the journal file while the connection is open. Without methods, that
    // file is not open.
    unsafe {
        let ask = |operation, to| {
            ffi::sqlite3_file_control(conn.handle(), c"main".as_ptr(), operation, to);
        };
        ask(ffi::SQLITE_FCNTL_LAST_ERRNO, (&raw mut found).cast());
        if found == 0 {
            ask(ffi::SQLITE_FCNTL_JOURNAL_POINTER, (&raw mut journal).cast());
            let methods = journal.as_ref().and_then(|file| file.pMethods.as_ref());
            if let Some(control) = methods.and_then(|methods| methods.xFileControl) {
                let to = (&raw mut found).cast();
                control(journal, ffi::SQLITE_FCNTL_LAST_ERRNO, to);
            }
        }
    }
    (found != 0).then_some(found)
}

/// Bring an inspected database up to date and make it ready for the app.
pub(super) fn prepare(
    conn: &mut Connection,
    path: &Path,
    upgrades: &[Upgrade],
    wait: Duration,
) -> Result<(), StateError> {
    let error = |source| sql_error(path, source);
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, false)
        .map_err(error)?;
    if conn.is_readonly("main").map_err(error)? {
        // SQLite opens such a file and then refuses every write.
        return Err(error(failure(
            ffi::SQLITE_READONLY,
            "the database cannot be written",
        )));
    }
    use_wal(conn, wait).map_err(error)?;
    // A transaction that reads first and writes later fails at once when
    // another process wrote in between; the busy timeout does not help there.
    conn.set_transaction_behavior(TransactionBehavior::Immediate);
    try_writing(conn, wait).map_err(error)?;
    if version(conn, path, upgrades.len())? < upgrades.len() {
        // With foreign keys on, replacing a table deletes the rows that refer
        // to it. This has no effect inside a transaction, so it comes first.
        conn.pragma_update(None, "foreign_keys", false)
            .map_err(error)?;
        upgrade(conn, path, upgrades)?;
    }
    conn.pragma_update(None, "foreign_keys", true)
        .map_err(error)
}

fn upgrade(conn: &mut Connection, path: &Path, upgrades: &[Upgrade]) -> Result<(), StateError> {
    let error = |source| sql_error(path, source);
    let tx = conn.transaction().map_err(error)?;
    // Read again under the write lock: another process may have been faster.
    let done = version(&tx, path, upgrades.len())?;
    for (index, step) in upgrades.iter().enumerate().skip(done) {
        // An error here is never damage: the file was just checked, and a step
        // may read another database, such as one from before Midgard.
        run(&tx, *step).map_err(|source| StateError::Upgrade {
            path: path.into(),
            number: index + 1,
            source: Arc::new(source),
        })?;
    }
    tx.pragma_update(None, "user_version", upgrades.len() as i32)
        .map_err(error)?;
    tx.commit().map_err(error)
}

fn run(tx: &Transaction<'_>, step: Upgrade) -> rusqlite::Result<()> {
    let fail = |code, message| Err(failure(code, message));
    step(tx)?;
    if tx.is_autocommit() {
        return fail(ffi::SQLITE_MISUSE, "the step ended the transaction");
    }
    if tx.prepare("PRAGMA foreign_key_check")?.exists([])? {
        let message = "a row refers to a row that does not exist";
        return fail(ffi::SQLITE_CONSTRAINT_FOREIGNKEY, message);
    }
    Ok(())
}

/// How many upgrades the file has had. An error if the app knows fewer.
fn version(conn: &Connection, path: &Path, known: usize) -> Result<usize, StateError> {
    let found: i32 = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|source| sql_error(path, source))?;
    match usize::try_from(found) {
        Ok(done) if done <= known => Ok(done),
        // A negative number is not from this module either.
        _ => Err(StateError::Newer {
            path: path.into(),
            found,
            known,
        }),
    }
}

/// Look for damage in the whole file. Opening alone reads only its start.
fn check(conn: &Connection, path: &Path) -> Result<(), StateError> {
    let found: String = match conn.query_row("PRAGMA quick_check", [], |row| row.get(0)) {
        Ok(found) => found,
        // The check itself does not work here, for example because a table uses
        // a collation that the app registers only after this. That says
        // nothing about the file.
        Err(rusqlite::Error::SqliteFailure(e, _))
            if e.extended_code.get() & 0xff == ffi::SQLITE_ERROR =>
        {
            return Ok(());
        }
        Err(source) => return Err(sql_error(path, source)),
    };
    // Broken structure is reported under this heading, in one row before
    // anything else. The other findings, such as a row that breaks a CHECK,
    // are about the app's data, and its file is still good.
    if !found.starts_with("*** in database") {
        return Ok(());
    }
    // A page that could not be read is in the same list. The pages under it
    // then count as lost, so nothing in the list is proof of damage.
    match found.lines().find(|line| is_failed_read(line)) {
        Some(line) => Err(sql_error(path, failure(ffi::SQLITE_IOERR_READ, line))),
        None => Err(damaged(path)),
    }
}

/// Whether a finding of `quick_check` says that SQLite did not get a page. It
/// does not always say why, so this may refuse to call real damage damage.
/// Then the file stays where it is, which is the safe side.
fn is_failed_read(finding: &str) -> bool {
    [
        "unable to get the page",
        "failed to get page",
        "Failed to read ptrmap key",
    ]
    .iter()
    .any(|text| finding.contains(text))
}

/// Whether a `-journal` file is left that SQLite has to undo a write with. It
/// does that before it looks at the database, and then the file is gone. So it
/// did not get that far, and it has closed the file, with the error.
pub(super) fn has_unused_journal(path: &Path) -> io::Result<bool> {
    let mut first = [0];
    match open_without_waiting(&companion(path, "-journal")) {
        // A finished one starts with a zero.
        Ok(mut file) => Ok(file.read(&mut first)? > 0 && first != [0]),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

/// Whether the database is empty or gone while its `-wal` file has something
/// in it. SQLite would take that for a new database and delete the `-wal`.
fn has_lost_its_database(path: &Path) -> io::Result<bool> {
    let size = |path: &Path| match std::fs::metadata(path) {
        Ok(found) if found.is_file() => Ok(Some(found.len())),
        Ok(_) => Ok(None),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Some(0)),
        Err(e) => Err(e),
    };
    // The `-wal` first: a new database gets it only after its own first page.
    let wal = size(&companion(path, "-wal"))?;
    Ok(wal > Some(0) && size(path)? == Some(0))
}

/// SQLite opens a `-journal` file that it finds by its name, and waits for a
/// writer when that is a named pipe. It takes no open file from here, so only
/// a pipe that appears after this look can still make it wait.
fn refuse_pipe_as_journal(path: &Path) -> io::Result<()> {
    match std::fs::metadata(companion(path, "-journal")) {
        Ok(found) if found.file_type().is_fifo() => {
            let message = "the -journal file is a named pipe";
            Err(io::Error::new(ErrorKind::InvalidInput, message))
        }
        Ok(_) => Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// Take the write lock and give it back. This finds a `-wal` file that cannot
/// be written.
fn try_writing(conn: &mut Connection, wait: Duration) -> rusqlite::Result<()> {
    conn.busy_timeout(Duration::ZERO)?;
    match conn.transaction().and_then(Transaction::rollback) {
        // Another process is writing, so writing works.
        Err(e) if e.sqlite_error_code() == Some(ErrorCode::DatabaseBusy) => {}
        result => result?,
    }
    conn.busy_timeout(wait)
}

fn use_wal(conn: &Connection, wait: Duration) -> rusqlite::Result<()> {
    let deadline = Instant::now() + wait;
    loop {
        // SQLite does not always wait by itself when two processes change the
        // mode of a new database at once.
        match conn.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(())) {
            Err(e)
                if e.sqlite_error_code() == Some(ErrorCode::DatabaseBusy)
                    && Instant::now() < deadline =>
            {
                std::thread::sleep(Duration::from_millis(10));
            }
            // A file system without WAL keeps the old mode. That is safe too,
            // only slower.
            result => return result,
        }
    }
}

fn damaged(path: &Path) -> StateError {
    StateError::Damaged {
        path: path.into(),
        moved_to: None,
        then: None,
    }
}

fn failure(code: c_int, message: &str) -> rusqlite::Error {
    rusqlite::Error::SqliteFailure(ffi::Error::new(code), Some(message.into()))
}

/// Only these two codes can mean damage. Busy, full, read-only and no
/// permission have their own. A failed read can hide behind them: see
/// [`failed_call`] and `replace_damaged`.
fn sql_error(path: &Path, source: rusqlite::Error) -> StateError {
    match source.sqlite_error_code() {
        Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => damaged(path),
        _ => StateError::Database {
            path: path.into(),
            source: Arc::new(source),
        },
    }
}
