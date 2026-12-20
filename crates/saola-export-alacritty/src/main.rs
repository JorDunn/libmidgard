//! Prints an Alacritty `colors.*` config for a Saola theme to stdout.
//!
//! Usage: `saola-export-alacritty [--theme <id>] [--mode <light|dark|auto>]`
//!
//! See [`saola_export_alacritty::USAGE`]. No `clap`: two flags do not earn a
//! new dependency (see the Boundaries section of `CLAUDE.md`).

use std::process::ExitCode;

use saola_tokens::paths::Env;

fn main() -> ExitCode {
    match saola_export_alacritty::run(std::env::args().skip(1), &Env::from_process()) {
        Ok(out) => {
            for notice in &out.notices {
                eprintln!("saola-export-alacritty: {notice}");
            }
            print!("{}", out.text);
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("saola-export-alacritty: {err}");
            eprintln!("{}", saola_export_alacritty::USAGE);
            ExitCode::FAILURE
        }
    }
}
