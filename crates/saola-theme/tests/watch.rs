//! The watcher against real files in a temp directory.
//!
//! Every test holds `ENV`: the watcher and `current()` read the process
//! environment (XDG paths, `DBUS_SESSION_BUS_ADDRESS`), and one test changes
//! it, so the tests in this binary run one at a time.
#![cfg(feature = "live")]

use std::future::poll_fn;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use futures_core::Stream;
use saola_theme::live::{current, watch, AppearanceEvent, WatchOptions};
use saola_tokens::Mode;

static ENV: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    ENV.lock().unwrap_or_else(|e| e.into_inner())
}

/// How long a test waits for an event it expects.
const EXPECT: Duration = Duration::from_secs(3);
/// How long a test listens to prove no (further) event comes. Well past
/// the 100 ms debounce.
const QUIET: Duration = Duration::from_millis(500);

/// A unique temp config directory, removed on drop.
struct Tmp(PathBuf);

impl Tmp {
    fn new(name: &str) -> Tmp {
        let dir =
            std::env::temp_dir().join(format!("saola-appearance-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("themes")).unwrap();
        Tmp(dir)
    }

    /// Write in place (truncate and write the same inode).
    fn write(&self, rel: &str, text: &str) {
        std::fs::write(self.0.join(rel), text).unwrap();
    }

    /// Write the way most editors save: a temp file renamed over the target.
    fn save_atomic(&self, rel: &str, text: &str) {
        let tmp = self.0.join(format!("{rel}.part"));
        std::fs::write(&tmp, text).unwrap();
        std::fs::rename(&tmp, self.0.join(rel)).unwrap();
    }

    fn options(&self, portal: bool) -> WatchOptions {
        WatchOptions {
            config_dir: Some(self.0.clone()),
            portal,
        }
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
}

/// The next event, or `None` if none arrives within `wait`.
fn next_within<S>(rt: &tokio::runtime::Runtime, s: &mut S, wait: Duration) -> Option<S::Item>
where
    S: Stream + Unpin,
{
    rt.block_on(async {
        tokio::time::timeout(wait, poll_fn(|cx| Pin::new(&mut *s).poll_next(cx)))
            .await
            .ok()
            .flatten()
    })
}

fn expect_changed<S>(rt: &tokio::runtime::Runtime, s: &mut S) -> std::sync::Arc<saola_tokens::Theme>
where
    S: Stream<Item = AppearanceEvent> + Unpin,
{
    match next_within(rt, s, EXPECT) {
        Some(AppearanceEvent::Changed(theme)) => theme,
        other => panic!("expected Changed, got {other:?}"),
    }
}

fn expect_quiet<S>(rt: &tokio::runtime::Runtime, s: &mut S)
where
    S: Stream<Item = AppearanceEvent> + Unpin,
{
    if let Some(event) = next_within(rt, s, QUIET) {
        panic!("expected no event, got {event:?}");
    }
}

const LIGHT: &str = "schema = 2\ntheme = \"index\"\nmode = \"light\"\n";
const DARK: &str = "schema = 2\ntheme = \"index\"\nmode = \"dark\"\n";

#[test]
fn an_atomic_save_of_theme_toml_emits_exactly_one_changed() {
    let _env = lock();
    let tmp = Tmp::new("atomic");
    tmp.write("theme.toml", LIGHT);
    let rt = runtime();
    let mut events = watch(tmp.options(false));

    tmp.save_atomic("theme.toml", DARK);
    assert_eq!(expect_changed(&rt, &mut events).mode, Mode::Dark);
    expect_quiet(&rt, &mut events);
}

#[test]
fn a_burst_of_writes_is_debounced_into_one_changed() {
    let _env = lock();
    let tmp = Tmp::new("burst");
    tmp.write("theme.toml", LIGHT);
    let rt = runtime();
    let mut events = watch(tmp.options(false));

    // Three saves meant to land inside one 100 ms window; only the last
    // one counts.
    let start = Instant::now();
    tmp.write("theme.toml", DARK);
    tmp.write("theme.toml", LIGHT);
    tmp.write("theme.toml", DARK);
    let took = start.elapsed();

    if took < BURST_BUDGET {
        // The writes all landed inside the window opened by the first one,
        // so the burst must collapse into exactly one event.
        assert_eq!(expect_changed(&rt, &mut events).mode, Mode::Dark);
        expect_quiet(&rt, &mut events);
    } else {
        // The machine stalled between writes, so they may span two windows
        // and the strict count proves nothing. Still require that the
        // watcher settles on the last value.
        eprintln!("burst writes took {took:?}; checking only the final value");
        let mut last = None;
        while let Some(event) = next_within(&rt, &mut events, QUIET) {
            last = Some(event);
        }
        match last {
            Some(AppearanceEvent::Changed(theme)) => assert_eq!(theme.mode, Mode::Dark),
            other => panic!("expected a final Changed, got {other:?}"),
        }
    }
}

/// Writes that finish within this time are inside one debounce window by
/// construction: the window is 100 ms from the first event, and the margin
/// covers the delay between a write and its inotify event being read.
const BURST_BUDGET: Duration = Duration::from_millis(50);

/// A bus socket that accepts connections and never answers, as a hung
/// session bus would. The listener thread holds every stream open.
fn silent_bus(dir: &std::path::Path) -> String {
    let path = dir.join("silent-bus");
    let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
    std::thread::spawn(move || {
        let mut held = Vec::new();
        for stream in listener.incoming().flatten() {
            held.push(stream);
        }
    });
    format!("unix:path={}", path.display())
}

#[test]
fn current_gives_up_on_a_bus_that_never_answers_within_300_ms() {
    let _env = lock();
    let tmp = Tmp::new("silent-bus");
    std::env::set_var("DBUS_SESSION_BUS_ADDRESS", silent_bus(&tmp.0));
    tmp.write("theme.toml", "theme = \"classic\"\nmode = \"dark\"\n");

    let start = Instant::now();
    let loaded = current(&tmp.options(true));
    let took = start.elapsed();

    // The 250 ms portal timeout must actually be what ends the wait.
    assert!(
        took >= Duration::from_millis(200),
        "current() took only {took:?}"
    );
    assert!(took < Duration::from_millis(300), "current() took {took:?}");
    assert!(loaded.error.is_none(), "{:?}", loaded.error);
    assert_eq!(loaded.theme.id, "classic");
}

#[test]
fn a_save_that_changes_nothing_emits_nothing() {
    let _env = lock();
    let tmp = Tmp::new("noop");
    tmp.write("theme.toml", LIGHT);
    let rt = runtime();
    let mut events = watch(tmp.options(false));

    tmp.save_atomic("theme.toml", LIGHT);
    // A comment changes the file but not the resolved theme.
    tmp.write("theme.toml", &format!("# hello\n{LIGHT}"));
    // So does a file next to it.
    tmp.write("panel.toml", "bottom = true\n");
    expect_quiet(&rt, &mut events);
}

#[test]
fn editing_the_active_user_theme_restyles_and_follows_the_selection() {
    let _env = lock();
    let tmp = Tmp::new("user-theme");
    let mine =
        |name: &str| format!("schema = 2\nid = \"mine\"\nextends = \"index\"\nname = \"{name}\"\n");
    tmp.write("themes/mine.toml", &mine("Mine"));
    tmp.write("theme.toml", "theme = \"mine\"\nmode = \"light\"\n");
    let rt = runtime();
    let mut events = watch(tmp.options(false));

    tmp.save_atomic("themes/mine.toml", &mine("Mine again"));
    assert_eq!(expect_changed(&rt, &mut events).name, "Mine again");
    expect_quiet(&rt, &mut events);

    // Select a built-in: the user theme's file is no longer followed.
    tmp.save_atomic("theme.toml", LIGHT);
    assert_eq!(expect_changed(&rt, &mut events).id, "index");
    tmp.save_atomic("themes/mine.toml", &mine("Ignored"));
    expect_quiet(&rt, &mut events);
}

#[test]
fn a_broken_selection_is_rejected_and_the_theme_kept() {
    let _env = lock();
    let tmp = Tmp::new("rejected");
    tmp.write("theme.toml", DARK);
    let rt = runtime();
    let mut events = watch(tmp.options(false));

    tmp.save_atomic("theme.toml", "mode = \"blue\"\n");
    match next_within(&rt, &mut events, EXPECT) {
        Some(AppearanceEvent::Rejected { kept, .. }) => assert_eq!(kept.mode, Mode::Dark),
        other => panic!("expected Rejected, got {other:?}"),
    }
    expect_quiet(&rt, &mut events);

    // Fixing the file restyles again.
    tmp.save_atomic("theme.toml", LIGHT);
    assert_eq!(expect_changed(&rt, &mut events).mode, Mode::Light);
}

/// Point the session bus at a socket that does not exist, for this
/// process only. The caller holds `ENV`.
fn without_a_bus() {
    std::env::set_var(
        "DBUS_SESSION_BUS_ADDRESS",
        "unix:path=/nonexistent/saola-appearance-test-bus",
    );
}

#[test]
fn current_without_a_bus_returns_within_300_ms() {
    let _env = lock();
    without_a_bus();
    let tmp = Tmp::new("current");
    tmp.write("theme.toml", "theme = \"classic\"\nmode = \"dark\"\n");

    let start = Instant::now();
    let loaded = current(&tmp.options(true));
    let took = start.elapsed();

    assert!(took < Duration::from_millis(300), "current() took {took:?}");
    assert!(loaded.error.is_none(), "{:?}", loaded.error);
    assert_eq!(loaded.theme.id, "classic");
    assert_eq!(loaded.theme.mode, Mode::Dark);
}

#[test]
fn watch_without_a_bus_carries_on_with_file_events() {
    let _env = lock();
    without_a_bus();
    let tmp = Tmp::new("no-bus");
    tmp.write("theme.toml", LIGHT);
    let rt = runtime();
    let mut events = watch(tmp.options(true));

    tmp.save_atomic("theme.toml", DARK);
    assert_eq!(expect_changed(&rt, &mut events).mode, Mode::Dark);
    expect_quiet(&rt, &mut events);
}

#[test]
fn current_reports_a_broken_selection_with_the_fallback() {
    let _env = lock();
    let tmp = Tmp::new("current-broken");
    tmp.write("theme.toml", "theme = [\n");
    let loaded = current(&tmp.options(false));
    assert!(loaded.error.is_some());
    assert_eq!(loaded.theme.id, "index");
}
