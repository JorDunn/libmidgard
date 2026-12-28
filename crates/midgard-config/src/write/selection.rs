//! Saving the user's choice of theme to `theme.toml`.
//!
//! The file sits next to `config.toml` in every folder, so [`Config`] knows
//! where it is, and it is saved in the same way.

use std::path::Path;

use midgard_theme::schema::SCHEMA;
use midgard_theme::{Mode, Preference, Selection, ThemeError};

use super::{text, Saved};
use crate::{Config, ConfigError};

const FILE_NAME: &str = "theme.toml";

impl Config {
    /// Save the theme, the mode and the motion setting to `theme.toml`
    /// (feature `write`). A running app with `midgard::live` restyles.
    ///
    /// ```no_run
    /// # use midgard_config::{Config, ConfigError};
    /// # use midgard_theme::{Mode, Preference, Selection};
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// let mut selection = Selection::discover()?;
    /// selection.mode = Preference::Fixed(Mode::Dark);
    /// Config::new().save_selection(&selection)?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// The three keys `theme`, `mode` and `reduce_motion` are all written,
    /// also when a value is the default or `auto`, so a later change of a
    /// default or of the system file does not undo the user's choice.
    /// Everything else in the file stays the same byte for byte, comments and
    /// unknown keys included. A new or empty file also gets `schema`. If the
    /// file already states all three keys with these values, nothing is
    /// written. A file that states only some of them gets the others, also
    /// when the choice is the same; a system file is then copied to the user's
    /// file first.
    ///
    /// The save works as [`Edit::save`](crate::Edit::save) does, with the same
    /// limits: it waits for the disk, so call it off the UI thread; the new
    /// file takes the place of the old one in one step; and only the user's
    /// file is ever written. When there is none, it starts as a copy of the
    /// system file, which [`Saved::copied_from`] then names.
    ///
    /// A save is refused when `theme.toml` leads to a system file or into a
    /// system settings folder, through any symbolic link on the way, and when a
    /// file in such a folder is a link to it. Links to any other place, such as
    /// a folder of dotfiles, work. A save that writes nothing returns `Ok` also
    /// through a link to a system file.
    /// [`Edit::save`](crate::Edit::save) says more.
    ///
    /// This does not set the system light or dark setting, which GTK and Qt
    /// apps follow. After the save, also call
    /// `midgard::live::system::sync_color_scheme_change` with the selections
    /// before and after it. It writes only when the mode changed, and a change
    /// to `auto` clears the system setting.
    ///
    /// # Errors
    ///
    /// The file stays as it was when it cannot be read, is not valid TOML,
    /// states a newer `schema`, or has a table under one of the three names;
    /// when `selection.theme` is not a theme id; when the save would change what
    /// a system folder shows; and when the disk refuses.
    /// A theme id that no theme has is saved: the apps report it.
    pub fn save_selection(&self, selection: &Selection) -> Result<Saved, ConfigError> {
        let config = Config {
            files: self
                .files
                .iter()
                .map(|file| file.with_file_name(FILE_NAME))
                .collect(),
            ..self.clone()
        };
        config.rewrite(|path, old| change(path, old, selection))
    }
}

/// The text of `theme.toml` with `selection` in it.
fn change(path: &Path, old: &str, selection: &Selection) -> Result<String, ConfigError> {
    let error = |key: &str, message: String| ConfigError::Change {
        path: path.to_path_buf(),
        table: String::new(),
        key: key.into(),
        message,
    };
    let mode = match selection.mode {
        Preference::Auto => "auto",
        Preference::Fixed(Mode::Light) => "light",
        Preference::Fixed(Mode::Dark) => "dark",
    };
    let motion = match selection.reduce_motion {
        Preference::Auto => "auto",
        Preference::Fixed(true) => "on",
        Preference::Fixed(false) => "off",
    };
    let string = |value: &str| toml::Value::from(value).to_string();
    let schema = old
        .trim()
        .is_empty()
        .then(|| ("schema", SCHEMA.to_string()));
    let keys = [
        ("theme", string(&selection.theme)),
        ("mode", string(mode)),
        ("reduce_motion", string(motion)),
    ];
    let mut new = old.to_string();
    for (key, value) in schema.into_iter().chain(keys) {
        new = text::set(&new, &[key], &value).map_err(|message| error(key, message))?;
    }
    // The apps must be able to read the result. This refuses a theme id that
    // is none, and a file of a newer schema.
    if let Err(e) = Selection::from_toml_str(&new) {
        let key = match &e {
            ThemeError::InvalidValue { path, .. } => path,
            _ => "schema",
        };
        return Err(error(key, e.to_string()));
    }
    Ok(new)
}

#[cfg(test)]
mod tests;
