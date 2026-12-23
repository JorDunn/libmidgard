//! Renders the niri look of a resolved Midgard theme as a KDL config file,
//! made to be included from the user's own `config.kdl`.
//!
//! [`run`] is the whole of `midgard-theme export niri`; the flags and
//! `theme.toml` handling it shares with the other exporters are in [`super`].
//!
//! # Only the look
//!
//! The file sets the border, focus ring, shadow, tab indicator and insert
//! hint colors, the overview and the window corners. Gaps, struts, keys,
//! outputs, the title bar preference and the wallpaper belong to the user.
//!
//! niri draws the desktop's own decorations, so every color and shadow comes
//! from the theme's shell ground.
//!
//! # Includes
//!
//! niri merges an included section key by key. `on` and `off` are always
//! written: an included `border {}` without `on` leaves the border off, and a
//! theme with no window shadow has to turn an earlier one off. The tab
//! indicator and the insert hint are only colored, so whether they show stays
//! the user's choice.

use super::{CliError, Exported};
use crate::paths::Env;
use crate::{Color, Mode, Shadow, Theme};

/// niri reads alpha from the last two of eight hex digits, so they are
/// written for opaque colors too.
fn hex(c: Color) -> String {
    format!("#{:02x}{:02x}{:02x}{:02x}", c.r, c.g, c.b, c.a)
}

/// `value` held inside the range niri accepts, since niri refuses the whole
/// config otherwise and a theme file sets no limits. NaN becomes `min`.
fn within(value: f32, min: f32, max: f32) -> f32 {
    value.max(min).min(max)
}

/// The body of a `shadow` or `workspace-shadow` section.
fn shadow_lines(shadow: Option<Shadow>) -> String {
    let Some(shadow) = shadow else {
        return "        off\n".to_string();
    };
    // A theme's blur is a CSS blur radius, which is what niri's softness is.
    format!(
        "        on
        softness {softness}
        spread 0
        offset x=0 y={y}
        color \"{color}\"
",
        softness = within(shadow.blur, 0.0, 1024.0),
        y = within(shadow.y, -65535.0, 65535.0),
        color = hex(shadow.color),
    )
}

/// Render `theme`'s niri look as a KDL config file.
pub fn render(theme: &Theme) -> String {
    let ground = &theme.shell;
    let focus = ground.interaction.focus;
    let colors = format!(
        "        active-color \"{}\"
        inactive-color \"{}\"
        urgent-color \"{}\"
",
        hex(focus),
        hex(ground.rule.hairline),
        hex(ground.status.danger),
    );
    // Half the focus color's alpha, so the window under the hint shows.
    let hint = hex(focus.with_alpha(focus.a.div_ceil(2)));
    let shadow = shadow_lines(ground.elevation.window.shadow);
    // niri's own unfocused shadow, written so that one from the user's config
    // does not outlive a theme change. The overview's shadow has no such key.
    let inactive_shadow = ground
        .elevation
        .window
        .shadow
        .map(|s| {
            // Three quarters of the alpha, as niri derives it, rounded.
            let alpha = (u16::from(s.color.a) * 3 + 2) / 4;
            let color = hex(s.color.with_alpha(alpha as u8));
            format!("        inactive-color \"{color}\"\n")
        })
        .unwrap_or_default();
    let mode = match theme.mode {
        Mode::Light => "light",
        Mode::Dark => "dark",
    };

    format!(
        "// The niri look of the Midgard theme \"{id}\" in {mode} mode.
// Written by `midgard-theme export niri`: the next export replaces this file.
// niri does not follow light or dark, so export again after you change either.

layout {{
    border {{
        on
        width {width}
{colors}    }}

    focus-ring {{
        off
    }}

    shadow {{
{shadow}{inactive_shadow}    }}

    tab-indicator {{
{colors}    }}

    insert-hint {{
        color \"{hint}\"
    }}
}}

overview {{
    backdrop-color \"{backdrop}\"

    workspace-shadow {{
{shadow}    }}
}}

window-rule {{
    geometry-corner-radius {radius}
    clip-to-geometry true
}}
",
        // A theme id is a file name: escaped, it cannot end the comment.
        id = theme.id.escape_debug(),
        width = within(theme.geometry.stroke.window_border, 0.0, 65535.0),
        // niri ignores the backdrop's alpha.
        backdrop = hex(ground.surface.base.with_alpha(255)),
        // Lower than a width's: niri reads a whole radius as a 16-bit integer.
        radius = within(theme.geometry.radius.window, 0.0, 32767.0),
    )
}

/// Usage text for `--help` and argument errors.
pub const USAGE: &str = concat!(
    "\
Usage: midgard-theme export niri [--theme <id>] [--mode <light|dark|auto>]

Prints a niri config file (KDL) to stdout, to include from your config.kdl.
",
    flags_help!()
);

/// `midgard-theme export niri`: parse the `args` after it and return the text
/// to print on stdout plus stderr notices.
pub fn run<I, S>(args: I, env: &Env) -> Result<Exported, CliError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    super::run(args, env, USAGE, render)
}
