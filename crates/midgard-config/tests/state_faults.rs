//! What `state::open` does when the system fails under it: reads, locks,
//! shared memory and memory. None of that is damage, so no file may move and
//! no row may be lost.
//!
//! One test, in a process of its own, because it changes SQLite for the whole
//! process: every file goes through a layer that can fail on demand.
#![cfg(feature = "state")]

use std::ffi::{c_char, c_int, c_void, CStr};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering::SeqCst};
use std::sync::OnceLock;

use midgard_config::state::rusqlite::config::DbConfig;
use midgard_config::state::rusqlite::{ffi, Connection};
use midgard_config::state::{self, Opened, StateError, Upgrade};

const ROWS: i64 = 200;
const UPGRADES: &[Upgrade] = &[|tx| {
    tx.execute_batch(
        "CREATE TABLE note (id INTEGER PRIMARY KEY, text TEXT);
         CREATE INDEX by_text ON note (text);
         CREATE TABLE gone (text TEXT);",
    )
}];

// ---- the layer ----

/// Which calls to SQLite's file layer fail.
static KIND: AtomicUsize = AtomicUsize::new(NONE);
/// Only calls for this offset in the database (reads), or -1 for all.
static OFFSET: AtomicI64 = AtomicI64::new(-1);
/// How many calls still work.
static WORKING: AtomicI64 = AtomicI64::new(0);
/// Whether calls work again after one failure.
static ONCE: AtomicBool = AtomicBool::new(false);
static FAILURES: AtomicUsize = AtomicUsize::new(0);

const NONE: usize = 0;
const READ: usize = 1;
const LOCK: usize = 2;
const SHM_MAP: usize = 3;
const SHM_LOCK: usize = 4;
const WRITE: usize = 5;

fn fails(kind: usize, offset: i64) -> bool {
    let only = OFFSET.load(SeqCst);
    if KIND.load(SeqCst) != kind || (only >= 0 && only != offset) {
        return false;
    }
    if WORKING.fetch_sub(1, SeqCst) > 0 {
        return false;
    }
    FAILURES.fetch_add(1, SeqCst);
    if ONCE.load(SeqCst) {
        KIND.store(NONE, SeqCst);
    }
    true
}

type XOpen = unsafe extern "C" fn(
    *mut ffi::sqlite3_vfs,
    *const c_char,
    *mut ffi::sqlite3_file,
    c_int,
    *mut c_int,
) -> c_int;

static REAL_OPEN: OnceLock<XOpen> = OnceLock::new();

/// The methods of one open file. SQLite sees the first part.
#[repr(C)]
struct Methods {
    layer: ffi::sqlite3_io_methods,
    real: ffi::sqlite3_io_methods,
}

/// The system's own methods for a file that `open` below has opened.
unsafe fn real(file: *mut ffi::sqlite3_file) -> &'static ffi::sqlite3_io_methods {
    &(*(*file).pMethods.cast::<Methods>()).real
}

unsafe extern "C" fn open(
    vfs: *mut ffi::sqlite3_vfs,
    name: *const c_char,
    file: *mut ffi::sqlite3_file,
    flags: c_int,
    out: *mut c_int,
) -> c_int {
    let code = REAL_OPEN.get().unwrap()(vfs, name, file, flags, out);
    if code == ffi::SQLITE_OK && !(*file).pMethods.is_null() {
        let real = *(*file).pMethods;
        let mut layer = real;
        layer.xRead = Some(read);
        layer.xWrite = Some(write);
        layer.xLock = Some(lock);
        // Only a database has shared memory.
        layer.xShmMap = real.xShmMap.and(Some(shm_map));
        layer.xShmLock = real.xShmLock.and(Some(shm_lock));
        // Never freed: the test ends soon.
        (*file).pMethods = Box::into_raw(Box::new(Methods { layer, real })).cast();
    }
    code
}

unsafe extern "C" fn read(
    file: *mut ffi::sqlite3_file,
    to: *mut c_void,
    amount: c_int,
    offset: i64,
) -> c_int {
    if fails(READ, offset) {
        return ffi::SQLITE_IOERR_READ;
    }
    real(file).xRead.unwrap()(file, to, amount, offset)
}

unsafe extern "C" fn write(
    file: *mut ffi::sqlite3_file,
    from: *const c_void,
    amount: c_int,
    offset: i64,
) -> c_int {
    if fails(WRITE, offset) {
        return ffi::SQLITE_FULL;
    }
    real(file).xWrite.unwrap()(file, from, amount, offset)
}

