//! Saving the user's own theme files, in `<config>/themes`.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use midgard_theme::paths::RESERVED_IDS;
use midgard_theme::schema::{is_theme_id, SCHEMA};
use midgard_theme::{
    rules, Catalog, Mode, ResolveOptions, Theme, ThemeError, ThemeFile, ThemeSource, Warning,
};
use serde::Serialize;

use super::replace::{resolve, Place};
use super::Change;
use crate::config::tables;
use crate::{Config, ConfigError};

/// Changes to one of the user's own themes, or a new one; made by
/// [`Config::edit_theme`] and [`Config::create_theme`]. Nothing happens until
/// [`save`](ThemeEdit::save).
///
/// # Keys
///
/// A key is the whole path in the theme file, with dots:
/// `"grounds.light.text.primary"`. A key that no theme file has is an error, so
/// that a typing mistake does not end up in the file.
///
/// The names of grounds and terminal palettes are free. A name that is neither
/// in the file yet nor in the base theme counts as a mistake, unless the
/// changed theme uses it: a mode names it, or another ground of the file
/// extends it. So make a new ground and its use in one save:
///
/// ```no_run
/// # use midgard_config::{Config, ConfigError};
/// # fn main() -> Result<(), ConfigError> {
/// Config::new()
///     .edit_theme("my-index")
///     .set("grounds.dusk.extends", "light")
///     .set("grounds.dusk.surface.base", "#F4EFE6")
///     .set("modes.light.shell", "dusk")
///     .save()?;
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone)]
#[must_use = "nothing is saved until `save`"]
pub struct ThemeEdit<'a> {
    config: &'a Config,
    id: String,
    /// What a new theme file starts as. `None` changes a file that exists.
    new: Option<String>,
    changes: Vec<Change>,
}

/// What [`ThemeEdit::save`] did.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct SavedTheme {
    /// What the theme could do better, in its light and its dark mode: text
    /// with too little contrast, for example. The theme is saved all the same.
    pub warnings: Vec<Warning>,
}

impl Config {
    /// Make a new theme of the user's own (feature `write`): a file in
    /// `themes` in the Midgard config folder that starts as the theme
    /// `extends`.
    ///
    /// ```no_run
    /// # use midgard_config::{Config, ConfigError};
    /// # use midgard_theme::Color;
    /// # fn main() -> Result<(), ConfigError> {
    /// let saved = Config::new()
    ///     .create_theme("my-index", "My Index", "index")
    ///     .set("grounds.light.interaction.active", Color::rgb(0x3D, 0x6A, 0x8F))
    ///     .set("geometry.radius.control", 6)
    ///     .save()?;
    /// for warning in &saved.warnings {
    ///     println!("{warning}");
    /// }
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// `id` names the file, and is made of lowercase ASCII letters, digits and
    /// `-`. No other theme may have it, a built-in or a system theme included:
    /// the new theme would hide the other one. `name` is what the user sees.
    ///
    /// `extends` is the id of any theme that does not itself extend another
    /// one. [`ThemeEdit`] says which keys there are to set.
    pub fn create_theme(&self, id: &str, name: &str, extends: &str) -> ThemeEdit<'_> {
        let string = |value: &str| toml::Value::from(value).to_string();
        let (id_value, name, extends) = (string(id), string(name), string(extends));
        ThemeEdit {
            config: self,
            id: id.into(),
            new: Some(format!(
                "schema = {SCHEMA}\nid = {id_value}\nname = {name}\nextends = {extends}\n"
            )),
            changes: Vec::new(),
        }
    }

    /// Change values in the user's own theme `id` (feature `write`).
    ///
    /// ```no_run
    /// # use midgard_config::{Config, ConfigError};
    /// # fn main() -> Result<(), ConfigError> {
    /// Config::new()
    ///     .edit_theme("my-index")
    ///     .set("name", "Mine")
    ///     .remove("geometry.radius.control") // the value of the base again
    ///     .save()?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn edit_theme(&self, id: &str) -> ThemeEdit<'_> {
        ThemeEdit {
            config: self,
            id: id.into(),
            new: None,
            changes: Vec::new(),
        }
    }
}

