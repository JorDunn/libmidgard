//! The two entry points, [`current`] and [`watch`], and what they share with
//! the watcher. The module docs of [`crate::live`] describe them.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use super::{portal, watcher};
use futures_core::Stream;
use midgard_theme::paths::Env;
use midgard_theme::Theme;
use midgard_theme::{load_with, Catalog, Loaded, Selection, SystemAppearance, ThemeError};

/// How long [`current`] waits for the settings portal before it falls back
/// to "no system preference" (spec section 5.3).
const PORTAL_TIMEOUT: Duration = Duration::from_millis(250);

/// Where to look and what to follow.
#[derive(Debug, Clone)]
pub struct WatchOptions {
    /// The Midgard config directory, for an app's `--config-dir`. `None`
    /// resolves it as `midgard_theme::paths::config_dir` does.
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
    pub(super) fn env(&self) -> Env {
        let mut env = Env::from_process();
        if let Some(dir) = &self.config_dir {
            env.midgard_config_dir = Some(dir.clone().into_os_string());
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
/// selected theme. Never fails: see [`midgard_theme::load_with`]. Blocks for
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
/// The stream compares with the theme at the moment `watch` is called, so a
/// change between [`current`] and `watch` is not reported. An iced app should
/// use [`subscription`](super::subscription), which reports the theme at its
/// start and so has no such gap.
///
/// The work runs on a thread of its own with a single-thread tokio runtime,
/// so the stream can be polled from any executor. Dropping the stream stops
/// the thread.
pub fn watch(o: WatchOptions) -> impl Stream<Item = AppearanceEvent> + Send + Unpin + 'static {
    watcher::spawn(o, watcher::Start::Compare)
}

/// The files read for one load: the catalog and the selection.
#[derive(Debug)]
pub(super) struct Snapshot {
    pub(super) catalog: Catalog,
    pub(super) selection: Selection,
    /// Why `theme.toml` could not be read; `selection` is then the default.
    selection_error: Option<ThemeError>,
}

impl Snapshot {
    pub(super) fn read(env: &Env) -> Snapshot {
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
    pub(super) fn load(self, system: &SystemAppearance) -> Loaded {
        let mut loaded = load_with(&self.catalog, &self.selection, system);
        if let Some(e) = self.selection_error {
            loaded.error = Some(e);
        }
        loaded
    }
}
