//! Saving values to `config.toml`, the selection to `theme.toml`, and the
//! user's own themes.
//!
//! This file, [`selection`] and [`themes`] know the files. The two other
//! modules do not, so that more files of Midgard can be saved in the same way:
//! [`text`] changes one key in a TOML text, and [`replace`] puts a new text in
//! a file's place.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;
use toml::ser::ValueSerializer;

use crate::config::tables;
use crate::{Config, ConfigError};

mod check;
mod replace;
mod selection;
mod text;
mod themes;

pub use themes::{SavedTheme, ThemeEdit};

/// Changes to one table of `config.toml`; made by [`Config::edit`]. Nothing
/// happens until [`save`](Edit::save).
#[derive(Debug, Clone)]
#[must_use = "nothing is saved until `save`"]
pub struct Edit<'a> {
    config: &'a Config,
    table: String,
    changes: Vec<Change>,
}

#[derive(Debug, Clone)]
struct Change {
    key: String,
    op: Op,
}

/// What to do with the key. A value is kept as TOML, or as why it cannot be
/// written.
#[derive(Debug, Clone)]
enum Op {
    Set(Result<String, String>),
    Remove,
    Rename(String),
    SetItem(usize, Result<String, String>),
    InsertItem(usize, Result<String, String>),
    RemoveItem(usize),
}

/// `value` as TOML.
fn to_toml(value: impl Serialize) -> Result<String, String> {
    let mut toml = String::new();
    let written = value
        .serialize(ValueSerializer::new(&mut toml))
        .map(drop)
        .map_err(|e| e.to_string());
    written.map(|()| toml)
}

/// The names that a key, as written in TOML, is made of.
fn key_names(key: &str) -> Result<Vec<String>, String> {
    let keys = toml_edit::Key::parse(key).map_err(|e| e.message().to_string())?;
    Ok(keys.iter().map(|name| name.get().to_string()).collect())
}

impl Change {
    fn new(key: &str, op: Op) -> Change {
        Change {
            key: key.into(),
            op,
        }
    }

    /// The names that the key is made of.
    fn names(&self) -> Result<Vec<String>, String> {
        key_names(&self.key)
    }

    /// Make the change in `text`, in `table` or else at the top of the file.
    fn apply(&self, text: &str, table: Option<&str>) -> Result<String, String> {
        let names = self.names()?;
        let path: Vec<_> = table
            .into_iter()
            .chain(names.iter().map(String::as_str))
            .collect();
        let new: String = match &self.op {
            Op::Set(value) => text::set(text, &path, &value.clone()?),
            Op::Remove => text::remove(text, &path),
            Op::Rename(name) => match key_names(name)?.as_slice() {
                [name] => text::rename(text, &path, name),
                _ => Err(format!("`{name}` is more than one name")),
            },
            Op::SetItem(index, value) => text::set_item(text, &path, *index, &value.clone()?),
            Op::InsertItem(index, value) => text::insert_item(text, &path, *index, &value.clone()?),
            Op::RemoveItem(index) => text::remove_item(text, &path, *index),
        }?;
        check::check(text, &new, &path, &self.op)?;
        Ok(new)
    }
}

/// What [`Edit::save`] or [`Config::save_selection`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Saved {
    /// The system file that the user's new file started as, if this save made
    /// one. Until now the user followed that file. From now on, changes to it
    /// no longer reach this user, so an app may want to say so.
    pub copied_from: Option<PathBuf>,
}

impl Config {
    /// Change values in `table` (feature `write`).
    ///
    /// ```no_run
    /// # use midgard_config::{Config, ConfigError};
    /// # fn main() -> Result<(), ConfigError> {
    /// Config::new()
    ///     .edit("panel")
    ///     .set("position", "bottom")
    ///     .set("window-title.max-chars", 40)
    ///     .remove("clock")
    ///     .save()?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// `table` is the name of a top-level table, as in [`load`](Config::load).
    /// Besides [`set`](Edit::set) and [`remove`](Edit::remove), a key can be
    /// [renamed](Edit::rename), and single items of a list can be
    /// [changed](Edit::set_item), [added](Edit::insert_item) and
    /// [removed](Edit::remove_item).
    ///
    /// A key is written as in TOML: a dot leads into a nested table, and a name
    /// with other characters than ASCII letters, digits, `-` and `_` needs
    /// quotes (`"\"a.b\""`).
    pub fn edit(&self, table: &str) -> Edit<'_> {
        Edit {
            config: self,
            table: table.into(),
            changes: Vec::new(),
        }
    }
}

