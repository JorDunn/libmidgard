use std::fs;
use std::os::unix::fs::PermissionsExt;

use rusqlite::config::DbConfig;

use super::*;
use crate::testing::Tmp;

const NOTES: Upgrade = |tx| tx.execute_batch("CREATE TABLE note (text TEXT NOT NULL)");
const SHORT_WAIT: Duration = Duration::from_millis(50);

fn open_app(tmp: &Tmp, upgrades: &[Upgrade]) -> Opened {
    open_with(tmp.as_ref(), "app", upgrades, SHORT_WAIT)
}

/// Open a database that must be fine.
fn good(tmp: &Tmp, upgrades: &[Upgrade]) -> Database {
    let opened = open_app(tmp, upgrades);
    assert!(opened.error.is_none(), "{:?}", opened.error);
    opened.database.unwrap()
}

/// The error of a database that must not open.
fn refused(tmp: &Tmp, upgrades: &[Upgrade]) -> StateError {
    let opened = open_app(tmp, upgrades);
    assert!(opened.database.is_none());
    opened.error.unwrap()
}

fn add(db: &Connection, text: &str) {
    db.execute("INSERT INTO note VALUES (?1)", [text]).unwrap();
}

fn notes(db: &Connection) -> Vec<String> {
    let mut query = db.prepare("SELECT text FROM note ORDER BY rowid").unwrap();
    let rows = query.query_map([], |row| row.get(0)).unwrap();
    rows.collect::<Result<_, _>>().unwrap()
}

