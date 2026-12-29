//! `midgard-config`: one shared settings file for every Midgard app.
//!
//! All apps read `~/.config/midgard/config.toml`. Each app owns one table in
//! it, named by what the app does:
//!
//! ```toml
//! [panel]
//! position = "bottom"
//!
//! [lockscreen]
//! blur = true
//! ```
//!
//! An app describes its table as a serde type and asks for it by name:
//!
//! ```no_run
//! use midgard_config::Config;
//! use serde::Deserialize;
//!
//! #[derive(Debug, Clone, PartialEq, Deserialize)]
//! #[serde(default)]
//! struct Panel {
//!     position: String,
//!     clock: bool,
//! }
//!
//! impl Default for Panel {
//!     fn default() -> Self {
//!         Panel { position: "top".into(), clock: true }
//!     }
//! }
//!
//! let loaded = Config::new().load::<Panel>("panel");
//! if let Some(error) = &loaded.error {
//!     eprintln!("{error}"); // names the file and the line
//! }
//! let panel = loaded.settings;
//! ```
//!
//! Put `#[serde(default)]` on the type, as above. Without it, a table that
//! leaves out one key is an error, and the app gets its defaults for all of
//! them.
//!
//! # Which file is read
//!
//! The first of these that exists; files are not merged:
//!
//! 1. `config.toml` in the Midgard config folder: `$MIDGARD_CONFIG_DIR`, else
//!    `$XDG_CONFIG_HOME/midgard`, else `~/.config/midgard`.
//! 2. `midgard/config.toml` in each folder of `$XDG_CONFIG_DIRS` (default
//!    `/etc/xdg`).
//!
//! The folders come from [`midgard_theme::paths`], so `config.toml` always
//! sits next to `theme.toml`. [`Config::in_dir`] replaces the config folder
//! (for a `--config-dir` option), and [`Config::system`] leaves it out (for
//! the greeter, which runs as another user).
//!
//! # Shared tables
//!
//! Some tables belong to no single app. Every app reads `[wallpaper]` into
//! [`Wallpaper`]. The settings of the niri compositor that Midgard can change
//! are in four tables, whose types are in [`niri`].
//!
//! # Errors never stop an app
//!
//! [`Config::load`] always returns settings. No file, or no table in it, gives
//! the defaults and no error. A file that is not valid TOML, or a bad value in
//! the app's own table, gives the defaults and a [`ConfigError`] to show the
//! user. A bad value in another app's table is not reported.
//!
//! # Following changes
//!
//! With the `watch` feature, `Config::watch` tells a running app when its
//! table changes.
//!
//! # Saving
//!
//! With the `write` feature, `Config::edit` sets, removes and renames single keys
//! and items of lists in the user's file and leaves the rest of it as it is. `Config::save_selection`
//! saves the theme, the mode and the motion setting to `theme.toml`, the file
//! next to `config.toml`, in the same way. `Config::create_theme` and
//! `Config::edit_theme` save the user's own themes.
//!
//! # History and other state
//!
//! With the `state` feature, `midgard_config::state` opens a SQLite database
//! for an app that has history or searchable data. It is off by default, and
//! an app without it does not compile SQLite.
#![warn(missing_docs)]

mod config;
mod error;
pub mod niri;
#[cfg(feature = "state")]
pub mod state;
#[cfg(test)]
mod testing;
mod wallpaper;
#[cfg(feature = "watch")]
mod watch;
#[cfg(feature = "write")]
mod write;

pub use config::{Config, Loaded};
pub use error::ConfigError;
pub use wallpaper::Wallpaper;
#[cfg(feature = "watch")]
pub use watch::{Event, Watcher};
#[cfg(feature = "write")]
pub use write::{Edit, Saved, SavedTheme, ThemeEdit};
