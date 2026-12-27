//! The theme catalog: which theme ids exist and where each one comes from
//! (spec section 2.4).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::paths::{Env, RESERVED_IDS};
use crate::resolved::{CLASSIC_TOML, INDEX_TOML};
use crate::schema::is_theme_id;
use crate::{ThemeError, ThemeFile, ThemeSource, Warning};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Origin {
    File(PathBuf),
    Builtin(&'static str),
}

/// Theme ids mapped to their sources, built from the search path: the
/// user's `<config>/themes`, `$XDG_DATA_HOME/midgard/themes`, each
/// `$XDG_DATA_DIRS` entry, then the built-ins. The first match for an id
/// wins; a file named after a built-in is ignored with a warning.
#[derive(Debug, Clone)]
pub struct Catalog {
    entries: BTreeMap<String, Origin>,
    warnings: Vec<Warning>,
}

impl Catalog {
    /// A catalog of the built-ins only.
    pub fn builtin() -> Catalog {
        let entries = [("index", INDEX_TOML), ("classic", CLASSIC_TOML)]
            .into_iter()
            .map(|(id, text)| (id.to_string(), Origin::Builtin(text)))
            .collect();
        Catalog {
            entries,
            warnings: Vec::new(),
        }
    }

    /// Search the directories `env` names (see [`Env::theme_dirs`]).
    /// Unreadable directories are skipped.
    pub fn discover_in(env: &Env) -> Catalog {
        Catalog::from_dirs(&env.theme_dirs())
    }

    /// [`Catalog::discover_in`] against the process environment.
    pub fn discover() -> Catalog {
        Catalog::discover_in(&Env::from_process())
    }

    /// Search `dirs` in order, then the built-ins.
    pub fn from_dirs(dirs: &[PathBuf]) -> Catalog {
        let mut catalog = Catalog::builtin();
        for dir in dirs {
            catalog.scan(dir);
        }
        catalog
    }

    fn scan(&mut self, dir: &Path) {
        let Ok(read) = std::fs::read_dir(dir) else {
            return;
        };
        let mut files: Vec<PathBuf> = read
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "toml") && p.is_file())
            .collect();
        files.sort();
        for path in files {
            let Some(id) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if RESERVED_IDS.contains(&id) {
                self.warnings.push(Warning::ReservedId {
                    path: path.display().to_string(),
                });
            } else if is_theme_id(id) {
                self.entries
                    .entry(id.to_string())
                    .or_insert_with(|| Origin::File(path.clone()));
            }
        }
    }

    /// Every theme id, sorted, for a theme picker.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    /// Whether a theme with this id can be loaded.
    pub fn contains(&self, id: &str) -> bool {
        self.entries.contains_key(id)
    }

    /// The file a user or system theme comes from; `None` for a built-in
    /// or an unknown id. The watcher uses it to follow the active theme.
    pub fn path(&self, id: &str) -> Option<&Path> {
        match self.entries.get(id)? {
            Origin::File(p) => Some(p),
            Origin::Builtin(_) => None,
        }
    }

    /// The id that the file of theme `id` names in `extends`, whether a
    /// theme with that id exists or not. `None` for a built-in, an unknown id, a
    /// file that cannot be read or parsed, and a name that is no theme id.
    /// Reads the file. The watcher uses it to follow the parent.
    pub fn extends(&self, id: &str) -> Option<String> {
        self.path(id)?;
        let source = self.source(id).ok()?;
        source
            .extends()
            .filter(|parent| is_theme_id(parent))
            .map(str::to_string)
    }

    /// Problems found while searching (files ignored for a reserved id).
    pub fn warnings(&self) -> &[Warning] {
        &self.warnings
    }

    fn source(&self, id: &str) -> Result<ThemeSource, ThemeError> {
        match self.entries.get(id) {
            None => Err(ThemeError::ThemeNotFound { id: id.to_string() }),
            Some(Origin::File(path)) => ThemeSource::from_path(path),
            Some(Origin::Builtin(text)) => ThemeSource::from_toml_str(text),
        }
    }

    /// Load a theme by id, merging the parent its `extends` names (found
    /// in this catalog by the same search).
    pub fn load(&self, id: &str) -> Result<ThemeFile, ThemeError> {
        self.load_source(&self.source(id)?)
    }

    /// Load a theme that may not be in a file yet, as [`Catalog::load`] would
    /// if it were: its parent comes from this catalog. An editor uses it to
    /// check a theme before it saves it.
    pub fn load_source(&self, source: &ThemeSource) -> Result<ThemeFile, ThemeError> {
        let parent = match source.extends() {
            // A self-reference must reach `from_sources` so it is reported
            // as such, not as a missing parent.
            Some(parent_id) if parent_id != source.id() && self.contains(parent_id) => {
                Some(self.source(parent_id)?)
            }
            _ => None,
        };
        ThemeFile::from_sources(source, parent.as_ref())
    }
}
