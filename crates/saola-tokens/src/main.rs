//! The `saola-tokens` command.
//!
//! `saola-tokens export alacritty [--theme <id>] [--mode <light|dark|auto>]`
//! prints an Alacritty `colors.*` config for a Saola theme to stdout.
//!
//! See [`alacritty::USAGE`]. No `clap`: two command words and two flags do not
//! earn a new dependency (see the Boundaries section of `CLAUDE.md`).

use std::process::ExitCode;

use saola_tokens::export::alacritty;
use saola_tokens::paths::Env;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let rest = match words.as_slice() {
        ["export", "alacritty", rest @ ..] => rest,
        // `export alacritty` is the only command, so its usage is the whole usage.
        ["-h" | "--help", ..] | ["export", "-h" | "--help", ..] => {
            print!("{}", alacritty::USAGE);
            return ExitCode::SUCCESS;
        }
        [] | ["export"] => {
            eprint!("{}", alacritty::USAGE);
            return ExitCode::FAILURE;
        }
        ["export", other, ..] | [other, ..] => {
            return fail(&format!("unexpected argument {other:?}"));
        }
    };
    match alacritty::run(rest, &Env::from_process()) {
        Ok(out) => {
            for notice in &out.notices {
                eprintln!("saola-tokens: {notice}");
            }
            print!("{}", out.text);
            ExitCode::SUCCESS
        }
        Err(err) => fail(&err.to_string()),
    }
}

fn fail(message: &str) -> ExitCode {
    eprintln!("saola-tokens: {message}");
    eprintln!("{}", alacritty::USAGE);
    ExitCode::FAILURE
}