fn names(tmp: &Tmp) -> Vec<String> {
    let entries = fs::read_dir(tmp.path("app")).unwrap();
    let mut names: Vec<String> = entries
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
fn a_row_is_still_there_after_the_next_open() {
    let tmp = Tmp::new();
    add(&good(&tmp, &[NOTES]), "one");
    assert_eq!(notes(&good(&tmp, &[NOTES])), ["one"]);
    assert_eq!(names(&tmp), ["state.db", "state.lock"]);
}

#[test]
fn new_folders_and_files_are_private() {
    let tmp = Tmp::new();
    let dir = tmp.path("state/midgard");
    let opened = open_with(&dir, "app", &[NOTES], SHORT_WAIT);
    add(opened.database.as_ref().unwrap(), "private");
    for folder in ["state", "state/midgard", "state/midgard/app"] {
        assert_eq!(mode(&tmp.path(folder)), 0o700, "{folder}");
    }
    for file in ["state.db", "state.db-wal", "state.db-shm", "state.lock"] {
        assert_eq!(mode(&dir.join("app").join(file)), 0o600, "{file}");
    }
}

#[test]
fn an_existing_wide_mode_is_narrowed() {
    let tmp = Tmp::new();
    let db = good(&tmp, &[NOTES]);
    add(&db, "private");
    let set = |rel: &str, mode| {
        fs::set_permissions(tmp.path(rel), fs::Permissions::from_mode(mode)).unwrap();
    };
    let files = ["app/state.db", "app/state.db-wal", "app/state.db-shm"];
    set("app", 0o755);
    files.iter().for_each(|file| set(file, 0o644));

    let _second = good(&tmp, &[NOTES]);

    assert_eq!(mode(&tmp.path("app")), 0o700);
    for file in files {
        assert_eq!(mode(&tmp.path(file)), 0o600, "{file}");
    }
}

#[test]
fn a_name_that_is_not_one_folder_is_refused() {
    let tmp = Tmp::new();
    let dir = tmp.path("state");
    for name in ["", ".", "..", "a/b", "/etc", "a/", "../x", "a\0b"] {
        let opened = open_with(&dir, name, &[NOTES], SHORT_WAIT);
        assert!(opened.database.is_none(), "{name:?}");
        assert!(
            matches!(opened.error, Some(StateError::AppName { .. })),
            "{name:?}"
        );
    }
    assert!(!dir.exists());
}

#[test]
fn each_upgrade_runs_once_and_in_order() {
    let tmp = Tmp::new();
    let first: Upgrade = |tx| tx.execute_batch("INSERT INTO note VALUES ('first')");
    let second: Upgrade = |tx| tx.execute_batch("INSERT INTO note VALUES ('second')");
    drop(good(&tmp, &[NOTES, first]));
    drop(good(&tmp, &[NOTES, first]));
    let db = good(&tmp, &[NOTES, first, second]);
    assert_eq!(notes(&db), ["first", "second"]);
}

#[test]
fn a_failed_upgrade_leaves_the_database_as_it_was() {
    let tmp = Tmp::new();
    add(&good(&tmp, &[NOTES]), "kept");
    let works: Upgrade = |tx| tx.execute_batch("ALTER TABLE note ADD COLUMN pinned");
    let fails: Upgrade = |tx| tx.execute_batch("DELETE FROM note; SELECT * FROM missing");

    let error = refused(&tmp, &[NOTES, works, fails]);

    assert!(
        matches!(error, StateError::Upgrade { number: 3, .. }),
        "{error:?}"
    );
    // The version of the app from before the upgrade still opens it, and the
    // upgrade that worked can run again.
    assert_eq!(notes(&good(&tmp, &[NOTES])), ["kept"]);
    assert_eq!(notes(&good(&tmp, &[NOTES, works])), ["kept"]);
}

#[test]
fn an_upgrade_that_ends_the_transaction_is_an_error() {
    let tmp = Tmp::new();
    let error = refused(&tmp, &[|tx| tx.execute_batch("COMMIT")]);
    assert!(
        matches!(error, StateError::Upgrade { number: 1, .. }),
        "{error:?}"
    );
}

const PARENT_AND_CHILD: Upgrade = |tx| {
    tx.execute_batch(
        "CREATE TABLE app (id INTEGER PRIMARY KEY);
         CREATE TABLE note (
             text TEXT NOT NULL,
             app_id INTEGER REFERENCES app (id) ON DELETE CASCADE
         );
         INSERT INTO app VALUES (1);
         INSERT INTO note VALUES ('kept', 1);",
    )
};

#[test]
fn an_upgrade_can_replace_a_table_that_others_refer_to() {
    let tmp = Tmp::new();
    drop(good(&tmp, &[PARENT_AND_CHILD]));
    let replace: Upgrade = |tx| {
        tx.execute_batch(
            "CREATE TABLE new_app (id INTEGER PRIMARY KEY, name TEXT);
             INSERT INTO new_app (id) SELECT id FROM app;
             DROP TABLE app;
             ALTER TABLE new_app RENAME TO app;",
        )
    };
    let db = good(&tmp, &[PARENT_AND_CHILD, replace]);
    assert_eq!(notes(&db), ["kept"]);
    // Foreign keys count again after the upgrades.
    let orphan = db.execute("INSERT INTO note VALUES ('orphan', 2)", []);
    assert!(orphan.is_err());
}

#[test]
fn an_upgrade_that_breaks_a_reference_is_undone() {
    let tmp = Tmp::new();
    let breaks: Upgrade = |tx| tx.execute_batch("DELETE FROM app");
    let error = refused(&tmp, &[PARENT_AND_CHILD, breaks]);
    assert!(
        matches!(error, StateError::Upgrade { number: 2, .. }),
        "{error:?}"
    );
}

#[test]
fn a_newer_database_is_left_untouched() {
    let tmp = Tmp::new();
    let newer: &[Upgrade] = &[NOTES, |tx| tx.execute_batch("CREATE TABLE more (x)")];
    let db = good(&tmp, newer);
    // Leave a `-wal` file behind, as a crash of the newer app does.
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)
        .unwrap();
    add(&db, "from the newer app");
    drop(db);
    let read = || ["app/state.db", "app/state.db-wal"].map(|f| fs::read(tmp.path(f)).unwrap());
    let before = read();

    let error = refused(&tmp, &[NOTES]);

    assert!(
        matches!(
            error,
            StateError::Newer {
                found: 2,
                known: 1,
                ..
            }
        ),
        "{error:?}"
    );
    assert!(before == read(), "the files changed");
    assert_eq!(notes(&good(&tmp, newer)), ["from the newer app"]);
}

