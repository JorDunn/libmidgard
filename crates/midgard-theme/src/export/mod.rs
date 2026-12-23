//! Exporters: a resolved theme written out in another program's format.
//!
//! Each format is a module of its own, [`alacritty`], [`ghostty`], [`niri`] and
//! [`oh_my_posh`], with its `render`, `USAGE` and `run`. The `midgard-theme
//! export <format>` command runs them. What the formats share is here: the `--theme`
//! and `--mode` flags, reading `theme.toml`, the notices and errors, and
//! blending a translucent color for a format with no alpha.

use std::fmt;

use crate::paths::Env;
use crate::{load_with, Catalog, Color, Mode, Preference, Selection, SystemAppearance, Theme};

/// The part of each exporter's usage text that describes the flags. A macro
/// because `concat!` takes literals, not constants.
macro_rules! flags_help {
    () => {
        "
With no flags the theme and mode come from theme.toml in the Midgard config
directory. --theme and --mode override that file for this run. With mode
\"auto\" (also the default) the theme's own default_mode is used: this tool
does not ask the desktop for its colour scheme.
"
    };
}

pub mod alacritty;
pub mod ghostty;
pub mod niri;
pub mod oh_my_posh;

/// Pre-composite a translucent token colour onto `background`, for a format
/// with no alpha. Every terminal exporter uses this one rule.
pub fn composite_over_background(color: Color, background: Color) -> Color {
    color.over(background)
}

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

/// A failure of [`parse_args`] or [`run`], printed by the command as one line.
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
///
/// `render` is the format: [`alacritty::render`], [`ghostty::render`],
/// [`niri::render`] or one layout of [`oh_my_posh::render`].
pub fn export(args: &Args, env: &Env, render: fn(&Theme) -> String) -> Result<Exported, CliError> {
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

/// The whole of one `export <format>` command: parse the `args` after it and
/// return the text to print on stdout plus stderr notices. `--help` returns
/// `usage`.
pub fn run<I, S>(
    args: I,
    env: &Env,
    usage: &str,
    render: fn(&Theme) -> String,
) -> Result<Exported, CliError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let args = parse_args(args)?;
    if args.help {
        return Ok(Exported {
            text: usage.to_string(),
            notices: Vec::new(),
        });
    }
    export(&args, env, render)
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
