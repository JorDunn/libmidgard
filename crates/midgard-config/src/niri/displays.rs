use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::raw::{boolean, number, whole, Raw, Table};
use super::{words, Invalid, Warning, SCALE};

/// The `[displays]` table: one table for each monitor. See the
/// [module docs](super) for what wrong values mean.
///
/// ```toml
/// [displays.eDP-1]
/// scale = 1.5
///
/// [displays."Dell Inc. U2720Q 1234"]
/// mode = "3840x2160@59.997"
/// position = { x = 1707, y = 0 }
/// ```
///
/// # Unset
///
/// niri takes the first `output` block for a monitor whole. With one key set
/// here, the user's own block for that monitor no longer counts, also not for
/// the keys that are unset here: those get niri's defaults. The user's block
/// applies only while **all** keys of the monitor are unset. Such a monitor is
/// not in [`list`](Displays::list), so write one block for each monitor there
/// and no other.
///
/// # Names
///
/// A monitor is named as in niri: by its connector (`eDP-1`), or by make,
/// model and serial with a space between them. Upper and lower case are the
/// same.
///
/// - Two names that differ only in case are one monitor. The one that comes
///   first in byte order counts, so `DP-1` before `dp-1`; the other gives a
///   [`Warning`].
/// - A connector and a make, model and serial can also be one monitor. Only
///   niri knows. It uses the first block, and `list` has the names with make,
///   model and serial first, so those win if the blocks are written in the
///   order of the list.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct Displays {
    /// The monitors with at least one key set, in the order to write them.
    pub list: Vec<Display>,
    /// The values that were left unset because they are wrong.
    pub warnings: Vec<Warning>,
}

/// One monitor, `[displays."<name>"]`.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct Display {
    /// The name, as it is in the file.
    pub name: String,
    /// `off`: whether the monitor is off. niri has no `off false`. For
    /// `false`, write the block without it: the monitor is then on.
    pub off: Option<bool>,
    /// `mode`: resolution and refresh rate.
    pub mode: Option<Mode>,
    /// `scale`: in [`SCALE`].
    pub scale: Option<f64>,
    /// `position`.
    pub position: Option<Position>,
    /// `transform`: rotation.
    pub transform: Option<Transform>,
}

/// A resolution and a refresh rate, written as in niri: `2560x1440@143.912`,
/// or `2560x1440` for the highest rate that the monitor has.
///
/// niri uses a mode only if the monitor has exactly this one, and else picks
/// one itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Mode {
    /// In physical pixels.
    pub width: u16,
    /// In physical pixels.
    pub height: u16,
    /// In thousandths of a hertz, as niri reports it over IPC.
    pub refresh_millihertz: Option<u32>,
}

/// Where the top left corner of the monitor is, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[allow(missing_docs)]
pub struct Position {
    pub x: i32,
    pub y: i32,
}

words! {
    /// Rotation, counter-clockwise in degrees. The flipped ones are also
    /// mirrored.
    Transform {
        /// Not rotated.
        Normal = "normal",
        /// By 90 degrees.
        Rotate90 = "90",
        /// By 180 degrees.
        Rotate180 = "180",
        /// By 270 degrees.
        Rotate270 = "270",
        /// Mirrored.
        Flipped = "flipped",
        /// Mirrored, by 90 degrees.
        Flipped90 = "flipped-90",
        /// Mirrored, by 180 degrees.
        Flipped180 = "flipped-180",
        /// Mirrored, by 270 degrees.
        Flipped270 = "flipped-270",
    }
}

impl Displays {
    /// The name of the table.
    pub const TABLE: &'static str = "displays";

    /// The settings that are saved under `name`, in upper or lower case.
    /// `None`: all its keys are unset.
    pub fn get(&self, name: &str) -> Option<&Display> {
        let mut displays = self.list.iter();
        displays.find(|display| display.name.eq_ignore_ascii_case(name))
    }
}

impl Display {
    fn is_unset(&self) -> bool {
        let unset = Display {
            name: self.name.clone(),
            ..Display::default()
        };
        *self == unset
    }
}

impl<'de> Deserialize<'de> for Displays {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Displays, D::Error> {
        let mut table = Table::top(Displays::TABLE, deserializer)?;
        let mut displays = Displays::default();
        for name in table.keys() {
            let display = display(&mut table, name, &mut displays.warnings);
            if display.is_unset() {
                continue;
            }
            if let Some(first) = displays.get(&display.name) {
                let message = format!("is the same monitor as {:?}, which is used", first.name);
                let warning = table.warning(&display.name, message);
                displays.warnings.push(warning);
                continue;
            }
            displays.list.push(display);
        }
        // Only a make, model and serial has spaces. The sort is stable.
        displays.list.sort_by_key(|each| !each.name.contains(' '));
        Ok(displays)
    }
}

fn display(displays: &mut Table, name: String, w: &mut Vec<Warning>) -> Display {
    let mut table = displays.table(&name, w);
    Display {
        name,
        off: table.take("off", w, boolean),
        mode: table.take("mode", w, |raw| match raw {
            Raw::Text(text) => text.parse().map_err(|e: Invalid| e.to_string()),
            _ => Err(MODE.into()),
        }),
        scale: table.take("scale", w, number(SCALE)),
        position: table.take("position", w, position),
        transform: table.take("transform", w, Transform::read),
    }
}

fn position(raw: Raw) -> Result<Position, String> {
    let Raw::Table(mut values) = raw else {
        return Err("must be a table with x and y".into());
    };
    let mut take = |key: &str| {
        let value = values.remove(key).ok_or("needs both x and y")?;
        whole(i32::MIN..=i32::MAX)(value).map_err(|message| format!("{key} {message}"))
    };
    Ok(Position {
        x: take("x")?,
        y: take("y")?,
    })
}

const MODE: &str = "must be a resolution such as \"1920x1080\" or \"1920x1080@59.997\"";

impl FromStr for Mode {
    type Err = Invalid;

    fn from_str(text: &str) -> Result<Mode, Invalid> {
        parse_mode(text).ok_or_else(|| Invalid(MODE.into()))
    }
}

fn parse_mode(text: &str) -> Option<Mode> {
    let (width, rest) = text.split_once('x')?;
    let (height, refresh) = match rest.split_once('@') {
        Some((height, refresh)) => (height, Some(refresh)),
        None => (rest, None),
    };
    let size = |text: &str| text.parse().ok().filter(|size: &u16| *size > 0);
    let refresh_millihertz = match refresh {
        Some(refresh) => {
            // niri rounds in the same way, and to an i32.
            let millihertz = (refresh.parse::<f64>().ok()? * 1000.0).round();
            let fits = (1.0..=f64::from(i32::MAX)).contains(&millihertz);
            Some(fits.then_some(millihertz as u32)?)
        }
        None => None,
    };
    Some(Mode {
        width: size(width)?,
        height: size(height)?,
        refresh_millihertz,
    })
}

impl fmt::Display for Mode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}x{}", self.width, self.height)?;
        match self.refresh_millihertz {
            Some(refresh) => write!(f, "@{}.{:03}", refresh / 1000, refresh % 1000),
            None => Ok(()),
        }
    }
}

impl Serialize for Mode {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}
