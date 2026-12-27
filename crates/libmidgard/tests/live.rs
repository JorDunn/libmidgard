//! `live::stream` turns an edit of `theme.toml` into a theme event, with no
//! session bus and no display. `live::subscription_with` also hands over the
//! theme as it is when it starts, so nothing that changed since
//! `live::initial_with` is missed. Needs the `live` feature.
//!
//! The tests with a portal use a fake one on a private socket, never the real
//! session bus.
//!
//! The last part is about programs that save `theme.toml` in place: they
//! empty the file and then write it, and a read may fall in between.
#![cfg(feature = "live")]

use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use iced::advanced::subscription::into_recipes;
use iced::futures::stream::{self, BoxStream};
use iced::futures::{FutureExt, StreamExt};
use midgard::live::{self, AppearanceEvent, WatchOptions};
use midgard_theme::{Mode, Theme};

// `watch` and `current` read the process environment; keep tests serial.
static ENV: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    let guard = ENV.lock().unwrap_or_else(|e| e.into_inner());
    // Keep the tests away from the real home, system folders and bus.
    for name in [
        "HOME",
        "XDG_CONFIG_HOME",
        "XDG_CONFIG_DIRS",
        "XDG_DATA_HOME",
        "XDG_DATA_DIRS",
    ] {
        std::env::set_var(name, "/nonexistent/libmidgard-live");
    }
    std::env::set_var(
        "DBUS_SESSION_BUS_ADDRESS",
        "unix:path=/nonexistent/libmidgard-live/bus",
    );
    guard
}

struct Tmp(PathBuf);

