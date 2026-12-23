//! Typed form of a v2 theme file after `extends` merging and reference
//! resolution, but before derivation (spec section 2.1).
//!
//! Every color role is an `Option<Color>`: whether a missing role is an
//! error or is derived is decided when a [`ThemeFile`] is resolved into a
//! theme, not here. The same holds for type, geometry and motion values.
//! Required top-level tables, mode mappings and every value's grammar are
//! checked before a `ThemeFile` exists.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::warning::Warning;
use crate::Color;

/// Light or dark: the mode axis of v2 (replaces v1's ink and paper surfaces).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Light,
    Dark,
}

/// A parsed, merged and reference-resolved theme file, both modes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeFile {
    /// Always [`super::SCHEMA`] once loaded.
    pub schema: u32,
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub default_mode: Mode,
    pub families: Families,
    #[serde(default)]
    pub palette: BTreeMap<String, Color>,
    pub grounds: BTreeMap<String, Ground>,
    pub modes: Modes,
    #[serde(rename = "type")]
    pub typography: TypeRoles,
    pub geometry: Geometry,
    pub motion: Motion,
    #[serde(default)]
    pub motifs: Motifs,
    pub terminals: BTreeMap<String, Terminal>,
    /// Warnings from loading (unknown keys); not part of the file.
    #[serde(skip)]
    pub(crate) warnings: Vec<Warning>,
}

impl ThemeFile {
    /// Warnings raised while loading this file and its parent, in that
    /// order: parent first. Warnings never refuse a theme.
    pub fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// `[families]`: the three font family names type roles refer to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Families {
    pub ui: String,
    pub display: String,
    pub mono: String,
}

/// `[modes]`: which ground each context uses in each mode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Modes {
    pub light: ModeMap,
    pub dark: ModeMap,
}

impl Modes {
    pub fn get(&self, mode: Mode) -> &ModeMap {
        match mode {
            Mode::Light => &self.light,
            Mode::Dark => &self.dark,
        }
    }
}

/// `[modes.light]` or `[modes.dark]`. Each name is checked to exist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModeMap {
    pub shell: String,
    pub window: String,
    pub terminal: String,
}

