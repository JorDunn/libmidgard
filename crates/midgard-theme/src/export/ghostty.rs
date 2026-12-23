//! Renders a resolved Midgard theme's terminal palette as a Ghostty theme
//! file: ordinary Ghostty config, one `key = value` per line.
//!
//! [`run`] is the whole of `midgard-theme export ghostty`; the flags and
//! `theme.toml` handling it shares with the other exporters are in [`super`].
//!
//! # Opaque colors
//!
//! Ghostty documents `#RRGGBB` and no alpha, so every color is written opaque:
//! the background drops any alpha, and every other color is blended onto it
//! with [`composite_over_background`]. In the built-in themes only the
//! selection is translucent.
//!
//! # Selection text
//!
//! The terminal palette has no "text on selection" role. The selection is a
//! translucent wash behind ordinary text, so selection text is the terminal
//! foreground.

use super::{composite_over_background, CliError, Exported};
use crate::paths::Env;
use crate::{AnsiColors, Theme};

/// Render `theme`'s terminal palette (the one its mode picked) as a Ghostty
/// theme file.
pub fn render(theme: &Theme) -> String {
    let t = &theme.terminal;
    let background = t.background.with_alpha(255);
    let opaque = |color| composite_over_background(color, background);
    let ansi = |a: AnsiColors| {
        [
            a.black, a.red, a.green, a.yellow, a.blue, a.magenta, a.cyan, a.white,
        ]
    };

    let mut out = String::new();
    for (key, color) in [
        ("background", background),
        ("foreground", opaque(t.foreground)),
        ("cursor-color", opaque(t.cursor)),
        ("cursor-text", opaque(t.cursor_text)),
        ("selection-background", opaque(t.selection)),
        ("selection-foreground", opaque(t.foreground)),
    ] {
        out.push_str(&format!("{key} = {color}\n"));
    }
    // Slots 0 to 7 are the normal colors and 8 to 15 the bright ones.
    let slots = ansi(t.normal).into_iter().chain(ansi(t.bright));
    for (index, color) in slots.enumerate() {
        out.push_str(&format!("palette = {index}={}\n", opaque(color)));
    }
    out
}

/// Usage text for `--help` and argument errors.
pub const USAGE: &str = concat!(
    "\
Usage: midgard-theme export ghostty [--theme <id>] [--mode <light|dark|auto>]

Prints a Ghostty theme file to stdout.
",
    flags_help!()
);

/// `midgard-theme export ghostty`: parse the `args` after it and return the
/// text to print on stdout plus stderr notices.
pub fn run<I, S>(args: I, env: &Env) -> Result<Exported, CliError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    super::run(args, env, USAGE, render)
}
