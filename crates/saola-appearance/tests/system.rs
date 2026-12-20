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
//! The reference blobs in `src/system.rs` were captured from `dconf write`
//! (dconf 0.40, Arch Linux, x86_64) on 2026-12-19, never on the real
//! session: `env -i PATH=/usr/bin HOME=$T/home XDG_CONFIG_HOME=$T/config
//! XDG_RUNTIME_DIR=$T/runtime dbus-run-session -- sh -c '...'` started a
//! throwaway bus whose activated `dconf-service` wrote a throwaway database
//! under `$T/config/dconf/user`, and inside it `dbus-monitor --session
//! "type='method_call',interface='ca.desrt.dconf.Writer'"` recorded the
//! `Change` bodies of `dconf write /org/gnome/desktop/interface/color-scheme
//! "'prefer-dark'"` (then `'prefer-light'` and `'default'`).

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::Thread;
use std::time::{Duration, Instant};

use saola_appearance::system::{
    set_color_scheme, set_color_scheme_blocking, sync_color_scheme, SystemScheme, Unavailable,
    WriteOutcome,
};
use saola_tokens::{Mode, Preference, Selection};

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

fn dark() -> Selection {
    Selection {
        mode: Preference::Fixed(Mode::Dark),
        ..Selection::default()
    }
}

/// A unique temp directory for sockets, removed on drop.
struct Tmp(PathBuf);

impl Tmp {
    fn new(name: &str) -> Tmp {
        let dir = std::env::temp_dir().join(format!(
            "saola-appearance-system-{name}-{}",
            std::process::id()
        ));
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

/// A dconf writer that records every `Change` blob.
struct FakeWriter {
    blobs: Arc<Mutex<Vec<Vec<u8>>>>,
}

#[zbus::interface(name = "ca.desrt.dconf.Writer")]
impl FakeWriter {
    fn change(&self, blob: Vec<u8>) -> String {
        self.blobs.lock().unwrap().push(blob);
        "fake-tag".into()
    }
}

/// What a real bus daemon answers for a call to a name that nobody owns
/// and no `.service` file can start.
struct NoOwner;

#[zbus::interface(name = "ca.desrt.dconf.Writer")]
impl NoOwner {
    fn change(&self, _blob: Vec<u8>) -> zbus::fdo::Result<String> {
        Err(zbus::fdo::Error::ServiceUnknown(
            "The name ca.desrt.dconf was not provided by any .service files".into(),
        ))
    }
}

/// A fake session bus. `dconf: true` serves [`FakeWriter`]; `false` serves
/// [`NoOwner`], a bus with nothing owning `ca.desrt.dconf`.
struct Bus {
    blobs: Arc<Mutex<Vec<Vec<u8>>>>,
}

impl Bus {
    /// Start the bus and point `DBUS_SESSION_BUS_ADDRESS` at it. The caller
    /// holds `ENV`.
    fn start(dir: &Path, dconf: bool) -> Bus {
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
                    let builder = if dconf {
                        builder.serve_at(
                            "/ca/desrt/dconf/Writer/user",
                            FakeWriter {
                                blobs: served.clone(),
                            },
                        )
                    } else {
                        builder.serve_at("/ca/desrt/dconf/Writer/user", NoOwner)
                    };
                    if let Ok(conn) = builder.unwrap().build().await {
                        held.push(conn);
                    }
                }
            });
        });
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
    let bus = Bus::start(&tmp.0, true);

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
fn auto_sends_nothing() {
    let _env = lock();
    let tmp = Tmp::new("auto");
    let bus = Bus::start(&tmp.0, true);
    let auto = Selection {
        mode: Preference::Auto,
        ..Selection::default()
    };

    assert_eq!(block_on(sync_color_scheme(&auto)), Ok(None));
    assert!(bus.blobs().is_empty());
}

#[test]
fn every_scheme_writes_only_the_color_scheme_key() {
    // Q7: no contrast setting is ever written, and nothing but
    // `color-scheme` is.
    let _env = lock();
    let tmp = Tmp::new("only-color-scheme");
    let bus = Bus::start(&tmp.0, true);

    let light = Selection {
        mode: Preference::Fixed(Mode::Light),
        ..Selection::default()
    };
    assert_eq!(
        block_on(sync_color_scheme(&light)),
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
    let bus = Bus::start(&tmp.0, true);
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
    let _bus = Bus::start(&tmp.0, false);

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
    std::env::set_var(
        "DBUS_SESSION_BUS_ADDRESS",
        "unix:path=/nonexistent/saola-appearance-test-bus",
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
