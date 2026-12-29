//! The selection file `theme.toml` and the system appearance (spec
//! sections 2.4, 5.2 and 5.4).

use std::path::Path;

use toml::{Table, Value};

use crate::paths::Env;
use crate::schema::SCHEMA;
use crate::{Mode, ThemeError};

/// A setting that is either "follow the system" or a fixed value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preference<T> {
    Auto,
    Fixed(T),
}

/// What the user chose, from `theme.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    /// A theme id.
    pub theme: String,
    pub mode: Preference<Mode>,
    pub reduce_motion: Preference<bool>,
}

impl Default for Selection {
    fn default() -> Self {
        Selection {
            theme: "index".into(),
            mode: Preference::Auto,
            reduce_motion: Preference::Auto,
        }
    }
}

/// What the desktop portal said. `None` means no preference or no portal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SystemAppearance {
    pub color_scheme: Option<Mode>,
    pub reduced_motion: Option<bool>,
    pub high_contrast: Option<bool>,
}

impl Selection {
    /// Parse a selection file. Missing keys take their defaults; unknown
    /// keys are ignored. A bad value or a `schema` newer than 2 is an error.
    pub fn from_toml_str(s: &str) -> Result<Selection, ThemeError> {
        let table: Table = s.parse()?;
        if let Some(schema) = table.get("schema") {
            match schema.as_integer() {
                Some(n) if n > i64::from(SCHEMA) => {
                    return Err(ThemeError::SchemaTooNew {
                        found: n,
                        supported: SCHEMA,
                    })
                }
                Some(_) => {}
                None => return Err(invalid("schema", "expected an integer")),
            }
        }
        let mut sel = Selection::default();
        if let Some(v) = table.get("theme") {
            match v {
                Value::String(id) if crate::schema::is_theme_id(id) => sel.theme = id.clone(),
                _ => return Err(invalid("theme", "expected a theme id")),
            }
        }
        if let Some(v) = table.get("mode") {
            sel.mode = match v.as_str() {
                Some("auto") => Preference::Auto,
                Some("light") => Preference::Fixed(Mode::Light),
                Some("dark") => Preference::Fixed(Mode::Dark),
                _ => return Err(invalid("mode", "expected \"auto\", \"light\" or \"dark\"")),
            };
        }
        if let Some(v) = table.get("reduce_motion") {
            sel.reduce_motion = match v.as_str() {
                Some("auto") => Preference::Auto,
                Some("on") => Preference::Fixed(true),
                Some("off") => Preference::Fixed(false),
                _ => {
                    return Err(invalid(
                        "reduce_motion",
                        "expected \"auto\", \"on\" or \"off\"",
                    ))
                }
            };
        }
        Ok(sel)
    }

    /// Read a selection file.
    pub fn from_path(path: impl AsRef<Path>) -> Result<Selection, ThemeError> {
        Selection::from_toml_str(&crate::open::read_to_string(path.as_ref())?)
    }

    /// Find and read the selection file for `env`: `<config>/theme.toml`,
    /// else the first `<dir>/midgard/theme.toml` of `$XDG_CONFIG_DIRS`. No
    /// file at all gives the default selection.
    pub fn read(env: &Env) -> Result<Selection, ThemeError> {
        match env.selection_files().into_iter().find(|p| p.is_file()) {
            Some(path) => Selection::from_path(path),
            None => Ok(Selection::default()),
        }
    }

    /// [`Selection::read`] against the process environment.
    pub fn discover() -> Result<Selection, ThemeError> {
        Selection::read(&Env::from_process())
    }
}

fn invalid(path: &str, reason: &str) -> ThemeError {
    ThemeError::InvalidValue {
        path: path.into(),
        reason: reason.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_file_is_the_default() {
        assert_eq!(Selection::from_toml_str("").unwrap(), Selection::default());
    }

    #[test]
    fn parses_every_key() {
        let s = Selection::from_toml_str(
            "schema = 2\ntheme = \"classic\"\nmode = \"dark\"\nreduce_motion = \"on\"\n",
        )
        .unwrap();
        assert_eq!(s.theme, "classic");
        assert_eq!(s.mode, Preference::Fixed(Mode::Dark));
        assert_eq!(s.reduce_motion, Preference::Fixed(true));
    }

    #[test]
    fn refuses_bad_values_and_new_schema() {
        assert!(Selection::from_toml_str("mode = \"blue\"").is_err());
        assert!(Selection::from_toml_str("reduce_motion = true").is_err());
        assert!(Selection::from_toml_str("theme = \"Bad Id\"").is_err());
        assert!(matches!(
            Selection::from_toml_str("schema = 3"),
            Err(ThemeError::SchemaTooNew { found: 3, .. })
        ));
        assert!(Selection::from_toml_str("theme = [").is_err());
    }
}