/// Open a damaged database; returns the new one and where the old one went.
fn replaced(tmp: &Tmp) -> (Database, PathBuf) {
    let opened = open_app(tmp, &[NOTES]);
    match opened.error {
        Some(StateError::Damaged {
            moved_to: Some(to), ..
        }) => (opened.database.unwrap(), to),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_file_that_is_no_database_is_moved_aside_with_its_companions() {
    let tmp = Tmp::new();
    let garbage = "not a database ".repeat(500);
    tmp.write("app/state.db", &garbage);
    tmp.write("app/state.db-wal", "old wal");
    // It starts with a zero, as a finished one does. SQLite uses up an
    // unfinished one by itself before it reads the database.
    tmp.write("app/state.db-journal", "\0old journal");
    // From an earlier time.
    tmp.write("app/state-damaged-1.db", "earlier");
    tmp.write("app/state-damaged-2.db-wal", "earlier wal");

    let (db, moved_to) = replaced(&tmp);
    add(&db, "new");

    assert_eq!(moved_to, tmp.path("app/state-damaged-3.db"));
    let read = |rel: &str| fs::read_to_string(tmp.path(rel)).unwrap();
    assert_eq!(read("app/state-damaged-3.db"), garbage);
    assert_eq!(read("app/state-damaged-3.db-wal"), "old wal");
    assert_eq!(read("app/state-damaged-3.db-journal"), "\0old journal");
    assert_eq!(read("app/state-damaged-1.db"), "earlier");
    assert_eq!(read("app/state-damaged-2.db-wal"), "earlier wal");
    drop(db);
    assert_eq!(notes(&good(&tmp, &[NOTES])), ["new"]);
}

/// A closed database with many pages.
fn fill(tmp: &Tmp) -> Vec<u8> {
    let db = good(tmp, &[NOTES]);
    for _ in 0..100 {
        add(&db, &"x".repeat(1000));
    }
    drop(db);
    fs::read(tmp.path("app/state.db")).unwrap()
}

#[test]
fn a_broken_page_in_the_middle_is_damage() {
    let tmp = Tmp::new();
    let mut bytes = fill(&tmp);
    let middle = bytes.len() / 2 / 4096 * 4096;
    bytes[middle..middle + 4096].fill(0xff);
    tmp.write("app/state.db", &bytes);
    let (db, moved_to) = replaced(&tmp);
    assert!(notes(&db).is_empty());
    assert!(fs::read(moved_to).unwrap() == bytes, "the old file changed");
}

#[test]
fn a_file_that_was_cut_short_is_damage() {
    let tmp = Tmp::new();
    let bytes = fill(&tmp);
    tmp.write("app/state.db", &bytes[..bytes.len() / 2]);
    let (db, _) = replaced(&tmp);
    assert!(notes(&db).is_empty());
}

#[test]
fn a_damaged_database_in_use_stays_where_it_is() {
    let tmp = Tmp::new();
    let in_use = good(&tmp, &[NOTES]);
    // Empty the `-wal` file, which still has good copies of the pages.
    in_use
        .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
        .unwrap();
    tmp.write("app/state.db", "not a database ".repeat(500));

    let error = refused(&tmp, &[NOTES]);

    assert!(
        matches!(error, StateError::Damaged { moved_to: None, .. }),
        "{error:?}"
    );
    assert!(!names(&tmp).iter().any(|name| name.contains("damaged")));
    drop(in_use);
}

#[test]
fn a_locked_database_is_not_damage() {
    let tmp = Tmp::new();
    // Not in WAL mode yet, so a writer locks out readers.
    fs::create_dir(tmp.path("app")).unwrap();
    let other = Connection::open(tmp.path("app/state.db")).unwrap();
    other
        .execute_batch("CREATE TABLE kept (x); BEGIN EXCLUSIVE")
        .unwrap();

    let error = refused(&tmp, &[NOTES]);

    assert!(matches!(error, StateError::Database { .. }), "{error:?}");
    other.execute_batch("COMMIT").unwrap();
    let db = good(&tmp, &[NOTES]);
    db.execute("INSERT INTO kept VALUES (1)", []).unwrap();
}

#[test]
fn a_file_that_cannot_be_opened_is_not_damage() {
    let tmp = Tmp::new();
    // A folder in its place: unlike a mode of 0000, this stops root too.
    fs::create_dir_all(tmp.path("app/state.db")).unwrap();
    let error = refused(&tmp, &[NOTES]);
    assert!(matches!(error, StateError::Database { .. }), "{error:?}");
    assert!(tmp.path("app/state.db").is_dir());
}

#[test]
fn a_full_disk_is_not_damage() {
    let tmp = Tmp::new();
    add(&good(&tmp, &[NOTES]), "kept");
    let fills: Upgrade = |tx| {
        // The same SQLite error as a full disk: SQLITE_FULL.
        tx.query_row("PRAGMA max_page_count = 3", [], |_| Ok(()))?;
        tx.execute("INSERT INTO note VALUES (zeroblob(100000))", [])
            .map(|_| ())
    };
    let error = refused(&tmp, &[NOTES, fills]);
    assert!(error.to_string().contains("full"), "{error}");
    assert_eq!(notes(&good(&tmp, &[NOTES])), ["kept"]);
}

#[test]
fn a_row_that_breaks_a_check_is_not_damage() {
    let tmp = Tmp::new();
    let checked: Upgrade = |tx| tx.execute_batch("CREATE TABLE note (text CHECK (text <> 'odd'))");
    let db = good(&tmp, &[checked]);
    db.execute_batch("PRAGMA ignore_check_constraints = ON")
        .unwrap();
    add(&db, "odd");
    drop(db);
    assert_eq!(notes(&good(&tmp, &[checked])), ["odd"]);
}

#[test]
fn a_transaction_takes_the_write_lock_when_it_starts() {
    let tmp = Tmp::new();
    let mut one = good(&tmp, &[NOTES]);
    let mut two = good(&tmp, &[NOTES]);
    let _writing = one.transaction().unwrap();
    assert!(two.transaction().is_err());
}

/// Leave a `-wal` file behind when `db` closes, as a crash does.
fn keep_wal(db: &Connection) {
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)
        .unwrap();
}

#[test]
fn a_replaced_database_is_reported_when_the_new_one_fails_too() {
    let tmp = Tmp::new();
    tmp.write("app/state.db", "not a database ".repeat(500));
    let fails: Upgrade = |tx| tx.execute_batch("SELECT * FROM missing");
    let error = refused(&tmp, &[NOTES, fails]).to_string();
    assert!(error.contains("state-damaged-1.db"), "{error}");
    assert!(error.contains("schema upgrade 2"), "{error}");
}

#[test]
fn an_empty_or_missing_database_does_not_lose_its_wal() {
    for missing in [false, true] {
        let tmp = Tmp::new();
        let db = good(&tmp, &[NOTES]);
        keep_wal(&db);
        add(&db, "only in the wal");
        drop(db);
        let wal = fs::read(tmp.path("app/state.db-wal")).unwrap();
        tmp.write("app/state.db", "");
        if missing {
            fs::remove_file(tmp.path("app/state.db")).unwrap();
        }

        let (db, moved_to) = replaced(&tmp);

        assert!(notes(&db).is_empty());
        assert!(moved_to.exists(), "{moved_to:?}");
        let moved = fs::read(tmp.path("app/state-damaged-1.db-wal")).unwrap();
        assert!(moved == wal, "the old wal changed");
    }
}

#[test]
fn a_wal_that_was_cut_short_is_not_damage() {
    let tmp = Tmp::new();
    let db = good(&tmp, &[NOTES]);
    keep_wal(&db);
    add(&db, "kept");
    let whole = fs::metadata(tmp.path("app/state.db-wal")).unwrap().len();
    add(&db, "cut");
    drop(db);
    // A full disk stops the last write in the middle.
    let wal = fs::read(tmp.path("app/state.db-wal")).unwrap();
    tmp.write("app/state.db-wal", &wal[..whole as usize + 1000]);
    assert_eq!(notes(&good(&tmp, &[NOTES])), ["kept"]);
}

/// Register what an app of its own would, through the C interface: the crate
/// does not turn on the features of rusqlite for it.
fn register_own(db: &Connection) {
    use rusqlite::ffi;
    use std::ffi::{c_int, c_void};

    unsafe extern "C" fn by_length(
        _: *mut c_void,
        a: c_int,
        _: *const c_void,
        b: c_int,
        _: *const c_void,
    ) -> c_int {
        a - b
    }
    unsafe extern "C" fn one(
        context: *mut ffi::sqlite3_context,
        _: c_int,
        _: *mut *mut ffi::sqlite3_value,
    ) {
        ffi::sqlite3_result_int(context, 1);
    }
    // SAFETY: the handle is open, and the functions fit their signatures.
    unsafe {
        let collation = ffi::sqlite3_create_collation_v2(
            db.handle(),
            c"by_length".as_ptr(),
            ffi::SQLITE_UTF8,
            std::ptr::null_mut(),
            Some(by_length),
            None,
        );
        assert_eq!(collation, ffi::SQLITE_OK);
        let function = ffi::sqlite3_create_function_v2(
            db.handle(),
            c"own".as_ptr(),
            1,
            ffi::SQLITE_UTF8 | ffi::SQLITE_DETERMINISTIC,
            std::ptr::null_mut(),
            Some(one),
            None,
            None,
            None,
        );
        assert_eq!(function, ffi::SQLITE_OK);
    }
}

#[test]
fn an_app_with_its_own_collation_or_function_opens_its_database_again() {
    let collation: Upgrade = |tx| {
        register_own(tx);
        tx.execute_batch(
            "CREATE TABLE note (text TEXT NOT NULL COLLATE by_length);
             CREATE INDEX note_text ON note (text);",
        )
    };
    let function: Upgrade = |tx| {
        register_own(tx);
        tx.execute_batch(
            "CREATE TABLE note (text TEXT NOT NULL, one AS (own(text)), CHECK (own(text)));
             CREATE INDEX note_own ON note (own(text));",
        )
    };
    for upgrade in [collation, function] {
        let tmp = Tmp::new();
        for round in 0..3 {
            let db = good(&tmp, &[upgrade]);
            register_own(&db);
            assert_eq!(notes(&db).len(), round);
            add(&db, &"x".repeat(round + 1));
        }
    }
}

#[test]
fn a_database_that_cannot_be_written_is_an_error() {
    for file in ["app/state.db", "app/state.db-wal"] {
        let tmp = Tmp::new();
        let db = good(&tmp, &[NOTES]);
        keep_wal(&db);
        add(&db, "kept");
        drop(db);
        let set = |mode| {
            fs::set_permissions(tmp.path(file), fs::Permissions::from_mode(mode)).unwrap();
        };
        set(0o400);
        if fs::OpenOptions::new()
            .append(true)
            .open(tmp.path(file))
            .is_ok()
        {
            return; // root writes anyway
        }

        let error = refused(&tmp, &[NOTES]);

        assert!(matches!(error, StateError::Database { .. }), "{error:?}");
        set(0o600);
        assert_eq!(notes(&good(&tmp, &[NOTES])), ["kept"]);
    }
}

#[test]
fn a_wide_lock_file_is_narrowed() {
    let tmp = Tmp::new();
    tmp.write("app/state.lock", "");
    let wide = fs::Permissions::from_mode(0o666);
    fs::set_permissions(tmp.path("app/state.lock"), wide).unwrap();
    let _db = good(&tmp, &[NOTES]);
    assert_eq!(mode(&tmp.path("app/state.lock")), 0o600);
}

#[test]
fn an_interrupted_move_is_finished_and_reported() {
    let tmp = Tmp::new();
    let db = good(&tmp, &[NOTES]);
    add(&db, "old");
    db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
        .unwrap();
    keep_wal(&db);
    add(&db, "in the wal");
    drop(db);
    // The process stopped after the first file. The database that is left is
    // sound, but older.
    tmp.write("app/state.lock", "1\n");
    let wal = "app/state-damaged-1.db-wal";
    fs::rename(tmp.path("app/state.db-wal"), tmp.path(wal)).unwrap();

    let (db, moved_to) = replaced(&tmp);

    assert!(notes(&db).is_empty());
    assert_eq!(moved_to, tmp.path("app/state-damaged-1.db"));
    drop(db);
    // The two parts are together again.
    assert_eq!(
        notes(&Connection::open(moved_to).unwrap()),
        ["old", "in the wal"]
    );
    good(&tmp, &[NOTES]);
}

#[test]
fn a_finished_move_never_replaces_a_file() {
    let tmp = Tmp::new();
    drop(good(&tmp, &[NOTES]));
    tmp.write("app/state.lock", "1\n");
    tmp.write("app/state-damaged-1.db", "someone else's");
    let (_db, moved_to) = replaced(&tmp);
    assert_eq!(moved_to, tmp.path("app/state-damaged-2.db"));
    let kept = fs::read_to_string(tmp.path("app/state-damaged-1.db")).unwrap();
    assert_eq!(kept, "someone else's");
}

#[test]
fn a_move_that_was_never_noted_in_full_did_not_start() {
    let tmp = Tmp::new();
    add(&good(&tmp, &[NOTES]), "kept");
    tmp.write("app/state.lock", "1");
    assert_eq!(notes(&good(&tmp, &[NOTES])), ["kept"]);
}
