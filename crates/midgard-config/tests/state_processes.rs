//! Several real processes of one app at once. Each test starts this test
//! binary again and runs only `child` in it. The processes find the database
//! through the environment, as an app does.
#![cfg(feature = "state")]

use std::io::{BufRead, BufReader, Lines, Read};
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};

use midgard_config::state::{self, StateError, Upgrade};

const PROCESSES: usize = 4;
const WRITES: usize = 100;

const TABLE: Upgrade = |tx| {
    tx.execute_batch(
        "CREATE TABLE counter (value INTEGER NOT NULL);
         INSERT INTO counter VALUES (0);",
    )
};
const KILLED: Upgrade = |tx| {
    tx.execute_batch("UPDATE counter SET value = -1; CREATE TABLE half (x);")?;
    // Nothing is rolled back or closed, as when the process is killed.
    std::process::exit(9)
};

#[test]
#[ignore = "the other tests start it as a process of its own"]
fn child() {
    let Ok(task) = std::env::var("STATE_TEST_TASK") else {
        return;
    };
    if task == "killed" {
        state::open("app", &[TABLE, KILLED]);
        unreachable!("the upgrade ends the process");
    }
    // All processes start when the parent has seen the last of them.
    println!("ready");
    std::io::stdin().read_line(&mut String::new()).unwrap();
    let opened = state::open("app", &[TABLE]);
    match opened.error {
        None => {}
        Some(StateError::Damaged {
            moved_to: Some(_), ..
        }) => println!("replaced"),
        Some(error) => panic!("{error}"),
    }
    let mut db = opened.database.unwrap();
    for _ in 0..WRITES {
        // Read, then write: the way a change gets lost.
        let tx = db.transaction().unwrap();
        let value: i64 = tx
            .query_row("SELECT value FROM counter", [], |row| row.get(0))
            .unwrap();
        tx.execute("UPDATE counter SET value = ?1", [value + 1])
            .unwrap();
        tx.commit().unwrap();
    }
    if task == "stay" {
        println!("written");
        // Keep the database open until the parent ends this process.
        std::thread::park();
    }
}

/// A temp state folder, removed on drop.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let dir = format!("midgard-state-{name}-{}", std::process::id());
        let dir = std::env::temp_dir().join(dir);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("app")).unwrap();
        Folder(dir)
    }

    fn start(&self, task: &str) -> Child {
        Command::new(std::env::current_exe().unwrap())
            .args(["child", "--exact", "--ignored", "--nocapture"])
            .env("STATE_TEST_TASK", task)
            .env("MIDGARD_STATE_DIR", &self.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    }

    /// Start a process and wait until it is about to open the database.
    fn start_ready(&self, task: &str) -> (Child, Lines<BufReader<ChildStdout>>) {
        let mut child = self.start(task);
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        assert!(lines.any(|line| line.unwrap().ends_with("ready")));
        (child, lines)
    }

    /// Let several processes open the database and write at the same moment.
    /// Returns how many of them replaced a damaged database.
    fn write_at_once(&self) -> usize {
        let mut children: Vec<_> = (0..PROCESSES).map(|_| self.start_ready("write")).collect();
        for (child, _) in &mut children {
            drop(child.stdin.take()); // the end of its input is the signal
        }
        let mut replaced = 0;
        for (child, lines) in children {
            replaced += lines.filter(|l| l.as_ref().unwrap() == "replaced").count();
            let output = child.wait_with_output().unwrap();
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(output.status.success(), "{stderr}");
        }
        replaced
    }

    /// Like `write_at_once`, but no process closes the database before all of
    /// them have written.
    fn write_and_stay(&self) -> usize {
        let mut children: Vec<_> = (0..PROCESSES).map(|_| self.start_ready("stay")).collect();
        for (child, _) in &mut children {
            drop(child.stdin.take());
        }
        let mut replaced = 0;
        let mut failed = Vec::new();
        for (child, lines) in &mut children {
            let mut written = false;
            for line in lines {
                match line.unwrap().as_str() {
                    "replaced" => replaced += 1,
                    "written" => {
                        written = true;
                        break;
                    }
                    _ => {}
                }
            }
            if !written {
                let mut stderr = String::new();
                let _ = child.stderr.take().unwrap().read_to_string(&mut stderr);
                failed.push(stderr);
            }
        }
        for (mut child, _) in children {
            child.kill().unwrap();
            child.wait().unwrap();
        }
        assert!(failed.is_empty(), "{failed:?}");
        replaced
    }

    fn counter(&self) -> i64 {
        let opened = state::open_in(&self.0, "app", &[TABLE]);
        assert!(opened.error.is_none(), "{:?}", opened.error);
        let db = opened.database.unwrap();
        db.query_row("SELECT value FROM counter", [], |row| row.get(0))
            .unwrap()
    }

    fn damaged_files(&self) -> usize {
        let entries = std::fs::read_dir(self.0.join("app")).unwrap();
        entries
            .filter(|entry| {
                let name = entry.as_ref().unwrap().file_name();
                name.to_string_lossy().starts_with("state-damaged-")
            })
            .count()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn processes_that_make_the_database_and_write_at_once_lose_nothing() {
    let folder = Folder::new("new");
    assert_eq!(folder.write_at_once(), 0);
    assert_eq!(folder.counter(), (PROCESSES * WRITES) as i64);
}

#[test]
fn processes_that_find_the_same_damage_replace_the_file_once() {
    let folder = Folder::new("damaged");
    let garbage = "not a database ".repeat(500);
    std::fs::write(folder.0.join("app/state.db"), garbage).unwrap();
    assert_eq!(folder.write_at_once(), 1);
    assert_eq!(folder.counter(), (PROCESSES * WRITES) as i64);
    assert_eq!(folder.damaged_files(), 1);
}

#[test]
fn processes_that_keep_the_database_open_all_get_the_new_one() {
    let folder = Folder::new("stay");
    let garbage = "not a database ".repeat(500);
    std::fs::write(folder.0.join("app/state.db"), garbage).unwrap();
    assert_eq!(folder.write_and_stay(), 1);
    assert_eq!(folder.counter(), (PROCESSES * WRITES) as i64);
    assert_eq!(folder.damaged_files(), 1);
}

#[test]
fn a_process_killed_in_an_upgrade_leaves_the_database_as_it_was() {
    let folder = Folder::new("killed");
    assert_eq!(folder.counter(), 0);
    let status = folder.start("killed").wait().unwrap();
    assert_eq!(status.code(), Some(9));
    assert_eq!(folder.counter(), 0);
}

#[test]
fn damage_is_reported_once_after_the_process_that_moved_it_died() {
    let folder = Folder::new("unreported");
    let garbage = "not a database ".repeat(500);
    std::fs::write(folder.0.join("app/state.db"), garbage).unwrap();
    // It moves the file and dies while it makes the new one.
    let status = folder.start("killed").wait().unwrap();
    assert_eq!(status.code(), Some(9));
    assert_eq!(folder.damaged_files(), 1);

    assert_eq!(folder.write_at_once(), 1);
    assert_eq!(folder.write_at_once(), 0);

    assert_eq!(folder.counter(), (2 * PROCESSES * WRITES) as i64);
    assert_eq!(folder.damaged_files(), 1);
}
