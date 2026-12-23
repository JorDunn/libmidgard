//! The watcher behind `watch()` (spec section 5.3).
//!
//! `spawn` sets up the inotify watches and reads the starting theme before
//! it returns, so a file change made right after `watch()` is never lost.
//! Then a thread runs a single-thread tokio runtime with three tasks: the
//! inotify reader, the portal listener and the stop signal. They feed one
//! internal channel; the main loop debounces it, reloads, and sends an
//! event out only on a real change.

use std::ffi::{OsStr, OsString};
use std::future::poll_fn;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use futures_core::Stream;
use inotify::{EventMask, Inotify, WatchDescriptor, WatchMask, Watches};
use saola_tokens::paths::Env;
use saola_tokens::Theme;
use saola_tokens::{Catalog, Selection, SystemAppearance};
use tokio::sync::mpsc;

use super::appearance::Snapshot;
use super::{portal, AppearanceEvent, WatchOptions};

/// The first relevant event opens this window; everything else that
/// arrives in it is folded into one reload.
const DEBOUNCE: Duration = Duration::from_millis(100);

const SELECTION_FILE: &str = "theme.toml";

/// The ways a file's content changes under its name in a watched
/// directory: an in-place save, an atomic rename onto it, created, deleted,
/// or moved away. Directories are watched, not files, because an atomic
/// save replaces the file's inode.
fn file_mask() -> WatchMask {
    WatchMask::CLOSE_WRITE
        | WatchMask::MOVED_TO
        | WatchMask::MOVED_FROM
        | WatchMask::CREATE
        | WatchMask::DELETE
}

/// What the tasks tell the main loop.
#[derive(Debug)]
enum Poke {
    /// An inotify event: which watch, and the file name it is about.
    File {
        wd: WatchDescriptor,
        mask: EventMask,
        name: Option<OsString>,
    },
    /// The portal's values: first when the listener starts, then after
    /// each `SettingChanged`.
    ///
    /// The first answer is handled like any change, against a baseline
    /// resolved with no system preference. So if `current()` timed out and
    /// fell back while this read succeeds, the app still gets the right
    /// theme. When `current()` did read the portal, the theme is resolved
    /// again but compares equal, so nothing is emitted unless the
    /// no-preference baseline differs; then one redundant `Changed` carries
    /// the theme the app already has.
    System(SystemAppearance),
    /// The consumer dropped the stream.
    Stop,
}

/// The stream `watch()` returns.
struct Events(mpsc::Receiver<AppearanceEvent>);

impl Stream for Events {
    type Item = AppearanceEvent;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<AppearanceEvent>> {
        self.get_mut().0.poll_recv(cx)
    }
}

pub(crate) fn spawn(o: WatchOptions) -> impl Stream<Item = AppearanceEvent> + Send + Unpin {
    let (out, events) = mpsc::channel(8);
    let mut state = State::new(o.env());
    let inotify = state.watch_files();
    let portal = o.portal;
    let started = std::thread::Builder::new()
        .name("saola-appearance".into())
        .spawn(move || {
            let rt = match tokio::runtime::Builder::new_current_thread()
                .enable_io()
                .enable_time()
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    eprintln!("saola-appearance: no runtime ({e}); live switching is off");
                    return;
                }
            };
            rt.block_on(run(state, inotify, portal, out));
            rt.shutdown_background();
        });
    if let Err(e) = started {
        eprintln!("saola-appearance: no watcher thread ({e}); live switching is off");
    }
    Events(events)
}

async fn run(
    mut state: State,
    inotify: Option<Inotify>,
    portal: bool,
    out: mpsc::Sender<AppearanceEvent>,
) {
    let (tx, mut rx) = mpsc::unbounded_channel();

    if let Some(inotify) = inotify {
        match inotify.into_event_stream([0u8; 4096]) {
            Ok(stream) => {
                tokio::spawn(read_files(stream, tx.clone()));
            }
            Err(e) => {
                eprintln!("saola-appearance: inotify stream failed ({e}); file watching is off")
            }
        }
    }
    if portal {
        tokio::spawn(listen_portal(tx.clone()));
    }
    {
        let out = out.clone();
        let tx = tx.clone();
        tokio::spawn(async move {
            out.closed().await;
            let _ = tx.send(Poke::Stop);
        });
    }
    drop(tx);

    while let Some(poke) = rx.recv().await {
        match state.take(poke) {
            None => return,
            Some(false) => continue,
            Some(true) => {}
        }
        // Drain the window. Whatever arrives in it is folded into the one
        // reload below, relevant or not.
        tokio::time::sleep(DEBOUNCE).await;
        while let Ok(poke) = rx.try_recv() {
            if state.take(poke).is_none() {
                return;
            }
        }
        if let Some(event) = state.reload() {
            if out.send(event).await.is_err() {
                return;
            }
        }
    }
}

