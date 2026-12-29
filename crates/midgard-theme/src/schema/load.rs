//! Loading: [`ThemeSource`] (one parsed file) and the merge into a
//! [`ThemeFile`].

use std::path::Path;

use toml::{Table, Value};

use crate::warning::Warning;
use crate::ThemeError;

use super::types::ThemeFile;
use super::{keys, SCHEMA};

/// Top-level keys every file must have once `extends` is merged.
const REQUIRED: &[&str] = &[
    "name",
    "default_mode",
    "families",
    "grounds",
    "modes",
    "type",
    "geometry",
    "motion",
    "terminals",
];

/// One theme file, parsed and schema-checked but not merged or resolved.
#[derive(Debug, Clone, PartialEq)]
pub struct ThemeSource {
    id: String,
    extends: Option<String>,
    table: toml::Table,
    warnings: Vec<Warning>,
}

impl ThemeSource {
    /// Parse a theme file's text.
    pub fn from_toml_str(s: &str) -> Result<Self, ThemeError> {
        let table: Table = s.parse()?;
        check_schema(&table)?;

        let id = match table.get("id") {
            None => return Err(missing("id")),
            Some(Value::String(id)) if is_theme_id(id) => id.clone(),
            Some(_) => {
                return Err(ThemeError::InvalidValue {
                    path: "id".into(),
                    reason: "expected lowercase letters, digits and `-`".into(),
                })
            }
        };
        let extends = match table.get("extends") {
            None => None,
            Some(Value::String(parent)) => Some(parent.clone()),
            Some(_) => {
                return Err(ThemeError::InvalidValue {
                    path: "extends".into(),
                    reason: "expected a theme id".into(),
                })
            }
        };
        let warnings = keys::unknown_keys(&id, &table);
        Ok(ThemeSource {
            id,
            extends,
            table,
            warnings,
        })
    }

    /// Read and parse a theme file, checking that its `id` equals the
    /// file stem.
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, ThemeError> {
        let path = path.as_ref();
        let source = ThemeSource::from_toml_str(&crate::open::read_to_string(path)?)?;
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        if stem != source.id {
            return Err(ThemeError::IdMismatch {
                id: source.id,
                stem,
            });
        }
        Ok(source)
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    /// The parent theme id, if the file names one.
    pub fn extends(&self) -> Option<&str> {
        self.extends.as_deref()
    }

    /// Unknown-key warnings from this file alone.
    pub fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

impl ThemeFile {
    /// Merge `source` over `parent` (when the source has `extends`),
    /// merge ground `extends`, resolve references and check the result.
    pub fn from_sources(
        source: &ThemeSource,
        parent: Option<&ThemeSource>,
    ) -> Result<ThemeFile, ThemeError> {
        let mut warnings = Vec::new();
        let mut table = match source.extends() {
            None => source.table.clone(),
            Some(extends) => {
                let parent = check_parent(source, extends, parent)?;
                warnings.extend_from_slice(&parent.warnings);
                let mut merged = parent.table.clone();
                deep_merge(&mut merged, source.table.clone());
                // The merged file stands alone.
                merged.remove("extends");
                merged
            }
        };
        warnings.extend_from_slice(&source.warnings);

        for key in REQUIRED {
            if !table.contains_key(*key) {
                return Err(missing(key));
            }
        }
        if table
            .get("grounds")
            .and_then(Value::as_table)
            .is_some_and(Table::is_empty)
        {
            return Err(ThemeError::InvalidValue {
                path: "grounds".into(),
                reason: "a theme needs at least one ground".into(),
            });
        }

        merge_ground_extends(&mut table)?;
        keys::resolve_colors(&mut table)?;

        let mut file: ThemeFile = Value::Table(table).try_into()?;
        file.warnings = warnings;
        check_modes(&file)?;
        Ok(file)
    }

    /// Parse and resolve a theme file that has no `extends`. A file with
    /// `extends` is refused with [`ThemeError::ExtendsNotFound`]: its
    /// parent has to come from a catalog, through [`Self::from_sources`].
    pub fn from_toml_str(s: &str) -> Result<ThemeFile, ThemeError> {
        ThemeFile::from_sources(&ThemeSource::from_toml_str(s)?, None)
    }

    /// As [`Self::from_toml_str`], reading a file whose stem must equal
    /// its `id`.
    pub fn from_path(path: impl AsRef<Path>) -> Result<ThemeFile, ThemeError> {
        ThemeFile::from_sources(&ThemeSource::from_path(path)?, None)
    }

    /// Write the resolved file back as schema-2 TOML. References are
    /// written as the hex colors they resolved to.
    pub fn to_toml_string(&self) -> Result<String, ThemeError> {
        Ok(toml::to_string(self)?)
    }
}

fn missing(path: &str) -> ThemeError {
    ThemeError::MissingKey {
        path: path.to_string(),
    }
}

/// Whether `id` can be the id of a theme: `[a-z0-9-]+` (spec 2.1). The id is
/// also the name of the theme's file, without `.toml`.
pub fn is_theme_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// No `schema` is a v1 file; anything but `schema = 2` is refused.
fn check_schema(table: &Table) -> Result<(), ThemeError> {
    match table.get("schema") {
        None => Err(ThemeError::V1File),
        Some(Value::Integer(n)) if *n > i64::from(SCHEMA) => Err(ThemeError::SchemaTooNew {
            found: *n,
            supported: SCHEMA,
        }),
        // v1 never wrote a schema key, so a number below 2 can only come
        // from a hand-edited v1-era file: refuse it the same way.
        Some(Value::Integer(n)) if *n < i64::from(SCHEMA) => Err(ThemeError::V1File),
        Some(Value::Integer(_)) => Ok(()),
        Some(_) => Err(ThemeError::InvalidValue {
            path: "schema".into(),
            reason: "expected an integer".into(),
        }),
    }
}

/// The parent must be the theme `extends` names, and must not extend
/// anything itself: `extends` is one level only, which also makes a cycle
/// impossible.
fn check_parent<'p>(
    source: &ThemeSource,
    extends: &str,
    parent: Option<&'p ThemeSource>,
) -> Result<&'p ThemeSource, ThemeError> {
    if extends == source.id {
        return Err(ThemeError::ExtendsSelf {
            id: source.id.clone(),
        });
    }
    let parent = parent
        .filter(|p| p.id == extends)
        .ok_or_else(|| ThemeError::ExtendsNotFound {
            id: source.id.clone(),
            extends: extends.to_string(),
        })?;
    if let Some(grandparent) = parent.extends() {
        return Err(ThemeError::ExtendsChain {
            id: source.id.clone(),
            parent: parent.id.clone(),
            grandparent: grandparent.to_string(),
        });
    }
    Ok(parent)
}