unsafe extern "C" fn lock(file: *mut ffi::sqlite3_file, level: c_int) -> c_int {
    if fails(LOCK, 0) {
        return ffi::SQLITE_IOERR_LOCK;
    }
    real(file).xLock.unwrap()(file, level)
}

unsafe extern "C" fn shm_map(
    file: *mut ffi::sqlite3_file,
    page: c_int,
    size: c_int,
    extend: c_int,
    out: *mut *mut c_void,
) -> c_int {
    if fails(SHM_MAP, 0) {
        return ffi::SQLITE_IOERR_SHMMAP;
    }
    real(file).xShmMap.unwrap()(file, page, size, extend, out)
}

unsafe extern "C" fn shm_lock(
    file: *mut ffi::sqlite3_file,
    offset: c_int,
    n: c_int,
    flags: c_int,
) -> c_int {
    // Giving up a lock does not fail.
    if flags & ffi::SQLITE_SHM_LOCK != 0 && fails(SHM_LOCK, 0) {
        return ffi::SQLITE_IOERR_SHMLOCK;
    }
    real(file).xShmLock.unwrap()(file, offset, n, flags)
}

fn install() {
    // SAFETY: before any other use of SQLite in this process. The copy keeps
    // every function of the system's layer except `xOpen`, and it is never
    // freed.
    unsafe {
        assert_eq!(ffi::sqlite3_initialize(), ffi::SQLITE_OK);
        let mut vfs = *ffi::sqlite3_vfs_find(std::ptr::null());
        REAL_OPEN.set(vfs.xOpen.unwrap()).unwrap();
        vfs.xOpen = Some(open);
        vfs.zName = c"faults".as_ptr();
        vfs.pNext = std::ptr::null_mut();
        let vfs = Box::leak(Box::new(vfs));
        assert_eq!(ffi::sqlite3_vfs_register(vfs, 1), ffi::SQLITE_OK);
        let name = CStr::from_ptr((*ffi::sqlite3_vfs_find(std::ptr::null())).zName);
        assert_eq!(name, c"faults");
    }
}

// ---- the test ----

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        // SQLite may leave this one after a failure; it holds no data.
        .filter(|name| name != "state.db-shm")
        .collect();
    names.sort();
    names
}

/// A failure is an error or it did no harm, but it is never damage.
fn assert_no_damage(opened: &Opened, folder: &Path, what: &str) {
    let error = &opened.error;
    assert!(
        matches!(error, None | Some(StateError::Database { .. })),
        "{what}: {error:?}"
    );
    assert_eq!(opened.database.is_none(), error.is_some(), "{what}");
    let names = names(folder);
    assert!(
        !names.iter().any(|name| name.contains("damaged")),
        "{what}: {names:?}"
    );
}

fn assert_rows(dir: &Path, what: &str) {
    let opened = state::open_in(dir, "app", UPGRADES);
    assert!(opened.error.is_none(), "{what}: {:?}", opened.error);
    assert_eq!(rows(&opened.database.unwrap()), ROWS, "{what}");
}

fn rows(db: &Connection) -> i64 {
    db.query_row("SELECT count(*) FROM note", [], |row| row.get(0))
        .unwrap()
}

/// Rows with overflow pages, an index, inner pages and a list of free pages.
/// With `in_wal`, part of it is only in the `-wal` file.
fn make(dir: &Path, in_wal: bool) {
    let _ = fs::remove_dir_all(dir);
    let opened = state::open_in(dir, "app", UPGRADES);
    assert!(opened.error.is_none(), "{:?}", opened.error);
    let mut db = opened.database.unwrap();
    let fill = |tx: &Connection, table: &str, rows: i64| {
        for i in 0..rows {
            let text = format!("{i}-{}", "x".repeat(6000));
            tx.execute(&format!("INSERT INTO {table} (text) VALUES (?1)"), [text])
                .unwrap();
        }
    };
    let tx = db.transaction().unwrap();
    fill(&tx, "note", ROWS / 2);
    fill(&tx, "gone", 50);
    tx.execute_batch("DELETE FROM gone").unwrap();
    tx.commit().unwrap();
    db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
        .unwrap();
    fill(&db, "note", ROWS / 2);
    if in_wal {
        db.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)
            .unwrap();
    }
}

