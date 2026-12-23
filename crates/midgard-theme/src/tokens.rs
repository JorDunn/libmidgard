//! Plain-data token groups that outlive v1: the fixed control paddings'
//! type and the terminal palette types. Everything else a theme carries
//! lives in the resolved types (`Theme`, `Ground`, `Geometry`, ...).

use crate::Color;
use serde::{Deserialize, Serialize};

/// Control-padding pairs as `[vertical, horizontal]` logical pixels: the
/// recurring interior paddings of Midgard's pill-shaped controls. They are
/// fixed, not theme values (spec section 3.3): the one instance is
/// [`PADDINGS`](crate::PADDINGS), and every consumer should read it instead
/// of re-inventing per-control constants.
///
/// The `[f32; 2]` order matches iced's `Padding::from([v, h])`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Paddings {
    /// A standard text-bearing pill button.
    pub pill_button: [f32; 2],
    /// An icon-only pill button.
    pub icon_button: [f32; 2],
    /// A control inside a toolbar/ops strip.
    pub strip: [f32; 2],
    /// A breadcrumb segment.
    pub breadcrumb: [f32; 2],
    /// A dialog's action button (larger hit target than `pill_button`).
    pub dialog_button: [f32; 2],
}

/// The 8 standard ANSI colors (used twice: once for `normal`, once for the
/// brighter `bright` variants).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AnsiColors {
    pub black: Color,
    pub red: Color,
    pub green: Color,
    pub yellow: Color,
    pub blue: Color,
    pub magenta: Color,
    pub cyan: Color,
    pub white: Color,
}

impl Default for AnsiColors {
    fn default() -> Self {
        // "normal" ANSI row. `bright` is a separate Default below.
        AnsiColors {
            black: Color::rgb(0x0C, 0x0A, 0x00),
            red: Color::rgb(0xC0, 0x5B, 0x3C),
            green: Color::rgb(0x7A, 0x8A, 0x5E),
            yellow: Color::rgb(0xC6, 0x91, 0x39),
            blue: Color::rgb(0x5E, 0x7A, 0x8A),
            magenta: Color::rgb(0x9E, 0x6B, 0x7A),
            cyan: Color::rgb(0x6E, 0x91, 0x88),
            white: Color::rgb(0xE8, 0xE0, 0xCE),
        }
    }
}

impl AnsiColors {
    fn bright() -> Self {
        AnsiColors {
            black: Color::rgb(0x3A, 0x34, 0x2A),
            red: Color::rgb(0xE0, 0x7A, 0x57),
            green: Color::rgb(0x9C, 0xB0, 0x77),
            yellow: Color::rgb(0xE0, 0xB2, 0x5C),
            blue: Color::rgb(0x7C, 0x9C, 0xAE),
            magenta: Color::rgb(0xC0, 0x8A, 0x99),
            cyan: Color::rgb(0x8F, 0xB3, 0xA8),
            white: Color::rgb(0xFF, 0xFF, 0xF0),
        }
    }
}

/// Terminal palette — pure data for terminal exporters (an Alacritty config,
/// other terminal emulators' theme formats, etc) and for apps with an embedded
/// terminal, which get it as iced colors from `midgard::terminal_palette`
/// and draw it in the character grid only. No widget or style helper of
/// `libmidgard` reads it. `design/midgard-alacritty.toml` shows the target shape
/// of one exporter's output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Terminal {
    pub background: Color,
    pub foreground: Color,
    pub cursor: Color,
    pub cursor_text: Color,
    pub selection: Color,
    pub normal: AnsiColors,
    pub bright: AnsiColors,
}

impl Default for Terminal {
    fn default() -> Self {
        Terminal {
            background: Color::rgb(0x0C, 0x0A, 0x00),
            foreground: Color::rgb(0xE8, 0xE0, 0xCE),
            cursor: Color::rgb(0xFF, 0xFF, 0xF0),
            cursor_text: Color::rgb(0x0C, 0x0A, 0x00),
            // Terracotta at 30% — exporters targeting formats without alpha
            // (Alacritty, Ghostty) pre-composite this over `background` with
            // `Color::over`.
            selection: Color::rgba(0xC6, 0x71, 0x39, 77), // 0.30
            normal: AnsiColors::default(),
            bright: AnsiColors::bright(),
        }
    }
}
