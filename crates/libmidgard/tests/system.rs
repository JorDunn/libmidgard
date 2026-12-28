//! The system color-scheme write against a fake session bus.
//!
//! The fake bus is a zbus peer-to-peer server on a private socket: it
//! answers `Hello` as a bus would and serves a fake `ca.desrt.dconf.Writer`
//! at `/ca/desrt/dconf/Writer/user`. No test touches the real session bus.
//!
//! Every test holds `ENV`: the write reads `DBUS_SESSION_BUS_ADDRESS` from
//! the process environment and each test points it somewhere else, so the
//! tests in this binary run one at a time.
//!
//! The reference blobs the encoder is checked against (`src/live/system.rs`
//! tests) are in `tests/fixtures/dconf-change.txt`. They were captured on
//! 2026-12-19 from `dconf write` (dconf 51.0, Arch Linux, x86_64) on a
//! private bus with a throwaway dconf database, never the real session, by
//! `tests/fixtures/capture-dconf-change.sh`. That script is the whole
//! procedure, including how the bytes are pulled out of the `dbus-monitor`
//! output; running it again reproduces the file byte for byte.
#![cfg(feature = "live")]

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::Thread;
use std::time::{Duration, Instant};

use midgard::live::system::{
    set_color_scheme, set_color_scheme_blocking, set_color_scheme_blocking_within,
    sync_color_scheme, sync_color_scheme_change, SystemScheme, Unavailable, WriteError,
    WriteOutcome,
};
use midgard_theme::{Mode, Preference, Selection};

static ENV: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    ENV.lock().unwrap_or_else(|e| e.into_inner())
}

/// A minimal executor that is not tokio, so the tests also prove the
/// async functions need no runtime from their caller (iced runs futures on
/// its own thread pool).
fn block_on<F: Future>(f: F) -> F::Output {
    struct Unpark(Thread);
    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Waker::from(Arc::new(Unpark(std::thread::current())));
    let mut cx = Context::from_waker(&waker);
    let mut f = pin!(f);
    loop {
        match f.as_mut().poll(&mut cx) {
            Poll::Ready(out) => return out,
            Poll::Pending => std::thread::park(),
        }
    }
}

fn selection(mode: Preference<Mode>) -> Selection {
    Selection {
        mode,
        ..Selection::default()
    }
}

fn dark() -> Selection {
    selection(Preference::Fixed(Mode::Dark))
}

fn light() -> Selection {
    selection(Preference::Fixed(Mode::Light))
}

fn auto() -> Selection {
    selection(Preference::Auto)
}

/// A unique temp directory for sockets, removed on drop.
struct Tmp(PathBuf);