/// Lay `over` onto `base`: tables merge key by key, any other value
/// (strings, numbers, arrays) replaces the base value whole.
fn deep_merge(base: &mut Table, over: Table) {
    for (key, value) in over {
        match (base.get_mut(&key), value) {
            (Some(Value::Table(b)), Value::Table(o)) => deep_merge(b, o),
            (_, value) => {
                base.insert(key, value);
            }
        }
    }
}

/// Replace each ground that has `extends = "<other>"` with the other
/// ground merged under it. One level only, same file.
fn merge_ground_extends(table: &mut Table) -> Result<(), ThemeError> {
    let Some(Value::Table(grounds)) = table.get_mut("grounds") else {
        return Ok(());
    };
    // Bases are read from the grounds as written, before any merge.
    let written = grounds.clone();
    for (name, ground) in grounds.iter_mut() {
        let Value::Table(ground) = ground else {
            continue;
        };
        let Some(extends) = ground.remove("extends") else {
            continue;
        };
        let Value::String(extends) = extends else {
            return Err(ThemeError::InvalidValue {
                path: format!("grounds.{name}.extends"),
                reason: "expected a ground name".into(),
            });
        };
        if extends == *name {
            return Err(ThemeError::GroundExtendsSelf {
                ground: name.clone(),
            });
        }
        let base = written
            .get(&extends)
            .and_then(Value::as_table)
            .ok_or_else(|| ThemeError::GroundExtendsNotFound {
                ground: name.clone(),
                extends: extends.clone(),
            })?;
        if let Some(grandparent) = base.get("extends") {
            return Err(ThemeError::GroundExtendsChain {
                ground: name.clone(),
                parent: extends,
                grandparent: grandparent.as_str().unwrap_or_default().to_string(),
            });
        }
        let mut merged = base.clone();
        deep_merge(&mut merged, std::mem::take(ground));
        *ground = merged;
    }
    Ok(())
}

/// Every mode names existing grounds and an existing terminal palette.
fn check_modes(file: &ThemeFile) -> Result<(), ThemeError> {
    for (mode, map) in [("light", &file.modes.light), ("dark", &file.modes.dark)] {
        for (context, ground) in [("shell", &map.shell), ("window", &map.window)] {
            if !file.grounds.contains_key(ground) {
                return Err(ThemeError::UnknownGround {
                    path: format!("modes.{mode}.{context}"),
                    ground: ground.clone(),
                });
            }
        }
        if !file.terminals.contains_key(&map.terminal) {
            return Err(ThemeError::UnknownTerminal {
                path: format!("modes.{mode}.terminal"),
                terminal: map.terminal.clone(),
            });
        }
    }
    Ok(())
}