impl Tmp {
    fn new(name: &str) -> Tmp {
        let dir =
            std::env::temp_dir().join(format!("libmidgard-live-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("themes")).unwrap();
        Tmp(dir)
    }

    fn options(&self) -> WatchOptions {
        WatchOptions {
            config_dir: Some(self.0.clone()),
            portal: false,
        }
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Poll the stream until it yields, or give up after `wait`.
fn next_within<S: iced::futures::Stream + Unpin>(s: &mut S, wait: Duration) -> Option<S::Item> {
    let end = Instant::now() + wait;
    while Instant::now() < end {
        if let Some(item) = s.next().now_or_never() {
            return item;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    None
}

#[test]
fn editing_theme_toml_yields_a_restyled_theme() {
    let _g = lock();
    let tmp = Tmp::new("edit");
    std::fs::write(
        tmp.0.join("theme.toml"),
        "schema = 2\ntheme = \"index\"\nmode = \"light\"\n",
    )
    .unwrap();

    let start = live::initial_with(&tmp.options());
    assert_eq!(start.mode, Mode::Light);

    let mut events = live::stream(tmp.options());
    std::fs::write(
        tmp.0.join("theme.toml"),
        "schema = 2\ntheme = \"index\"\nmode = \"dark\"\n",
    )
    .unwrap();

    match next_within(&mut events, Duration::from_secs(3)) {
        Some(AppearanceEvent::Changed(t)) => {
            assert_eq!(t.mode, Mode::Dark);
        }
        other => panic!("expected Changed, got {other:?}"),
    }
}

/// How long a test waits for an event it expects.
const EXPECT: Duration = Duration::from_secs(5);
/// How long a test listens to prove no (further) event comes. Well past the
/// 100 ms debounce.
const QUIET: Duration = Duration::from_millis(500);

const LIGHT: &str = "schema = 2\ntheme = \"index\"\nmode = \"light\"\n";
const DARK: &str = "schema = 2\ntheme = \"index\"\nmode = \"dark\"\n";
const AUTO: &str = "schema = 2\ntheme = \"index\"\nmode = \"auto\"\n";
const CLASSIC: &str = "schema = 2\ntheme = \"classic\"\nmode = \"dark\"\n";
const BROKEN: &str = "mode = \"blue\"\n";

/// Start `live::subscription_with` the way iced's runtime does.
fn subscribe(options: WatchOptions) -> BoxStream<'static, AppearanceEvent> {
    let mut recipes = into_recipes(live::subscription_with(options));
    assert_eq!(recipes.len(), 1);
    recipes.remove(0).stream(stream::pending().boxed())
}

#[track_caller]
fn expect_changed(events: &mut BoxStream<'static, AppearanceEvent>) -> Arc<Theme> {
    match next_within(events, EXPECT) {
        Some(AppearanceEvent::Changed(theme)) => theme,
        other => panic!("expected Changed, got {other:?}"),
    }
}

#[track_caller]
fn expect_quiet(events: &mut BoxStream<'static, AppearanceEvent>) {
    if let Some(event) = next_within(events, QUIET) {
        panic!("expected no event, got {event:?}");
    }
}

/// The mode of `auto` when the system has no preference, and the other one,
/// each with its portal value.
fn auto_and_other(tmp: &Tmp) -> ((Mode, u32), (Mode, u32)) {
    let (dark, light) = ((Mode::Dark, 1), (Mode::Light, 2));
    match live::initial_with(&tmp.options()).mode {
        Mode::Dark => (dark, light),
        Mode::Light => (light, dark),
    }
}

/// The calls every client of a session bus makes.
struct FakeBus;

#[zbus::interface(name = "org.freedesktop.DBus")]
impl FakeBus {
    fn hello(&self) -> String {
        ":1.1".into()
    }
    fn add_match(&self, _rule: String) {}
    fn remove_match(&self, _rule: String) {}
    fn get_name_owner(&self, _name: String) -> String {
        ":1.2".into()
    }
}

/// A settings portal that has only `color-scheme`.
struct FakePortal(Arc<AtomicU32>);

#[zbus::interface(name = "org.freedesktop.portal.Settings")]
impl FakePortal {
    fn read_one(
        &self,
        _namespace: String,
        key: String,
    ) -> zbus::fdo::Result<zbus::zvariant::OwnedValue> {
        match key.as_str() {
            "color-scheme" => Ok(self.0.load(Ordering::SeqCst).into()),
            _ => Err(zbus::fdo::Error::Failed("no such key".into())),
        }
    }
}

/// Start a fake session bus with a portal on it, and point the process at
/// it. The caller holds `ENV`. Returns the `color-scheme` the portal gives.
fn portal(tmp: &Tmp, color_scheme: u32) -> Arc<AtomicU32> {
    portal_with_signals(tmp, color_scheme).0
}

/// [`portal`], and a sender: a `color-scheme` sent to it is announced to
/// every client with `SettingChanged`.
fn portal_with_signals(
    tmp: &Tmp,
    color_scheme: u32,
) -> (Arc<AtomicU32>, tokio::sync::mpsc::UnboundedSender<u32>) {
    let scheme = Arc::new(AtomicU32::new(color_scheme));
    let served = scheme.clone();
    let path = tmp.0.join("bus");
    let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
    listener.set_nonblocking(true).unwrap();
    let (announce, mut announced) = tokio::sync::mpsc::unbounded_channel::<u32>();
    // The bus thread lives until the test binary exits.
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .enable_time()
            .build()
            .unwrap();
        rt.block_on(async move {
            let listener = tokio::net::UnixListener::from_std(listener).unwrap();
            let held = Arc::new(Mutex::new(Vec::<zbus::Connection>::new()));
            let clients = held.clone();
            tokio::spawn(async move {
                while let Some(value) = announced.recv().await {
                    let message = zbus::Message::signal(
                        "/org/freedesktop/portal/desktop",
                        "org.freedesktop.portal.Settings",
                        "SettingChanged",
                    )
                    .unwrap()
                    // The owner that `FakeBus::get_name_owner` gives.
                    .sender(":1.2")
                    .unwrap()
                    .build(&(
                        "org.freedesktop.appearance",
                        "color-scheme",
                        zbus::zvariant::Value::from(value),
                    ))
                    .unwrap();
                    let clients = clients.lock().unwrap().clone();
                    for client in clients {
                        // A client that has gone fails; that is fine.
                        let _ = client.send(&message).await;
                    }
                }
            });
            loop {
                let (stream, _) = listener.accept().await.unwrap();
                let conn = zbus::connection::Builder::unix_stream(stream)
                    .server(zbus::Guid::generate())
                    .unwrap()
                    .p2p()
                    .serve_at("/org/freedesktop/DBus", FakeBus)
                    .unwrap()
                    .serve_at(
                        "/org/freedesktop/portal/desktop",
                        FakePortal(served.clone()),
                    )
                    .unwrap()
                    .build()
                    .await;
                held.lock().unwrap().extend(conn);
            }
        });
    });
    std::env::set_var(
        "DBUS_SESSION_BUS_ADDRESS",
        format!("unix:path={}", path.display()),
    );
    (scheme, announce)
}

fn with_portal(tmp: &Tmp) -> WatchOptions {
    WatchOptions {
        portal: true,
        ..tmp.options()
    }
}

/// What a running app shows when the user switches from a fixed mode to
/// `auto`: the saved file, then `default` in the key that Midgard had set
/// (`tests/system.rs` covers that write), then another program's choice.
#[test]
fn a_switch_to_auto_shows_the_default_mode_and_then_follows_other_programs() {
    let _g = lock();
    for (text, set_by_midgard) in [(DARK, (Mode::Dark, 1)), (LIGHT, (Mode::Light, 2))] {
        let tmp = Tmp::new("to-auto");
        let ((default, _), (other, other_value)) = auto_and_other(&tmp);
        std::fs::write(tmp.0.join("theme.toml"), text).unwrap();
        let (mode, value) = set_by_midgard;
        let (scheme, announce) = portal_with_signals(&tmp, value);
        let mut events = subscribe(with_portal(&tmp));
        assert_eq!(expect_changed(&mut events).mode, mode);

        // The file alone changes nothing: `auto` still follows the old key.
        std::fs::write(tmp.0.join("theme.toml"), AUTO).unwrap();
        expect_quiet(&mut events);
        scheme.store(0, Ordering::SeqCst);
        announce.send(0).unwrap();
        if mode == default {
            expect_quiet(&mut events);
        } else {
            assert_eq!(expect_changed(&mut events).mode, default);
        }

        scheme.store(other_value, Ordering::SeqCst);
        announce.send(other_value).unwrap();
        assert_eq!(expect_changed(&mut events).mode, other);
    }
}

#[test]
fn a_theme_change_between_initial_and_the_subscription_reaches_the_app() {
    let _g = lock();
    let tmp = Tmp::new("gap-theme");
    std::fs::write(tmp.0.join("theme.toml"), LIGHT).unwrap();
    assert_eq!(live::initial_with(&tmp.options()).id, "index");

    std::fs::write(tmp.0.join("theme.toml"), CLASSIC).unwrap();

    let mut events = subscribe(tmp.options());
    assert_eq!(expect_changed(&mut events).id, "classic");
    expect_quiet(&mut events);
}

/// The new system mode is the one a watcher assumes before the portal
/// answers, so comparing with its own starting theme shows no change.
#[test]
fn a_system_mode_change_between_initial_and_the_subscription_reaches_the_app() {
    let _g = lock();
    let tmp = Tmp::new("gap-mode");
    std::fs::write(tmp.0.join("theme.toml"), AUTO).unwrap();
    let ((auto, auto_value), (other, other_value)) = auto_and_other(&tmp);
    let scheme = portal(&tmp, other_value);
    assert_eq!(live::initial_with(&with_portal(&tmp)).mode, other);

    scheme.store(auto_value, Ordering::SeqCst);

    let mut events = subscribe(with_portal(&tmp));
    assert_eq!(expect_changed(&mut events).mode, auto);
    expect_quiet(&mut events);
}

/// The first event has to wait for the portal: a theme in the mode of "no
/// preference" would flash on the screen.
#[test]
fn a_start_with_nothing_changed_repeats_the_theme_once_in_the_right_mode() {
    let _g = lock();
    let tmp = Tmp::new("gap-none");
    std::fs::write(tmp.0.join("theme.toml"), AUTO).unwrap();
    let ((auto, auto_value), (other, other_value)) = auto_and_other(&tmp);
    let scheme = portal(&tmp, auto_value);
    for (mode, value) in [(auto, auto_value), (other, other_value)] {
        scheme.store(value, Ordering::SeqCst);
        let start = live::initial_with(&with_portal(&tmp));
        assert_eq!(start.mode, mode);
        let mut events = subscribe(with_portal(&tmp));
        assert_eq!(expect_changed(&mut events), start);
        expect_quiet(&mut events);
    }
}

#[test]
fn a_change_before_the_subscription_reaches_the_app_when_the_bus_never_answers() {
    let _g = lock();
    let tmp = Tmp::new("gap-silent-bus");
    std::fs::write(tmp.0.join("theme.toml"), LIGHT).unwrap();
    // Connections wait in the backlog; nobody accepts them.
    let path = tmp.0.join("bus");
    let _bus = std::os::unix::net::UnixListener::bind(&path).unwrap();
    std::env::set_var(
        "DBUS_SESSION_BUS_ADDRESS",
        format!("unix:path={}", path.display()),
    );
    assert_eq!(live::initial_with(&with_portal(&tmp)).mode, Mode::Light);

    std::fs::write(tmp.0.join("theme.toml"), DARK).unwrap();

    let mut events = subscribe(with_portal(&tmp));
    assert_eq!(expect_changed(&mut events).mode, Mode::Dark);
    std::fs::write(tmp.0.join("theme.toml"), LIGHT).unwrap();
    assert_eq!(expect_changed(&mut events).mode, Mode::Light);
}

/// A file that is broken at the start leaves the app on its theme. The first
/// theme that loads is reported, even when it is the fallback the watcher
/// started from: the app may hold another one.
#[test]
fn the_first_theme_after_a_broken_start_reaches_the_app() {
    let _g = lock();
    let tmp = Tmp::new("gap-broken");
    std::fs::write(tmp.0.join("theme.toml"), CLASSIC).unwrap();
    assert_eq!(live::initial_with(&tmp.options()).id, "classic");

    std::fs::write(tmp.0.join("theme.toml"), BROKEN).unwrap();
    let mut events = subscribe(tmp.options());
    expect_quiet(&mut events);

    std::fs::remove_file(tmp.0.join("theme.toml")).unwrap();
    assert_eq!(expect_changed(&mut events).id, "index");
    expect_quiet(&mut events);
}

/// Two apps' worth of state in one process: neither start hides the change
/// from the other.
#[test]
fn every_subscription_gets_the_theme_at_its_own_start() {
    let _g = lock();
    let tmp = Tmp::new("gap-two");
    std::fs::write(tmp.0.join("theme.toml"), LIGHT).unwrap();
    let first = live::initial_with(&tmp.options());
    std::fs::write(tmp.0.join("theme.toml"), DARK).unwrap();
    let second = live::initial_with(&tmp.options());
    assert_ne!(first.mode, second.mode);

    let mut events = [subscribe(tmp.options()), subscribe(tmp.options())];
    for events in &mut events {
        assert_eq!(expect_changed(events).mode, Mode::Dark);
        expect_quiet(events);
    }
}

// Saves in place.

const CLASSIC_LIGHT: &str = "schema = 2\ntheme = \"classic\"\nmode = \"light\"\n";
const CLASSIC_AUTO: &str = "schema = 2\ntheme = \"classic\"\nmode = \"auto\"\n";

/// How long a test keeps a save half done: past the debounce, so that the
/// watcher reads the file meanwhile, and well below the half second after
/// which an empty or broken file is taken as it is.
const PAUSE: Duration = Duration::from_millis(200);

impl Tmp {
    fn selection(&self) -> PathBuf {
        self.0.join("theme.toml")
    }

    /// A file that was saved long ago.
    fn saved_before(&self, text: &str) {
        std::fs::write(self.selection(), text).unwrap();
        let file = File::options().write(true).open(self.selection()).unwrap();
        file.set_modified(SystemTime::now() - Duration::from_secs(60))
            .unwrap();
    }

    /// Give the watcher an event, and so a read 100 ms later, with a save
    /// that changes nothing. Then start a save in place, which gives none.
    fn read_during_a_save(&self, same: &str) -> File {
        let part = self.0.join("theme.toml.part");
        std::fs::write(&part, format!("# again\n{same}")).unwrap();
        std::fs::rename(&part, self.selection()).unwrap();
        self.start_save()
    }

    /// The first step of a save in place: the file is empty.
    fn start_save(&self) -> File {
        File::create(self.selection()).unwrap()
    }
}

/// Finish a save after `pause`, on another thread.
fn finish(mut file: File, text: &'static str, pause: Duration) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        std::thread::sleep(pause);
        file.write_all(text.as_bytes()).unwrap();
    })
}

/// A subscription that has reported `text`, saved long ago.
fn running(tmp: &Tmp, text: &str) -> BoxStream<'static, AppearanceEvent> {
    tmp.saved_before(text);
    let mut events = subscribe(tmp.options());
    expect_changed(&mut events);
    events
}