impl ThemeEdit<'_> {
    /// Give `key` this value, whether it is in the file or not.
    ///
    /// A color is a [`Color`](midgard_theme::Color), or a string as in a theme
    /// file, such as `"@black/0.5"`. A struct or a map is written as an inline
    /// table. [`ThemeEdit`] says which keys there are.
    pub fn set(mut self, key: &str, value: impl Serialize) -> Self {
        self.changes.push(Change::set(key, value));
        self
    }

    /// Take `key` out of the file, so that the value of the base theme applies
    /// again.
    ///
    /// A key that is not in the file is no error if a theme could have it. If
    /// not, it is a typing mistake and an error, as in [`set`](ThemeEdit::set).
    /// That includes a key of a ground or terminal palette that is nowhere (see
    /// [`ThemeEdit`]). A key in the file that this version does not know can be
    /// removed.
    ///
    /// The comments around it stay, and so does its table, even when empty.
    pub fn remove(mut self, key: &str) -> Self {
        self.changes.push(Change::remove(key));
        self
    }

    /// Save all the changes, or none of them if there is an error.
    ///
    /// The save works as [`Edit::save`](crate::Edit::save) does, with the same
    /// limits: everything else in the file stays the same byte for byte, the
    /// new file takes the place of the old one in one step, a symbolic link
    /// stays and the file it leads to is replaced, and saves wait for each
    /// other. A running app with `midgard::live` that uses this theme, or one
    /// that extends it, restyles.
    ///
    /// # When to save
    ///
    /// When the user finished a change, not on each step of a slider or a color
    /// picker. Every save reads the theme folders, loads and checks the theme,
    /// waits until the disk has the new file, and makes all running apps
    /// restyle. Call it off the UI thread.
    ///
    /// # Errors
    ///
    /// The file stays as it was, and a new one is not made:
    ///
    /// - [`InvalidThemeId`](ConfigError::InvalidThemeId),
    ///   [`ThemeExists`](ConfigError::ThemeExists) for a new theme, and
    ///   [`NoUserTheme`](ConfigError::NoUserTheme) for a change.
    /// - [`Change`](ConfigError::Change) when a key is not one of a theme file
    ///   or belongs to a ground or terminal palette that nothing uses (see
    ///   [`ThemeEdit`]), and when the theme would not load, for example because a color is no
    ///   color or the base theme is missing. A theme that already does not load
    ///   can be saved with the changes that repair it.
    /// - [`Syntax`](ConfigError::Syntax) when the file is not valid TOML.
    /// - [`NoUserFile`](ConfigError::NoUserFile), [`Read`](ConfigError::Read)
    ///   and [`Write`](ConfigError::Write), also when the save would change what
    ///   a data folder shows: when the file is a link that leads to or through
    ///   one, or when a theme there is a link to this file. The message names
    ///   the data folder. One that is the user's own themes folder, because
    ///   `XDG_CONFIG_HOME` and `XDG_DATA_HOME` are the same, does not count.
    ///
    /// Only this theme is checked. A change to a theme that others extend can
    /// stop those from loading, for example when a palette color that they use
    /// is removed.
    pub fn save(self) -> Result<SavedTheme, ConfigError> {
        let folder = self.config.user_themes().ok_or(ConfigError::NoUserFile)?;
        // This also keeps the file in the folder: an id has no `/` and no dot.
        if !is_theme_id(&self.id) {
            return Err(ConfigError::InvalidThemeId { id: self.id });
        }
        let file = folder.join(format!("{}.toml", self.id));
        // First without the lock, so that a mistake leaves no empty folder
        // behind.
        let result = self.result(&file, None)?;
        if result.text.is_none() {
            return Ok(result.saved);
        }
        let place = Place::lock(&file).map_err(|e| write_error(&file, e))?;
        // Again: another save may have changed the themes since.
        let result = self.result(&file, Some(place.file()))?;
        if let Some(text) = &result.text {
            place
                .replace(text.as_bytes(), self.new.is_none())
                .map_err(|e| write_error(&file, e))?;
        }
        Ok(result.saved)
    }

    /// Make the changes and check the theme. `locked` is the path that will be
    /// written, once it is known.
    fn result(&self, file: &Path, locked: Option<&Path>) -> Result<Outcome, ConfigError> {
        let target = self.config.target(file).map_err(|e| write_error(file, e))?;
        if locked.is_some_and(|locked| locked != target) {
            let message = "a symbolic link on the way to it changed during the save";
            return Err(write_error(file, io::Error::other(message)));
        }
        let catalog = Catalog::from_dirs(&self.config.theme_dirs);
        let old = match &self.new {
            Some(new) => {
                self.check_free(file, &catalog)?;
                new.clone()
            }
            None => self.read(file, &target)?,
        };
        let error = |(key, message)| ConfigError::Change {
            path: file.to_path_buf(),
            table: String::new(),
            key,
            message,
        };
        let new = self.apply(&old).map_err(error)?;
        let (theme, warnings) = load(&self.id, &new, &catalog)
            .map_err(|e| {
                (
                    self.blame(&e, &old, &new, &catalog),
                    e.to_string().trim().into(),
                )
            })
            .map_err(error)?;
        self.check_names(&old, &new, &theme, &catalog)
            .map_err(error)?;
        Ok(Outcome {
            text: (self.new.is_some() || new != old).then_some(new),
            saved: SavedTheme { warnings },
        })
    }

    /// Whether a new theme can have this id.
    fn check_free(&self, file: &Path, catalog: &Catalog) -> Result<(), ConfigError> {
        // The catalog skips what is not a readable file. That, and a link that
        // leads nowhere, is in the way all the same.
        let in_the_way = match fs::symlink_metadata(file) {
            Ok(_) => true,
            Err(e) if is_missing(&e) => false,
            Err(e) => return Err(write_error(file, e)),
        };
        if in_the_way || catalog.contains(&self.id) {
            return Err(ConfigError::ThemeExists {
                id: self.id.clone(),
            });
        }
        Ok(())
    }

    fn read(&self, file: &Path, target: &Path) -> Result<String, ConfigError> {
        let missing = || ConfigError::NoUserTheme {
            id: self.id.clone(),
        };
        // The catalog ignores a file with such a name.
        if RESERVED_IDS.contains(&self.id.as_str()) {
            return Err(missing());
        }
        let bytes = fs::read(target).map_err(|e| {
            if is_missing(&e) {
                return missing();
            }
            ConfigError::Read {
                path: file.to_path_buf(),
                source: Arc::new(e),
            }
        })?;
        let (text, _) = tables(file, &bytes)?;
        Ok(text.into())
    }

    fn apply(&self, old: &str) -> Result<String, Refusal> {
        let mut text = old.to_string();
        for change in &self.changes {
            let refuse = |message| (change.key.clone(), message);
            let new = change.apply(&text, None).map_err(refuse)?;
            // A key that this version does not know can still be cleaned up.
            if change.value.is_some() || new == text {
                if let Some(path) = unknown_key(change) {
                    return Err(refuse(format!("a theme has no key `{path}`")));
                }
            }
            text = new;
        }
        Ok(text)
    }

    /// The key to name when the changed theme does not load.
    fn blame(&self, error: &ThemeError, old: &str, new: &str, catalog: &Catalog) -> String {
        // The change without which it would load.
        for skipped in 0..self.changes.len() {
            let mut others = self.clone();
            others.changes.remove(skipped);
            let text = others.apply(old);
            if text.is_ok_and(|text| load(&self.id, &text, catalog).is_ok()) {
                return self.changes[skipped].key.clone();
            }
        }
        // Several are wrong, or the theme did not load before either. So name
        // what the loader refuses.
        let source = ThemeSource::from_toml_str(new);
        let in_base = source.is_ok_and(|source| source.id() == self.id);
        let own = |key: &str| if in_base { "extends" } else { key }.to_string();
        match error {
            ThemeError::V1File | ThemeError::SchemaTooNew { .. } => own("schema"),
            ThemeError::IdMismatch { .. } => own("id"),
            // These are read from each file before the two are put together.
            ThemeError::MissingKey { path } | ThemeError::InvalidValue { path, .. }
                if matches!(path.as_str(), "schema" | "id" | "extends") =>
            {
                own(path)
            }
            ThemeError::MissingKey { path }
            | ThemeError::InvalidValue { path, .. }
            | ThemeError::UnresolvedReference { path, .. }
            | ThemeError::UnknownGround { path, .. }
            | ThemeError::UnknownTerminal { path, .. } => path.clone(),
            ThemeError::GroundExtendsNotFound { ground, .. }
            | ThemeError::GroundExtendsSelf { ground }
            | ThemeError::GroundExtendsChain { ground, .. } => format!("grounds.{ground}.extends"),
            // A value of the wrong type, or a base that is not valid TOML.
            ThemeError::Parse(e) => wrong_type(e).unwrap_or_else(|| "extends".into()),
            _ => "extends".into(),
        }
    }

    /// The names of grounds and terminal palettes are free, so the loader
    /// cannot tell a mistake from a new one. A new one that nothing uses is
    /// taken for a mistake.
    fn check_names(
        &self,
        old: &str,
        new: &str,
        theme: &ThemeFile,
        catalog: &Catalog,
    ) -> Result<(), Refusal> {
        let (old, new) = (table(old), table(new));
        let parent = new.get("extends").and_then(toml::Value::as_str);
        let parent = parent.and_then(|id| catalog.load(id).ok());
        let modes = [&theme.modes.light, &theme.modes.dark];
        for change in &self.changes {
            let refuse = |message| (change.key.clone(), message);
            let names = change.names().map_err(refuse)?;
            let [section, name, ..] = names.as_slice() else {
                continue;
            };
            let (what, known) = match section.as_str() {
                "grounds" => {
                    let extended = new.get(section).and_then(toml::Value::as_table);
                    let extended = extended.is_some_and(|grounds| {
                        let mut bases = grounds.values().filter_map(|g| g.get("extends"));
                        bases.any(|base| base.as_str() == Some(name))
                    });
                    let in_parent = parent.as_ref().map(|p| p.grounds.contains_key(name));
                    let used = modes.iter().any(|m| m.shell == *name || m.window == *name);
                    ("ground", used || extended || in_parent == Some(true))
                }
                "terminals" => {
                    let in_parent = parent.as_ref().map(|p| p.terminals.contains_key(name));
                    let used = modes.iter().any(|m| m.terminal == *name);
                    ("terminal palette", used || in_parent == Some(true))
                }
                _ => continue,
            };
            let was_there = old.get(section).is_some_and(|s| s.get(name).is_some());
            if !known && !was_there {
                return Err(refuse(format!("no mode uses a {what} `{name}`")));
            }
        }
        Ok(())
    }
}