/// `[grounds.<name>]`: every color role for one background tone, with
/// ground-level `extends` already merged in.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ground {
    pub surface: Surfaces,
    pub text: TextRoles,
    pub rule: Rules,
    pub fill: Fills,
    pub control: Controls,
    pub interaction: Interaction,
    pub status: Status,
    pub category: Category,
    pub scrim: Scrim,
    pub elevation: Elevation,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Surfaces {
    pub base: Option<Color>,
    pub raised: Option<Color>,
    pub sunken: Option<Color>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TextRoles {
    pub primary: Option<Color>,
    pub secondary: Option<Color>,
    pub tertiary: Option<Color>,
    pub placeholder: Option<Color>,
    pub disabled: Option<Color>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Rules {
    pub hairline: Option<Color>,
    pub strong: Option<Color>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Fills {
    pub subtle: Option<Color>,
    pub default: Option<Color>,
    pub strong: Option<Color>,
    pub track: Option<Color>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Controls {
    pub rest: Option<Color>,
    pub rest_text: Option<Color>,
    pub rest_hover: Option<Color>,
    pub rest_pressed: Option<Color>,
    pub border: Option<Color>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Interaction {
    pub focus: Option<Color>,
    pub active: Option<Color>,
    pub on_active: Option<Color>,
    pub active_hover: Option<Color>,
    pub active_pressed: Option<Color>,
    pub selection: Option<Color>,
    pub on_selection: Option<Color>,
    pub text_highlight: Option<Color>,
    pub on_text_highlight: Option<Color>,
    pub accent_text: Option<Color>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub info: Option<Color>,
    pub success: Option<Color>,
    pub warning: Option<Color>,
    pub danger: Option<Color>,
    pub on_info: Option<Color>,
    pub on_success: Option<Color>,
    pub on_warning: Option<Color>,
    pub on_danger: Option<Color>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Category {
    pub c1: Option<Color>,
    pub c2: Option<Color>,
    pub c3: Option<Color>,
}

/// `[grounds.<name>.scrim]`: the tint color and optional alpha overrides.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Scrim {
    pub tint: Option<Color>,
    pub boot: Option<f32>,
    pub shutdown: Option<f32>,
    pub lock_awake: Option<f32>,
    pub launcher: Option<f32>,
    pub overview: Option<f32>,
    pub capture: Option<f32>,
    pub modal: Option<f32>,
    pub canvas: Option<f32>,
    pub translucent_panel: Option<f32>,
    /// `[top, middle, bottom]` stop alphas of the rest gradient.
    pub lock_rest: Option<[f32; 3]>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Elevation {
    pub popover: Option<ElevationLevel>,
    pub overlay: Option<ElevationLevel>,
    pub window: Option<ElevationLevel>,
}

/// One elevation level. An outline of `"none"` is a transparent color.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ElevationLevel {
    pub shadow: Option<Shadow>,
    pub outline: Option<Color>,
}

/// `shadow = "none"` or `shadow = { color, y, blur }`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "ShadowRepr", into = "ShadowRepr")]
pub enum Shadow {
    None,
    Drop { color: Color, y: f32, blur: f32 },
}

/// Wire form of [`Shadow`]: the keyword or the table.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum ShadowRepr {
    Keyword(String),
    Drop { color: Color, y: f32, blur: f32 },
}

impl TryFrom<ShadowRepr> for Shadow {
    type Error = String;

    fn try_from(r: ShadowRepr) -> Result<Self, Self::Error> {
        match r {
            ShadowRepr::Keyword(k) if k == "none" => Ok(Shadow::None),
            ShadowRepr::Keyword(k) => Err(format!(
                "shadow must be \"none\" or {{ color, y, blur }}, got \"{k}\""
            )),
            ShadowRepr::Drop { color, y, blur } => Ok(Shadow::Drop { color, y, blur }),
        }
    }
}

impl From<Shadow> for ShadowRepr {
    fn from(s: Shadow) -> Self {
        match s {
            Shadow::None => ShadowRepr::Keyword("none".to_string()),
            Shadow::Drop { color, y, blur } => ShadowRepr::Drop { color, y, blur },
        }
    }
}

/// `[type]`: the fixed type role names (spec section 3.2).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TypeRoles {
    pub clock: Option<TypeRole>,
    pub title: Option<TypeRole>,
    pub heading: Option<TypeRole>,
    pub dialog_title: Option<TypeRole>,
    pub section: Option<TypeRole>,
    pub input_large: Option<TypeRole>,
    pub body: Option<TypeRole>,
    pub body_strong: Option<TypeRole>,
    pub bar: Option<TypeRole>,
    pub secondary: Option<TypeRole>,
    pub meta: Option<TypeRole>,
    pub label: Option<TypeRole>,
    pub keycap: Option<TypeRole>,
    pub code: Option<TypeRole>,
    pub date: Option<TypeRole>,
    pub metrics: Option<TypeMetrics>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TypeRole {
    pub family: Option<FamilyRole>,
    pub size: Option<f32>,
    pub weight: Option<u16>,
    /// In em. Stored, not rendered by iced 0.14.
    pub tracking: Option<f32>,
    pub case: Option<Case>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TypeMetrics {
    pub line_height: Option<f32>,
}

/// A key of `[families]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FamilyRole {
    Ui,
    Display,
    Mono,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Case {
    None,
    Upper,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Geometry {
    pub radius: Radius,
    pub stroke: Stroke,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Radius {
    pub control: Option<f32>,
    pub row: Option<f32>,
    pub checkbox: Option<f32>,
    pub knob: Option<f32>,
    pub tile: Option<f32>,
    pub inset: Option<f32>,
    pub card: Option<f32>,
    pub popover: Option<f32>,
    pub popover_wide: Option<f32>,
    pub window: Option<f32>,
    pub selection: Option<f32>,
    pub indicator: Option<f32>,
    pub avatar: Option<f32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    pub hairline: Option<f32>,
    pub rule_strong: Option<f32>,
    pub ring: Option<f32>,
    pub ring_offset: Option<f32>,
    pub window_border: Option<f32>,
    pub control_border: Option<f32>,
    pub checkbox_border: Option<f32>,
    pub icon: Option<f32>,
}

/// `[motion]`: the themeable transitions (spec section 3.5).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Motion {
    pub hover: Option<Transition>,
    pub popover: Option<Transition>,
    pub wake: Option<Transition>,
    pub toast_in: Option<Transition>,
    pub toast_out: Option<Transition>,
    pub flash: Option<Transition>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Transition {
    /// Milliseconds.
    pub duration: Option<u32>,
    pub easing: Option<Easing>,
    /// Logical pixels (`popover` only).
    pub travel: Option<f32>,
    /// `popover` and `wake` only.
    pub scale: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Easing {
    Linear,
    Ease,
    EaseIn,
    EaseOut,
    EaseInOut,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Motifs {
    pub section_mark: Option<String>,
    pub label_case: Option<Case>,
}

/// `[terminals.<name>]`: a terminal palette for the terminal exporters.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Terminal {
    pub background: Option<Color>,
    pub foreground: Option<Color>,
    pub cursor: Option<Color>,
    pub cursor_text: Option<Color>,
    pub selection: Option<Color>,
    pub normal: Option<Ansi>,
    pub bright: Option<Ansi>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Ansi {
    pub black: Option<Color>,
    pub red: Option<Color>,
    pub green: Option<Color>,
    pub yellow: Option<Color>,
    pub blue: Option<Color>,
    pub magenta: Option<Color>,
    pub cyan: Option<Color>,
    pub white: Option<Color>,
}
