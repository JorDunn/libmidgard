//! `saola-appearance`: follow the Saola theme selection and the system
//! appearance, and hand out resolved themes (spec section 5).
//!
//! Two entry points:
//!
//! - [`current`] reads everything once, synchronously, for an app's first
//!   frame. The settings portal gets at most 250 ms.
//! - [`watch`] returns a [`Stream`] of [`AppearanceEvent`]s: one each time
//!   the resolved theme actually changes.
//!
//! The watcher never polls. It sleeps on inotify (the config directory for
//! `theme.toml`, and the active user theme's directory) and on the portal's
//! `SettingChanged` signal. The first event opens a 100 ms debounce window;
//! then the selection and theme are read once, resolved, and compared with
//! the last theme, so a save that changes nothing emits nothing.
//!
//! The watcher only reads. Writing the system `color-scheme`, so GTK and Qt
//! apps follow a Saola light/dark switch, is the [`system`] module's job,
//! and only the code that saves a new mode calls it.
//!
//! The crate has no iced dependency, so a daemon or an exporter can follow
//! the theme too. Path, selection and loading rules all come from
//! `saola-tokens`.
//!
//! # Using it in an iced app
//!
//! An app that depends on this crate directly, and keeps the
//! `linux-theme-detection` feature of iced or of `iced_layershell` (both on by
//! default), must turn on iced's `tokio` feature:
//!
//! ```toml
//! iced = { version = "0.14", features = ["tokio"] }
//! ```
//!
//! This crate turns on zbus's `tokio` feature, and Cargo applies it to the
//! whole build, including the zbus that iced and `iced_layershell` use to read
//! the color scheme at start. That zbus then needs a Tokio runtime, which
//! iced's default executor provides only with the `tokio` feature. Without it
//! the app panics with "there is no reactor running". An app that sets its own
//! executor has to use a Tokio one. The `live` feature of `saola-theme` turns
//! the feature on itself.

mod portal;
pub mod system;
mod watcher;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use futures_core::Stream;
use saola_tokens::paths::Env;
use saola_tokens::Theme;
use saola_tokens::{load_with, Catalog, Loaded, Selection, SystemAppearance, ThemeError};

/// How long [`current`] waits for the settings portal before it falls back
/// to "no system preference" (spec section 5.3).
const PORTAL_TIMEOUT: Duration = Duration::from_millis(250);

/// Where to look and what to follow.
#[derive(Debug, Clone)]
pub struct WatchOptions {
    /// The Saola config directory, for an app's `--config-dir`. `None`
    /// resolves it as `saola_tokens::paths::config_dir` does.
    pub config_dir: Option<PathBuf>,
    /// Ask the settings portal for the system color scheme and reduced
    /// motion. With `false`, or with no session bus, `auto` settings fall
    /// back as spec section 5.2 says.
    pub portal: bool,
}

impl Default for WatchOptions {
    fn default() -> Self {
        WatchOptions {
            config_dir: None,
            portal: true,
        }
    }
}

impl WatchOptions {
    /// The process environment, with the config-dir override applied.
    fn env(&self) -> Env {
        let mut env = Env::from_process();
        if let Some(dir) = &self.config_dir {
            env.saola_config_dir = Some(dir.clone().into_os_string());
        }
        env
    }
}

/// What the watcher reports.
#[derive(Debug, Clone)]
pub enum AppearanceEvent {
    /// The resolved theme changed. Replace the app's theme with this one.
    Changed(Arc<Theme>),
    /// The selection or the selected theme could not be loaded. The app
    /// keeps `kept`, the theme it already has.
    Rejected {
        error: Arc<ThemeError>,
        kept: Arc<Theme>,
    },
}

/// Read the selection, the catalog and the portal once, and load the
/// selected theme. Never fails: see [`saola_tokens::load_with`]. Blocks for
/// at most 250 ms on the portal.
pub fn current(o: &WatchOptions) -> Loaded {
    let system = if o.portal {
        portal::read_blocking(PORTAL_TIMEOUT)
    } else {
        SystemAppearance::default()
    };
    Snapshot::read(&o.env()).load(&system)
}

/// Follow the selection, the active theme file and the portal. The stream
/// yields an event only when the resolved theme changes, or when a change
/// is refused. Take the starting theme from [`current`].
///
/// The work runs on a thread of its own with a single-thread tokio runtime,
/// so the stream can be polled from any executor. Dropping the stream stops
/// the thread.
pub fn watch(o: WatchOptions) -> impl Stream<Item = AppearanceEvent> + Send + Unpin + 'static {
    watcher::spawn(o)
}

/// The files read for one load: the catalog and the selection.
#[derive(Debug)]
struct Snapshot {
    catalog: Catalog,
    selection: Selection,
    /// Why `theme.toml` could not be read; `selection` is then the default.
    selection_error: Option<ThemeError>,
}

impl Snapshot {
    fn read(env: &Env) -> Snapshot {
        let (selection, selection_error) = match Selection::read(env) {
            Ok(s) => (s, None),
            Err(e) => (Selection::default(), Some(e)),
        };
        Snapshot {
            catalog: Catalog::discover_in(env),
            selection,
            selection_error,
        }
    }

    /// Load the selected theme. A broken selection file loads the default
    /// selection and reports the selection's error.
    fn load(self, system: &SystemAppearance) -> Loaded {
        let mut loaded = load_with(&self.catalog, &self.selection, system);
        if let Some(e) = self.selection_error {
            loaded.error = Some(e);
        }
        loaded
    }
}
