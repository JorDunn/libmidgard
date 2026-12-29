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
use midgard::live::{current, watch, AppearanceEvent, WatchOptions};
use midgard_config::Config;
use midgard_theme::{Mode, Preference, Selection};

static ENV: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    let guard = ENV.lock().unwrap_or_else(|e| e.into_inner());
    // Keep the tests away from the real home and system folders.
    let root = outside();
    std::env::set_var("HOME", root.join("home"));
    std::env::set_var("XDG_CONFIG_HOME", root.join("config"));
    std::env::set_var("XDG_CONFIG_DIRS", root.join("etc"));
    std::env::set_var("XDG_DATA_HOME", root.join("data"));
    std::env::set_var("XDG_DATA_DIRS", root.join("share"));
    guard
}

/// Where the XDG variables point during a test. A test that makes it also
/// removes it.
fn outside() -> PathBuf {
    std::env::temp_dir().join(format!("libmidgard-outside-{}", std::process::id()))
}

/// How long a test waits for an event it expects. Far more than the watcher
/// needs, because a busy machine can hold up a file write for many seconds. A
/// passing test does not wait this long.
const EXPECT: Duration = Duration::from_secs(60);
/// How long [`assert_quick_once`] goes on trying.
const PATIENCE: Duration = Duration::from_secs(30);
/// How long a test listens to prove no (further) event comes. Well past
/// the 100 ms debounce.
const QUIET: Duration = Duration::from_millis(500);

/// A unique temp config directory, removed on drop.
struct Tmp(PathBuf);

impl Tmp {
    fn new(name: &str) -> Tmp {
        let dir = std::env::temp_dir().join(format!("libmidgard-{name}-{}", std::process::id()));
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

fn expect_changed<S>(
    rt: &tokio::runtime::Runtime,
    s: &mut S,
) -> std::sync::Arc<midgard_theme::Theme>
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

/// Passes as soon as one `attempt` takes less than `limit`. A busy machine
/// makes some attempts slow, but code that waits too long makes every one slow.
#[track_caller]
fn assert_quick_once(limit: Duration, mut attempt: impl FnMut() -> Duration) {
    let end = Instant::now() + PATIENCE;
    let mut best = Duration::MAX;
    for tries in 1.. {
        best = best.min(attempt());
        if best < limit {
            return;
        }
        // A few tries even if one of them took all the time.
        assert!(
            tries < 3 || Instant::now() < end,
            "the quickest of {tries} tries took {best:?}, not under {limit:?}"
        );
    }
}

/// How long after `save` the theme called `name` arrives. The time that the
/// save takes is not counted.
#[track_caller]
fn time_to<S>(rt: &tokio::runtime::Runtime, s: &mut S, name: &str, save: impl FnOnce()) -> Duration
where
    S: Stream<Item = AppearanceEvent> + Unpin,
{
    save();
    let saved = Instant::now();
    expect_theme(rt, s, name);
    saved.elapsed()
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
fn a_saved_selection_emits_exactly_one_changed() {
    let _env = lock();
    let tmp = Tmp::new("saved");
    tmp.write("theme.toml", LIGHT);
    let rt = runtime();
    let mut events = watch(tmp.options(false));

    let selection = Selection {
        theme: "classic".into(),
        mode: Preference::Fixed(Mode::Dark),
        ..Selection::default()
    };
    Config::in_dir(&tmp.0).save_selection(&selection).unwrap();
    let theme = expect_changed(&rt, &mut events);
    assert_eq!((theme.id.as_str(), theme.mode), ("classic", Mode::Dark));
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
        let mut last = next_within(&rt, &mut events, EXPECT);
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

    assert_quick_once(CURRENT_LIMIT, || {
        let start = Instant::now();
        let loaded = current(&tmp.options(true));
        let took = start.elapsed();

        // The 250 ms portal timeout must actually be what ends the wait.
        assert!(
            took >= Duration::from_millis(200),
            "current() took only {took:?}"
        );
        assert!(loaded.error.is_none(), "{:?}", loaded.error);
        assert_eq!(loaded.theme.id, "classic");
        took
    });
}

/// The longest an app's first frame may wait for [`current`].
const CURRENT_LIMIT: Duration = Duration::from_millis(300);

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

/// Saved with `midgard-config`, as the settings app does it.
#[test]
fn a_saved_user_theme_or_its_base_restyles() {
    let _env = lock();
    let tmp = Tmp::new("saved-theme");
    let config = Config::in_dir(&tmp.0);
    let classic = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../midgard-theme/themes/classic.toml"
    ));
    let base = classic.unwrap().replacen("\"classic\"", "\"base\"", 1);
    tmp.write("themes/base.toml", &base);
    let mine = config.create_theme("mine", "Mine", "base");
    mine.save().unwrap();
    tmp.write("theme.toml", "theme = \"mine\"\nmode = \"light\"\n");
    let rt = runtime();
    let mut events = watch(tmp.options(false));

    let radius = "geometry.radius.control";
    let edit = config.edit_theme("mine").set(radius, 5);
    edit.save().unwrap();
    let theme = expect_changed(&rt, &mut events);
    assert_eq!(theme.geometry.radius.control, 5.0);
    expect_quiet(&rt, &mut events);

    let edit = config.edit_theme("base").set("geometry.radius.row", 7);
    edit.save().unwrap();
    let theme = expect_changed(&rt, &mut events);
    assert_eq!(theme.geometry.radius.control, 5.0);
    assert_eq!(theme.geometry.radius.row, 7.0);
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
        "unix:path=/nonexistent/libmidgard-test-bus",
    );
}

