//! `live::stream` turns an edit of `theme.toml` into a theme event, with no
//! session bus and no display. `live::subscription_with` also hands over the
//! theme as it is when it starts, so nothing that changed since
//! `live::initial_with` is missed. Needs the `live` feature.
//!
//! The tests with a portal use a fake one on a private socket, never the real
//! session bus.
#![cfg(feature = "live")]

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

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
    let scheme = Arc::new(AtomicU32::new(color_scheme));
    let served = scheme.clone();
    let path = tmp.0.join("bus");
    let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
    listener.set_nonblocking(true).unwrap();
    // The bus thread lives until the test binary exits.
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .enable_time()
            .build()
            .unwrap();
        rt.block_on(async move {
            let listener = tokio::net::UnixListener::from_std(listener).unwrap();
            let mut held = Vec::new();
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
                held.extend(conn);
            }
        });
    });
    std::env::set_var(
        "DBUS_SESSION_BUS_ADDRESS",
        format!("unix:path={}", path.display()),
    );
    scheme
}

fn with_portal(tmp: &Tmp) -> WatchOptions {
    WatchOptions {
        portal: true,
        ..tmp.options()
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