impl Edit<'_> {
    /// Give `key` this value, whether it is in the file or not.
    ///
    /// The value takes the place of the old one, and comments inside an old
    /// array go with it; to keep them, change single items with
    /// [`set_item`](Edit::set_item). If the file already says the same, it
    /// stays as it is. A struct or a map is written as an inline table,
    /// `{ a = 1 }`.
    ///
    /// A table that the user wrote under a header of its own (`[panel.clock]`)
    /// or as dotted keys (`clock.format = "%R"`) is instead changed key by key
    /// when the value is a struct or a map: a key that stays keeps its place
    /// and its comments, and a key that the value does not have is removed. A
    /// list of tables (`[[panel.launchers]]`) is changed table by table in the
    /// same way. Any other value for them is an error; [`remove`](Edit::remove)
    /// the key first, in the same save.
    pub fn set(mut self, key: &str, value: impl Serialize) -> Self {
        let op = Op::Set(to_toml(value));
        self.changes.push(Change::new(key, op));
        self
    }

    /// Take `key` out of the file, so that the app uses its default. A key that
    /// is not there is no error.
    ///
    /// A table or a list of tables goes with everything in it, its headers or
    /// dotted keys included. The comments around what is removed stay, and so
    /// does the table that held the key, even when empty.
    pub fn remove(mut self, key: &str) -> Self {
        self.changes.push(Change::new(key, Op::Remove));
        self
    }

    /// Give `key` the name `name`. Its value, its place in its table and the
    /// comments on it and inside it stay.
    ///
    /// `name` is one name, written as in a key: `"clock"`, or `"\"Mod+Q\""`
    /// with quotes. Every place that names the key gets the new name: a
    /// header, the headers of the tables inside it and each dotted key. It is
    /// an error if `key` is not there, or if its table has `name` already;
    /// the same name as before changes nothing.
    pub fn rename(mut self, key: &str, name: &str) -> Self {
        let op = Op::Rename(name.into());
        self.changes.push(Change::new(key, op));
        self
    }

    /// Change one item of the list `key`. `index` counts from 0.
    ///
    /// The comments on the list and on its items stay; those inside an old
    /// item that is itself an array go with it. In a list of tables
    /// (`[[panel.launchers]]`), the value is a struct or a map, and the table
    /// is changed key by key, as [`set`](Edit::set) says. It is an error if
    /// there is no such item.
    pub fn set_item(mut self, key: &str, index: usize, value: impl Serialize) -> Self {
        let op = Op::SetItem(index, to_toml(value));
        self.changes.push(Change::new(key, op));
        self
    }

    /// Add an item to the list `key`, before the one at `index`. An `index` of
    /// the length of the list adds it at the end, and `0` makes a list that is
    /// not in the file yet. It is an error if `index` is past the end.
    ///
    /// The comments stay with the items that they are by. A list that is
    /// written over several lines gets the new item on a line of its own.
    pub fn insert_item(mut self, key: &str, index: usize, value: impl Serialize) -> Self {
        let op = Op::InsertItem(index, to_toml(value));
        self.changes.push(Change::new(key, op));
        self
    }

    /// Remove one item of the list `key`. It is an error if there is no such
    /// item.
    ///
    /// The comments stay, also one on the line of the removed item. The list
    /// stays when it is empty, but a list of tables without a table is not in
    /// the file at all.
    ///
    /// The changes of one save are made one after the other, so each `index`
    /// counts in the list as the changes before it left it.
    pub fn remove_item(mut self, key: &str, index: usize) -> Self {
        self.changes.push(Change::new(key, Op::RemoveItem(index)));
        self
    }

    /// Save all the changes, or none of them if there is an error.
    ///
    /// Everything else in the file stays the same byte for byte. The new file
    /// takes the place of the old one in one step, so an app that reads at that
    /// moment gets one or the other, and `Config::watch` reports one change. If
    /// `config.toml` is a symbolic link, the link stays and the file it leads
    /// to is replaced. If the changes make no difference, nothing is written.
    ///
    /// This waits for the disk, and up to five seconds for another save, so
    /// call it off the UI thread.
    ///
    /// # When there is no user file
    ///
    /// The file and its folder are made. Files are not merged, so a new file
    /// that held only these changes would hide every other setting of a system
    /// file (`/etc/xdg/midgard/config.toml`). The new file therefore starts as a
    /// copy of the system file that was read until now, and
    /// [`Saved::copied_from`] names it.
    ///
    /// # System files
    ///
    /// Only the user's file is ever written, never a system file, also not
    /// through a symbolic link. A save is refused when the user's file leads to
    /// a system file or into a system settings folder (`midgard` in each folder
    /// of `$XDG_CONFIG_DIRS`), through any link on the way, and when a file in
    /// such a folder is a link to the user's file. In a system folder that can
    /// be entered but not listed, only the file of the same name is found. A
    /// system folder with the same path as the user's own does not count. A
    /// link to any other place, such as a folder of dotfiles, works, in place
    /// of the file or of the whole folder. A save that changes nothing returns
    /// `Ok` also through a link to a system file, because it writes nothing.
    ///
    /// # Errors
    ///
    /// The file stays as it was, and a missing one is not made, when it
    /// (or the system file to copy) cannot be read or is not valid TOML; when a
    /// key is not a valid one or leads through something that is not a table;
    /// when a table of its own or of dotted keys is given a value that is not
    /// a table; when a list or an item that a change needs is not there; when
    /// a new name is taken; when a value cannot be written as TOML; when the file is read-only; when the save would change what a
    /// system folder shows (see above; the message names the folder); when the
    /// path to it cannot lead to a file even after making what is missing, such
    /// as through a symbolic link to `config.toml/`, or with `..` after a
    /// missing folder, in a link or in `$MIDGARD_CONFIG_DIR` itself; and when
    /// the disk refuses.
    ///
    /// # Limits
    ///
    /// - Saves wait for each other, in one process and between processes, so
    ///   two that touch different keys both stay. For the same key, the last
    ///   one wins. Other programs know nothing of this: a change that a text
    ///   editor saves in the milliseconds between the read and the replace is
    ///   lost, and an editor with the file open may later save its old text.
    /// - On a file system that cannot lock a folder, such as some network ones,
    ///   saves do not wait for each other.
    /// - The result is a new file. It has the permissions of the old one, but
    ///   it belongs to the user of this process, and hard links to the old file
    ///   and its extended attributes are not carried over.
    pub fn save(self) -> Result<Saved, ConfigError> {
        self.config.rewrite(|path, old| self.apply(path, old))
    }

    /// Make the changes in `old`, which is the text of the file at `path`.
    fn apply(&self, path: &Path, old: &str) -> Result<String, ConfigError> {
        let mut new = old.to_string();
        for change in &self.changes {
            new = change
                .apply(&new, Some(&self.table))
                .map_err(|message| ConfigError::Change {
                    // Not the user's file while there is none: the mistake
                    // is in the file that the text comes from.
                    path: path.to_path_buf(),
                    table: self.table.clone(),
                    key: change.key.clone(),
                    message,
                })?;
        }
        Ok(new)
    }
}