#[test]
fn current_without_a_bus_returns_within_300_ms() {
    let _env = lock();
    without_a_bus();
    let tmp = Tmp::new("current");
    tmp.write("theme.toml", "theme = \"classic\"\nmode = \"dark\"\n");

    assert_quick_once(CURRENT_LIMIT, || {
        let start = Instant::now();
        let loaded = current(&tmp.options(true));
        let took = start.elapsed();

        assert!(loaded.error.is_none(), "{:?}", loaded.error);
        assert_eq!(loaded.theme.id, "classic");
        assert_eq!(loaded.theme.mode, Mode::Dark);
        took
    });
}

// How soon the news comes. Only real time can tell. The limits are the 100 ms
// debounce and the half second for an empty file, with room.

const CLASSIC_DARK: &str = "schema = 2\ntheme = \"classic\"\nmode = \"dark\"\n";

#[test]
fn a_saved_selection_restyles_soon() {
    let _env = lock();
    let tmp = Tmp::new("soon");
    tmp.write("theme.toml", DARK);
    let rt = runtime();
    let mut events = watch(tmp.options(false));

    let mut next = [(CLASSIC_DARK, "Classic"), (DARK, "Index")]
        .into_iter()
        .cycle();
    assert_quick_once(Duration::from_millis(400), || {
        let (text, name) = next.next().unwrap();
        time_to(&rt, &mut events, name, || {
            tmp.save_atomic("theme.toml", text)
        })
    });
}

