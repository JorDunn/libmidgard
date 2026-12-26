//! Where Midgard reads its files (spec section 2.4).
//!
//! [`Env`] holds the environment variables the lookups read, so the path
//! logic can run against any set of values. [`Env::from_process`] reads the
//! real environment; the free functions here use it.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The reserved ids of the built-in themes.
pub const RESERVED_IDS: [&str; 2] = ["index", "classic"];

/// The environment variables path lookups read. An empty value counts as
/// unset, as in saola-panel.
#[derive(Debug, Clone, Default)]
pub struct Env {
    /// `$MIDGARD_CONFIG_DIR` (or an app's `--config-dir`).
    pub midgard_config_dir: Option<OsString>,
    pub xdg_config_home: Option<OsString>,
    pub xdg_config_dirs: Option<OsString>,
    pub xdg_data_home: Option<OsString>,
    pub xdg_data_dirs: Option<OsString>,
    pub home: Option<OsString>,
}

fn set(v: &Option<OsString>) -> Option<&OsString> {
    v.as_ref().filter(|v| !v.is_empty())
}

impl Env {
    /// Read the variables from the process environment.
    pub fn from_process() -> Env {
        let get = |k| std::env::var_os(k);
        Env {
            midgard_config_dir: get("MIDGARD_CONFIG_DIR"),
            xdg_config_home: get("XDG_CONFIG_HOME"),
            xdg_config_dirs: get("XDG_CONFIG_DIRS"),
            xdg_data_home: get("XDG_DATA_HOME"),
            xdg_data_dirs: get("XDG_DATA_DIRS"),
            home: get("HOME"),
        }
    }

    /// The Midgard config directory: `$MIDGARD_CONFIG_DIR`, then
    /// `$XDG_CONFIG_HOME/midgard`, then `~/.config/midgard`. `None` when none of
    /// them can be built (no `HOME`).
    pub fn config_dir(&self) -> Option<PathBuf> {
        if let Some(dir) = set(&self.midgard_config_dir) {
            return Some(PathBuf::from(dir));
        }
        if let Some(dir) = set(&self.xdg_config_home) {
            return Some(PathBuf::from(dir).join("midgard"));
        }
        set(&self.home).map(|h| PathBuf::from(h).join(".config/midgard"))
    }

    /// `$XDG_DATA_HOME/midgard`, default `~/.local/share/midgard`.
    pub fn data_dir(&self) -> Option<PathBuf> {
        if let Some(dir) = set(&self.xdg_data_home) {
            return Some(PathBuf::from(dir).join("midgard"));
        }
        set(&self.home).map(|h| PathBuf::from(h).join(".local/share/midgard"))
    }

    /// `path` with a leading `~` replaced by `$HOME`. Any other path is
    /// returned as it is, `~name` included. `None` when `path` starts with `~`
    /// and there is no `HOME`.
    pub fn expand_home(&self, path: &Path) -> Option<PathBuf> {
        let Ok(rest) = path.strip_prefix("~") else {
            return Some(path.to_path_buf());
        };
        let home = PathBuf::from(set(&self.home)?);
        // Joining an empty path would add a trailing slash.
        Some(if rest.as_os_str().is_empty() {
            home
        } else {
            home.join(rest)
        })
    }

    /// The directories theme files are searched in, first match wins:
    /// `<config>/themes`, `$XDG_DATA_HOME/midgard/themes`, then
    /// `<dir>/midgard/themes` for each `$XDG_DATA_DIRS` entry.
    pub fn theme_dirs(&self) -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        dirs.extend(self.config_dir().map(|d| d.join("themes")));
        dirs.extend(self.data_dir().map(|d| d.join("themes")));
        let data_dirs = split_dirs(&self.xdg_data_dirs, "/usr/local/share:/usr/share");
        dirs.extend(data_dirs.map(|d| d.join("midgard/themes")));
        dirs
    }

    /// Where the selection file may be, first existing one wins:
    /// `<config>/theme.toml`, then `<dir>/midgard/theme.toml` for each
    /// `$XDG_CONFIG_DIRS` entry (default `/etc/xdg`).
    pub fn selection_files(&self) -> Vec<PathBuf> {
        let mut files = Vec::new();
        files.extend(self.config_dir().map(|d| d.join("theme.toml")));
        let dirs = split_dirs(&self.xdg_config_dirs, "/etc/xdg");
        files.extend(dirs.map(|d| d.join("midgard/theme.toml")));
        files
    }
}

fn split_dirs(value: &Option<OsString>, default: &str) -> impl Iterator<Item = PathBuf> {
    let raw = set(value).cloned().unwrap_or_else(|| default.into());
    std::env::split_paths(&raw)
        .filter(|p| !p.as_os_str().is_empty())
        .collect::<Vec<_>>()
        .into_iter()
}

/// The Midgard config directory for this process (see [`Env::config_dir`]).
pub fn config_dir() -> Option<PathBuf> {
    Env::from_process().config_dir()
}

/// The Midgard state directory for this process, where apps keep their
/// history: `$MIDGARD_STATE_DIR`, then `$XDG_STATE_HOME/midgard`, then
/// `~/.local/state/midgard`. `None` when none of them can be built (no
/// `HOME`).
pub fn state_dir() -> Option<PathBuf> {
    let get = |k| std::env::var_os(k);
    state_dir_from(get("MIDGARD_STATE_DIR"), get("XDG_STATE_HOME"), get("HOME"))
}

