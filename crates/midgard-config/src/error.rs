use std::io;
use std::path::PathBuf;
use std::sync::Arc;

/// Why settings could not be read, followed or saved.
///
/// The message names the file and, for a mistake in it, the line:
/// `/home/ada/.config/midgard/config.toml:12: invalid type: ...`.
#[derive(Debug, Clone, thiserror::Error)]
#[non_exhaustive]
pub enum ConfigError {
    /// The file exists but cannot be read.
    #[error("{}: {source}", path.display())]
    #[non_exhaustive]
    Read {
        /// The file.
        path: PathBuf,
        /// What the system said.
        source: Arc<io::Error>,
    },
    /// The file is not valid TOML, so no app can read it.
    #[error("{}:{line}: {message}", path.display())]
    #[non_exhaustive]
    Syntax {
        /// The file.
        path: PathBuf,
        /// The line of the mistake, from 1.
        line: usize,
        /// What is wrong.
        message: String,
    },
    /// The app's own table does not fit its settings type.
    #[error("{}:{line}: in [{table}]: {message}", path.display())]
    #[non_exhaustive]
    Value {
        /// The file.
        path: PathBuf,
        /// The line of the bad value, from 1. For a missing key, the line
        /// where its table starts.
        line: usize,
        /// The app's table.
        table: String,
        /// What is wrong.
        message: String,
    },
    /// The file cannot be followed, so a running app will not see changes.
    /// Only the `watch` feature reports this.
    #[error("cannot follow changes to config.toml: {source}")]
    #[non_exhaustive]
    Watch {
        /// What the system said.
        source: Arc<io::Error>,
    },
    /// The file cannot be saved, and is as it was. Only the `write` feature
    /// reports this and the ones below.
    #[error("cannot save {}: {source}", path.display())]
    #[non_exhaustive]
    Write {
        /// The user's file.
        path: PathBuf,
        /// What the system said.
        source: Arc<io::Error>,
    },
    /// One of the changes cannot be made, so none was. The file is as it was.
    #[error("{}: cannot change {key}{}: {message}", path.display(), in_table(.table))]
    #[non_exhaustive]
    Change {
        /// The file that the changes were made in: the user's file, or the
        /// system file while there is no user file.
        path: PathBuf,
        /// The app's table. Empty for `theme.toml` and theme files, where
        /// `key` starts at the top of the file.
        table: String,
        /// The key, as the app gave it. When a theme would not load and no
        /// single change is the cause, the key that the loader refuses.
        key: String,
        /// What is wrong.
        message: String,
    },
    /// There is no user file to save to. This is always so for
    /// [`Config::system`](crate::Config::system), and for the others when the
    /// environment names no config folder and no home.
    #[error("these settings have no user file to save to")]
    NoUserFile,
    /// A theme id is made of lowercase ASCII letters, digits and `-`.
    #[error("`{id}` cannot be the id of a theme: use lowercase letters, digits and `-`")]
    #[non_exhaustive]
    InvalidThemeId {
        /// The id, as the app gave it.
        id: String,
    },
    /// A new theme cannot take the id of another one, built-in and system
    /// themes included.
    #[error("there is already a theme with the id `{id}`")]
    #[non_exhaustive]
    ThemeExists {
        /// The id.
        id: String,
    },
    /// The user has no theme file with this id. Built-in and system themes
    /// cannot be changed, only extended.
    #[error("the user has no theme of their own with the id `{id}`")]
    #[non_exhaustive]
    NoUserTheme {
        /// The id.
        id: String,
    },
}

/// ` in [panel]`, or nothing for a key at the top of the file.
fn in_table(table: &str) -> String {
    if table.is_empty() {
        String::new()
    } else {
        format!(" in [{table}]")
    }
}