#[test]
fn a_read_while_theme_toml_is_empty_does_not_restyle() {
    let _g = lock();
    let tmp = Tmp::new("half-empty");
    let mut events = running(&tmp, CLASSIC);
    let save = finish(tmp.read_during_a_save(CLASSIC), CLASSIC_LIGHT, PAUSE);
    let theme = expect_changed(&mut events);
    assert_eq!((theme.id.as_str(), theme.mode), ("classic", Mode::Light));
    save.join().unwrap();
    expect_quiet(&mut events);
}

#[test]
fn a_read_while_theme_toml_is_cut_off_gives_no_error() {
    let _g = lock();
    let tmp = Tmp::new("half-cut");
    let mut events = running(&tmp, CLASSIC);
    let mut file = tmp.read_during_a_save(CLASSIC);
    let (first, rest) = CLASSIC_LIGHT.split_at(20);
    file.write_all(first.as_bytes()).unwrap();
    let save = finish(file, rest, PAUSE);
    let theme = expect_changed(&mut events);
    assert_eq!((theme.id.as_str(), theme.mode), ("classic", Mode::Light));
    save.join().unwrap();
    expect_quiet(&mut events);
}

#[test]
fn a_theme_toml_that_stays_empty_gives_the_default_theme_after_a_short_wait() {
    let _g = lock();
    let tmp = Tmp::new("stays-empty");
    let mut events = running(&tmp, CLASSIC);
    let start = Instant::now();
    drop(tmp.start_save());
    assert_eq!(expect_changed(&mut events).id, "index");
    let took = start.elapsed();
    assert!(took >= Duration::from_millis(450), "{took:?}");
    expect_quiet(&mut events);
}