impl Tmp {
    fn new(name: &str) -> Tmp {
        let dir =
            std::env::temp_dir().join(format!("libmidgard-system-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Tmp(dir)
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Answers the `Hello` every bus client sends first.
struct FakeBus;

#[zbus::interface(name = "org.freedesktop.DBus")]
impl FakeBus {
    fn hello(&self) -> String {
        ":1.1".into()
    }
}

/// How the fake writer answers `Change`.
#[derive(Clone, Copy)]
enum Reply {
    /// Record the blob and answer with a tag, as dconf does.
    Tag,
    /// Answer with this D-Bus error.
    Error(fn() -> zbus::fdo::Error),
    /// Never answer.
    Never,
}

/// A dconf writer that records every `Change` blob and answers as told.
struct FakeWriter {
    blobs: Arc<Mutex<Vec<Vec<u8>>>>,
    reply: Reply,
}

#[zbus::interface(name = "ca.desrt.dconf.Writer")]
impl FakeWriter {
    async fn change(&self, blob: Vec<u8>) -> zbus::fdo::Result<String> {
        self.blobs.lock().unwrap().push(blob);
        match self.reply {
            Reply::Tag => Ok("fake-tag".into()),
            Reply::Error(error) => Err(error()),
            Reply::Never => std::future::pending().await,
        }
    }
}

/// What a real bus daemon answers for a call to a name that nobody owns
/// and no `.service` file can start.
fn service_unknown() -> zbus::fdo::Error {
    zbus::fdo::Error::ServiceUnknown(
        "The name ca.desrt.dconf was not provided by any .service files".into(),
    )
}

/// A fake session bus whose writer answers `Change` with `reply`.
struct Bus {
    blobs: Arc<Mutex<Vec<Vec<u8>>>>,
}

impl Bus {
    /// Start the bus and point `DBUS_SESSION_BUS_ADDRESS` at it. The caller
    /// holds `ENV`.
    fn start(dir: &Path, reply: Reply) -> Bus {
        let path = dir.join("bus");
        let blobs = Arc::new(Mutex::new(Vec::new()));
        let served = blobs.clone();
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
                    let builder = zbus::connection::Builder::unix_stream(stream)
                        .server(zbus::Guid::generate())
                        .unwrap()
                        .p2p()
                        .serve_at("/org/freedesktop/DBus", FakeBus)
                        .unwrap();
                    let builder = builder.serve_at(
                        "/ca/desrt/dconf/Writer/user",
                        FakeWriter {
                            blobs: served.clone(),
                            reply,
                        },
                    );
                    if let Ok(conn) = builder.unwrap().build().await {
                        held.push(conn);
                    }
                }
            });
        });
        // TODO(edition 2024): `set_var` becomes `unsafe` there, and bus
        // threads from earlier tests are still running when it is called.
        // `ENV` keeps it sound under edition 2021 only.
        std::env::set_var(
            "DBUS_SESSION_BUS_ADDRESS",
            format!("unix:path={}", path.display()),
        );
        Bus { blobs }
    }

    fn blobs(&self) -> Vec<Vec<u8>> {
        self.blobs.lock().unwrap().clone()
    }
}

/// One decoded changeset entry: the key, and the value's GVariant type and
/// bytes (`None` for a reset).
type Entry = (String, Option<(String, Vec<u8>)>);

/// Decode a dconf changeset (`a{smv}`), independently of the encoder.
/// Only small blobs (1-byte framing offsets) are handled, which is all a
/// color-scheme write produces.
fn decode_changeset(blob: &[u8]) -> Vec<Entry> {
    assert!(
        blob.len() < 256,
        "the test decoder handles only small blobs"
    );
    let end_of_entries = *blob.last().unwrap() as usize;
    let offsets = &blob[end_of_entries..];
    let mut start = 0;
    let mut entries = Vec::new();
    for &end in offsets {
        let end = end as usize;
        let entry = &blob[start..end];
        // The key's end is the entry's last byte; the value fills the rest
        // from the next 8-byte boundary.
        let key_end = *entry.last().unwrap() as usize;
        let key = std::str::from_utf8(&entry[..key_end - 1])
            .unwrap()
            .to_owned();
        let value_start = key_end.next_multiple_of(8);
        let maybe = &entry[value_start..entry.len() - 1];
        let value = if maybe.is_empty() {
            None
        } else {
            // Just(v): drop the trailing NUL, then split the variant at its
            // last NUL into value and type string.
            let variant = &maybe[..maybe.len() - 1];
            let sep = variant.iter().rposition(|&b| b == 0).unwrap();
            let ty = std::str::from_utf8(&variant[sep + 1..]).unwrap().to_owned();
            Some((ty, variant[..sep].to_vec()))
        };
        entries.push((key, value));
        start = end.next_multiple_of(8);
    }
    entries
}

fn string_entry(key: &str, value: &str) -> Entry {
    let mut bytes = value.as_bytes().to_vec();
    bytes.push(0);
    (key.to_owned(), Some(("s".to_owned(), bytes)))
}

const KEY: &str = "/org/gnome/desktop/interface/color-scheme";

#[test]
fn a_fixed_dark_selection_sends_one_change_for_prefer_dark() {
    let _env = lock();
    let tmp = Tmp::new("dark");
    let bus = Bus::start(&tmp.0, Reply::Tag);

    let outcome = block_on(sync_color_scheme(&dark()));

    assert_eq!(outcome, Ok(Some(WriteOutcome::Written)));
    let blobs = bus.blobs();
    assert_eq!(blobs.len(), 1, "expected exactly one Change");
    assert_eq!(
        decode_changeset(&blobs[0]),
        vec![string_entry(KEY, "prefer-dark")]
    );
}

