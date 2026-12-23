use std::io;
use std::path::PathBuf;
use std::sync::Arc;

/// Why settings could not be read or followed.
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
}