#[test]
fn a_theme_toml_that_stays_broken_is_reported_after_a_short_wait() {
    let _g = lock();
    let tmp = Tmp::new("stays-broken");
    let mut events = running(&tmp, CLASSIC);
    let start = Instant::now();
    std::fs::write(tmp.selection(), BROKEN).unwrap();
    match next_within(&mut events, EXPECT) {
        Some(AppearanceEvent::Rejected { kept, .. }) => assert_eq!(kept.id, "classic"),
        other => panic!("expected Rejected, got {other:?}"),
    }
    let took = start.elapsed();
    assert!(took >= Duration::from_millis(450), "{took:?}");
    expect_quiet(&mut events);
}

/// The best of several tries, so that a busy machine does not fail it.
#[test]
fn a_whole_save_in_place_restyles_after_the_debounce_only() {
    let _g = lock();
    let tmp = Tmp::new("speed");
    let mut events = running(&tmp, CLASSIC);
    let mut best = Duration::MAX;
    for text in [CLASSIC_LIGHT, CLASSIC].into_iter().cycle().take(10) {
        let start = Instant::now();
        std::fs::write(tmp.selection(), text).unwrap();
        expect_changed(&mut events);
        best = best.min(start.elapsed());
    }
    assert!(best < Duration::from_millis(150), "{best:?}");
}

