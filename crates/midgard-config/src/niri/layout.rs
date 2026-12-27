use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::raw::{number, whole, Raw, Table};
use super::{words, Warning, GAPS};

/// The `[layout]` table: the space around windows, and how wide columns are.
/// See the [module docs](super) for what unset and wrong values mean.
///
/// ```toml
/// [layout]
/// gaps = 12
/// center-focused-column = "on-overflow"
/// preset-column-widths = [{ proportion = 0.5 }, { fixed = 1280 }]
/// default-column-width = { proportion = 0.5 }
/// ```
///
/// niri merges it key by key with the user's own `layout`. A `layout` block in
/// an `output` or a `workspace`, and a window rule, still win over it.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct Layout {
    /// `gaps`: logical pixels around windows, in [`GAPS`].
    pub gaps: Option<f64>,
    /// `center-focused-column`.
    pub center_focused_column: Option<CenterFocusedColumn>,
    /// `preset-column-widths`: the widths that a key press goes through. They
    /// replace the user's own list. An empty list is not the same as unset: it
    /// gives niri's own three widths. One wrong width leaves the list unset.
    pub preset_column_widths: Option<Vec<ColumnWidth>>,
    /// `default-column-width`: how wide a new window is.
    pub default_column_width: Option<DefaultColumnWidth>,
    /// The values that were left unset because they are wrong.
    pub warnings: Vec<Warning>,
}

/// How wide a column is.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ColumnWidth {
    /// `{ proportion = 0.5 }`: a part of the screen, more than 0 and at most
    /// 10000. niri refuses a whole number here, so write `1.0` to its config
    /// and not `1`. In `config.toml` both are fine.
    Proportion(f64),
    /// `{ fixed = 1280 }`: logical pixels, from 1 to 100000.
    Fixed(i32),
}

/// How wide a new window is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DefaultColumnWidth {
    /// This wide.
    Width(ColumnWidth),
    /// `"window"`: the window decides. In a niri config that is an empty
    /// `default-column-width` block.
    Window,
}

words! {
    /// When niri moves the focused column to the center of the screen.
    CenterFocusedColumn {
        /// Never.
        Never = "never",
        /// Always.
        Always = "always",
        /// When it does not fit next to the column that had the focus before.
        OnOverflow = "on-overflow",
    }
}

impl Layout {
    /// The name of the table.
    pub const TABLE: &'static str = "layout";
}

impl<'de> Deserialize<'de> for Layout {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Layout, D::Error> {
        let mut table = Table::top(Layout::TABLE, deserializer)?;
        let mut warnings = Vec::new();
        let w = &mut warnings;
        Ok(Layout {
            gaps: table.take("gaps", w, number(GAPS)),
            center_focused_column: table.take(
                "center-focused-column",
                w,
                CenterFocusedColumn::read,
            ),
            preset_column_widths: table.take("preset-column-widths", w, widths),
            default_column_width: table.take("default-column-width", w, |raw| match raw {
                Raw::Text(text) if text == "window" => Ok(DefaultColumnWidth::Window),
                Raw::Table(_) => width(raw).map(DefaultColumnWidth::Width),
                _ => Err(format!("{WIDTH}, or \"window\"")),
            }),
            warnings,
        })
    }
}

const WIDTH: &str = "must be { proportion = ... } or { fixed = ... }";

fn widths(raw: Raw) -> Result<Vec<ColumnWidth>, String> {
    let Raw::List(list) = raw else {
        return Err("must be a list".into());
    };
    let widths = list
        .into_iter()
        .enumerate()
        .map(|(index, raw)| width(raw).map_err(|message| format!("width {} {message}", index + 1)));
    widths.collect()
}

/// niri also accepts zero, less, and more than these, which are the limits it
/// has for a resized window. None of that is a width to choose.
fn width(raw: Raw) -> Result<ColumnWidth, String> {
    let Raw::Table(mut values) = raw else {
        return Err(WIDTH.into());
    };
    match (values.remove("proportion"), values.remove("fixed")) {
        (Some(raw), None) => match number(0.0..=10_000.0)(raw) {
            Ok(proportion) if proportion > 0.0 => Ok(ColumnWidth::Proportion(proportion)),
            _ => Err("proportion must be a number above 0 and up to 10000".into()),
        },
        (None, Some(raw)) => whole(1..=100_000)(raw)
            .map(ColumnWidth::Fixed)
            .map_err(|message| format!("fixed {message}")),
        _ => Err(WIDTH.into()),
    }
}

impl Serialize for DefaultColumnWidth {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            DefaultColumnWidth::Width(width) => width.serialize(serializer),
            DefaultColumnWidth::Window => serializer.serialize_str("window"),
        }
    }
}
