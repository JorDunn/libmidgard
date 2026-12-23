//! Renders a resolved Midgard theme's terminal palette as an Alacritty
//! `colors.*` TOML config.
//!
//! The output depends on the theme and the mode: each theme file carries one
//! terminal palette per mode (spec section 11, T16). [`run`] is the whole of
//! `midgard-theme export alacritty`; the flags and `theme.toml` handling it
//! shares with the other exporters are in [`super`].
//!
//! # The alpha problem
//!
//! Alacritty's colour fields are plain `#rrggbb` strings with no alpha. A
//! theme's terminal selection is translucent, so [`render`] pre-composites it
//! with [`crate::Color::over`] onto `terminal.background`. Classic
//! dark's `#C671394D` over `#0C0A00` becomes `#442911`.
//!
//! # Selection text
//!
//! The terminal palette has no "text on selection" role. The selection is a
//! translucent wash behind ordinary text, so selection text is the terminal
//! foreground. (v1 used ivory, which would be unreadable on a light wash.)

use serde::{Deserialize, Serialize};

use super::{composite_over_background, CliError, Exported};
use crate::paths::Env;
use crate::{AnsiColors, Color, Theme};

/// `[colors.primary]`: the terminal's default background/foreground pair.
///
/// Derives `Deserialize` too (not just `Serialize`) so tests can parse the output
/// back through these exact same types.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Primary {
    background: Color,
    foreground: Color,
}

/// `[colors.cursor]`: the block cursor and the text drawn underneath it.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct CursorColors {
    cursor: Color,
    text: Color,
}

/// `[colors.selection]`: the highlighted-text background/foreground pair.
/// `background` is the pre-composited (opaque) selection color — see the
/// module docs and [`composite_over_background`].
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct SelectionColors {
    background: Color,
    text: Color,
}

/// The `[colors]` table: everything Alacritty needs, nested under `colors`.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Colors {
    primary: Primary,
    cursor: CursorColors,
    selection: SelectionColors,
    normal: AnsiColors,
    bright: AnsiColors,
}

/// The whole document: just the one top-level `colors` table.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct AlacrittyConfig {
    colors: Colors,
}

/// Render `theme`'s terminal palette (the one its mode picked) as an
/// Alacritty colours TOML document.
///
/// # Panics
///
/// Panics if TOML serialization fails. `AlacrittyConfig` is a plain tree of
/// strings and tables, so no theme value can make that happen.
pub fn render(theme: &Theme) -> String {
    let t = &theme.terminal;
    let config = AlacrittyConfig {
        colors: Colors {
            primary: Primary {
                background: t.background,
                foreground: t.foreground,
            },
            cursor: CursorColors {
                cursor: t.cursor,
                text: t.cursor_text,
            },
            selection: SelectionColors {
                background: composite_over_background(t.selection, t.background),
                text: t.foreground,
            },
            normal: t.normal,
            bright: t.bright,
        },
    };
    toml::to_string_pretty(&config).expect("AlacrittyConfig always serializes to valid TOML")
}

/// Usage text for `--help` and argument errors.
pub const USAGE: &str = concat!(
    "\
Usage: midgard-theme export alacritty [--theme <id>] [--mode <light|dark|auto>]

Prints an Alacritty colours config to stdout.
",
    flags_help!()
);

/// `midgard-theme export alacritty`: parse the `args` after it and return
/// the text to print on stdout plus stderr notices.
pub fn run<I, S>(args: I, env: &Env) -> Result<Exported, CliError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    super::run(args, env, USAGE, render)
}