async fn next<S: Stream + Unpin>(s: &mut S) -> Option<S::Item> {
    poll_fn(|cx| Pin::new(&mut *s).poll_next(cx)).await
}

async fn read_files(mut stream: inotify::EventStream<[u8; 4096]>, tx: mpsc::UnboundedSender<Poke>) {
    while let Some(event) = next(&mut stream).await {
        let event = match event {
            Ok(event) => event,
            Err(e) => {
                eprintln!("saola-appearance: inotify read failed ({e}); file watching is off");
                return;
            }
        };
        let poke = Poke::File {
            wd: event.wd,
            mask: event.mask,
            name: event.name,
        };
        if tx.send(poke).is_err() {
            return;
        }
    }
}

async fn listen_portal(tx: mpsc::UnboundedSender<Poke>) {
    let conn = match zbus::Connection::session().await {
        Ok(conn) => conn,
        Err(e) => {
            eprintln!("saola-appearance: no session bus ({e}); following files only");
            return;
        }
    };
    let proxy = match portal::settings(&conn).await {
        Ok(proxy) => proxy,
        Err(e) => {
            eprintln!("saola-appearance: no settings portal ({e}); following files only");
            return;
        }
    };
    // Subscribe before the first read, so a change in between is not lost.
    let mut signals = match proxy.receive_signal("SettingChanged").await {
        Ok(signals) => signals,
        Err(e) => {
            eprintln!("saola-appearance: no settings portal ({e}); following files only");
            return;
        }
    };
    let mut system = portal::read(&proxy).await;
    if tx.send(Poke::System(system)).is_err() {
        return;
    }
    while let Some(message) = next(&mut signals).await {
        let Ok((namespace, key, value)) =
            message
                .body()
                .deserialize::<(String, String, zbus::zvariant::OwnedValue)>()
        else {
            continue;
        };
        if namespace != portal::NAMESPACE {
            continue;
        }
        let Some(value) = portal::as_u32(&value) else {
            continue;
        };
        let before = system;
        portal::apply(&mut system, &key, value);
        if system != before && tx.send(Poke::System(system)).is_err() {
            return;
        }
    }
}

/// The active theme's file, when it is a file: the directory watched and
/// the name followed in it.
#[derive(Debug)]
struct ThemeTarget {
    dir: PathBuf,
    name: OsString,
    wd: WatchDescriptor,
}

#[derive(Debug)]
struct State {
    env: Env,
    system: SystemAppearance,
    /// The catalog and selection of the last reload, for following the
    /// active theme's file.
    catalog: Catalog,
    selection: Selection,
    theme: Arc<Theme>,
    /// The last refusal reported, so the same error is not reported again
    /// for every portal change while the file stays broken.
    last_error: Option<String>,
    watches: Option<Watches>,
    config: Option<(PathBuf, WatchDescriptor)>,
    target: Option<ThemeTarget>,
}

impl State {
    fn new(env: Env) -> State {
        let snapshot = Snapshot::read(&env);
        let catalog = snapshot.catalog.clone();
        let selection = snapshot.selection.clone();
        let loaded = snapshot.load(&SystemAppearance::default());
        State {
            env,
            system: SystemAppearance::default(),
            catalog,
            selection,
            theme: Arc::new(loaded.theme),
            last_error: loaded.error.map(|e| e.to_string()),
            watches: None,
            config: None,
            target: None,
        }
    }

    /// Watch the config directory and the active theme's directory. `None`
    /// (with one stderr line) when there is nothing to watch.
    fn watch_files(&mut self) -> Option<Inotify> {
        let Some(dir) = self.env.config_dir() else {
            eprintln!("saola-appearance: no config directory; file watching is off");
            return None;
        };
        let inotify = match Inotify::init() {
            Ok(inotify) => inotify,
            Err(e) => {
                eprintln!("saola-appearance: inotify unavailable ({e}); file watching is off");
                return None;
            }
        };
        let mut watches = inotify.watches();
        let mask = file_mask() | WatchMask::DELETE_SELF | WatchMask::MOVE_SELF;
        match watches.add(&dir, mask) {
            Ok(wd) => self.config = Some((dir, wd)),
            Err(e) => {
                eprintln!(
                    "saola-appearance: cannot watch {} ({e}); file watching is off",
                    dir.display()
                );
                return None;
            }
        }
        self.watches = Some(watches);
        self.retarget();
        Some(inotify)
    }

