//! A process that dies while `state::open` replaces a damaged database. The
//! next start must report the damage, wherever that was.
//!
//! The test starts this test binary again and runs only `child` in it. That
//! process ends just before one of its calls that change a file: the first one
//! in the first round, the second one in the next, until `open` returns. Between
//! two such calls the files are the same, so this is every moment there is.
#![cfg(feature = "state")]

use std::ffi::{c_char, c_int, c_void, CStr};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicI64, Ordering::SeqCst};

use midgard_config::state::{self, Opened, StateError, Upgrade};

const UPGRADES: &[Upgrade] = &[|tx| tx.execute_batch("CREATE TABLE note (text TEXT)")];
const DIED: i32 = 9;

/// How many more calls work. Negative: all of them.
static WORKING: AtomicI64 = AtomicI64::new(-1);

extern "C" {
    fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
    fn _exit(code: c_int) -> !;
}

/// End the process if its time has come, else return the system's function.
unsafe fn next(name: &CStr) -> *mut c_void {
    if WORKING.load(SeqCst) >= 0 && WORKING.fetch_sub(1, SeqCst) == 0 {
        _exit(DIED);
    }
    const RTLD_NEXT: *mut c_void = -1_isize as *mut c_void;
    let real = dlsym(RTLD_NEXT, name.as_ptr());
    assert!(!real.is_null());
    real
}

/// Takes the place of the system's functions, for SQLite and the Rust library.
macro_rules! deadly {
    ($($name:ident($($arg:ident: $type:ty),*) -> $result:ty;)*) => {$(
        #[no_mangle]
        unsafe extern "C" fn $name($($arg: $type),*) -> $result {
            type Real = unsafe extern "C" fn($($type),*) -> $result;
            let name = CStr::from_ptr(concat!(stringify!($name), "\0").as_ptr().cast());
            std::mem::transmute::<*mut c_void, Real>(next(name))($($arg),*)
        }
    )*};
}

deadly! {
    rename(from: *const c_char, to: *const c_char) -> c_int;
    unlink(path: *const c_char) -> c_int;
    ftruncate(fd: c_int, length: i64) -> c_int;
    ftruncate64(fd: c_int, length: i64) -> c_int;
    fsync(fd: c_int) -> c_int;
    fdatasync(fd: c_int) -> c_int;
    write(fd: c_int, from: *const c_void, amount: usize) -> isize;
    pwrite(fd: c_int, from: *const c_void, amount: usize, offset: i64) -> isize;
    pwrite64(fd: c_int, from: *const c_void, amount: usize, offset: i64) -> isize;
}

#[test]
#[ignore = "the other tests start it as a process of its own"]
fn child() {
    let (Some(dir), Ok(calls)) = (
        std::env::var_os("STATE_TEST_DIR"),
        std::env::var("STATE_TEST_CALLS"),
    ) else {
        return;
    };
    WORKING.store(calls.parse().unwrap(), SeqCst);
    let opened = state::open_in(dir, "app", UPGRADES);
    WORKING.store(-1, SeqCst);
    match &opened.error {
        None => {}
        Some(_) if moved_to(&opened).is_some() => println!("reported"),
        Some(error) => panic!("{error}"),
    }
}

