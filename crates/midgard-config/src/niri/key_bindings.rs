use std::collections::BTreeSet;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer};

use super::action::{self, Action};
use super::raw::Table;
use super::{Invalid, Warning};

/// The `[key-bindings]` table: which keys do what. See the
/// [module docs](super) for what wrong values mean.
///
/// ```toml
/// [key-bindings]
/// "Mod+Q" = { action = "close-window" }
/// "Mod+T" = { action = "spawn", args = ["alacritty", "--hold"] }
/// "Mod+3" = { action = "focus-workspace", args = [3] }
/// ```
///
/// - **The user's own bindings.** A binding here takes the place of the user's
///   binding of the same keys, if `Mod` is written as `Mod` in both. The
///   user's `Super+Q` wins over a `Mod+Q` here.
/// - **Turning off.** Remove the entry. The user's own binding of these keys
///   then applies again. niri has no way to remove a binding of the user, so
///   this table has none either.
/// - **Two spellings.** `Mod+Shift+A` and `Shift+Mod+a` are the same keys, and
///   niri refuses a file with both. The one that comes first in byte order
///   counts; the other gives a [`Warning`].
/// - **A wrong binding** is left out whole.
///
/// # What is not checked
///
/// niri refuses a whole file for one key name that it does not know. The names
/// are those of libxkbcommon, which this crate does not use, so a name such as
/// `Mod+Foo` is not found here. Neither are two names for one key, such as
/// `Page_Up` and `Prior`. Check the written file with `niri validate`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct KeyBindings {
    /// The bindings, in the byte order of their keys.
    pub list: Vec<KeyBinding>,
    /// The bindings that were left out because they are wrong.
    pub warnings: Vec<Warning>,
}

/// One binding.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct KeyBinding {
    /// The keys as they are written in the file. To change or remove the
    /// binding with `Config::edit`, use this through
    /// [`quoted`](super::quoted).
    pub written: String,
    /// The keys.
    pub keys: Keys,
    /// What they do.
    pub action: Action,
}

/// Keys that are pressed together: modifiers and one other key, such as
/// `Mod+Shift+Slash`. The last part is an XKB key name, or a mouse button or
/// scroll direction as niri names them (`MouseLeft`, `WheelScrollDown`).
///
/// Two spellings of the same keys are equal. `Mod` and the key that it stands
/// for are not, because that key is a setting of niri; see
/// [`with_mod`](Keys::with_mod).
#[derive(Debug, Clone)]
pub struct Keys {
    modifiers: BTreeSet<Modifier>,
    key: String,
}

/// A key that is held down. niri also knows other names for some: `Control`,
/// `Win`, `Mod5` and `Mod3`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Modifier {
    /// The key that niri's `mod-key` setting names. Super by default, and Alt
    /// when niri runs in a window.
    Mod,
    /// The key with a logo.
    Super,
    /// Control.
    Ctrl,
    /// Alt.
    Alt,
    /// Shift.
    Shift,
    /// AltGr, on layouts that have it.
    IsoLevel3Shift,
    /// A second key of that kind, on the few layouts that have it.
    IsoLevel5Shift,
}

impl Modifier {
    /// Its name in the keys of a binding.
    pub fn as_str(self) -> &'static str {
        match self {
            Modifier::Mod => "Mod",
            Modifier::Super => "Super",
            Modifier::Ctrl => "Ctrl",
            Modifier::Alt => "Alt",
            Modifier::Shift => "Shift",
            Modifier::IsoLevel3Shift => "ISO_Level3_Shift",
            Modifier::IsoLevel5Shift => "ISO_Level5_Shift",
        }
    }
}

impl KeyBindings {
    /// The name of the table.
    pub const TABLE: &'static str = "key-bindings";
}

impl<'de> Deserialize<'de> for KeyBindings {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<KeyBindings, D::Error> {
        let mut table = Table::top(KeyBindings::TABLE, deserializer)?;
        let mut bindings = KeyBindings::default();
        for written in table.keys() {
            let keys = match written.parse::<Keys>() {
                Ok(keys) => keys,
                Err(e) => {
                    let warning = table.warning(&written, e.to_string());
                    bindings.warnings.push(warning);
                    continue;
                }
            };
            let Some(mut entry) = table.try_table(&written, &mut bindings.warnings) else {
                continue;
            };
            let Some(action) = action::read(&mut entry, &mut bindings.warnings) else {
                continue;
            };
            if let Some(first) = bindings.list.iter().find(|each| each.keys == keys) {
                let message = format!("is the same keys as {:?}, which is used", first.written);
                bindings.warnings.push(table.warning(&written, message));
                continue;
            }
            bindings.list.push(KeyBinding {
                written,
                keys,
                action,
            });
        }
        Ok(bindings)
    }
}

impl Keys {
    /// The keys that are held down.
    pub fn modifiers(&self) -> &BTreeSet<Modifier> {
        &self.modifiers
    }

    /// The key that is pressed last, as it was written.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// The same keys with `modifier` in the place of `Mod`. Two bindings are
    /// pressed with the same keys if they are equal after this.
    ///
    /// `modifier` is niri's `mod-key` setting, by default [`Modifier::Super`].
    pub fn with_mod(mut self, modifier: Modifier) -> Keys {
        if self.modifiers.remove(&Modifier::Mod) {
            self.modifiers.insert(modifier);
        }
        self
    }

    /// The key as niri compares it. It takes a name in any case, but for one
    /// pair of keys whose names differ in nothing else.
    fn key_id(&self) -> String {
        match self.key.as_str() {
            "XF86Screensaver" => self.key.clone(),
            key => key.to_ascii_lowercase(),
        }
    }
}

impl PartialEq for Keys {
    fn eq(&self, other: &Keys) -> bool {
        self.modifiers == other.modifiers && self.key_id() == other.key_id()
    }
}

impl Eq for Keys {}

impl FromStr for Keys {
    type Err = Invalid;

    /// Reads what niri reads. The error is for the user.
    fn from_str(text: &str) -> Result<Keys, Invalid> {
        let (held, key) = match text.rsplit_once('+') {
            Some((held, key)) => (Some(held), key),
            None => (None, text),
        };
        let parts = held.into_iter().flat_map(|held| held.split('+'));
        let modifiers = parts
            .map(|part| modifier(part.trim()))
            .collect::<Result<_, _>>()?;
        // All XKB names are like this. It finds the common mistake of the
        // character for its name, such as `Mod+/`.
        let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
        if key.is_empty() || !key.chars().all(is_name) {
            return Err(Invalid(format!(
                "{key:?} is not the name of a key, such as \"Slash\" for \"/\""
            )));
        }
        Ok(Keys {
            modifiers,
            key: key.into(),
        })
    }
}

fn modifier(name: &str) -> Result<Modifier, Invalid> {
    Ok(match name.to_ascii_lowercase().as_str() {
        "mod" => Modifier::Mod,
        "super" | "win" => Modifier::Super,
        "ctrl" | "control" => Modifier::Ctrl,
        "alt" => Modifier::Alt,
        "shift" => Modifier::Shift,
        "iso_level3_shift" | "mod5" => Modifier::IsoLevel3Shift,
        "iso_level5_shift" | "mod3" => Modifier::IsoLevel5Shift,
        _ => {
            return Err(Invalid(format!(
                "{name:?} is not a modifier, such as \"Mod\""
            )))
        }
    })
}

/// In one order, so that two spellings of the same keys look the same but for
/// the case of the last one.
impl fmt::Display for Keys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for modifier in &self.modifiers {
            write!(f, "{}+", modifier.as_str())?;
        }
        f.write_str(&self.key)
    }
}
