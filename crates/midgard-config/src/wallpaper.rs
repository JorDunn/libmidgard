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
/// This crate does not open an image. On the desktop, an app draws its usual
/// plain background when `path` is `None` or the image cannot be read. The
/// image for the login screen comes from
/// [`login_screen_image`](Wallpaper::login_screen_image). If that image
/// cannot be read, the login screen draws its own plain background, not the
/// image in `path`. The greeter does not read this table.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct Wallpaper {
    /// The desktop image. Always an absolute path: a leading `~` in the file is
    /// already replaced by `$HOME`, and a relative path is an error.
    #[serde(deserialize_with = "path")]
    pub path: Option<PathBuf>,
    /// Whether the login screen uses the same image as `path`. Off unless the
    /// user turns it on, because it lets a copy of the image leave their home
    /// folder. It has no effect when `login_screen_path` is set. The greeter
    /// itself never reads this table.
    pub use_on_login_screen: bool,
    /// A separate image for the login screen. Unset by default. Naming an
    /// image here is the user's consent to a copy of it leaving their home
    /// folder, so it needs no switch. The same path rules as `path`.
    #[serde(deserialize_with = "login_screen_path")]
    pub login_screen_path: Option<PathBuf>,
}

impl Wallpaper {
    /// The image the login screen gets. Every app asks here, so that all of
    /// them follow the same rule:
    ///
    /// - `login_screen_path` when it is set, whatever `use_on_login_screen`
    ///   says;
    /// - else `path` when `use_on_login_screen` is on;
    /// - else `None`.
    ///
    /// `None` means that the login screen draws its plain background. That is
    /// also the answer when the switch is on and there is no `path`.
    pub fn login_screen_image(&self) -> Option<&Path> {
        match &self.login_screen_path {
            Some(own) => Some(own),
            None if self.use_on_login_screen => self.path.as_deref(),
            None => None,
        }
    }
}

fn path<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<PathBuf>, D::Error> {
    image_path("path", deserializer)
}

fn login_screen_path<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<PathBuf>, D::Error> {
    image_path("login_screen_path", deserializer)
}

/// Read an image path. `key` is its name, for the error.
fn image_path<'de, D: Deserializer<'de>>(
    key: &str,
    deserializer: D,
) -> Result<Option<PathBuf>, D::Error> {
    let written = PathBuf::deserialize(deserializer)?;
    absolute(key, &written, &Env::from_process())
        .map(Some)
        .map_err(D::Error::custom)
}

/// The path as apps get it, or why it is refused.
fn absolute(key: &str, written: &Path, env: &Env) -> Result<PathBuf, String> {
    match env.expand_home(written) {
        Some(path) if path.is_absolute() => Ok(path),
        // `~` alone or `~/...`, with a `HOME` that is unset or relative.
        _ if written.starts_with("~") => Err(format!(
            "{key} {written:?} starts with `~`, and HOME is not set to an absolute path"
        )),
        _ => Err(format!(
            "{key} must be absolute or start with `~/`, not {written:?}"
        )),
    }
}

#[cfg(test)]
mod tests;
