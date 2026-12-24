//! Checking a database and running the app's upgrades.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rusqlite::config::DbConfig;
use rusqlite::{ffi, Connection, ErrorCode, Transaction, TransactionBehavior};

use super::{StateError, Upgrade};

/// Open the file and check it, without a change to it. `known` is the number
/// of upgrades the app has.
pub(super) fn inspect(path: &Path, known: usize, wait: Duration) -> Result<Connection, StateError> {
    let error = |source| sql_error(path, source);
    let conn = Connection::open(path).map_err(error)?;
    conn.busy_timeout(wait).map_err(error)?;
    // Closing would otherwise write a `-wal` file that is left into the
    // database, also into a damaged or a newer one.
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)
        .map_err(error)?;
    // First, because a newer SQLite may have written things this one would
    // call damage.
    version(&conn, path, known)?;
    check(&conn, path)?;
    Ok(conn)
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
    use_wal(conn, wait).map_err(error)?;
    // A transaction that reads first and writes later fails at once when
    // another process wrote in between; the busy timeout does not help there.
    conn.set_transaction_behavior(TransactionBehavior::Immediate);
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
    let fail = |code, message: &str| {
        let error = ffi::Error::new(code);
        Err(rusqlite::Error::SqliteFailure(error, Some(message.into())))
    };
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
    let found: String = conn
        .query_row("PRAGMA quick_check(1)", [], |row| row.get(0))
        .map_err(|source| sql_error(path, source))?;
    // Broken structure is reported under this heading, before anything else.
    // The other findings, such as a row that breaks a CHECK, are about the
    // app's data, and its file is still good.
    if found.starts_with("*** in database") {
        return Err(damaged(path));
    }
    Ok(())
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
    }
}

/// Only these two codes mean damage. Busy, full, read-only, no permission and
/// a failing disk have their own.
fn sql_error(path: &Path, source: rusqlite::Error) -> StateError {
    match source.sqlite_error_code() {
        Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => damaged(path),
        _ => StateError::Database {
            path: path.into(),
            source: Arc::new(source),
        },
    }
}