#[test]
fn an_emptied_selection_restyles_soon() {
    let _env = lock();
    let tmp = Tmp::new("soon-empty");
    tmp.write("theme.toml", CLASSIC);
    let rt = runtime();
    let mut events = watch(tmp.options(false));

    let mut first = true;
    assert_quick_once(Duration::from_secs(1), || {
        if !std::mem::take(&mut first) {
            tmp.save_atomic("theme.toml", CLASSIC);
            expect_theme(&rt, &mut events, "Classic");
        }
        time_to(&rt, &mut events, "Index", || tmp.write("theme.toml", ""))
    });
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

/// Wait until the theme called `name` arrives. Under load the watcher may
/// read between two steps of a test and report that state first.
#[track_caller]
fn expect_theme<S>(rt: &tokio::runtime::Runtime, s: &mut S, name: &str)
where
    S: Stream<Item = AppearanceEvent> + Unpin,
{
    let mut last = None;
    while let Some(event) = next_within(rt, s, EXPECT) {
        if matches!(&event, AppearanceEvent::Changed(theme) if theme.name == name) {
            return;
        }
        last = Some(event);
    }
    panic!("expected the theme {name}, last got {last:?}");
}

/// Options for a config folder at `rel`, which the test makes itself.
fn options_at(tmp: &Tmp, rel: &str) -> WatchOptions {
    WatchOptions {
        config_dir: Some(tmp.0.join(rel)),
        portal: false,
    }
}

/// Make the folder of `rel`, and at once write the file in it.
fn make(tmp: &Tmp, rel: &str, text: &str) {
    std::fs::create_dir_all(tmp.0.join(rel).parent().unwrap()).unwrap();
    tmp.write(rel, text);
}

/// Index in the mode that the empty selection does not give. With no portal
/// `auto` is the theme's own default, so read it instead of assuming it.
fn other_mode(options: &WatchOptions) -> (Mode, &'static str) {
    match current(options).theme.mode {
        Mode::Light => (Mode::Dark, DARK),
        Mode::Dark => (Mode::Light, LIGHT),
    }
}

const CLASSIC: &str = "schema = 2\ntheme = \"classic\"\nmode = \"light\"\n";

#[test]
fn a_config_folder_made_after_the_start_is_followed() {
    let _env = lock();
    let tmp = Tmp::new("missing");
    let options = options_at(&tmp, "midgard");
    let (mode, text) = other_mode(&options);
    let rt = runtime();
    let mut events = watch(options);

    make(&tmp, "midgard/theme.toml", text);
    assert_eq!(expect_changed(&rt, &mut events).mode, mode);
    // The folder itself is watched from now on.
    tmp.save_atomic("midgard/theme.toml", CLASSIC);
    expect_theme(&rt, &mut events, "Classic");
    expect_quiet(&rt, &mut events);
}

#[test]
fn several_missing_folders_made_at_once_are_followed() {
    let _env = lock();
    let tmp = Tmp::new("missing-many");
    let rt = runtime();
    let mut events = watch(options_at(&tmp, "home/.config/midgard"));

    make(&tmp, "home/.config/midgard/theme.toml", CLASSIC);
    expect_theme(&rt, &mut events, "Classic");
    tmp.save_atomic("home/.config/midgard/theme.toml", DARK);
    expect_theme(&rt, &mut events, "Index");
}

#[test]
fn missing_folders_made_one_at_a_time_change_nothing_until_the_file_is_there() {
    let _env = lock();
    let tmp = Tmp::new("missing-steps");
    let rt = runtime();
    let mut events = watch(options_at(&tmp, "home/.config/midgard"));

    for dir in ["home", "home/.config", "home/.config/midgard"] {
        std::fs::create_dir(tmp.0.join(dir)).unwrap();
        expect_quiet(&rt, &mut events);
    }
    tmp.write("home/.config/midgard/theme.toml", CLASSIC);
    expect_theme(&rt, &mut events, "Classic");
}

/// The folder's own event opens the debounce window, and the watch moves into
/// the folder at its end. Write the file at moments all around that one.
#[test]
fn a_file_written_while_the_watch_moves_into_a_new_folder_is_not_missed() {
    let _env = lock();
    let rt = runtime();
    for delay in (90..=115).step_by(1) {
        let tmp = Tmp::new("missing-race");
        let mut events = watch(options_at(&tmp, "a/midgard"));
        std::fs::create_dir_all(tmp.0.join("a/midgard")).unwrap();
        std::thread::sleep(Duration::from_millis(delay));
        tmp.save_atomic("a/midgard/theme.toml", CLASSIC);
        expect_theme(&rt, &mut events, "Classic");
    }
}

#[test]
fn a_config_folder_deleted_and_made_again_is_followed() {
    let _env = lock();
    let tmp = Tmp::new("remade");
    make(&tmp, "home/midgard/theme.toml", CLASSIC);
    let rt = runtime();
    let mut events = watch(options_at(&tmp, "home/midgard"));

    // Gone for a while, with the folder above it.
    std::fs::remove_dir_all(tmp.0.join("home")).unwrap();
    expect_theme(&rt, &mut events, "Index");
    make(&tmp, "home/midgard/theme.toml", CLASSIC);
    expect_theme(&rt, &mut events, "Classic");

    // Made again at once, so that the watcher sees only the new folder.
    std::fs::remove_dir_all(tmp.0.join("home/midgard")).unwrap();
    make(&tmp, "home/midgard/theme.toml", DARK);
    expect_theme(&rt, &mut events, "Index");
    tmp.save_atomic("home/midgard/theme.toml", CLASSIC);
    expect_theme(&rt, &mut events, "Classic");
}

/// The kernel reports a deleted folder on the folder's own watch only when
/// nothing uses it any more, and a shell may still be in it. The folder is
/// empty, so no deleted file gives the change away either.
#[test]
fn a_deleted_config_folder_that_is_still_in_use_is_followed_when_made_again() {
    let _env = lock();
    let tmp = Tmp::new("remade-in-use");
    let folder = tmp.0.join("midgard");
    std::fs::create_dir(&folder).unwrap();
    let rt = runtime();
    let mut events = watch(options_at(&tmp, "midgard"));

    let _in_use = std::fs::File::open(&folder).unwrap();
    std::fs::remove_dir(&folder).unwrap();
    make(&tmp, "midgard/theme.toml", CLASSIC);
    expect_theme(&rt, &mut events, "Classic");
}

const MINE: &str = "schema = 2\nid = \"mine\"\nextends = \"index\"\nname = \"Mine\"\n";
const SELECT_MINE: &str = "theme = \"mine\"\nmode = \"light\"\n";

fn expect_rejected<S>(rt: &tokio::runtime::Runtime, s: &mut S)
where
    S: Stream<Item = AppearanceEvent> + Unpin,
{
    match next_within(rt, s, EXPECT) {
        Some(AppearanceEvent::Rejected { .. }) => {}
        other => panic!("expected Rejected, got {other:?}"),
    }
}

#[test]
fn a_selected_theme_that_appears_later_is_picked_up() {
    let _env = lock();
    let tmp = Tmp::new("theme-later");
    let rt = runtime();
    let mut events = watch(options_at(&tmp, "midgard"));

    make(&tmp, "midgard/theme.toml", SELECT_MINE);
    expect_rejected(&rt, &mut events);
    make(&tmp, "midgard/themes/mine.toml", MINE);
    expect_theme(&rt, &mut events, "Mine");
}

/// Removes [`outside`] at the end of a test.
struct Outside;

impl Drop for Outside {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(outside());
    }
}