#[test]
fn a_system_mode_change_during_a_save_restyles_the_theme_in_use() {
    let _g = lock();
    let tmp = Tmp::new("half-mode");
    let ((auto, auto_value), (other, other_value)) = auto_and_other(&tmp);
    tmp.saved_before(CLASSIC_AUTO);
    let (_scheme, announce) = portal_with_signals(&tmp, auto_value);
    let mut events = subscribe(with_portal(&tmp));
    let theme = expect_changed(&mut events);
    assert_eq!((theme.id.as_str(), theme.mode), ("classic", auto));

    let file = tmp.start_save();
    announce.send(other_value).unwrap();
    // The save goes on only after the event, so the event came from a read
    // of the empty file.
    let theme = expect_changed(&mut events);
    assert_eq!((theme.id.as_str(), theme.mode), ("classic", other));
    finish(file, CLASSIC_AUTO, Duration::ZERO).join().unwrap();
    expect_quiet(&mut events);
}

#[test]
fn a_subscription_that_starts_during_a_save_waits_for_its_end() {
    let _g = lock();
    let tmp = Tmp::new("half-start");
    tmp.saved_before(CLASSIC);
    assert_eq!(live::initial_with(&tmp.options()).id, "classic");
    let file = tmp.start_save();
    let mut events = subscribe(tmp.options());
    let save = finish(file, CLASSIC_LIGHT, PAUSE);
    let theme = expect_changed(&mut events);
    assert_eq!((theme.id.as_str(), theme.mode), ("classic", Mode::Light));
    save.join().unwrap();
    expect_quiet(&mut events);
}

