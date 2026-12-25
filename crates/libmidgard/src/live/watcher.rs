//! The watcher behind `watch()` (spec section 5.3).
//!
//! `spawn` reads the starting theme and sets up the inotify watches before
//! it returns, so a file change made right after `watch()` is never lost.
//! Every reload places the watches again before it reads, because folders may
//! have come or gone: a change made after the watches are placed gives an
//! event, and one made before is in the files that are read.
//! Then a thread runs a single-thread tokio runtime with three tasks: the
//! inotify reader, the portal listener and the stop signal. They feed one
//! internal channel; the main loop debounces it, reloads, and sends an
//! event out only on a real change.
//!
//! A `theme.toml` that may be half saved is not believed yet (see
//! [`Doubt`]). The last selection that was believed stays in force, also for
//! a change of the system mode, and one timer brings the next look.
//!
//! The iced subscription also asks for the theme at the start
//! ([`Start::Report`]), because the watcher cannot know which theme the app
//! read before. That first event waits for the portal's first answer.

use std::collections::HashSet;
use std::future::poll_fn;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use futures_core::Stream;
use inotify::{EventOwned, Inotify};
use midgard_theme::paths::{Env, RESERVED_IDS};
use midgard_theme::Theme;
use midgard_theme::{load_with, Catalog, Selection, SystemAppearance, ThemeError};
use tokio::sync::mpsc;

use super::folders::Folders;
use super::selection::{self, Doubt};
use super::{portal, AppearanceEvent, WatchOptions};

/// The first relevant event opens this window; everything else that
/// arrives in it is folded into one reload.
pub(super) const DEBOUNCE: Duration = Duration::from_millis(100);

/// How long the first event of [`Start::Report`] waits for the portal. A
/// theme sent before the answer could be in the wrong mode and flash on the
/// screen, so this is well above what a busy login needs. It ends the wait
/// for a bus that never answers.
const PORTAL_START: Duration = Duration::from_secs(1);

const SELECTION_FILE: &str = "theme.toml";

/// What a watcher does with the theme it finds at its start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Start {
    /// Keep it to compare with: only later changes are reported.
    Compare,
    /// Report it as the first [`AppearanceEvent::Changed`].
    Report,
}

/// What the tasks tell the main loop.
#[derive(Debug)]
enum Poke {
    /// An inotify event.
    File(EventOwned),
    /// The portal's values: first when the listener starts, then after
    /// each `SettingChanged`.
    ///
    /// The first answer is handled like any change, against a baseline
    /// resolved with no system preference. So if `current()` timed out and
    /// fell back while this read succeeds, the app still gets the right
    /// theme. When `current()` did read the portal, the theme is resolved
    /// again but compares equal, so nothing is emitted unless the
    /// no-preference baseline differs; then one redundant `Changed` carries
    /// the theme the app already has. [`Start::Report`] waits for this
    /// answer, so there the first event has the right mode.
    System(SystemAppearance),
    /// There is no portal to listen to, or no longer one.
    NoPortal,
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

pub(crate) fn spawn(
    o: WatchOptions,
    start: Start,
) -> impl Stream<Item = AppearanceEvent> + Send + Unpin {
    let (out, events) = mpsc::channel(8);
    let mut state = State::new(o.env());
    let inotify = state.watch_files();
    state.report_next |= start == Start::Report;
    // Only to place the watches. `run` reads again and reports what changed
    // since the first read.
    state.read();
    let portal = o.portal;
    let started = std::thread::Builder::new()
        .name("libmidgard".into())
        .spawn(move || {
            let rt = match tokio::runtime::Builder::new_current_thread()
                .enable_io()
                .enable_time()
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    eprintln!("libmidgard: no runtime ({e}); live switching is off");
                    return;
                }
            };
            rt.block_on(run(state, inotify, start, portal, out));
            rt.shutdown_background();
        });
    if let Err(e) = started {
        eprintln!("libmidgard: no watcher thread ({e}); live switching is off");
    }
    Events(events)
}