impl Config {
    /// The only folder in which a save may change themes.
    fn user_themes(&self) -> Option<&Path> {
        let first = self.theme_dirs.first()?;
        self.has_user_file.then_some(first)
    }

    /// The file that `file` leads to, which may not exist yet. An error if
    /// replacing it could change a theme in a data folder: when it is in one,
    /// or is reached through one, or when a theme there is a link to it.
    ///
    /// With `XDG_CONFIG_HOME` and `XDG_DATA_HOME` set to the same folder, the
    /// user's own folder is a data folder too. It is still the user's own.
    fn target(&self, file: &Path) -> io::Result<PathBuf> {
        let way = resolve(file)?;
        let user = self.user_themes();
        let data = self.theme_dirs.iter().skip(1);
        for path in data.filter(|path| Some(path.as_path()) != user) {
            // What cannot be read is no theme that an app shows.
            let Ok(folder) = resolve(path) else {
                continue;
            };
            let is_in_folder = |path: &PathBuf| path.starts_with(&folder.file);
            let themes = fs::read_dir(&folder.file).into_iter().flatten().flatten();
            let mut themes = themes.filter_map(|theme| resolve(&theme.path()).ok());
            if way.links.iter().any(is_in_folder)
                || is_in_folder(&way.file)
                || themes.any(|theme| theme.file == way.file)
            {
                let message = format!(
                    "it shares a file with the data folder {}, where themes are not changed",
                    path.display()
                );
                return Err(io::Error::new(ErrorKind::PermissionDenied, message));
            }
        }
        Ok(way.file)
    }
}

