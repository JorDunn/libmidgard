//! A temp folder for tests, removed on drop.

use std::fs::OpenOptions;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use midgard_theme::paths::Env;
use serde::Deserialize;

/// The settings type the tests read.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct Panel {
    pub position: String,
    pub height: u32,
}

impl Default for Panel {
    fn default() -> Self {
        Panel {
            position: "top".into(),
            height: 32,
        }
    }
}

pub fn panel(position: &str) -> Panel {
    Panel {
        position: position.into(),
        ..Panel::default()
    }
}

/// Run `call` on another thread with a time limit, so that a call that waits
/// on `pipe` fails the test instead of hanging the suite. On a timeout the pipe
/// gets a writer, which lets the thread end before the test fails.
pub fn in_time<T: Send + 'static>(pipe: &Path, call: impl FnOnce() -> T + Send + 'static) -> T {
    let (done, result) = std::sync::mpsc::channel();
    let thread = std::thread::spawn(move || {
        let _ = done.send(call());
    });
    let found = result.recv_timeout(Duration::from_secs(10));
    if found.is_err() {
        while !thread.is_finished() {
            // Open for reading and writing never waits on a pipe.
            let _ = OpenOptions::new().read(true).write(true).open(pipe);
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    thread.join().expect("the call panicked");
    found.expect("the call waited on the named pipe")
}

pub struct Tmp(PathBuf);

impl Tmp {
    pub fn new() -> Tmp {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("midgard-config-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Tmp(dir)
    }

    pub fn path(&self, rel: &str) -> PathBuf {
        self.0.join(rel)
    }

    /// Write `rel`, and make its folder first.
    pub fn write(&self, rel: &str, text: impl AsRef<[u8]>) {
        let path = self.path(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// Put a named pipe with no writer at `rel`. An ordinary open of it for
    /// reading never returns.
    pub fn pipe(&self, rel: &str) -> PathBuf {
        let path = self.path(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let status = std::process::Command::new("mkfifo")
            .arg(&path)
            .status()
            .expect("run mkfifo");
        assert!(status.success(), "mkfifo failed: {status}");
        path
    }

    /// Save as most editors do: a new file, renamed into place.
    #[cfg(feature = "watch")]
    pub fn save_atomic(&self, rel: &str, text: &str) {
        let part = format!("{rel}.part");
        self.write(&part, text);
        std::fs::rename(self.path(&part), self.path(rel)).unwrap();
    }

    /// `HOME` is `<tmp>/home` and the only system folder is `<tmp>/etc`, so
    /// no test sees the real ones.
    pub fn env(&self) -> Env {
        Env {
            home: Some(self.path("home").into()),
            xdg_config_dirs: Some(self.path("etc").into()),
            ..Env::default()
        }
    }
}

impl AsRef<Path> for Tmp {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