async fn run(
    mut state: State,
    inotify: Option<Inotify>,
    start: Start,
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
                eprintln!("libmidgard: inotify stream failed ({e}); file watching is off")
            }
        }
    }
    if portal {
        let tx = tx.clone();
        tokio::spawn(async move {
            listen_portal(&tx).await;
            let _ = tx.send(Poke::NoPortal);
        });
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

    if start == Start::Report && portal {
        if wait_for_portal(&mut state, &mut rx).await.is_none() {
            return;
        }
        state.doubt.restart();
    }

    loop {
        let wait = state.read();
        if let Some(event) = state.news() {
            if out.send(event).await.is_err() {
                return;
            }
        }
        let change = change(&mut state, &mut rx);
        let changed = if wait.is_zero() {
            change.await
        } else {
            match tokio::time::timeout(wait, change).await {
                Ok(changed) => changed,
                // Nothing happened. Look again whether it is believed now.
                Err(_) => continue,
            }
        };
        if changed.is_none() {
            return;
        }
        // Drain the window. Whatever arrives in it is folded into the next
        // read, relevant or not.
        tokio::time::sleep(DEBOUNCE).await;
        while let Ok(poke) = rx.try_recv() {
            if state.take(poke).is_none() {
                return;
            }
        }
    }
}

/// Wait for something that calls for a reload. `None` when the watcher
/// should stop. A wait that is cancelled loses nothing.
async fn change(state: &mut State, rx: &mut mpsc::UnboundedReceiver<Poke>) -> Option<()> {
    while !state.take(rx.recv().await?)? {}
    Some(())
}

/// Wait until the portal answered, turned out to be missing, or took longer
/// than [`PORTAL_START`]. The caller reloads next, so a file event that
/// arrives meanwhile needs nothing more. `None` when the watcher should stop.
async fn wait_for_portal(state: &mut State, rx: &mut mpsc::UnboundedReceiver<Poke>) -> Option<()> {
    let answer = async {
        while let Some(poke) = rx.recv().await {
            let settled = matches!(poke, Poke::System(_) | Poke::NoPortal);
            state.take(poke)?;
            if settled {
                break;
            }
        }
        Some(())
    };
    tokio::time::timeout(PORTAL_START, answer)
        .await
        .unwrap_or(Some(()))
}

async fn next<S: Stream + Unpin>(s: &mut S) -> Option<S::Item> {
    poll_fn(|cx| Pin::new(&mut *s).poll_next(cx)).await
}

async fn read_files(mut stream: inotify::EventStream<[u8; 4096]>, tx: mpsc::UnboundedSender<Poke>) {
    while let Some(event) = next(&mut stream).await {
        let event = match event {
            Ok(event) => event,
            Err(e) => {
                eprintln!("libmidgard: inotify read failed ({e}); file watching is off");
                return;
            }
        };
        if tx.send(Poke::File(event)).is_err() {
            return;
        }
    }
}

