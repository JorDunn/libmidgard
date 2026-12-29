use std::path::PathBuf;

use super::*;

const CLASSIC: &str = "theme = \"classic\"\n";

struct Tmp(PathBuf);

impl Tmp {
    fn new(name: &str) -> Tmp {
        let dir = std::env::temp_dir().join(format!(
            "libmidgard-selection-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Tmp(dir)
    }

    fn env(&self) -> Env {
        Env {
            midgard_config_dir: Some(self.0.clone().into_os_string()),
            // Not the real system folder.
            xdg_config_dirs: Some("/nonexistent".into()),
            ..Env::default()
        }
    }

    fn write(&self, content: impl AsRef<[u8]>) {
        std::fs::write(self.0.join("theme.toml"), content).unwrap();
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn an_empty_or_broken_file_looks_half_saved() {
    let tmp = Tmp::new("kinds");
    assert!(!read(&tmp.env()).half_saved, "no file");
    for (content, half_saved) in [
        (&b""[..], true),
        (b"theme = \"cla", true),
        (b"mode = \"blue\"\n", true),
        (b"theme = \"\xff\"\n", true),
        (b"# nothing chosen\n", false),
        (CLASSIC.as_bytes(), false),
    ] {
        tmp.write(content);
        let read = read(&tmp.env());
        assert_eq!(read.half_saved, half_saved, "{content:?}");
        assert!(read.age.is_some_and(|age| age < Duration::from_secs(5)));
    }
}

/// What counts is what was read, not what is there a moment later.
#[test]
fn a_save_that_starts_or_ends_during_the_read_shows() {
    let tmp = Tmp::new("between");
    for (before, after) in [("", CLASSIC), (CLASSIC, "")] {
        tmp.write(before);
        let read = read_with(&tmp.env(), || tmp.write(after));
        assert!(read.half_saved, "{before:?}, then {after:?}");
    }
}

const MS: Duration = Duration::from_millis(1);

fn look(half_saved: bool, age: Option<Duration>) -> Read {
    Read {
        selection: Ok(Selection::default()),
        half_saved,
        age,
    }
}

#[test]
fn a_file_is_believed_when_it_has_been_quiet_long_enough() {
    let now = Instant::now();
    for (half_saved, age, wait) in [
        (true, 0, 500),
        (true, 120, 380),
        (true, 500, 0),
        (false, 0, 100),
        (false, 30, 70),
        (false, 100, 0),
    ] {
        let read = look(half_saved, Some(age * MS));
        assert_eq!(Doubt::new(now).wait(&read, now), wait * MS, "{read:?}");
    }
}

#[test]
fn without_a_useful_time_only_a_half_saved_file_waits_and_from_the_last_event() {
    let now = Instant::now();
    let mut doubt = Doubt::new(now);
    assert_eq!(doubt.wait(&look(false, None), now), Duration::ZERO);
    assert_eq!(doubt.wait(&look(true, None), now), 500 * MS);
    doubt.event(now + 100 * MS);
    assert_eq!(doubt.wait(&look(true, None), now + 200 * MS), 400 * MS);
    assert_eq!(
        doubt.wait(&look(true, None), now + 600 * MS),
        Duration::ZERO
    );
}

#[test]
fn a_pause_without_a_look_does_not_count_towards_the_limit() {
    let now = Instant::now();
    let mut doubt = Doubt::new(now);
    let young = look(false, Some(Duration::ZERO));
    assert_eq!(doubt.wait(&young, now), 100 * MS);
    doubt.restart();
    assert_eq!(doubt.wait(&young, now + 1000 * MS), 100 * MS);
}

/// The file changes just before every read, one each 100 ms.
fn reads_until_believed(kinds: impl IntoIterator<Item = bool>) -> usize {
    let start = Instant::now();
    let mut doubt = Doubt::new(start);
    let believed = |(n, half_saved): (u32, bool)| {
        doubt
            .wait(&look(half_saved, Some(MS)), start + n * 100 * MS)
            .is_zero()
    };
    (0..).zip(kinds).position(believed).unwrap()
}

#[test]
fn a_file_that_never_rests_is_believed_after_a_limit() {
    use std::iter::{repeat, repeat_n};
    assert_eq!(reads_until_believed(repeat(false)), 2);
    assert_eq!(reads_until_believed(repeat(true)), 30);
    // A whole file ends the row of half saves; its own doubt goes on.
    let row = repeat_n(true, 29).chain([false]).chain(repeat(true));
    assert_eq!(reads_until_believed(row), 60);
}

/// A pipe can take the file's place after the look for a file, so this goes
/// past that look.
#[test]
fn a_named_pipe_is_an_error_not_a_wait() {
    let tmp = Tmp::new("pipe");
    let pipe = tmp.0.join("theme.toml");
    let status = std::process::Command::new("mkfifo")
        .arg(&pipe)
        .status()
        .expect("run mkfifo");
    assert!(status.success(), "mkfifo failed: {status}");

    let (done, result) = std::sync::mpsc::channel();
    let path = pipe.clone();
    let thread = std::thread::spawn(move || done.send(read_file(&path, || {}).selection));
    let found = result.recv_timeout(Duration::from_secs(10));
    if found.is_err() {
        // A writer lets the thread end. Read and write never waits on a pipe.
        while !thread.is_finished() {
            let _ = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&pipe);
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    let _ = thread.join().expect("the read panicked");
    let found = found.expect("the read waited on the named pipe");
    assert!(matches!(found, Err(ThemeError::Io(_))), "{found:?}");
}
