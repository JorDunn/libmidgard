//! Opening a file at a path that the user controls.
//!
//! An ordinary open of a named pipe with no writer waits for one, so a pipe in
//! the place of a settings or theme file would stop the app that reads it.

use std::fs::File;
use std::io;
use std::path::Path;

/// Open `path` for reading without waiting, and refuse a named pipe. Links are
/// followed; everything that is not a pipe is opened as `File::open` opens it.
///
/// The type is checked on the open file, so a swap of the path cannot pass the
/// check. Where opening would have to wait for another reason (a file that
/// another process holds a write lease on), this fails instead. On a target
/// whose `O_NONBLOCK` is not known here (see `NONBLOCK`), the type is checked
/// before the open, so only a swap in between can still make it wait.
///
/// For the Midgard crates; not part of the public API.
#[cfg(unix)]
#[doc(hidden)]
pub fn open_without_waiting(path: &Path) -> io::Result<File> {
    use std::fs::OpenOptions;
    use std::os::unix::fs::{FileTypeExt as _, OpenOptionsExt as _};

    let refuse_pipe = |metadata: std::fs::Metadata| {
        if metadata.file_type().is_fifo() {
            let message = "it is a named pipe, not a file";
            return Err(io::Error::new(io::ErrorKind::InvalidInput, message));
        }
        Ok(())
    };
    let mut options = OpenOptions::new();
    options.read(true);
    match NONBLOCK {
        Some(flag) => {
            options.custom_flags(flag);
        }
        None => refuse_pipe(std::fs::metadata(path)?)?,
    }
    let file = options.open(path)?;
    refuse_pipe(file.metadata()?)?;
    Ok(file)
}

/// Without named pipes in the file system, there is nothing to guard against.
#[cfg(not(unix))]
#[doc(hidden)]
pub fn open_without_waiting(path: &Path) -> io::Result<File> {
    File::open(path)
}

/// Linux's `O_NONBLOCK`, from `asm-generic/fcntl.h`. The standard library does
/// not name it, and this crate does not take `libc` for one number. MIPS,
/// SPARC and other systems use other values, so check before adding one.
#[cfg(unix)]
const NONBLOCK: Option<i32> = if cfg!(all(
    target_os = "linux",
    any(
        target_arch = "x86",
        target_arch = "x86_64",
        target_arch = "arm",
        target_arch = "aarch64",
        target_arch = "riscv32",
        target_arch = "riscv64",
        target_arch = "powerpc",
        target_arch = "powerpc64",
        target_arch = "s390x",
        target_arch = "loongarch64",
    )
)) {
    Some(0o4000)
} else {
    None
};

/// [`std::fs::read_to_string`] through [`open_without_waiting`].
pub(crate) fn read_to_string(path: &Path) -> io::Result<String> {
    let mut text = String::new();
    io::Read::read_to_string(&mut open_without_waiting(path)?, &mut text)?;
    Ok(text)
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs::{self, OpenOptions};
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use crate::{Selection, ThemeError, ThemeSource};

    const THEME: &str = "schema = 2\nid = \"mine\"\n";

    /// A temp folder, removed on drop.
    struct Tmp(PathBuf);

    impl Tmp {
        fn new(name: &str) -> Tmp {
            let dir = format!("midgard-theme-open-{}-{name}", std::process::id());
            let dir = std::env::temp_dir().join(dir);
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Tmp(dir)
        }

        /// A named pipe with no writer. An ordinary open of it for reading
        /// never returns.
        fn pipe(&self) -> PathBuf {
            let path = self.0.join("pipe.toml");
            let status = std::process::Command::new("mkfifo")
                .arg(&path)
                .status()
                .expect("run mkfifo");
            assert!(status.success(), "mkfifo failed: {status}");
            path
        }

        fn link_to(&self, text: &str) -> PathBuf {
            // A theme file's name is its id.
            let (file, link) = (self.0.join("file.toml"), self.0.join("mine.toml"));
            fs::write(&file, text).unwrap();
            std::os::unix::fs::symlink(file, &link).unwrap();
            link
        }
    }

    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Run `call` on another thread with a time limit, so that a call that
    /// waits on `pipe` fails the test instead of hanging the suite. On a
    /// timeout the pipe gets a writer, which lets the thread end first.
    fn in_time<T: Send + 'static>(pipe: &Path, call: impl FnOnce() -> T + Send + 'static) -> T {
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

    #[test]
    fn a_named_pipe_as_selection_file_is_an_error_not_a_wait() {
        let tmp = Tmp::new("selection");
        let pipe = tmp.pipe();
        let path = pipe.clone();
        let found = in_time(&pipe, move || Selection::from_path(path));
        assert!(matches!(found, Err(ThemeError::Io(_))), "{found:?}");
    }

    #[test]
    fn a_named_pipe_as_theme_file_is_an_error_not_a_wait() {
        let tmp = Tmp::new("source");
        let pipe = tmp.pipe();
        let path = pipe.clone();
        let found = in_time(&pipe, move || ThemeSource::from_path(path));
        assert!(matches!(found, Err(ThemeError::Io(_))), "{found:?}");
    }

    #[test]
    fn a_link_to_a_regular_selection_file_loads() {
        let tmp = Tmp::new("selection-link");
        let link = tmp.link_to("theme = \"classic\"\n");
        assert_eq!(Selection::from_path(link).unwrap().theme, "classic");
    }

    #[test]
    fn a_link_to_a_regular_theme_file_loads() {
        let tmp = Tmp::new("source-link");
        let link = tmp.link_to(THEME);
        assert_eq!(ThemeSource::from_path(link).unwrap().id(), "mine");
    }
}
