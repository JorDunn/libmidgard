use std::io;
use std::path::PathBuf;
use std::sync::Arc;

/// Why an app's saved state could not be used, or what happened to it.
///
/// The message names the file, so it can be shown to the user as it is.
#[derive(Debug, Clone, thiserror::Error)]
#[non_exhaustive]
pub enum StateError {
    /// The app name is not usable as the name of one folder.
    #[error("{name:?} cannot be the name of a state folder")]
    #[non_exhaustive]
    AppName {
        /// The name the app gave.
        name: String,
    },
    /// The environment does not say where state goes: there is no `$HOME`.
    #[error("there is no folder for saved state: HOME is not set")]
    NoFolder,
    /// A folder or file could not be made, made private, locked or moved.
    #[error("{}: {source}", path.display())]
    #[non_exhaustive]
    File {
        /// The folder or file.
        path: PathBuf,
        /// What the system said.
        source: Arc<io::Error>,
    },
    /// The database was damaged.
    ///
    /// With a `moved_to`, it was moved there, and the app has a new, empty
    /// database, unless `then` says why the new one failed. A move that an
    /// earlier start could not report is reported like this too. Without a
    /// `moved_to`, it is still in its place and the app runs without saved
    /// state: another process of the app is using it, or a second look did not
    /// find the damage again.
    #[error("{}: the database {}", path.display(), match (moved_to, then) {
        (None, _) => "looks damaged; it was not moved aside, because it is in use \
                      or a second look found it sound".into(),
        (Some(to), None) => format!("is damaged; it was moved to {}, and a new one was made", to.display()),
        (Some(to), Some(then)) => {
            format!("is damaged; it was moved to {}, but the new one cannot be used: {then}", to.display())
        }
    })]
    #[non_exhaustive]
    Damaged {
        /// The database.
        path: PathBuf,
        /// Where the damaged database is now. A name that ends in `-wal` if
        /// that file was all there was.
        moved_to: Option<PathBuf>,
        /// Why the new database cannot be used either. If that one was damaged
        /// and moved too, this says so, and the app has the one after it.
        then: Option<Box<StateError>>,
    },
    /// The database comes from a newer version of the app. Its contents were
    /// not changed.
    #[error(
        "{}: a newer version of the app made this database \
         (it has schema version {found}, this app knows {known})",
        path.display()
    )]
    #[non_exhaustive]
    Newer {
        /// The database.
        path: PathBuf,
        /// The schema version in the file.
        found: i32,
        /// How many upgrades this version of the app has.
        known: usize,
    },
    /// A schema upgrade failed. The database is as it was before the app
    /// opened it.
    #[error("{}: schema upgrade {number} failed: {source}", path.display())]
    #[non_exhaustive]
    Upgrade {
        /// The database.
        path: PathBuf,
        /// The upgrade's place in the app's list, from 1.
        number: usize,
        /// What SQLite said.
        source: Arc<rusqlite::Error>,
    },
    /// SQLite could not open or prepare the database: the disk is full or
    /// fails, the file may not be read or written, or another process kept it
    /// locked. The database is still in its place.
    #[error("{}: {source}", path.display())]
    #[non_exhaustive]
    Database {
        /// The database.
        path: PathBuf,
        /// What SQLite said.
        source: Arc<rusqlite::Error>,
    },
}