impl Config {
    /// Change the file that is in force with `change`, and put the result in
    /// the user's file, as [`Edit::save`] documents it. `change` gets the path
    /// and the text of that file, and may run twice.
    fn rewrite(
        &self,
        change: impl Fn(&Path, &str) -> Result<String, ConfigError>,
    ) -> Result<Saved, ConfigError> {
        let user = self.user_file().ok_or(ConfigError::NoUserFile)?;
        // First without the lock: a mistake, or changes that make no
        // difference, must not leave an empty folder behind.
        if self.changed(user, &change)?.text.is_none() {
            return Ok(Saved { copied_from: None });
        }
        let write_error = |source: io::Error| ConfigError::Write {
            path: user.to_path_buf(),
            source: Arc::new(source),
        };
        // Before the lock, which would make folders that are missing.
        self.settings_target(user).map_err(write_error)?;
        let place = replace::Place::lock(user).map_err(write_error)?;
        // Again: another save may have changed the file since.
        let edited = self.changed(user, &change)?;
        let Some(text) = edited.text else {
            return Ok(Saved { copied_from: None });
        };
        // Again: a link may have changed since.
        let target = self.settings_target(user).map_err(write_error)?;
        replace::check_unchanged(place.file(), &target).map_err(write_error)?;
        place
            .replace(text.as_bytes(), edited.is_user_file)
            .map_err(write_error)?;
        Ok(Saved {
            copied_from: edited.copied_from,
        })
    }

    /// The file that a save of `user` replaces. An error if that could change
    /// what a system folder shows.
    ///
    /// With `XDG_CONFIG_DIRS` naming `XDG_CONFIG_HOME`, the user's own folder
    /// is a system folder too. It is still the user's own.
    fn settings_target(&self, user: &Path) -> io::Result<PathBuf> {
        let system = self.files.iter().skip(1).filter_map(|file| file.parent());
        let name = user.file_name();
        replace::resolve_outside(user, user.parent(), system, name, |folder| {
            format!(
                "it shares a file with the system folder {}, where settings are not changed",
                folder.display()
            )
        })
    }

    /// Read the file that is in force and change its text.
    fn changed(
        &self,
        user: &Path,
        change: impl Fn(&Path, &str) -> Result<String, ConfigError>,
    ) -> Result<Edited, ConfigError> {
        let found = self.open()?;
        let is_user_file = found.as_ref().is_some_and(|file| file.path == user);
        let (path, bytes) = match found {
            Some(mut file) => {
                let bytes = file.content()?;
                (file.path, bytes)
            }
            None => (user.to_path_buf(), Vec::new()),
        };
        // The same check, with the same message, as when the file is loaded.
        let (old, _) = tables(&path, &bytes)?;
        let new = change(&path, old)?;
        Ok(Edited {
            text: (new != old).then_some(new),
            is_user_file,
            copied_from: (path != user).then_some(path),
        })
    }
}

struct Edited {
    /// `None` if it would be the same.
    text: Option<String>,
    /// Whether the text comes from the user's file. If not, there is none.
    is_user_file: bool,
    /// The system file that the text comes from.
    copied_from: Option<PathBuf>,
}

#[cfg(test)]
mod forms_tests;
#[cfg(test)]
mod tests;
