//! What `state::open` does when the system fails under it: reads, locks,
//! shared memory and memory. None of that is damage, so no file may move and
//! no row may be lost.
//!
//! One test, in a process of its own, because it changes SQLite and the system
//! calls for the whole process. Reads fail in the system's own `read` and
//! `pread`, so SQLite and the crate see the same bad disk, and SQLite makes of
//! it what it makes of a real one. The other calls fail in a layer under
//! SQLite.
#![cfg(feature = "state")]

use std::ffi::{c_char, c_int, c_void, CStr};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering::SeqCst};
use std::sync::OnceLock;
use std::time::Instant;

use midgard_config::state::rusqlite::config::DbConfig;
use midgard_config::state::rusqlite::{ffi, Connection};
use midgard_config::state::{self, Opened, StateError, Upgrade};

const ROWS: i64 = 60;
const UPGRADES: &[Upgrade] = &[|tx| {
    tx.execute_batch(
        "CREATE TABLE note (id INTEGER PRIMARY KEY, text TEXT);
         CREATE INDEX by_text ON note (text);
         CREATE TABLE gone (text TEXT);",
    )?;
    // SQLite reads the schema before anything else. This one fills several
    // pages.
    for n in 0..100 {
        tx.execute_batch(&format!(
            "CREATE TABLE more_{n} (first_column, second_column)"
        ))?;
    }
    Ok(())
}];

// ---- the layer ----

/// Which calls fail.
static KIND: AtomicUsize = AtomicUsize::new(NONE);
/// Reads fail only in this file, an index in `FILES`, or `FILES.len()` for all.
static FILE: AtomicUsize = AtomicUsize::new(FILES.len());
/// Reads fail only in the block that starts here, or -1 for all.
static OFFSET: AtomicI64 = AtomicI64::new(-1);
/// Whether only SQLite's reads fail, as on a disk that works now and then.
static ONLY_SQLITE: AtomicBool = AtomicBool::new(false);
/// With more than 1, only one in so many calls fails.
static ONE_IN: AtomicI64 = AtomicI64::new(1);
/// How many calls still work.
static WORKING: AtomicI64 = AtomicI64::new(0);
/// Whether calls work again after one failure.
static ONCE: AtomicBool = AtomicBool::new(false);
static FAILURES: AtomicUsize = AtomicUsize::new(0);

const FILES: [&str; 4] = [
    "state.db",
    "state.db-wal",
    "state.db-journal",
    "state.db-shm",
];
const BLOCK: i64 = 4096;

const NONE: usize = 0;
const READ: usize = 1;
const LOCK: usize = 2;
const SHM_MAP: usize = 3;
const SHM_LOCK: usize = 4;
const WRITE: usize = 5;

fn fails(kind: usize) -> bool {
    if KIND.load(SeqCst) != kind {
        return false;
    }
    let working = WORKING.fetch_sub(1, SeqCst);
    if working > 0 || working % ONE_IN.load(SeqCst) != 0 {
        return false;
    }
    FAILURES.fetch_add(1, SeqCst);
    if ONCE.load(SeqCst) {
        KIND.store(NONE, SeqCst);
    }
    true
}

#[repr(C)]
struct IoVec {
    to: *mut c_void,
    amount: usize,
}

extern "C" {
    fn readv(fd: c_int, to: *const IoVec, count: c_int) -> isize;
    fn preadv64(fd: c_int, to: *const IoVec, count: c_int, offset: i64) -> isize;
    fn lseek64(fd: c_int, offset: i64, from: c_int) -> i64;
    fn __errno_location() -> *mut c_int;
}

/// How much of a read the disk gives before the bad block, or `None` for an
/// error. As from a real disk, a read that starts earlier ends at the block.
fn readable(fd: c_int, amount: usize, offset: i64) -> Option<usize> {
    if KIND.load(SeqCst) != READ {
        return Some(amount);
    }
    let path = fs::read_link(format!("/proc/self/fd/{fd}")).unwrap_or_default();
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    match FILES.get(FILE.load(SeqCst)) {
        Some(file) if name != *file => return Some(amount),
        None if !name.starts_with("state.") => return Some(amount),
        _ => {}
    }
    let bad = OFFSET.load(SeqCst);
    if bad >= 0 && (offset >= bad + BLOCK || offset + amount as i64 <= bad) {
        return Some(amount);
    }
    if offset < bad {
        return Some((bad - offset) as usize);
    }
    (!fails(READ)).then_some(amount)
}

