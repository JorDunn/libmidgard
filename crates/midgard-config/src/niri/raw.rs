//! Reading a table key by key, so that one wrong value costs only itself.
//!
//! Deriving `Deserialize` would not do: serde stops at the first mistake, and
//! the app would get none of the table.

use std::collections::BTreeMap;
use std::fmt::{self, Display};
use std::ops::RangeInclusive;

use serde::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};

use super::{quoted, Warning};

/// Any TOML value.
#[derive(Debug, Clone)]
pub(super) enum Raw {
    Bool(bool),
    Whole(i128),
    Float(f64),
    Text(String),
    List(Vec<Raw>),
    Table(BTreeMap<String, Raw>),
    /// Valid TOML that Rust has no number for.
    Unreadable,
}

impl<'de> Deserialize<'de> for Raw {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Raw, D::Error> {
        // An error here would take the whole table with it.
        Ok(deserializer
            .deserialize_any(RawVisitor)
            .unwrap_or(Raw::Unreadable))
    }
}

struct RawVisitor;

impl<'de> Visitor<'de> for RawVisitor {
    type Value = Raw;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a value")
    }

    fn visit_bool<E: Error>(self, value: bool) -> Result<Raw, E> {
        Ok(Raw::Bool(value))
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Raw, E> {
        Ok(Raw::Whole(value.into()))
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Raw, E> {
        Ok(Raw::Whole(value.into()))
    }

    fn visit_f64<E: Error>(self, value: f64) -> Result<Raw, E> {
        Ok(Raw::Float(value))
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Raw, E> {
        Ok(Raw::Text(value.into()))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Raw, A::Error> {
        let mut list = Vec::new();
        while let Some(value) = seq.next_element()? {
            list.push(value);
        }
        Ok(Raw::List(list))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Raw, A::Error> {
        let mut table = BTreeMap::new();
        while let Some((key, value)) = map.next_entry()? {
            table.insert(key, value);
        }
        Ok(Raw::Table(table))
    }
}

/// A table that is being read, and where it is in the file.
#[derive(Debug)]
pub(super) struct Table {
    path: String,
    values: BTreeMap<String, Raw>,
}

impl Table {
    /// The top-level table `name`, or the error that it is none.
    pub(super) fn top<'de, D: Deserializer<'de>>(
        name: &str,
        deserializer: D,
    ) -> Result<Table, D::Error> {
        Ok(Table {
            path: name.into(),
            values: BTreeMap::deserialize(deserializer)?,
        })
    }

    /// The value of `key` as `read` returns it, or `None` if it is not there.
    /// What `read` says about a wrong value becomes a warning.
    pub(super) fn take<T>(
        &mut self,
        key: &str,
        warnings: &mut Vec<Warning>,
        read: impl FnOnce(Raw) -> Result<T, String>,
    ) -> Option<T> {
        match read(self.values.remove(key)?) {
            Ok(value) => Some(value),
            Err(message) => {
                warnings.push(self.warning(key, message));
                None
            }
        }
    }

    /// The table `key` in this one, or `None` if it is not there.
    pub(super) fn try_table(&mut self, key: &str, warnings: &mut Vec<Warning>) -> Option<Table> {
        let values = self.take(key, warnings, |raw| match raw {
            Raw::Table(values) => Ok(values),
            _ => Err("must be a table".into()),
        })?;
        Some(Table {
            path: self.path_of(key),
            values,
        })
    }

    /// The table `key` in this one. If it is not there, it is empty.
    pub(super) fn table(&mut self, key: &str, warnings: &mut Vec<Warning>) -> Table {
        self.try_table(key, warnings).unwrap_or_else(|| Table {
            path: self.path_of(key),
            values: BTreeMap::new(),
        })
    }

    pub(super) fn has(&self, key: &str) -> bool {
        self.values.contains_key(key)
    }

    /// The keys that are left, in the order of their bytes.
    pub(super) fn keys(&self) -> Vec<String> {
        self.values.keys().cloned().collect()
    }

    pub(super) fn warning(&self, key: &str, message: impl Into<String>) -> Warning {
        Warning {
            key: self.path_of(key),
            message: message.into(),
        }
    }

    fn path_of(&self, key: &str) -> String {
        format!("{}.{}", self.path, quoted(key))
    }
}

pub(super) fn boolean(raw: Raw) -> Result<bool, String> {
    match raw {
        Raw::Bool(value) => Ok(value),
        _ => Err("must be true or false".into()),
    }
}

/// A whole number in `range`.
pub(super) fn whole<T>(range: RangeInclusive<T>) -> impl FnOnce(Raw) -> Result<T, String>
where
    T: TryFrom<i128> + PartialOrd + Display,
{
    move |raw| {
        let value = match raw {
            Raw::Whole(value) => T::try_from(value).ok(),
            _ => None,
        };
        value
            .filter(|value| range.contains(value))
            .ok_or_else(|| in_range("a whole number", &range))
    }
}

/// A number in `range`, whole or not.
pub(super) fn number(range: RangeInclusive<f64>) -> impl FnOnce(Raw) -> Result<f64, String> {
    move |raw| {
        let value = match raw {
            Raw::Whole(value) => Some(value as f64),
            Raw::Float(value) => Some(value),
            _ => None,
        };
        value
            .filter(|value| range.contains(value))
            .ok_or_else(|| in_range("a number", &range))
    }
}

fn in_range<T: Display>(what: &str, range: &RangeInclusive<T>) -> String {
    format!("must be {what} from {} to {}", range.start(), range.end())
}

/// A text without NUL characters. niri hands these texts to C libraries, which
/// cannot take one: a keyboard layout with a NUL stops niri.
pub(super) fn text(raw: Raw) -> Result<String, String> {
    match raw {
        Raw::Text(value) if value.contains('\0') => Err("must not hold a NUL character".into()),
        Raw::Text(value) => Ok(value),
        _ => Err("must be a text in quotes".into()),
    }
}