/// Not a method of [`Env`]: its fields are all public, so another one would
/// break apps that build it.
fn state_dir_from(
    midgard_state_dir: Option<OsString>,
    xdg_state_home: Option<OsString>,
    home: Option<OsString>,
) -> Option<PathBuf> {
    if let Some(dir) = set(&midgard_state_dir) {
        return Some(PathBuf::from(dir));
    }
    if let Some(dir) = set(&xdg_state_home) {
        return Some(PathBuf::from(dir).join("midgard"));
    }
    set(&home).map(|h| PathBuf::from(h).join(".local/state/midgard"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &[(&str, &str)]) -> Env {
        let mut e = Env::default();
        for (k, v) in pairs {
            let v = Some(OsString::from(v));
            match *k {
                "MIDGARD_CONFIG_DIR" => e.midgard_config_dir = v,
                "XDG_CONFIG_HOME" => e.xdg_config_home = v,
                "XDG_CONFIG_DIRS" => e.xdg_config_dirs = v,
                "XDG_DATA_HOME" => e.xdg_data_home = v,
                "XDG_DATA_DIRS" => e.xdg_data_dirs = v,
                "HOME" => e.home = v,
                _ => panic!("unknown variable"),
            }
        }
        e
    }

    #[test]
    fn config_dir_chain() {
        let all = env(&[
            ("MIDGARD_CONFIG_DIR", "/s"),
            ("XDG_CONFIG_HOME", "/x"),
            ("HOME", "/h"),
        ]);
        assert_eq!(all.config_dir(), Some("/s".into()));
        let no_s = env(&[("XDG_CONFIG_HOME", "/x"), ("HOME", "/h")]);
        assert_eq!(no_s.config_dir(), Some("/x/midgard".into()));
        assert_eq!(
            env(&[("HOME", "/h")]).config_dir(),
            Some("/h/.config/midgard".into())
        );
        assert_eq!(Env::default().config_dir(), None);
    }

    #[test]
    fn empty_variable_counts_as_unset() {
        let e = env(&[
            ("MIDGARD_CONFIG_DIR", ""),
            ("XDG_CONFIG_HOME", ""),
            ("HOME", "/h"),
        ]);
        assert_eq!(e.config_dir(), Some("/h/.config/midgard".into()));
    }

    #[test]
    fn state_dir_chain() {
        let dir = |midgard: &str, xdg: &str, home: &str| {
            // An empty value counts as unset.
            state_dir_from(Some(midgard.into()), Some(xdg.into()), Some(home.into()))
        };
        assert_eq!(dir("/s", "/x", "/h"), Some("/s".into()));
        assert_eq!(dir("", "/x", "/h"), Some("/x/midgard".into()));
        assert_eq!(dir("", "", "/h"), Some("/h/.local/state/midgard".into()));
        assert_eq!(dir("", "", ""), None);
        assert_eq!(state_dir_from(None, None, None), None);
    }

    #[test]
    fn expand_home_replaces_only_a_leading_tilde() {
        let e = env(&[("HOME", "/h")]);
        let expand = |p: &str| e.expand_home(Path::new(p));
        assert_eq!(expand("~"), Some("/h".into()));
        assert_eq!(expand("~/a/b.png"), Some("/h/a/b.png".into()));
        for same in ["/a/~/b", "a.png", "~ada/a.png", ""] {
            assert_eq!(expand(same), Some(same.into()), "{same:?}");
        }
        let none = Env::default();
        assert_eq!(none.expand_home(Path::new("~/a")), None);
        assert_eq!(none.expand_home(Path::new("/a")), Some("/a".into()));
    }

    #[test]
    fn theme_dirs_in_order_with_defaults() {
        let e = env(&[("HOME", "/h")]);
        let want: Vec<PathBuf> = [
            "/h/.config/midgard/themes",
            "/h/.local/share/midgard/themes",
            "/usr/local/share/midgard/themes",
            "/usr/share/midgard/themes",
        ]
        .map(PathBuf::from)
        .into();
        assert_eq!(e.theme_dirs(), want);
    }

    #[test]
    fn theme_dirs_follow_xdg_data_dirs() {
        let e = env(&[
            ("MIDGARD_CONFIG_DIR", "/c"),
            ("XDG_DATA_HOME", "/d"),
            ("XDG_DATA_DIRS", "/a::/b"),
        ]);
        let want: Vec<PathBuf> = [
            "/c/themes",
            "/d/midgard/themes",
            "/a/midgard/themes",
            "/b/midgard/themes",
        ]
        .map(PathBuf::from)
        .into();
        assert_eq!(e.theme_dirs(), want);
    }

    #[test]
    fn selection_files_fall_back_to_xdg_config_dirs() {
        let e = env(&[("MIDGARD_CONFIG_DIR", "/c"), ("XDG_CONFIG_DIRS", "/e1:/e2")]);
        let want: Vec<PathBuf> = [
            "/c/theme.toml",
            "/e1/midgard/theme.toml",
            "/e2/midgard/theme.toml",
        ]
        .map(PathBuf::from)
        .into();
        assert_eq!(e.selection_files(), want);
        assert_eq!(
            Env::default().selection_files(),
            vec![PathBuf::from("/etc/xdg/midgard/theme.toml")]
        );
    }
}