#[test]
fn a_switch_to_auto_after_dark_or_light_clears_the_preference() {
    let _env = lock();
    for (name, fixed, nick) in [
        ("dark-auto", dark(), "prefer-dark"),
        ("light-auto", light(), "prefer-light"),
    ] {
        let tmp = Tmp::new(name);
        let bus = Bus::start(&tmp.0, Reply::Tag);

        // The two ways an app may call it: after each change of the mode,
        // or with the selections before and after a save.
        for outcome in [
            block_on(sync_color_scheme(&fixed)),
            block_on(sync_color_scheme(&auto())),
            block_on(sync_color_scheme_change(&auto(), &fixed)),
            block_on(sync_color_scheme_change(&fixed, &auto())),
        ] {
            assert_eq!(outcome, Ok(Some(WriteOutcome::Written)), "{name}");
        }

        let written: Vec<Vec<Entry>> = bus.blobs().iter().map(|b| decode_changeset(b)).collect();
        let expected =
            [nick, "default", nick, "default"].map(|value| vec![string_entry(KEY, value)]);
        assert_eq!(written, expected, "{name}");
    }
}

#[test]
fn a_save_that_keeps_the_mode_writes_nothing() {
    let _env = lock();
    let tmp = Tmp::new("same-mode");
    let bus = Bus::start(&tmp.0, Reply::Tag);

    for before in [auto(), dark(), light()] {
        let after = Selection {
            theme: "classic".into(),
            reduce_motion: Preference::Fixed(true),
            ..before.clone()
        };
        assert_eq!(
            block_on(sync_color_scheme_change(&before, &after)),
            Ok(None),
            "{:?}",
            before.mode
        );
    }
    assert!(bus.blobs().is_empty());
}

#[test]
fn every_scheme_writes_only_the_color_scheme_key() {
    // No theme ships a high-contrast mode, so no contrast setting is ever
    // written, and nothing but `color-scheme` is.
    let _env = lock();
    let tmp = Tmp::new("only-color-scheme");
    let bus = Bus::start(&tmp.0, Reply::Tag);

    assert_eq!(
        block_on(sync_color_scheme(&light())),
        Ok(Some(WriteOutcome::Written))
    );
    assert_eq!(
        set_color_scheme_blocking(SystemScheme::Default),
        Ok(WriteOutcome::Written)
    );
    assert_eq!(
        block_on(set_color_scheme(SystemScheme::PreferDark)),
        Ok(WriteOutcome::Written)
    );

    let written: Vec<Vec<Entry>> = bus.blobs().iter().map(|b| decode_changeset(b)).collect();
    assert_eq!(
        written,
        vec![
            vec![string_entry(KEY, "prefer-light")],
            vec![string_entry(KEY, "default")],
            vec![string_entry(KEY, "prefer-dark")],
        ]
    );
}

#[test]
fn the_blocking_write_works_inside_a_tokio_runtime() {
    let _env = lock();
    let tmp = Tmp::new("in-tokio");
    let bus = Bus::start(&tmp.0, Reply::Tag);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();

    let outcome = rt.block_on(async { set_color_scheme_blocking(SystemScheme::PreferLight) });

    assert_eq!(outcome, Ok(WriteOutcome::Written));
    assert_eq!(bus.blobs().len(), 1);
}

#[test]
fn no_dconf_service_is_unavailable() {
    let _env = lock();
    let tmp = Tmp::new("no-dconf");
    let _bus = Bus::start(&tmp.0, Reply::Error(service_unknown));

    let start = Instant::now();
    let outcome = block_on(sync_color_scheme(&dark()));
    let took = start.elapsed();

    assert_eq!(
        outcome,
        Ok(Some(WriteOutcome::Unavailable(Unavailable::NoDconf)))
    );
    assert!(took < Duration::from_millis(300), "took {took:?}");
}

