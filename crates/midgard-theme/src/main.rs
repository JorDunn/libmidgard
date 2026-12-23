//! The `midgard-theme` command.
//!
//! `midgard-theme export <format> [--theme <id>] [--mode <light|dark|auto>]`
//! prints a Midgard theme to stdout in another program's format: the terminal
//! colors as an Alacritty config (`alacritty`) or a Ghostty theme file
//! (`ghostty`), or the niri look as a KDL config file (`niri`).
//!
//! See [`alacritty::USAGE`], [`ghostty::USAGE`] and [`niri::USAGE`]. No `clap`: two command
//! words and two flags do not earn a new dependency (see the Boundaries
//! section of `CLAUDE.md`).

use std::process::ExitCode;

use midgard_theme::export::{alacritty, ghostty, niri};
use midgard_theme::paths::Env;

/// Usage text when no format has been chosen: every command there is.
const USAGE: &str = "\
Usage: midgard-theme export alacritty [--theme <id>] [--mode <light|dark|auto>]
       midgard-theme export ghostty [--theme <id>] [--mode <light|dark|auto>]
       midgard-theme export niri [--theme <id>] [--mode <light|dark|auto>]

Prints to stdout a theme's terminal colors, for Alacritty or Ghostty, or its
window look, for niri.
Add --help after the format for what the flags do.
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let (result, usage) = match words.as_slice() {
        ["export", "alacritty", rest @ ..] => {
            (alacritty::run(rest, &Env::from_process()), alacritty::USAGE)
        }
        ["export", "ghostty", rest @ ..] => {
            (ghostty::run(rest, &Env::from_process()), ghostty::USAGE)
        }
        ["export", "niri", rest @ ..] => (niri::run(rest, &Env::from_process()), niri::USAGE),
        ["-h" | "--help", ..] | ["export", "-h" | "--help", ..] => {
            print!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        [] | ["export"] => {
            eprint!("{USAGE}");
            return ExitCode::FAILURE;
        }
        ["export", other, ..] | [other, ..] => {
            return fail(&format!("unexpected argument {other:?}"), USAGE);
        }
    };
    match result {
        Ok(out) => {
            for notice in &out.notices {
                eprintln!("midgard-theme: {notice}");
            }
            print!("{}", out.text);
            ExitCode::SUCCESS
        }
        Err(err) => fail(&err.to_string(), usage),
    }
}

fn fail(message: &str, usage: &str) -> ExitCode {
    eprintln!("midgard-theme: {message}");
    eprintln!("{usage}");
    ExitCode::FAILURE
}
