//! Renders oh-my-posh configs (TOML): the shell prompt and the Claude Code
//! status line.
//!
//! [`run`] is the whole of `midgard-theme export oh-my-posh`; the `--theme`
//! flag and `theme.toml` handling it shares with the other exporters are in
//! [`super`].
//!
//! # No colors of its own
//!
//! Both configs name the terminal's colors (`red`, `default`, ...) and never a
//! hex value, so the terminal theme decides how they look and light or dark
//! needs no second file. That is why there is no `--mode`. The text of a
//! filled block is `transparent`, which oh-my-posh draws in the terminal's
//! background color.
//!
//! # What a theme changes
//!
//! Only the shape of the prompt's blocks, and the theme's name in the header
//! comment. Blocks are rounded where the theme's controls are pills
//! (`radius.control` of at least half of `SIZES.panel_pill_clock`, the lowest
//! control) and square otherwise. The status line has no filled blocks.
//!
//! Glyphs are written as TOML escapes, so the file survives copying.

use super::{CliError, Exported};
use crate::paths::Env;
use crate::{Theme, SIZES};

/// Which config to print.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Layout {
    /// The shell prompt.
    #[default]
    Prompt,
    /// The Claude Code status line, for `oh-my-posh claude`.
    Claude,
}

const PROMPT: &str = include_str!("oh_my_posh/prompt.toml");
const CLAUDE: &str = include_str!("oh_my_posh/claude.toml");

/// Render the oh-my-posh config of `layout` for `theme`.
pub fn render(theme: &Theme, layout: Layout) -> String {
    let (template, flag) = match layout {
        Layout::Prompt => (PROMPT, ""),
        Layout::Claude => (CLAUDE, " --layout claude"),
    };
    // The half circles of the Powerline glyphs, or a flat edge. The space
    // after a block keeps it apart from the next one. oh-my-posh paints a
    // plain space there with the next block's fill, so the square edge names a
    // transparent background.
    let (leading, trailing) = if theme.geometry.radius.control >= SIZES.panel_pill_clock / 2.0 {
        ("\\uE0B6", "\\uE0B4 ")
    } else {
        ("", "<default,transparent> </>")
    };
    // A theme id is a file name: escaped, it cannot end the comment.
    let id = theme.id.escape_default();
    let body = template
        .replace("@LEADING@", leading)
        .replace("@TRAILING@", trailing);
    format!(
        "# The oh-my-posh config of the Midgard theme \"{id}\".
# Written by `midgard-theme export oh-my-posh{flag}`: the next export
# replaces this file. Keep your changes in your own file, with `extends`.
#
{body}"
    )
}

/// Usage text for `--help` and argument errors.
pub const USAGE: &str = "\
Usage: midgard-theme export oh-my-posh [--layout <prompt|claude>] [--theme <id>]

Prints an oh-my-posh config (TOML) to stdout: the shell prompt (prompt, the
default) or the Claude Code status line (claude).

With no --theme the theme comes from theme.toml in the Midgard config
directory. There is no --mode: the config names the terminal's own colors, so
it serves light and dark alike.
";

/// `midgard-theme export oh-my-posh`: parse the `args` after it and return the
/// text to print on stdout plus stderr notices.
pub fn run<I, S>(args: I, env: &Env) -> Result<Exported, CliError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    // `--layout` is this format's own flag and `--mode` is not one of its
    // flags; the rest goes to the shared parser.
    let mut layout = Layout::default();
    let mut rest = Vec::new();
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        let arg = arg.as_ref();
        let (flag, inline) = match arg.split_once('=') {
            Some((flag, value)) => (flag, Some(value.to_string())),
            None => (arg, None),
        };
        match flag {
            "--layout" => {
                let value = inline
                    .or_else(|| iter.next().map(|v| v.as_ref().to_string()))
                    .ok_or_else(|| CliError("--layout needs a value".to_string()))?;
                layout = match value.as_str() {
                    "prompt" => Layout::Prompt,
                    "claude" => Layout::Claude,
                    other => {
                        return Err(CliError(format!(
                            "--layout expects prompt or claude, not {other:?}"
                        )))
                    }
                };
            }
            "--mode" => return Err(CliError(format!("unexpected argument {flag:?}"))),
            "--theme" => {
                rest.push(arg.to_string());
                // A value of its own, even one that looks like a flag.
                if inline.is_none() {
                    rest.extend(iter.next().map(|v| v.as_ref().to_string()));
                }
            }
            _ => rest.push(arg.to_string()),
        }
    }
    let render: fn(&Theme) -> String = match layout {
        Layout::Prompt => |theme| render(theme, Layout::Prompt),
        Layout::Claude => |theme| render(theme, Layout::Claude),
    };
    super::run(rest, env, USAGE, render)
}
