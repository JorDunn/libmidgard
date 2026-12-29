use std::fs::File;
use std::io::{ErrorKind, Read as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use midgard_theme::open_without_waiting;
use midgard_theme::paths::Env;
use serde::de::DeserializeOwned;
use toml::de::{DeTable, ValueDeserializer};

use crate::ConfigError;

const FILE_NAME: &str = "config.toml";

/// Where to look for `config.toml`.
///
/// The folders are fixed when the value is made; the file is read again on
/// every [`load`](Config::load).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Config {
    /// The first one that exists is read.
    pub(crate) files: Vec<PathBuf>,
    /// Whether the first one is the user's own. The others are system files,
    /// which are never written.
    #[cfg(feature = "write")]
    pub(crate) has_user_file: bool,
    /// Where themes are looked for, in this order. With `has_user_file`, the
    /// first folder is the user's own.
    #[cfg(feature = "write")]
    pub(crate) theme_dirs: Vec<PathBuf>,
}

/// What [`Config::load`] found: always settings, and maybe an error.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Loaded<T> {
    /// The app's settings. The defaults when there is an error.
    pub settings: T,
    /// Why the file was not used, to show the user.
    pub error: Option<ConfigError>,
}

impl Config {
    /// The user's `config.toml`, else the system one. The environment of this
    /// process decides the folders (see the [crate docs](crate)).
    #[allow(clippy::new_without_default)] // It reads the environment.
    pub fn new() -> Config {
        Config::from_env(&Env::from_process())
    }

    /// Like [`Config::new`], with `dir` as the Midgard config folder. For an
    /// app's `--config-dir` option.
    pub fn in_dir(dir: impl Into<PathBuf>) -> Config {
        Config::from_env(&Env {
            midgard_config_dir: Some(dir.into().into_os_string()),
            ..Env::from_process()
        })
    }

    /// Only the system `config.toml`, in `$XDG_CONFIG_DIRS`. For an app that
    /// runs as another user, such as the greeter. `$MIDGARD_CONFIG_DIR` names
    /// a user's folder, so this skips it too.
    pub fn system() -> Config {
        Config::system_from_env(&Env::from_process())
    }

    pub(crate) fn from_env(env: &Env) -> Config {
        // `config.toml` sits next to `theme.toml` in every folder, so the
        // list of selection files is the list of folders. This keeps
        // `midgard_theme::paths` the only place with path rules.
        let files = env.selection_files().into_iter();
        let files = files.map(|file| absolute(file.with_file_name(FILE_NAME)));
        Config {
            files: files.collect(),
            #[cfg(feature = "write")]
            has_user_file: env.config_dir().is_some(),
            #[cfg(feature = "write")]
            theme_dirs: env.theme_dirs().into_iter().map(absolute).collect(),
        }
    }

    pub(crate) fn system_from_env(env: &Env) -> Config {
        // Without these three there is no user folder.
        Config::from_env(&Env {
            midgard_config_dir: None,
            xdg_config_home: None,
            home: None,
            ..env.clone()
        })
    }

    /// Read `table` from the file into the app's own type.
    ///
    /// This never fails. No file and no table give `T::default()`. So does an
    /// error, which is then in [`Loaded::error`]. The settings are never a mix
    /// of the file and an error.
    ///
    /// `table` is the name of a top-level table, such as `"panel"`.
    pub fn load<T: DeserializeOwned + Default>(&self, table: &str) -> Loaded<T> {
        let found = self.open().and_then(|file| match file {
            Some(mut file) => {
                let bytes = file.content()?;
                parse(&file.path, &bytes, table)
            }
            None => Ok(None),
        });
        Loaded::new(found)
    }

    /// The only file that a save may change.
    #[cfg(feature = "write")]
    pub(crate) fn user_file(&self) -> Option<&Path> {
        let first = self.files.first()?;
        self.has_user_file.then_some(first)
    }

    /// Open the first file that exists.
    pub(crate) fn open(&self) -> Result<Option<OpenFile>, ConfigError> {
        for path in &self.files {
            match open_without_waiting(path) {
                Ok(file) => {
                    return Ok(Some(OpenFile {
                        path: path.clone(),
                        file,
                    }))
                }
                Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {}
                Err(e) => return Err(read_error(path, e)),
            }
        }
        Ok(None)
    }
}

/// A relative folder must not move when the app changes directory.
fn absolute(path: PathBuf) -> PathBuf {
    std::path::absolute(&path).unwrap_or(path)
}

impl<T: Default> Loaded<T> {
    /// No settings and no error means no file, or no table in it.
    pub(crate) fn new(found: Result<Option<T>, ConfigError>) -> Loaded<T> {
        match found {
            Ok(settings) => Loaded {
                settings: settings.unwrap_or_default(),
                error: None,
            },
            Err(error) => Loaded {
                settings: T::default(),
                error: Some(error),
            },
        }
    }
}

/// The `config.toml` that is read. It stays the same file, also when another
/// one takes its place.
pub(crate) struct OpenFile {
    pub(crate) path: PathBuf,
    pub(crate) file: File,
}

impl OpenFile {
    pub(crate) fn content(&mut self) -> Result<Vec<u8>, ConfigError> {
        let mut bytes = Vec::new();
        match self.file.read_to_end(&mut bytes) {
            Ok(_) => Ok(bytes),
            Err(e) => Err(read_error(&self.path, e)),
        }
    }
}

fn read_error(path: &Path, source: std::io::Error) -> ConfigError {
    ConfigError::Read {
        path: path.to_path_buf(),
        source: Arc::new(source),
    }
}

/// Take one table out of the file. Only that table is checked against a type,
/// so a bad value elsewhere does no harm.
pub(crate) fn parse<T: DeserializeOwned>(
    path: &Path,
    bytes: &[u8],
    table: &str,
) -> Result<Option<T>, ConfigError> {
    let (_, mut tables) = tables(path, bytes)?;
    let Some(value) = tables.remove(table) else {
        return Ok(None);
    };
    let start = value.span().start;
    T::deserialize(ValueDeserializer::from(value))
        .map(Some)
        .map_err(|e| ConfigError::Value {
            path: path.to_path_buf(),
            line: line_at(bytes, e.span().map_or(start, |span| span.start)),
            table: table.into(),
            message: e.message().into(),
        })
}

/// The file as text and as tables, or the line of the first mistake.
pub(crate) fn tables<'a>(
    path: &Path,
    bytes: &'a [u8],
) -> Result<(&'a str, DeTable<'a>), ConfigError> {
    let syntax = |offset: usize, message: &str| ConfigError::Syntax {
        path: path.to_path_buf(),
        line: line_at(bytes, offset),
        message: message.into(),
    };
    let text = std::str::from_utf8(bytes)
        .map_err(|e| syntax(e.valid_up_to(), "the text is not valid UTF-8"))?;
    let tables = DeTable::parse(text)
        .map_err(|e| syntax(e.span().unwrap_or_default().start, e.message()))?;
    Ok((text, tables.into_inner()))
}

/// The line, from 1, that holds the byte at `offset`.
fn line_at(bytes: &[u8], offset: usize) -> usize {
    let before = &bytes[..offset.min(bytes.len())];
    before.iter().filter(|b| **b == b'\n').count() + 1
}

#[cfg(test)]
mod tests;
