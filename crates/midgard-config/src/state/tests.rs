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