const EIO: c_int = 5;

/// Takes the place of the system's function: the Rust library reads with it.
#[no_mangle]
unsafe extern "C" fn read(fd: c_int, to: *mut c_void, amount: usize) -> isize {
    let readable = if KIND.load(SeqCst) == READ && !ONLY_SQLITE.load(SeqCst) {
        readable(fd, amount, lseek64(fd, 0, 1))
    } else {
        Some(amount)
    };
    match readable {
        Some(amount) => readv(fd, &IoVec { to, amount }, 1),
        None => {
            *__errno_location() = EIO;
            -1
        }
    }
}

/// The same for SQLite, which reads with one of these two.
#[no_mangle]
unsafe extern "C" fn pread64(fd: c_int, to: *mut c_void, amount: usize, offset: i64) -> isize {
    match readable(fd, amount, offset) {
        Some(amount) => preadv64(fd, &IoVec { to, amount }, 1, offset),
        None => {
            *__errno_location() = EIO;
            -1
        }
    }
}

#[no_mangle]
unsafe extern "C" fn pread(fd: c_int, to: *mut c_void, amount: usize, offset: i64) -> isize {
    pread64(fd, to, amount, offset)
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

unsafe extern "C" fn write(
    file: *mut ffi::sqlite3_file,
    from: *const c_void,
    amount: c_int,
    offset: i64,
) -> c_int {
    if fails(WRITE) {
        return ffi::SQLITE_FULL;
    }
    real(file).xWrite.unwrap()(file, from, amount, offset)
}

unsafe extern "C" fn lock(file: *mut ffi::sqlite3_file, level: c_int) -> c_int {
    if fails(LOCK) {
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
    if fails(SHM_MAP) {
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
    if flags & ffi::SQLITE_SHM_LOCK != 0 && fails(SHM_LOCK) {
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
        matches!(
            error,
            None | Some(StateError::Database { .. } | StateError::File { .. })
        ),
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
    fill(&tx, "gone", 15);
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

/// A database from a file system without WAL, left by a crash in the middle of
/// a write: some pages are already changed, and the journal has the old ones.
fn make_with_journal(dir: &Path, _: bool) {
    make(dir, false);
    let folder = dir.join("app");
    let database = folder.join("state.db");
    let conn = Connection::open(&database).unwrap();
    conn.execute_batch(
        "PRAGMA journal_mode = DELETE; PRAGMA cache_size = 5;
         BEGIN; UPDATE note SET text = 'changed' || text;",
    )
    .unwrap();
    let files = read_files(&folder);
    conn.execute_batch("ROLLBACK").unwrap();
    drop(conn);
    write_files(&folder, &files);
}

fn read_files(folder: &Path) -> Vec<(String, Vec<u8>)> {
    let entries = fs::read_dir(folder).unwrap();
    let mut files: Vec<_> = entries
        .map(|entry| {
            let entry = entry.unwrap();
            let name = entry.file_name().into_string().unwrap();
            (name, fs::read(entry.path()).unwrap())
        })
        .collect();
    files.sort();
    files
}

/// Make the folder hold these files and no others.
fn write_files(folder: &Path, files: &[(String, Vec<u8>)]) {
    fs::remove_dir_all(folder).unwrap();
    fs::create_dir_all(folder).unwrap();
    for (name, bytes) in files {
        fs::write(folder.join(name), bytes).unwrap();
    }
}

/// Removes the folder at the end, also when the test fails.
struct Removed(PathBuf);

impl Drop for Removed {
    fn drop(&mut self) {
        // Or the calls that remove it could fail too.
        KIND.store(NONE, SeqCst);
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_failure_of_the_system_is_never_damage() {
    install();
    let dir = std::env::temp_dir().join(format!("midgard-state-faults-{}", std::process::id()));
    let _removed = Removed(dir.clone());
    let folder = dir.join("app");

    // Every block of every file in turn, for as long as the error lasts.
    for (file, fixture) in [
        ("state.db", make as fn(&Path, bool)),
        ("state.db-wal", make),
        ("state.db-shm", make),
        ("state.db-journal", make_with_journal),
        ("state.db", make_with_journal),
    ] {
        fixture(&dir, file != "state.db");
        let files = read_files(&folder);
        FILE.store(FILES.iter().position(|f| *f == file).unwrap(), SeqCst);
        let size = fs::metadata(folder.join(file)).unwrap().len() as i64;
        assert!(size > BLOCK, "{file}: {size}");
        let mut refused = 0;
        for offset in (0..size).step_by(BLOCK as usize) {
            for only_sqlite in [false, true] {
                let what = format!("{file} at {offset}, only SQLite: {only_sqlite}");
                write_files(&folder, &files);
                FAILURES.store(0, SeqCst);
                OFFSET.store(offset, SeqCst);
                ONLY_SQLITE.store(only_sqlite, SeqCst);
                WORKING.store(0, SeqCst);
                KIND.store(READ, SeqCst);
                let started = Instant::now();
                let opened = state::open_in(&dir, "app", UPGRADES);
                KIND.store(NONE, SeqCst);
                assert_no_damage(&opened, &folder, &what);
                // SQLite does not read the inside of a free page.
                assert_eq!(opened.error.is_some(), FAILURES.load(SeqCst) > 0, "{what}");
                assert!(started.elapsed().as_secs() < 4, "{what}: it waited");
                refused += usize::from(opened.error.is_some());
                drop(opened);
                assert_rows(&dir, &what);
            }
        }
        // SQLite reads shared memory without a system call.
        assert_eq!(refused > 0, file != "state.db-shm", "{file}");
    }
    FILE.store(FILES.len(), SeqCst);
    OFFSET.store(-1, SeqCst);

    // A disk on which one in so many reads fails, whoever reads.
    for only_sqlite in [false, true] {
        ONLY_SQLITE.store(only_sqlite, SeqCst);
        for fixture in [make as fn(&Path, bool), make_with_journal] {
            fixture(&dir, true);
            let files = read_files(&folder);
            for one_in in (2..60).chain((60..600).step_by(23)) {
                for first in [0, one_in / 2] {
                    let what = format!("one in {one_in} from {first}, only SQLite: {only_sqlite}");
                    write_files(&folder, &files);
                    ONE_IN.store(one_in, SeqCst);
                    WORKING.store(first, SeqCst);
                    KIND.store(READ, SeqCst);
                    let opened = state::open_in(&dir, "app", UPGRADES);
                    KIND.store(NONE, SeqCst);
                    assert_no_damage(&opened, &folder, &what);
                    drop(opened);
                    assert_rows(&dir, &what);
                }
            }
        }
    }
    ONE_IN.store(1, SeqCst);
    ONLY_SQLITE.store(false, SeqCst);

    // A damaged database stays too while any of its files cannot be read, and
    // moves when they can.
    for file in FILES {
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&folder).unwrap();
        for name in FILES {
            // The zero makes it a finished journal, which SQLite leaves alone.
            fs::write(folder.join(name), "\0no database".repeat(900)).unwrap();
        }
        let before = read_files(&folder);
        FILE.store(FILES.iter().position(|f| *f == file).unwrap(), SeqCst);
        // A block that SQLite does not come to: it stops at the first page.
        OFFSET.store(BLOCK, SeqCst);
        KIND.store(READ, SeqCst);
        let opened = state::open_in(&dir, "app", UPGRADES);
        KIND.store(NONE, SeqCst);
        assert!(
            matches!(opened.error, Some(StateError::File { .. })),
            "{file}: {:?}",
            opened.error
        );
        let after = read_files(&folder);
        for ((name, before), (_, after)) in before.iter().zip(&after) {
            // SQLite makes the shared memory anew by itself.
            assert!(before == after || name == "state.db-shm", "{file}: {name}");
        }
        let opened = state::open_in(&dir, "app", UPGRADES);
        assert!(
            matches!(
                opened.error,
                Some(StateError::Damaged {
                    moved_to: Some(_),
                    then: None,
                    ..
                })
            ),
            "{file}: {:?}",
            opened.error
        );
    }
    FILE.store(FILES.len(), SeqCst);
    OFFSET.store(-1, SeqCst);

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
                        None | Some(
                            StateError::Database { .. }
                                | StateError::Upgrade { .. }
                                | StateError::File { .. }
                        )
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
}