#[test]
fn no_session_bus_is_unavailable_within_300_ms() {
    let _env = lock();
    // TODO(edition 2024): `set_var` becomes `unsafe`; see `Bus::start`.
    std::env::set_var(
        "DBUS_SESSION_BUS_ADDRESS",
        "unix:path=/nonexistent/libmidgard-test-bus",
    );

    let start = Instant::now();
    let outcome = block_on(sync_color_scheme(&dark()));
    let took = start.elapsed();

    assert_eq!(
        outcome,
        Ok(Some(WriteOutcome::Unavailable(Unavailable::NoSessionBus)))
    );
    assert!(took < Duration::from_millis(300), "took {took:?}");
}

#[test]
fn a_bus_that_never_answers_is_no_session_bus_within_300_ms() {
    let _env = lock();
    let tmp = Tmp::new("silent");
    // Accepts connections and never answers, as a hung bus would.
    let path = tmp.0.join("silent-bus");
    let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
    std::thread::spawn(move || {
        let mut held = Vec::new();
        for stream in listener.incoming().flatten() {
            held.push(stream);
        }
    });
    // TODO(edition 2024): `set_var` becomes `unsafe`; see `Bus::start`.
    std::env::set_var(
        "DBUS_SESSION_BUS_ADDRESS",
        format!("unix:path={}", path.display()),
    );

    let start = Instant::now();
    let outcome = set_color_scheme_blocking(SystemScheme::PreferDark);
    let took = start.elapsed();

    assert_eq!(
        outcome,
        Ok(WriteOutcome::Unavailable(Unavailable::NoSessionBus))
    );
    assert!(took < Duration::from_millis(300), "took {took:?}");
}

#[test]
fn the_bus_saying_no_owner_or_spawn_failure_is_no_dconf() {
    fn no_owner() -> zbus::fdo::Error {
        zbus::fdo::Error::NameHasNoOwner("Could not get owner of name 'ca.desrt.dconf'".into())
    }
    fn spawn_not_found() -> zbus::fdo::Error {
        zbus::fdo::Error::SpawnServiceNotFound("ca.desrt.dconf".into())
    }
    fn exec_failed() -> zbus::fdo::Error {
        zbus::fdo::Error::SpawnExecFailed("Failed to execute dconf-service".into())
    }
    let _env = lock();
    for (name, error) in [
        ("no-owner", no_owner as fn() -> zbus::fdo::Error),
        ("spawn-not-found", spawn_not_found),
        ("exec-failed", exec_failed),
    ] {
        let tmp = Tmp::new(name);
        let _bus = Bus::start(&tmp.0, Reply::Error(error));
        assert_eq!(
            set_color_scheme_blocking(SystemScheme::PreferDark),
            Ok(WriteOutcome::Unavailable(Unavailable::NoDconf)),
            "{name}"
        );
    }
}

#[test]
fn any_other_error_from_the_writer_is_refused_with_its_name_and_message() {
    fn denied() -> zbus::fdo::Error {
        zbus::fdo::Error::AccessDenied("not today".into())
    }
    let _env = lock();
    let tmp = Tmp::new("refused");
    let bus = Bus::start(&tmp.0, Reply::Error(denied));

    let outcome = block_on(sync_color_scheme(&dark()));

    assert_eq!(
        outcome,
        Err(WriteError::Refused {
            name: "org.freedesktop.DBus.Error.AccessDenied".into(),
            message: Some("not today".into()),
        })
    );
    assert_eq!(bus.blobs().len(), 1, "the change did reach the writer");
}

#[test]
fn a_writer_that_never_answers_times_out() {
    let _env = lock();
    let tmp = Tmp::new("timeout");
    let bus = Bus::start(&tmp.0, Reply::Never);
    // The real bound is 2 s; the test injects 300 ms.
    let bound = Duration::from_millis(300);

    let start = Instant::now();
    let outcome = set_color_scheme_blocking_within(SystemScheme::PreferDark, bound);
    let took = start.elapsed();

    assert_eq!(outcome, Err(WriteError::TimedOut));
    assert_eq!(bus.blobs().len(), 1, "the change did reach the writer");
    assert!(took >= bound, "gave up after only {took:?}");
    assert!(took < bound + Duration::from_millis(500), "took {took:?}");
}