#[test]
fn a_theme_in_the_data_folder_is_followed() {
    let _env = lock();
    let tmp = Tmp::new("data-theme");
    let _outside = Outside;
    let themes = outside().join("data/midgard/themes");
    tmp.write("theme.toml", DARK);
    let rt = runtime();
    let mut events = watch(tmp.options(false));

    tmp.save_atomic("theme.toml", SELECT_MINE);
    expect_rejected(&rt, &mut events);
    std::fs::create_dir_all(&themes).unwrap();
    std::fs::write(themes.join("mine.toml"), MINE).unwrap();
    expect_theme(&rt, &mut events, "Mine");
    std::fs::write(themes.join("mine.toml"), MINE.replace("Mine", "Edited")).unwrap();
    expect_theme(&rt, &mut events, "Edited");
}

/// How long dropped watchers get to end. A dropped watcher ends by itself, so
/// this only has to outlast a starved machine: with the test process held to
/// 0.3% of one CPU, five have taken 170 s. A passing test does not wait this
/// long, since it goes on as soon as nothing is left.
const GONE: Duration = Duration::from_secs(300);

/// Watcher threads and inotify descriptors of this process.
fn in_use() -> (usize, usize) {
    let threads = std::fs::read_dir("/proc/self/task")
        .unwrap()
        .flatten()
        .filter(|t| {
            std::fs::read_to_string(t.path().join("comm")).is_ok_and(|n| n.trim() == "libmidgard")
        })
        .count();
    let descriptors = std::fs::read_dir("/proc/self/fd")
        .unwrap()
        .flatten()
        .filter(|fd| {
            std::fs::read_link(fd.path()).is_ok_and(|to| to.to_string_lossy().contains("inotify"))
        })
        .count();
    (threads, descriptors)
}

