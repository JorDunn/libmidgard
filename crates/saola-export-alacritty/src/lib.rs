//! Renders a resolved Saola theme's terminal palette as an Alacritty
//! `colors.*` TOML config.
//!
//! This crate depends on `saola-tokens` only (plus `serde`/`toml` for the
//! TOML I/O), so it cannot see `iced`. It is the first of what should become
//! a family of exporters that read the same pure-data tokens.
//!
//! The output depends on the theme and the mode: each theme file carries one
//! terminal palette per mode (spec section 11, T16). [`run`] is the whole CLI
//! behind `main`: it reads `theme.toml` by default and takes `--theme` and
//! `--mode` overrides.
//!
//! # The alpha problem
//!
//! Alacritty's colour fields are plain `#rrggbb` strings with no alpha. A
//! theme's terminal selection is translucent, so [`render`] pre-composites it
//! with [`saola_tokens::Color::over`] onto `terminal.background`. Classic
//! dark's `#C671394D` over `#0C0A00` becomes `#442911`.
//!
//! # Selection text
//!
//! The terminal palette has no "text on selection" role. The selection is a
//! translucent wash behind ordinary text, so selection text is the terminal
//! foreground. (v1 used ivory, which would be unreadable on a light wash.)

use std::fmt;

use saola_tokens::paths::Env;
use saola_tokens::resolved::Theme;
use saola_tokens::{
    load_with, AnsiColors, Catalog, Color, Mode, Preference, Selection, SystemAppearance,
};
use serde::{Deserialize, Serialize};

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
/// module docs and [`selection_background`].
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

/// Pre-composite a translucent token colour onto `background` for a no-alpha
/// export target. Public so other no-alpha exporters can reuse the rule.
pub fn composite_over_background(color: Color, background: Color) -> Color {
    color.over(background)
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
pub const USAGE: &str = "\
Usage: saola-export-alacritty [--theme <id>] [--mode <light|dark|auto>]

Prints an Alacritty colours config to stdout.

With no flags the theme and mode come from theme.toml in the Saola config
directory. --theme and --mode override that file for this run. With mode
\"auto\" (also the default) the theme's own default_mode is used: this tool
does not ask the desktop for its colour scheme.
";

/// What the command line asked for.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Args {
    /// `--theme <id>`: a built-in or user theme id.
    pub theme: Option<String>,
    /// `--mode <light|dark|auto>`.
    pub mode: Option<Preference<Mode>>,
    /// `--help` was given.
    pub help: bool,
}

/// A failure of [`parse_args`] or [`run`], printed by `main` as one line.
#[derive(Debug, PartialEq, Eq)]
pub struct CliError(pub String);

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CliError {}

/// Parse the arguments after the program name. Hand-rolled: two flags do not
/// earn a CLI-parser dependency. Both `--flag value` and `--flag=value` work.
pub fn parse_args<I, S>(args: I) -> Result<Args, CliError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut out = Args::default();
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        let arg = arg.as_ref();
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) if f.starts_with("--") => (f, Some(v.to_string())),
            _ => (arg, None),
        };
        match flag {
            "-h" | "--help" => out.help = true,
            "--theme" | "--mode" => {
                let value = match inline {
                    Some(v) => v,
                    None => iter
                        .next()
                        .map(|v| v.as_ref().to_string())
                        .ok_or_else(|| CliError(format!("{flag} needs a value")))?,
                };
                if flag == "--theme" {
                    out.theme = Some(value);
                } else {
                    out.mode = Some(match value.as_str() {
                        "auto" => Preference::Auto,
                        "light" => Preference::Fixed(Mode::Light),
                        "dark" => Preference::Fixed(Mode::Dark),
                        other => {
                            return Err(CliError(format!(
                                "--mode expects light, dark or auto, not {other:?}"
                            )))
                        }
                    });
                }
            }
            other => return Err(CliError(format!("unexpected argument {other:?}"))),
        }
    }
    Ok(out)
}

/// The result of [`export`]: the document and anything worth telling the
/// user on stderr.
#[derive(Debug)]
pub struct Exported {
    pub text: String,
    pub notices: Vec<String>,
}

/// Work out the theme and mode and render them.
///
/// Order: `theme.toml` (found through `env`) gives the selection; `--theme`
/// and `--mode` replace its fields. The effective mode follows spec 5.2 with
/// no system colour scheme (this crate cannot reach the portal), so `auto`
/// means the theme's `default_mode`.
///
/// A broken `theme.toml`, or a selected theme that fails to load, falls back
/// the way [`load_with`] does (Index) and adds a notice. An explicit
/// `--theme` that fails to load is an error instead: the user asked for that
/// theme by name.
pub fn export(args: &Args, env: &Env) -> Result<Exported, CliError> {
    let mut notices = Vec::new();
    let mut selection = match Selection::read(env) {
        Ok(selection) => selection,
        Err(err) => {
            notices.push(format!("ignoring theme.toml: {err}"));
            Selection::default()
        }
    };
    if let Some(theme) = &args.theme {
        selection.theme = theme.clone();
    }
    if let Some(mode) = args.mode {
        selection.mode = mode;
    }

    let catalog = Catalog::discover_in(env);
    let loaded = load_with(&catalog, &selection, &SystemAppearance::default());
    if let Some(err) = loaded.error {
        if args.theme.is_some() {
            return Err(CliError(format!(
                "cannot load theme {:?}: {err}",
                selection.theme
            )));
        }
        notices.push(format!(
            "theme {:?} failed to load, using Index: {err}",
            selection.theme
        ));
    }
    Ok(Exported {
        text: render(&loaded.theme),
        notices,
    })
}

/// The CLI behind `main`: parse `args` (without the program name) and return
/// the text to print on stdout plus stderr notices.
pub fn run<I, S>(args: I, env: &Env) -> Result<Exported, CliError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let args = parse_args(args)?;
    if args.help {
        return Ok(Exported {
            text: USAGE.to_string(),
            notices: Vec::new(),
        });
    }
    export(&args, env)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn composites_translucent_selection_over_ink() {
        // Classic dark: #C671394D over #0C0A00.
        let t = Theme::classic(Mode::Dark).terminal;
        assert_eq!(
            composite_over_background(t.selection, t.background),
            Color::rgb(0x44, 0x29, 0x11)
        );
    }

    #[test]
    fn parses_both_flag_forms() {
        let a = parse_args(["--theme", "classic", "--mode=dark"]).unwrap();
        assert_eq!(a.theme.as_deref(), Some("classic"));
        assert_eq!(a.mode, Some(Preference::Fixed(Mode::Dark)));
        assert_eq!(
            parse_args(["--mode", "auto"]).unwrap().mode,
            Some(Preference::Auto)
        );
    }

    #[test]
    fn rejects_bad_arguments() {
        assert!(parse_args(["--mode", "sepia"]).is_err());
        assert!(parse_args(["--theme"]).is_err());
        assert!(parse_args(["theme.toml"]).is_err());
    }
}
