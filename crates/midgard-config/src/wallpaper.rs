//! The `[wallpaper]` table, which every app reads the same way.

use std::path::{Path, PathBuf};

use midgard_theme::paths::Env;
use serde::de::{Deserializer, Error};
use serde::Deserialize;

/// The `[wallpaper]` table of `config.toml`, read like any app's own table:
///
/// ```no_run
/// use midgard_config::{Config, Wallpaper};
///
/// let loaded = Config::new().load::<Wallpaper>("wallpaper");
/// if let Some(path) = &loaded.settings.path {
///     // Decode the image. If that fails, draw the plain background.
/// }
/// ```
///
/// `Config::watch` follows it in the same way. A wrong value behaves as in
/// any other table: `Config::load` gives the defaults, plus a
/// [`ConfigError`](crate::ConfigError), while a running `Config::watch` keeps
/// the last good settings and reports the error.
///
/// This crate does not open the image. An app draws its usual plain
/// background when `path` is `None` or the image cannot be read. The greeter
/// does not read this table.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct Wallpaper {
    /// The image. Always an absolute path: a leading `~` in the file is
    /// already replaced by `$HOME`, and a relative path is an error.
    #[serde(deserialize_with = "image_path")]
    pub path: Option<PathBuf>,
    /// Whether the login screen uses the same image. Off unless the user
    /// turns it on, because it lets a copy of the image leave their home
    /// folder. The greeter itself never reads this table.
    pub use_on_login_screen: bool,
}

fn image_path<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<PathBuf>, D::Error> {
    let written = PathBuf::deserialize(deserializer)?;
    absolute(&written, &Env::from_process())
        .map(Some)
        .map_err(D::Error::custom)
}

/// The path as apps get it, or why it is refused.
fn absolute(written: &Path, env: &Env) -> Result<PathBuf, String> {
    match env.expand_home(written) {
        Some(path) if path.is_absolute() => Ok(path),
        // `~` alone or `~/...`, with a `HOME` that is unset or relative.
        _ if written.starts_with("~") => Err(format!(
            "path {written:?} starts with `~`, and HOME is not set to an absolute path"
        )),
        _ => Err(format!(
            "path must be absolute or start with `~/`, not {written:?}"
        )),
    }
}

#[cfg(test)]
mod tests;