/// Returns when there is no portal, or no longer one.
async fn listen_portal(tx: &mpsc::UnboundedSender<Poke>) {
    let conn = match zbus::Connection::session().await {
        Ok(conn) => conn,
        Err(e) => {
            eprintln!("libmidgard: no session bus ({e}); following files only");
            return;
        }
    };
    let proxy = match portal::settings(&conn).await {
        Ok(proxy) => proxy,
        Err(e) => {
            eprintln!("libmidgard: no settings portal ({e}); following files only");
            return;
        }
    };
    // Subscribe before the first read, so a change in between is not lost.
    let mut signals = match proxy.receive_signal("SettingChanged").await {
        Ok(signals) => signals,
        Err(e) => {
            eprintln!("libmidgard: no settings portal ({e}); following files only");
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

#[derive(Debug)]
struct State {
    env: Env,
    system: SystemAppearance,
    catalog: Catalog,
    /// The selection in force: the last one that was believed.
    selection: Selection,
    /// Why `theme.toml` was refused; `selection` is then the default.
    selection_error: Option<Arc<ThemeError>>,
    /// Whether a read of `theme.toml` was ever believed. Until then the app
    /// is told nothing.
    settled: bool,
    doubt: Doubt,
    theme: Arc<Theme>,
    /// Report the next theme that loads, even if it equals `theme`: the app
    /// was not told about any theme yet and may hold another one.
    report_next: bool,
    /// The last refusal reported, so the same error is not reported again
    /// for every portal change while the file stays broken.
    last_error: Option<String>,
    /// `None` when files are not watched at all.
    folders: Option<Folders>,
    /// The last folder that could not be watched, so that it is reported
    /// once and not on every reload.
    unwatched: Option<PathBuf>,
}

impl State {
    fn new(env: Env) -> State {
        let mut doubt = Doubt::new(Instant::now());
        let read = selection::read(&env);
        let settled = doubt.wait(&read, Instant::now()).is_zero();
        let half_saved = read.half_saved;
        let mut state = State {
            catalog: Catalog::discover_in(&env),
            env,
            system: SystemAppearance::default(),
            selection: Selection::default(),
            selection_error: None,
            settled,
            doubt,
            theme: Arc::default(),
            // What this read gives may be no theme the user ever chose, so
            // it is nothing to compare the first sure one with.
            report_next: half_saved && !settled,
            last_error: None,
            folders: None,
            unwatched: None,
        };
        state.select(read.selection);
        let loaded = load_with(&state.catalog, &state.selection, &state.system);
        state.theme = Arc::new(loaded.theme);
        state.last_error = match &state.selection_error {
            Some(error) => Some(error.to_string()),
            None => loaded.error.map(|e| e.to_string()),
        };
        state
    }

    /// Put what was read from `theme.toml` in force.
    fn select(&mut self, read: Result<Selection, ThemeError>) {
        (self.selection, self.selection_error) = match read {
            Ok(selection) => (selection, None),
            Err(e) => (Selection::default(), Some(Arc::new(e))),
        };
    }

    /// Turn file watching on. The next [`read`](State::read) places the
    /// watches. `None` (with one stderr line) when there is nothing to watch.
    fn watch_files(&mut self) -> Option<Inotify> {
        if self.env.config_dir().is_none() {
            eprintln!("libmidgard: no config directory; file watching is off");
            return None;
        }
        match Inotify::init() {
            Ok(inotify) => {
                self.folders = Some(Folders::new(&inotify));
                Some(inotify)
            }
            Err(e) => {
                eprintln!("libmidgard: inotify unavailable ({e}); file watching is off");
                None
            }
        }
    }

    /// The files that decide the theme, whether they exist or not: the
    /// selection, and for the selected theme and each theme it is built on
    /// through `extends`, every place it is looked for, up to the one it is
    /// found in. Built-ins have no file.
    ///
    /// The loader allows one level of `extends` today. The whole chain is
    /// followed all the same, and a circle ends at the first theme seen
    /// twice.
    fn files(&self) -> Vec<PathBuf> {
        let mut files = Vec::new();
        files.extend(self.env.config_dir().map(|dir| dir.join(SELECTION_FILE)));
        let mut seen = HashSet::new();
        let mut next = Some(self.selection.theme.clone());
        while let Some(id) = next.take() {
            if RESERVED_IDS.contains(&id.as_str()) || !seen.insert(id.clone()) {
                break;
            }
            let found = self.catalog.path(&id);
            for dir in self.env.theme_dirs() {
                let file = dir.join(format!("{id}.toml"));
                let last = found == Some(file.as_path());
                files.push(file);
                if last {
                    break;
                }
            }
            next = self.catalog.extends(&id);
        }
        // A relative `--config-dir` has no folder above it to wait in.
        files
            .into_iter()
            .map(|file| std::path::absolute(&file).unwrap_or(file))
            .collect()
    }

    /// Place the watches, then read the files. Which theme files to follow
    /// depends on the selection and on what the themes extend, so when
    /// those turn out to be others, place the watches and read again.
    ///
    /// Returns how long to wait before looking at `theme.toml` again, if
    /// nothing happens first. Zero when it is believed; otherwise the
    /// selection in force stays the same.
    fn read(&mut self) -> Duration {
        self.read_with(selection::read)
    }

    /// `look` lets a test choose the age of `theme.toml`, which otherwise
    /// comes from the wall clock.
    fn read_with(&mut self, look: impl FnOnce(&Env) -> selection::Read) -> Duration {
        let mut files = self.follow();
        let read = look(&self.env);
        let wait = self.doubt.wait(&read, Instant::now());
        if wait.is_zero() {
            self.settled = true;
            self.select(read.selection);
        }
        loop {
            self.catalog = Catalog::discover_in(&self.env);
            if self.files() == files {
                return wait;
            }
            files = self.follow();
        }
    }

    /// Place the watches for the files that decide the theme now, and return
    /// those files.
    fn follow(&mut self) -> Vec<PathBuf> {
        let files = self.files();
        if let Some(folders) = &mut self.folders {
            let refused = folders.arm(&files);
            if let Some((folder, e)) = &refused {
                if self.unwatched.as_ref() != Some(folder) {
                    eprintln!(
                        "libmidgard: cannot watch {} ({e}); changes in it are not seen",
                        folder.display()
                    );
                }
            }
            self.unwatched = refused.map(|(folder, _)| folder);
        }
        files
    }

    /// Fold one poke into the state. `Some(true)` when a reload is owed,
    /// `None` when the watcher should stop.
    fn take(&mut self, poke: Poke) -> Option<bool> {
        match poke {
            Poke::Stop => None,
            Poke::NoPortal => Some(false),
            Poke::File(event) => {
                let concerns = self.folders.as_ref().is_some_and(|f| f.concerns(&event));
                if concerns {
                    self.doubt.event(Instant::now());
                }
                Some(concerns)
            }
            Poke::System(system) => {
                self.system = system;
                Some(true)
            }
        }
    }

    /// Resolve the selection in force. An event only for a real change, a
    /// new refusal, or the theme that [`report_next`](State::report_next)
    /// asks for.
    fn news(&mut self) -> Option<AppearanceEvent> {
        if !self.settled {
            return None;
        }
        let result = match &self.selection_error {
            Some(error) => Err(error.clone()),
            None => {
                let loaded = load_with(&self.catalog, &self.selection, &self.system);
                match loaded.error {
                    Some(error) => Err(Arc::new(error)),
                    None => Ok(loaded.theme),
                }
            }
        };
        match result {
            Err(error) => {
                let message = error.to_string();
                if self.last_error.as_deref() == Some(message.as_str()) {
                    return None;
                }
                self.last_error = Some(message);
                Some(AppearanceEvent::Rejected {
                    error,
                    kept: self.theme.clone(),
                })
            }
            Ok(theme) => {
                self.last_error = None;
                let report = std::mem::take(&mut self.report_next);
                if theme == *self.theme && !report {
                    return None;
                }
                self.theme = Arc::new(theme);
                Some(AppearanceEvent::Changed(self.theme.clone()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use midgard_theme::Mode;
    use std::os::fd::AsRawFd;

    impl State {
        /// What the main loop does when nothing happens meanwhile.
        fn reload(&mut self) -> Option<AppearanceEvent> {
            loop {
                let wait = self.read();
                if wait.is_zero() {
                    return self.news();
                }
                std::thread::sleep(wait);
            }
        }
    }

    /// The watcher's first portal answer restyles when it differs from the
    /// no-preference baseline, so a `current()` that timed out to the
    /// fallback does not leave the app on the wrong mode.
    #[test]
    fn the_first_portal_answer_restyles_a_fallback_start() {
        let dir = std::env::temp_dir().join(format!("libmidgard-initial-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("theme.toml"),
            "theme = \"index\"\nmode = \"auto\"\n",
        )
        .unwrap();
        let env = Env {
            midgard_config_dir: Some(dir.clone().into_os_string()),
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

    /// `theme.toml` with only its first part written is a valid file, and
    /// only its age tells that more may follow.
    #[test]
    fn the_first_part_of_a_save_changes_nothing_yet() {
        let dir = std::env::temp_dir().join(format!("libmidgard-part-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("theme.toml");
        let write = |text| std::fs::write(&file, text).unwrap();
        write("theme = \"classic\"\nmode = \"dark\"\n");
        let mut state = State::new(Env {
            midgard_config_dir: Some(dir.clone().into_os_string()),
            ..Env::default()
        });
        assert!(state.reload().is_none());

        write("theme = \"index\"\n");
        // A fixed age: the real one is wrong when the machine stalls or its
        // clock is set.
        let wait = state.read_with(|env| selection::Read {
            age: Some(Duration::ZERO),
            ..selection::read(env)
        });
        assert_eq!(wait, DEBOUNCE);
        assert!(state.news().is_none());
        write("theme = \"index\"\nmode = \"dark\"\n");
        match state.reload() {
            Some(AppearanceEvent::Changed(theme)) => {
                assert_eq!((theme.id.as_str(), theme.mode), ("index", Mode::Dark));
            }
            event => panic!("expected Changed, got {event:?}"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The reload that places the first watches reports what changed since
    /// the first read, when nothing was watched yet.
    #[test]
    fn a_folder_made_between_the_first_read_and_the_watches_is_seen() {
        let dir = std::env::temp_dir().join(format!("libmidgard-between-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let env = Env {
            midgard_config_dir: Some(dir.clone().into_os_string()),
            // Not the real system folder.
            xdg_config_dirs: Some("/nonexistent".into()),
            ..Env::default()
        };
        let mut state = State::new(env);
        let _inotify = state.watch_files().unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("theme.toml"), "theme = \"classic\"\n").unwrap();
        match state.reload() {
            Some(AppearanceEvent::Changed(theme)) => assert_eq!(theme.id, "classic"),
            event => panic!("expected Changed, got {event:?}"),
        }
        assert!(state.reload().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A config folder with these themes, each `(id, extends)`, and `mine`
    /// selected.
    fn themes(name: &str, files: &[(&str, &str)]) -> (PathBuf, Env) {
        let dir = std::env::temp_dir().join(format!("libmidgard-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("themes")).unwrap();
        std::fs::write(dir.join("theme.toml"), "theme = \"mine\"\n").unwrap();
        for (id, extends) in files {
            extend(&dir, id, extends);
        }
        let env = Env {
            midgard_config_dir: Some(dir.clone().into_os_string()),
            // Not the real system folders.
            xdg_config_dirs: Some("/nonexistent".into()),
            xdg_data_home: Some(dir.join("data").into_os_string()),
            xdg_data_dirs: Some("/nonexistent".into()),
            ..Env::default()
        };
        (dir, env)
    }

    fn extend(dir: &std::path::Path, id: &str, extends: &str) {
        std::fs::write(
            dir.join(format!("themes/{id}.toml")),
            format!("schema = 2\nid = \"{id}\"\nextends = \"{extends}\"\n"),
        )
        .unwrap();
    }

    /// The ids of the theme files in the user's folder that are followed.
    fn followed(state: &State, dir: &std::path::Path) -> Vec<String> {
        state
            .files()
            .iter()
            .filter(|file| file.parent() == Some(&dir.join("themes")))
            .map(|file| file.file_stem().unwrap().to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn the_whole_chain_of_extended_themes_is_followed() {
        let (dir, env) = themes("chain", &[("mine", "a"), ("a", "b"), ("b", "index")]);
        let mut state = State::new(env);
        assert_eq!(followed(&state, &dir), ["mine", "a", "b"]);
        // Only the new parent is followed, whether it is there or not.
        extend(&dir, "mine", "c");
        state.read();
        assert_eq!(followed(&state, &dir), ["mine", "c"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_circle_of_extended_themes_is_followed_once() {
        for (name, files, expected) in [
            ("self", &[("mine", "mine")][..], &["mine"][..]),
            (
                "circle",
                &[("mine", "a"), ("a", "b"), ("b", "mine")],
                &["mine", "a", "b"],
            ),
        ] {
            let (dir, env) = themes(name, files);
            assert_eq!(followed(&State::new(env), &dir), expected);
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// A parent that is missing is looked for in more folders than one that
    /// is found, so changing parents adds and drops watches.
    #[test]
    fn changing_parents_leaves_no_watch_behind() {
        let (dir, env) = themes("watches", &[("mine", "base")]);
        std::fs::create_dir_all(dir.join("data/midgard/themes")).unwrap();
        std::fs::write(dir.join("themes/base.toml"), "schema = 2\nid = \"base\"\n").unwrap();
        let mut state = State::new(env);
        let inotify = state.watch_files().unwrap();
        let watches = || {
            let info = format!("/proc/self/fdinfo/{}", inotify.as_raw_fd());
            let info = std::fs::read_to_string(info).unwrap();
            info.lines()
                .filter(|l| l.starts_with("inotify wd:"))
                .count()
        };
        state.read();
        let found = watches();
        extend(&dir, "mine", "missing");
        state.read();
        let missing = watches();
        assert!(missing > found, "{missing} and {found}");
        for _ in 0..3 {
            extend(&dir, "mine", "base");
            state.read();
            assert_eq!(watches(), found);
            extend(&dir, "mine", "missing");
            state.read();
            assert_eq!(watches(), missing);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// With a relative path there is no folder above to wait in.
    #[test]
    fn a_relative_config_folder_is_followed_from_the_current_one() {
        let env = Env {
            midgard_config_dir: Some("missing/midgard".into()),
            // Not the real system folder.
            xdg_config_dirs: Some("/nonexistent".into()),
            ..Env::default()
        };
        let here = std::env::current_dir().unwrap();
        assert_eq!(
            State::new(env).files(),
            [here.join("missing/midgard/theme.toml")]
        );
    }
}