/// Open the database in a process that dies before the call after `calls`
/// others, or never if `calls` is negative.
fn start(dir: &Path, calls: i64) -> Child {
    Command::new(std::env::current_exe().unwrap())
        .args(["child", "--exact", "--ignored", "--nocapture"])
        .env("STATE_TEST_DIR", dir)
        .env("STATE_TEST_CALLS", calls.to_string())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

/// Whether the process reported the damage. `None` if it died before `open`
/// returned.
fn end(child: Child) -> Option<bool> {
    let output = child.wait_with_output().unwrap();
    if output.status.code() == Some(DIED) {
        return None;
    }
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    Some(stdout.contains("reported"))
}

/// Run one process. Returns whether `open` returned, and then it reported the
/// damage.
fn returns(dir: &Path, calls: i64) -> bool {
    let reported = end(start(dir, calls));
    assert_ne!(reported, Some(false), "died after {calls} calls");
    reported.is_some()
}

fn moved_to(opened: &Opened) -> Option<&Path> {
    match &opened.error {
        Some(StateError::Damaged {
            moved_to: Some(to),
            then: None,
            ..
        }) => Some(to),
        _ => None,
    }
}

/// A temp state folder, removed on drop.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Folder {
    fn new(name: &str) -> Folder {
        let dir = format!("midgard-state-{name}-{}", std::process::id());
        Folder(std::env::temp_dir().join(dir))
    }

    /// Start with a damaged database and its `-wal` file, and nothing else.
    fn damage(&self) {
        let _ = fs::remove_dir_all(&self.0);
        fs::create_dir_all(self.0.join("app")).unwrap();
        fs::write(self.0.join("app/state.db"), GARBAGE).unwrap();
        fs::write(self.0.join("app/state.db-wal"), "old wal").unwrap();
    }

    /// The next start reports the damage, and only that one does.
    fn assert_reported_once(&self, what: &str) {
        let opened = state::open_in(&self.0, "app", UPGRADES);
        let to = self.0.join("app/state-damaged-1.db");
        assert_eq!(moved_to(&opened), Some(&*to), "{what}: {:?}", opened.error);
        assert_eq!(fs::read(&to).unwrap(), GARBAGE, "{what}");
        let wal = fs::read(self.0.join("app/state-damaged-1.db-wal")).unwrap();
        assert_eq!(wal, b"old wal", "{what}");
        drop(opened);
        self.assert_nothing_to_report(what);
    }

    fn assert_nothing_to_report(&self, what: &str) {
        let opened = state::open_in(&self.0, "app", UPGRADES);
        assert!(opened.error.is_none(), "{what}: {:?}", opened.error);
        assert!(!self.0.join("app/state-damaged-2.db").exists(), "{what}");
    }
}

const GARBAGE: &[u8] = &[b'x'; 9000];

#[test]
fn a_start_that_dies_at_any_moment_leaves_the_report_to_the_next() {
    let folder = Folder::new("deaths");
    let mut calls = 0;
    loop {
        folder.damage();
        if returns(&folder.0, calls) {
            break;
        }
        folder.assert_reported_once(&format!("died after {calls} calls"));
        calls += 1;
    }
    folder.assert_nothing_to_report("it returned");
    // The renames, the notes and a whole new database.
    assert!(calls > 20, "{calls}");
}

#[test]
fn a_second_start_that_dies_too_leaves_the_report_to_the_third() {
    let folder = Folder::new("second-deaths");
    folder.damage();
    let mut all = 0;
    while !returns(&folder.0, all) {
        folder.damage();
        all += 1;
    }
    // The first start dies early, in the middle, and as late as it can.
    for first in [all / 4, all / 2, all - 1] {
        let mut calls = 0;
        loop {
            folder.damage();
            assert!(!returns(&folder.0, first));
            if returns(&folder.0, calls) {
                break;
            }
            folder.assert_reported_once(&format!("died after {first}, then {calls} calls"));
            calls += 1;
        }
        folder.assert_nothing_to_report("it returned");
        assert!(calls > 0);
    }
}

#[test]
fn a_death_among_several_starts_loses_and_repeats_no_report() {
    let folder = Folder::new("deaths-among-others");
    // Up to about twice the calls that one start needs.
    for calls in (0..120).step_by(3) {
        folder.damage();
        let children = [calls, -1, -1].map(|calls| start(&folder.0, calls));
        let mut reports = children.map(end).iter().flatten().filter(|r| **r).count();
        let opened = state::open_in(&folder.0, "app", UPGRADES);
        reports += usize::from(moved_to(&opened).is_some());
        assert_eq!(reports, 1, "one died after {calls} calls");
        drop(opened);
        folder.assert_nothing_to_report("after all of them");
    }
}