#[test]
fn a_dropped_watcher_leaves_no_thread_or_descriptor() {
    let _env = lock();
    let tmp = Tmp::new("dropped");
    // Watchers of earlier tests may still be ending.
    let none_left = || {
        let end = Instant::now() + GONE;
        while in_use() != (0, 0) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
        }
        in_use()
    };
    assert_eq!(none_left(), (0, 0));
    let five = || -> Vec<_> {
        (0..5)
            .map(|_| watch(options_at(&tmp, "a/midgard")))
            .collect()
    };
    // Idle watchers: nothing but the drop itself can end them.
    let watchers = five();
    assert_eq!(in_use().1, 5);
    drop(watchers);
    assert_eq!(none_left(), (0, 0));
    // Watchers dropped while a change is on its way to them.
    let watchers = five();
    assert_eq!(in_use().1, 5);
    make(&tmp, "a/midgard/theme.toml", CLASSIC);
    drop(watchers);
    assert_eq!(none_left(), (0, 0));
}

/// A complete theme file, to be extended. A child that states only its id
/// and `extends` takes this name.
fn parent(id: &str, name: &str) -> String {
    midgard_theme::INDEX_TOML
        .replacen("id = \"index\"", &format!("id = \"{id}\""), 1)
        .replacen("name = \"Index\"", &format!("name = \"{name}\""), 1)
}

fn child(id: &str, extends: &str) -> String {
    format!("schema = 2\nid = \"{id}\"\nextends = \"{extends}\"\n")
}

#[test]
fn saving_the_theme_that_is_extended_restyles() {
    let _env = lock();
    let tmp = Tmp::new("parent-saved");
    tmp.write("themes/base.toml", &parent("base", "One"));
    tmp.write("themes/mine.toml", &child("mine", "base"));
    tmp.write("theme.toml", SELECT_MINE);
    let rt = runtime();
    let mut events = watch(tmp.options(false));

    tmp.save_atomic("themes/base.toml", &parent("base", "Two"));
    expect_theme(&rt, &mut events, "Two");
    tmp.write("themes/base.toml", &parent("base", "Three"));
    expect_theme(&rt, &mut events, "Three");
    // A save that changes nothing emits nothing.
    tmp.save_atomic("themes/base.toml", &parent("base", "Three"));
    expect_quiet(&rt, &mut events);
}

/// `extends` is one level only, so a theme two levels down is refused. The
/// files of the whole chain are followed, and mending it restyles.
#[test]
fn a_chain_of_extended_themes_is_followed_until_it_loads() {
    let _env = lock();
    let tmp = Tmp::new("parent-chain");
    tmp.write("themes/base.toml", &parent("base", "Base"));
    tmp.write("themes/middle.toml", &child("middle", "base"));
    tmp.write("themes/mine.toml", &child("mine", "middle"));
    tmp.write("theme.toml", SELECT_MINE);
    let rt = runtime();
    let mut events = watch(tmp.options(false));

    tmp.save_atomic("themes/base.toml", &parent("base", "Base again"));
    expect_quiet(&rt, &mut events);
    tmp.save_atomic("themes/middle.toml", &parent("middle", "Middle"));
    expect_theme(&rt, &mut events, "Middle");
    tmp.save_atomic("themes/middle.toml", &parent("middle", "Middle again"));
    expect_theme(&rt, &mut events, "Middle again");
}