#[test]
fn a_failure_of_the_system_is_never_damage() {
    install();
    let dir = std::env::temp_dir().join(format!("midgard-state-faults-{}", std::process::id()));
    let folder = dir.join("app");
    let database = folder.join("state.db");

    // Every page of the database in turn, for as long as the error lasts.
    make(&dir, false);
    let before = fs::read(&database).unwrap();
    for offset in (0..before.len() as i64).step_by(4096) {
        let what = format!("read at {offset}");
        FAILURES.store(0, SeqCst);
        OFFSET.store(offset, SeqCst);
        WORKING.store(0, SeqCst);
        KIND.store(READ, SeqCst);
        let opened = state::open_in(&dir, "app", UPGRADES);
        KIND.store(NONE, SeqCst);
        assert_no_damage(&opened, &folder, &what);
        // SQLite does not read the inside of a free page.
        assert_eq!(opened.error.is_some(), FAILURES.load(SeqCst) > 0, "{what}");
        drop(opened);
        assert!(fs::read(&database).unwrap() == before, "{what}");
    }
    OFFSET.store(-1, SeqCst);
    assert_rows(&dir, "after the failed reads");

    // Every call in turn, once and for good, with and without a `-wal` file.
    for in_wal in [false, true] {
        for kind in [READ, LOCK, SHM_MAP, SHM_LOCK, WRITE] {
            for once in [true, false] {
                make(&dir, in_wal);
                let mut working = 0;
                loop {
                    let what = format!("kind {kind}, once {once}, wal {in_wal}, call {working}");
                    FAILURES.store(0, SeqCst);
                    ONCE.store(once, SeqCst);
                    WORKING.store(working, SeqCst);
                    KIND.store(kind, SeqCst);
                    let opened = state::open_in(&dir, "app", UPGRADES);
                    KIND.store(NONE, SeqCst);
                    assert_no_damage(&opened, &folder, &what);
                    if FAILURES.load(SeqCst) == 0 {
                        break;
                    }
                    // Keep the `-wal` file for the next round.
                    if let Some(db) = &opened.database {
                        db.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, in_wal)
                            .unwrap();
                    }
                    // Many reads are alike; the first ones differ.
                    working += if working < 60 { 1 } else { 17 };
                }
                ONCE.store(false, SeqCst);
                assert_rows(
                    &dir,
                    &format!("after kind {kind}, once {once}, wal {in_wal}"),
                );
            }
        }
    }

    // The same while the database is made: what is left is a database that
    // the next start can finish.
    for kind in [READ, LOCK, SHM_MAP, SHM_LOCK, WRITE] {
        for once in [true, false] {
            for working in 0.. {
                let what = format!("new, kind {kind}, once {once}, call {working}");
                let _ = fs::remove_dir_all(&dir);
                FAILURES.store(0, SeqCst);
                ONCE.store(once, SeqCst);
                WORKING.store(working, SeqCst);
                KIND.store(kind, SeqCst);
                let opened = state::open_in(&dir, "app", UPGRADES);
                let failures = FAILURES.load(SeqCst);
                let error = opened.error;
                drop(opened.database);
                KIND.store(NONE, SeqCst);
                assert!(
                    matches!(
                        error,
                        None | Some(StateError::Database { .. } | StateError::Upgrade { .. })
                    ),
                    "{what}: {error:?}"
                );
                let next = state::open_in(&dir, "app", UPGRADES);
                assert!(next.error.is_none(), "{what}, next: {:?}", next.error);
                if failures == 0 {
                    break;
                }
            }
        }
    }

    // Too little memory.
    make(&dir, false);
    let mut refused = 0;
    for kib in (0..4096).step_by(8) {
        // SAFETY: plain calls; 0 takes the limit away.
        let opened = unsafe {
            ffi::sqlite3_hard_heap_limit64(ffi::sqlite3_memory_used() + 1 + kib * 1024);
            let opened = state::open_in(&dir, "app", UPGRADES);
            ffi::sqlite3_hard_heap_limit64(0);
            opened
        };
        assert_no_damage(&opened, &folder, &format!("{kib} KiB"));
        if opened.error.is_none() {
            break;
        }
        refused += 1;
    }
    assert!((1..512).contains(&refused), "{refused}");
    assert_rows(&dir, "after too little memory");

    let _ = fs::remove_dir_all(&dir);
}
