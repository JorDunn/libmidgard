//! Reading `theme.toml` while another program may be saving it.
//!
//! A program that saves in place empties the file and then writes it.
//! Emptying gives no inotify event, so a read for another reason can find
//! half a save and no sign of it. An empty file is a valid selection, the
//! default one, so the app would switch to the default theme for a moment.
//!
//! [`read`] therefore also says whether the file looks half saved and how
//! long ago it changed, and [`Doubt`] decides when the watcher believes it.
//! `midgard-config` does the same for `config.toml` with its own copy
//! (`src/watch.rs`).

use std::io::Read as _;
use std::path::Path;
use std::time::{Duration, Instant};

use midgard_theme::paths::Env;
use midgard_theme::{open_without_waiting, Selection, ThemeError};

/// How long an empty or broken file must stay as it is before it is believed.
const HALF_SAVED: Duration = Duration::from_millis(500);

/// The same for a file that parses. It may be the first part of a save, but
/// mostly it is a whole one, and the debounce has already waited this long.
const WHOLE: Duration = super::watcher::DEBOUNCE;

/// While saves never pause, no file stays as it is for long. After this much
/// time in doubt it is believed all the same. It is longer for an empty or
/// broken file, so that a whole one is almost sure to be seen before.
const LIMIT_HALF_SAVED: Duration = Duration::from_secs(3);
const LIMIT_WHOLE: Duration = Duration::from_millis(200);

/// The longest [`read_at_start`] waits, and how often it looks. An app draws
/// nothing until then.
const START_LIMIT: Duration = Duration::from_millis(100);
const START_STEP: Duration = Duration::from_millis(10);

/// One look at the selection file.
#[derive(Debug)]
pub(super) struct Read {
    pub(super) selection: Result<Selection, ThemeError>,
    /// The file is empty or broken, or it changed while it was read.
    pub(super) half_saved: bool,
    /// How long before the read the file was last changed. `None`: there is
    /// no file, or its time is of no use.
    pub(super) age: Option<Duration>,
}

/// Like [`Selection::read`], with what [`Doubt`] needs to know.
pub(super) fn read(env: &Env) -> Read {
    read_with(env, || {})
}

/// `between` lets a test change the file at an exact moment.
fn read_with(env: &Env, between: impl FnOnce()) -> Read {
    let Some(path) = env.selection_files().into_iter().find(|p| p.is_file()) else {
        return Read {
            selection: Ok(Selection::default()),
            half_saved: false,
            age: None,
        };
    };
    read_file(&path, between)
}

/// The part of [`read_with`] that comes after the look for a file. The path
/// may be another kind of thing by now.
fn read_file(path: &Path, between: impl FnOnce()) -> Read {
    let mut whole = false;
    let mut age = None;
    let selection = open_without_waiting(path)
        .map_err(ThemeError::from)
        .and_then(|mut file| {
            let mut text = String::new();
            let content = file.read_to_string(&mut text);
            between();
            // From the same open file, and after the content, so that a save
            // that starts in between shows.
            if let Ok(now) = file.metadata() {
                // A time in the future says nothing.
                age = now.modified().ok().and_then(|time| time.elapsed().ok());
                whole = !text.is_empty() && text.len() as u64 == now.len();
            }
            content?;
            Selection::from_toml_str(&text)
        });
    Read {
        half_saved: !whole || selection.is_err(),
        selection,
        age,
    }
}

/// [`read`] for an app that starts and has no theme to keep. An empty or
/// broken file that changed a moment ago gets a short time to be finished.
pub(super) fn read_at_start(env: &Env) -> Read {
    let start = Instant::now();
    loop {
        let read = read(env);
        let changing = read.half_saved && read.age.is_some_and(|age| age < START_LIMIT);
        if !changing || start.elapsed() >= START_LIMIT {
            return read;
        }
        std::thread::sleep(START_STEP);
    }
}

/// Decides when a read is believed.
///
/// Half a save is mostly an empty file, or one that is cut off and does not
/// parse. It can also be valid, with `mode` still to come; then only the time
/// of the last change gives it away.
///
/// Each kind has its own limit, so that time spent on one does not make the
/// other believed too early.
#[derive(Debug)]
pub(super) struct Doubt {
    /// The last event about a file, for a file whose own time is of no use.
    event: Instant,
    /// The time since the first of the empty or broken reads in a row.
    half_saved: Duration,
    /// The time spent in doubt about files that parse.
    whole: Duration,
    /// The last read in doubt: whether it was a half save, and when.
    last: Option<(bool, Instant)>,
}

impl Doubt {
    pub(super) fn new(now: Instant) -> Doubt {
        Doubt {
            event: now,
            half_saved: Duration::ZERO,
            whole: Duration::ZERO,
            last: None,
        }
    }

    /// Something happened to a file.
    pub(super) fn event(&mut self, now: Instant) {
        self.event = now;
    }

    /// Forget the time in doubt so far. For a pause in which nobody looked at
    /// the file, so that it does not count towards a limit.
    pub(super) fn restart(&mut self) {
        *self = Doubt::new(self.event);
    }

    /// How long to wait before looking again, if no event comes first. Zero:
    /// the read is believed now, and the next one starts afresh.
    pub(super) fn wait(&mut self, read: &Read, now: Instant) -> Duration {
        if let Some((half_saved, then)) = self.last.take() {
            let spent = now.saturating_duration_since(then);
            if half_saved {
                self.half_saved += spent;
            } else {
                self.whole += spent;
            }
        }
        let (needed, quiet, spent, limit) = if read.half_saved {
            let quiet = read
                .age
                .unwrap_or_else(|| now.saturating_duration_since(self.event));
            (HALF_SAVED, quiet, self.half_saved, LIMIT_HALF_SAVED)
        } else {
            self.half_saved = Duration::ZERO;
            // No file, or no useful time: nothing speaks against it.
            let quiet = read.age.unwrap_or(Duration::MAX);
            (WHOLE, quiet, self.whole, LIMIT_WHOLE)
        };
        if quiet >= needed || spent >= limit {
            self.restart();
            return Duration::ZERO;
        }
        self.last = Some((read.half_saved, now));
        needed - quiet
    }
}

#[cfg(test)]
mod tests;