#[test]
fn a_theme_that_starts_to_extend_another_follows_the_new_parent() {
    let _env = lock();
    let tmp = Tmp::new("parent-switched");
    tmp.write("themes/old.toml", &parent("old", "Old"));
    tmp.write("themes/new.toml", &parent("new", "New"));
    tmp.write("themes/mine.toml", &child("mine", "old"));
    tmp.write("theme.toml", SELECT_MINE);
    let rt = runtime();
    let mut events = watch(tmp.options(false));

    tmp.save_atomic("themes/mine.toml", &child("mine", "new"));
    expect_theme(&rt, &mut events, "New");
    tmp.save_atomic("themes/new.toml", &parent("new", "Newer"));
    expect_theme(&rt, &mut events, "Newer");
    tmp.save_atomic("themes/old.toml", &parent("old", "Ignored"));
    expect_quiet(&rt, &mut events);
}

#[test]
fn an_extended_theme_that_appears_later_is_picked_up() {
    let _env = lock();
    let tmp = Tmp::new("parent-later");
    tmp.write("themes/mine.toml", &child("mine", "base"));
    tmp.write("theme.toml", SELECT_MINE);
    let rt = runtime();
    let mut events = watch(tmp.options(false));

    tmp.save_atomic("themes/base.toml", &parent("base", "Late"));
    expect_theme(&rt, &mut events, "Late");
    tmp.save_atomic("themes/base.toml", &parent("base", "Later"));
    expect_theme(&rt, &mut events, "Later");
}

#[test]
fn an_extended_theme_in_a_data_folder_that_appears_later_is_followed() {
    let _env = lock();
    let tmp = Tmp::new("parent-data");
    let _outside = Outside;
    let themes = outside().join("data/midgard/themes");
    tmp.write("themes/mine.toml", &child("mine", "base"));
    tmp.write("theme.toml", SELECT_MINE);
    let rt = runtime();
    let mut events = watch(tmp.options(false));

    std::fs::create_dir_all(&themes).unwrap();
    std::fs::write(themes.join("base.toml"), parent("base", "Data")).unwrap();
    expect_theme(&rt, &mut events, "Data");
    std::fs::write(themes.join("base.toml"), parent("base", "Edited")).unwrap();
    expect_theme(&rt, &mut events, "Edited");
}

#[test]
fn a_broken_extended_theme_is_rejected_and_repairing_it_restyles() {
    let _env = lock();
    let tmp = Tmp::new("parent-broken");
    tmp.write("themes/base.toml", &parent("base", "Sound"));
    tmp.write("themes/mine.toml", &child("mine", "base"));
    tmp.write("theme.toml", SELECT_MINE);
    let rt = runtime();
    let mut events = watch(tmp.options(false));

    tmp.save_atomic("themes/base.toml", "schema = [");
    expect_rejected(&rt, &mut events);
    expect_quiet(&rt, &mut events);
    tmp.save_atomic("themes/base.toml", &parent("base", "Mended"));
    expect_theme(&rt, &mut events, "Mended");
}

#[test]
fn themes_that_extend_in_a_circle_are_followed_until_one_is_mended() {
    let _env = lock();
    let tmp = Tmp::new("parent-circle");
    tmp.write("themes/mine.toml", &child("mine", "mine"));
    tmp.write("themes/a.toml", &child("a", "b"));
    tmp.write("themes/b.toml", &child("b", "c"));
    tmp.write("themes/c.toml", &child("c", "a"));
    tmp.write("theme.toml", SELECT_MINE);
    let rt = runtime();
    let mut events = watch(tmp.options(false));

    // Itself.
    tmp.save_atomic("themes/mine.toml", &child("mine", "a"));
    expect_rejected(&rt, &mut events);
    expect_quiet(&rt, &mut events);
    // A loop further up.
    tmp.save_atomic("themes/a.toml", &parent("a", "Out of the loop"));
    expect_theme(&rt, &mut events, "Out of the loop");
}
