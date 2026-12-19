//! Where Saola reads its files (spec section 2.4).
//!
//! [`Env`] holds the environment variables the lookups read, so the path
//! logic can run against any set of values. [`Env::from_process`] reads the
//! real environment; the free functions here use it.

use std::ffi::OsString;
use std::path::PathBuf;

/// The reserved ids of the built-in themes.
pub const RESERVED_IDS: [&str; 2] = ["index", "classic"];

/// The environment variables path lookups read. An empty value counts as
/// unset, as in saola-panel.
#[derive(Debug, Clone, Default)]
pub struct Env {
    /// `$SAOLA_CONFIG_DIR` (or an app's `--config-dir`).
    pub saola_config_dir: Option<OsString>,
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
            saola_config_dir: get("SAOLA_CONFIG_DIR"),
            xdg_config_home: get("XDG_CONFIG_HOME"),
            xdg_config_dirs: get("XDG_CONFIG_DIRS"),
            xdg_data_home: get("XDG_DATA_HOME"),
            xdg_data_dirs: get("XDG_DATA_DIRS"),
            home: get("HOME"),
        }
    }

    /// The Saola config directory: `$SAOLA_CONFIG_DIR`, then
    /// `$XDG_CONFIG_HOME/saola`, then `~/.config/saola`. `None` when none of
    /// them can be built (no `HOME`).
    pub fn config_dir(&self) -> Option<PathBuf> {
        if let Some(dir) = set(&self.saola_config_dir) {
            return Some(PathBuf::from(dir));
        }
        if let Some(dir) = set(&self.xdg_config_home) {
            return Some(PathBuf::from(dir).join("saola"));
        }
        set(&self.home).map(|h| PathBuf::from(h).join(".config/saola"))
    }

    /// `$XDG_DATA_HOME/saola`, default `~/.local/share/saola`.
    pub fn data_dir(&self) -> Option<PathBuf> {
        if let Some(dir) = set(&self.xdg_data_home) {
            return Some(PathBuf::from(dir).join("saola"));
        }
        set(&self.home).map(|h| PathBuf::from(h).join(".local/share/saola"))
    }

    /// The directories theme files are searched in, first match wins:
    /// `<config>/themes`, `$XDG_DATA_HOME/saola/themes`, then
    /// `<dir>/saola/themes` for each `$XDG_DATA_DIRS` entry.
    pub fn theme_dirs(&self) -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        dirs.extend(self.config_dir().map(|d| d.join("themes")));
        dirs.extend(self.data_dir().map(|d| d.join("themes")));
        let data_dirs = split_dirs(&self.xdg_data_dirs, "/usr/local/share:/usr/share");
        dirs.extend(data_dirs.map(|d| d.join("saola/themes")));
        dirs
    }

    /// Where the selection file may be, first existing one wins:
    /// `<config>/theme.toml`, then `<dir>/saola/theme.toml` for each
    /// `$XDG_CONFIG_DIRS` entry (default `/etc/xdg`).
    pub fn selection_files(&self) -> Vec<PathBuf> {
        let mut files = Vec::new();
        files.extend(self.config_dir().map(|d| d.join("theme.toml")));
        let dirs = split_dirs(&self.xdg_config_dirs, "/etc/xdg");
        files.extend(dirs.map(|d| d.join("saola/theme.toml")));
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

/// The Saola config directory for this process (see [`Env::config_dir`]).
pub fn config_dir() -> Option<PathBuf> {
    Env::from_process().config_dir()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &[(&str, &str)]) -> Env {
        let mut e = Env::default();
        for (k, v) in pairs {
            let v = Some(OsString::from(v));
            match *k {
                "SAOLA_CONFIG_DIR" => e.saola_config_dir = v,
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
            ("SAOLA_CONFIG_DIR", "/s"),
            ("XDG_CONFIG_HOME", "/x"),
            ("HOME", "/h"),
        ]);
        assert_eq!(all.config_dir(), Some("/s".into()));
        let no_s = env(&[("XDG_CONFIG_HOME", "/x"), ("HOME", "/h")]);
        assert_eq!(no_s.config_dir(), Some("/x/saola".into()));
        assert_eq!(
            env(&[("HOME", "/h")]).config_dir(),
            Some("/h/.config/saola".into())
        );
        assert_eq!(Env::default().config_dir(), None);
    }

    #[test]
    fn empty_variable_counts_as_unset() {
        let e = env(&[
            ("SAOLA_CONFIG_DIR", ""),
            ("XDG_CONFIG_HOME", ""),
            ("HOME", "/h"),
        ]);
        assert_eq!(e.config_dir(), Some("/h/.config/saola".into()));
    }

    #[test]
    fn theme_dirs_in_order_with_defaults() {
        let e = env(&[("HOME", "/h")]);
        let want: Vec<PathBuf> = [
            "/h/.config/saola/themes",
            "/h/.local/share/saola/themes",
            "/usr/local/share/saola/themes",
            "/usr/share/saola/themes",
        ]
        .map(PathBuf::from)
        .into();
        assert_eq!(e.theme_dirs(), want);
    }

    #[test]
    fn theme_dirs_follow_xdg_data_dirs() {
        let e = env(&[
            ("SAOLA_CONFIG_DIR", "/c"),
            ("XDG_DATA_HOME", "/d"),
            ("XDG_DATA_DIRS", "/a::/b"),
        ]);
        let want: Vec<PathBuf> = [
            "/c/themes",
            "/d/saola/themes",
            "/a/saola/themes",
            "/b/saola/themes",
        ]
        .map(PathBuf::from)
        .into();
        assert_eq!(e.theme_dirs(), want);
    }

    #[test]
    fn selection_files_fall_back_to_xdg_config_dirs() {
        let e = env(&[("SAOLA_CONFIG_DIR", "/c"), ("XDG_CONFIG_DIRS", "/e1:/e2")]);
        let want: Vec<PathBuf> = [
            "/c/theme.toml",
            "/e1/saola/theme.toml",
            "/e2/saola/theme.toml",
        ]
        .map(PathBuf::from)
        .into();
        assert_eq!(e.selection_files(), want);
        assert_eq!(
            Env::default().selection_files(),
            vec![PathBuf::from("/etc/xdg/saola/theme.toml")]
        );
    }
}