    /// Follow the file of the selected theme, if it has one. Built-ins
    /// need no watch.
    fn retarget(&mut self) {
        let want = self
            .catalog
            .path(&self.selection.theme)
            .and_then(|p| Some((p.parent()?.to_path_buf(), p.file_name()?.to_os_string())));
        let (Some(watches), Some((config_dir, config_wd))) = (&mut self.watches, &self.config)
        else {
            return;
        };
        match (&mut self.target, want) {
            (Some(target), Some((dir, name))) if target.dir == dir => target.name = name,
            (old, want) => {
                if let Some(old) = old.take() {
                    if old.wd != *config_wd {
                        let _ = watches.remove(old.wd);
                    }
                }
                let Some((dir, name)) = want else { return };
                let wd = if dir == *config_dir {
                    Some(config_wd.clone())
                } else {
                    watches.add(&dir, file_mask()).ok()
                };
                *old = wd.map(|wd| ThemeTarget { dir, name, wd });
            }
        }
    }

    /// Fold one poke into the state. `Some(true)` when a reload is owed,
    /// `None` when the watcher should stop.
    fn take(&mut self, poke: Poke) -> Option<bool> {
        match poke {
            Poke::Stop => None,
            Poke::File { wd, mask, name } => Some(self.relevant(&wd, mask, name.as_deref())),
            Poke::System(system) => {
                self.system = system;
                Some(true)
            }
        }
    }

    fn relevant(&mut self, wd: &WatchDescriptor, mask: EventMask, name: Option<&OsStr>) -> bool {
        if let Some((dir, config_wd)) = &self.config {
            if wd == config_wd {
                if mask.intersects(EventMask::DELETE_SELF | EventMask::MOVE_SELF) {
                    eprintln!(
                        "saola-appearance: {} is gone; file watching is off until restart",
                        dir.display()
                    );
                    return false;
                }
                if name == Some(OsStr::new(SELECTION_FILE)) {
                    return true;
                }
            }
        }
        self.target
            .as_ref()
            .is_some_and(|t| t.wd == *wd && name == Some(t.name.as_os_str()))
    }

    /// Read the files again and resolve. An event only for a real change or
    /// a new refusal.
    fn reload(&mut self) -> Option<AppearanceEvent> {
        let snapshot = Snapshot::read(&self.env);
        self.catalog = snapshot.catalog.clone();
        self.selection = snapshot.selection.clone();
        // Follow the selected theme's file even when it is broken, so the
        // fix is seen.
        self.retarget();
        let loaded = snapshot.load(&self.system);
        match loaded.error {
            Some(error) => {
                let message = error.to_string();
                if self.last_error.as_deref() == Some(message.as_str()) {
                    return None;
                }
                self.last_error = Some(message);
                Some(AppearanceEvent::Rejected {
                    error: Arc::new(error),
                    kept: self.theme.clone(),
                })
            }
            None => {
                self.last_error = None;
                if loaded.theme == *self.theme {
                    return None;
                }
                self.theme = Arc::new(loaded.theme);
                Some(AppearanceEvent::Changed(self.theme.clone()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use saola_tokens::Mode;

    /// The watcher's first portal answer restyles when it differs from the
    /// no-preference baseline, so a `current()` that timed out to the
    /// fallback does not leave the app on the wrong mode.
    #[test]
    fn the_first_portal_answer_restyles_a_fallback_start() {
        let dir =
            std::env::temp_dir().join(format!("saola-appearance-initial-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("theme.toml"),
            "theme = \"index\"\nmode = \"auto\"\n",
        )
        .unwrap();
        let env = Env {
            saola_config_dir: Some(dir.clone().into_os_string()),
            ..Env::default()
        };
        let mut state = State::new(env);
        let other = match state.theme.mode {
            Mode::Light => Mode::Dark,
            Mode::Dark => Mode::Light,
        };
        let system = SystemAppearance {
            color_scheme: Some(other),
            ..SystemAppearance::default()
        };

        assert_eq!(state.take(Poke::System(system)), Some(true));
        match state.reload() {
            Some(AppearanceEvent::Changed(theme)) => assert_eq!(theme.mode, other),
            event => panic!("expected Changed, got {event:?}"),
        }
        // The same answer again changes nothing.
        assert_eq!(state.take(Poke::System(system)), Some(true));
        assert!(state.reload().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