/// The empty file looks like the default selection, so comparing the saved
/// one with it would show no change.
#[test]
fn a_stream_that_starts_during_a_save_reports_the_saved_theme() {
    let _g = lock();
    let tmp = Tmp::new("half-stream");
    let index = "schema = 2\ntheme = \"index\"\n";
    let file = tmp.start_save();
    let mut events = live::stream(tmp.options()).boxed();
    let save = finish(file, index, PAUSE);
    assert_eq!(expect_changed(&mut events).id, "index");
    save.join().unwrap();
    expect_quiet(&mut events);
}

#[test]
fn an_app_that_starts_during_a_save_gets_the_saved_theme() {
    let _g = lock();
    let tmp = Tmp::new("half-initial");
    tmp.saved_before(LIGHT);
    let save = finish(tmp.start_save(), CLASSIC, Duration::from_millis(30));
    assert_eq!(live::initial_with(&tmp.options()).id, "classic");
    save.join().unwrap();
}

/// Only a file that has just changed can be half saved.
#[test]
fn an_empty_or_broken_theme_toml_from_before_does_not_delay_the_start() {
    let _g = lock();
    let tmp = Tmp::new("old-initial");
    for text in ["", BROKEN] {
        tmp.saved_before(text);
        let best = (0..5)
            .map(|_| {
                let start = Instant::now();
                assert_eq!(live::initial_with(&tmp.options()).id, "index");
                start.elapsed()
            })
            .min()
            .unwrap();
        assert!(best < Duration::from_millis(50), "{best:?}");
    }
}

/// Every read has an even chance to find the file empty.
#[test]
fn a_program_that_keeps_saving_in_place_never_shows_the_default_theme() {
    let _g = lock();
    let tmp = Tmp::new("half-loop");
    let mut events = running(&tmp, CLASSIC);
    let path = tmp.selection();
    let saver = std::thread::spawn(move || {
        let end = Instant::now() + Duration::from_millis(1500);
        let mut saves = [CLASSIC_LIGHT, CLASSIC].into_iter().cycle();
        while Instant::now() < end {
            let mut file = File::create(&path).unwrap();
            std::thread::sleep(Duration::from_millis(7));
            file.write_all(saves.next().unwrap().as_bytes()).unwrap();
            drop(file);
            std::thread::sleep(Duration::from_millis(7));
        }
    });
    while !saver.is_finished() {
        match next_within(&mut events, Duration::from_millis(50)) {
            Some(AppearanceEvent::Changed(theme)) => assert_eq!(theme.id, "classic"),
            Some(event) => panic!("{event:?}"),
            None => {}
        }
    }
    saver.join().unwrap();
}

/// How often each running watcher thread has gone to sleep.
fn sleeps() -> Vec<(std::ffi::OsString, String)> {
    let mut sleeps = Vec::new();
    for task in std::fs::read_dir("/proc/self/task").unwrap().flatten() {
        let Ok(status) = std::fs::read_to_string(task.path().join("status")) else {
            continue;
        };
        if status.starts_with("Name:\tlibmidgard\n") {
            let count = status
                .lines()
                .find(|line| line.starts_with("voluntary_ctxt_switches"))
                .unwrap();
            sleeps.push((task.file_name(), count.to_string()));
        }
    }
    sleeps
}

#[test]
fn a_watcher_that_waited_for_a_save_sleeps_again_afterwards() {
    let _g = lock();
    // The folder above the config folder is watched too, and other tests use
    // the one for temporary files. So go one down.
    let outer = Tmp::new("idle");
    let tmp = Tmp(outer.0.join("themes"));
    let mut events = running(&tmp, CLASSIC);
    drop(tmp.start_save());
    assert_eq!(expect_changed(&mut events).id, "index");
    std::thread::sleep(PAUSE);
    let before = sleeps();
    assert_eq!(before.len(), 1);
    std::thread::sleep(Duration::from_millis(1200));
    assert_eq!(sleeps(), before);
}