struct Outcome {
    /// `None` if the file already says so.
    text: Option<String>,
    saved: SavedTheme,
}

/// A key, and what is wrong with it.
type Refusal = (String, String);

fn write_error(file: &Path, source: io::Error) -> ConfigError {
    ConfigError::Write {
        path: PathBuf::from(file),
        source: Arc::new(source),
    }
}

fn is_missing(error: &io::Error) -> bool {
    matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}

/// Load the theme in `text` as an app would, in both modes.
fn load(id: &str, text: &str, catalog: &Catalog) -> Result<(ThemeFile, Vec<Warning>), ThemeError> {
    let source = ThemeSource::from_toml_str(text)?;
    if source.id() != id {
        return Err(ThemeError::IdMismatch {
            id: source.id().into(),
            stem: id.into(),
        });
    }
    let file = catalog.load_source(&source)?;
    let mut warnings = file.warnings().to_vec();
    for mode in [Mode::Light, Mode::Dark] {
        let options = ResolveOptions {
            mode,
            reduce_motion: false,
        };
        warnings.extend(rules::check(&Theme::resolve(&file, options)?));
    }
    Ok((file, warnings))
}

/// The key that has a value of the wrong type. Only the text of the error says
/// it, in its last line.
fn wrong_type(error: &toml::de::Error) -> Option<String> {
    let text = error.to_string();
    let key = text.trim_end().lines().last()?.strip_prefix("in `")?;
    Some(key.strip_suffix('`')?.into())
}

/// The first name in `change` that no theme file has. The loader only warns
/// about those, for the sake of newer files.
fn unknown_key(change: &Change) -> Option<String> {
    let value = match &change.value {
        Some(Ok(value)) => value,
        _ => "0",
    };
    let text = format!("schema = {SCHEMA}\nid = \"x\"\n{} = {value}\n", change.key);
    // `schema` and `id` themselves are now there twice, and known.
    let source = ThemeSource::from_toml_str(&text).ok()?;
    source.warnings().iter().find_map(|warning| match warning {
        Warning::UnknownKey { path, .. } => Some(path.clone()),
        _ => None,
    })
}

/// `text` was parsed before, so it is never the empty table instead.
fn table(text: &str) -> toml::Table {
    text.parse().unwrap_or_default()
}

#[cfg(test)]
mod tests;
