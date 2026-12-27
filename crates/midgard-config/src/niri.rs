//! The settings of the niri compositor that Midgard can change.
//!
//! The settings app saves them in `config.toml`. The session app reads them
//! and writes two files, [`OUTPUTS_FILE`] and [`MAIN_FILE`], that the user's
//! niri config includes. This module is what the two agree on: the tables, the
//! keys and the values that niri accepts. It writes no niri config itself.
//!
//! | Table | Type | Goes into |
//! |---|---|---|
//! | `[input]` | [`Input`] | [`MAIN_FILE`] |
//! | `[displays]` | [`Displays`] | [`OUTPUTS_FILE`] |
//! | `[layout]` | [`Layout`] | [`MAIN_FILE`] |
//! | `[key-bindings]` | [`KeyBindings`] | [`MAIN_FILE`] |
//!
//! ```no_run
//! use midgard_config::{niri::Input, Config};
//!
//! let loaded = Config::new().load::<Input>(Input::TABLE);
//! if let Some(error) = &loaded.error {
//!     eprintln!("{error}"); // the file cannot be used
//! }
//! for warning in &loaded.settings.warnings {
//!     eprintln!("{warning}"); // one value cannot be used
//! }
//! if let Some(rate) = loaded.settings.keyboard.repeat_rate {
//!     println!("repeat-rate {rate}");
//! }
//! ```
//!
//! Keys and values have niri's own names, as of niri 26.04, so niri's
//! documentation explains them.
//!
//! # Unset
//!
//! Every key is unset by default, and nothing is written to niri for it, so
//! the user's own niri config applies. niri takes some blocks whole, though.
//! Once one key of such a block is set in Midgard, the user's own block no
//! longer counts, and the other keys get niri's defaults:
//!
//! - `[input.keyboard.xkb]`, `[input.touchpad]` and `[input.mouse]`;
//! - each monitor in `[displays]`.
//!
//! Do not write such a block at all while [`Xkb::is_unset`] and its
//! namesakes say so. An empty block would also replace the user's.
//!
//! # Wrong values
//!
//! A wrong value is left unset, with a [`Warning`] that names its full key.
//! All other keys keep their values. Only a file that is not valid TOML, or a
//! table that is not a table (`input = 3`), is a
//! [`ConfigError`](crate::ConfigError). Keys that this version does not know
//! are ignored.
//!
//! # Saving
//!
//! With the `write` feature, `Config::edit` saves each key. The types of
//! single values, such as [`Mode`] and [`Action`], can be given to it as they
//! are. A name in a key, such as a monitor's, goes through [`quoted`]:
//!
//! ```
//! use midgard_config::niri::quoted;
//!
//! let key = format!("{}.scale", quoted("Dell Inc. U2720Q 1234"));
//! assert_eq!(key, r#""Dell Inc. U2720Q 1234".scale"#);
//! // Config::new().edit(Displays::TABLE).set(&key, 1.5).save()?;
//! ```
//!
//! # Writing the niri config
//!
//! The app that writes the KDL files must quote and escape what these types
//! hold:
//!
//! - A key name such as `3` or `0x61` needs quotes, because KDL reads it as a
//!   number.
//! - Text in an action's arguments, in the keyboard layout settings and in a
//!   monitor name must be escaped. Otherwise a quote in it can end its string,
//!   and the rest of the text adds other settings.
//!
//! [`quoted`] is for TOML keys, not for KDL.

use std::fmt::{self, Write as _};
use std::ops::RangeInclusive;

mod action;
mod displays;
mod input;
mod key_bindings;
mod layout;
mod raw;

pub use action::{Action, Arg};
pub use displays::{Display, Displays, Mode, Position, Transform};
pub use input::{AccelProfile, Input, Keyboard, Mouse, ScrollMethod, Touchpad, Xkb};
pub use key_bindings::{KeyBinding, KeyBindings, Keys, Modifier};
pub use layout::{CenterFocusedColumn, ColumnWidth, DefaultColumnWidth, Layout};

/// The include file for the monitors, in the folder of the user's niri config.
/// It is included at the top of that config, because niri uses the first
/// `output` block for a monitor.
pub const OUTPUTS_FILE: &str = "midgard-outputs.kdl";

/// The include file for everything else, in the same folder. It is included at
/// the end, because there the later setting wins.
pub const MAIN_FILE: &str = "midgard.kdl";

/// What niri accepts for `accel-speed` of a pointer device.
pub const ACCEL_SPEED: RangeInclusive<f64> = -1.0..=1.0;

/// What niri accepts for `scale` of a monitor. It treats a scale below 0.1 as
/// 0.1.
pub const SCALE: RangeInclusive<f64> = 0.0..=10.0;

/// What niri accepts for `gaps`, in logical pixels.
pub const GAPS: RangeInclusive<f64> = 0.0..=65535.0;

/// A value in `config.toml` that cannot be used, and is left unset.
///
/// It reads `input.keyboard.repeat-rate: must be a whole number from 0 to 255`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Warning {
    /// The full key, with the table, as TOML writes it.
    pub key: String,
    /// What is wrong.
    pub message: String,
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.key, self.message)
    }
}

/// Why a text or an action is not one that niri accepts.
#[derive(Debug, Clone, PartialEq, Eq, Hash, thiserror::Error)]
#[error("{0}")]
pub struct Invalid(String);

/// `name` as one part of a TOML key, in quotes if it needs them. For the names
/// of monitors and the keys of bindings, which hold spaces, dots and `+`. It
/// is not for KDL; see [the module docs](self#writing-the-niri-config).
pub fn quoted(name: &str) -> String {
    let bare = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
    if !name.is_empty() && name.chars().all(bare) {
        return name.into();
    }
    let mut key = String::from('"');
    for c in name.chars() {
        match c {
            '"' | '\\' => key.extend(['\\', c]),
            c if c.is_control() => {
                // Writing to a String does not fail.
                let _ = write!(key, "\\u{:04X}", u32::from(c));
            }
            c => key.push(c),
        }
    }
    key.push('"');
    key
}

/// An enum of the words that niri accepts for one key.
macro_rules! words {
    ($(#[$meta:meta])* $name:ident { $($(#[$doc:meta])* $variant:ident = $word:literal,)+ }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        pub enum $name {
            $($(#[$doc])* $variant,)+
        }

        impl $name {
            /// Every choice, for a list to pick from.
            pub const ALL: &'static [$name] = &[$($name::$variant,)+];

            /// The word for it, the same in `config.toml` and in niri.
            pub fn as_str(self) -> &'static str {
                match self {
                    $($name::$variant => $word,)+
                }
            }

            pub(super) fn read(raw: $crate::niri::raw::Raw) -> Result<$name, String> {
                match raw {
                    $($crate::niri::raw::Raw::Text(text) if text == $word => Ok($name::$variant),)+
                    _ => Err(concat!("must be one of", $(" \"", $word, "\"",)+).into()),
                }
            }
        }

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }
    };
}
use words;

#[cfg(test)]
mod tests;
