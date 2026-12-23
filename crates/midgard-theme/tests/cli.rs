//! The `midgard-theme` command: which argument lists reach an exporter.
//!
//! The child process gets a cleared environment that points every lookup at a
//! temp directory, so no test reads the real user config.

use std::path::PathBuf;
use std::process::{Command, Output};

/// Run the command with `args` in an empty environment.
fn midgard_theme(name: &str, args: &[&str]) -> Output {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("midgard-theme-cli-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_midgard-theme"))
        .args(args)
        .env_clear()
        .env("MIDGARD_CONFIG_DIR", &dir)
        .env("XDG_CONFIG_DIRS", &dir)
        .env("XDG_DATA_DIRS", &dir)
        .env("HOME", &dir)
        .output()
        .expect("the command runs");
    let _ = std::fs::remove_dir_all(&dir);
    out
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).expect("UTF-8 output")
}

const USAGE_LINE: &str = "Usage: midgard-theme export alacritty [--theme <id>]";
const GHOSTTY_LINE: &str = "midgard-theme export ghostty [--theme <id>]";
const NIRI_LINE: &str = "midgard-theme export niri [--theme <id>]";
const OH_MY_POSH_LINE: &str = "midgard-theme export oh-my-posh [--layout <prompt|claude>]";

#[test]
fn export_alacritty_prints_the_config() {
    let out = midgard_theme(
        "export",
        &[
            "export",
            "alacritty",
            "--theme",
            "classic",
            "--mode",
            "dark",
        ],
    );
    assert!(out.status.success());
    assert_eq!(
        text(&out.stdout),
        include_str!("fixtures/alacritty/classic-dark.toml")
    );
    assert_eq!(text(&out.stderr), "");
}

#[test]
fn export_ghostty_prints_the_theme_file() {
    let out = midgard_theme(
        "export-ghostty",
        &["export", "ghostty", "--theme", "classic", "--mode", "dark"],
    );
    assert!(out.status.success());
    assert_eq!(
        text(&out.stdout),
        include_str!("fixtures/ghostty/classic-dark")
    );
    assert_eq!(text(&out.stderr), "");
}

#[test]
fn export_niri_prints_the_config() {
    let out = midgard_theme(
        "export-niri",
        &["export", "niri", "--theme", "classic", "--mode", "dark"],
    );
    assert!(out.status.success());
    assert_eq!(
        text(&out.stdout),
        include_str!("fixtures/niri/classic-dark.kdl")
    );
    assert_eq!(text(&out.stderr), "");
}

#[test]
fn export_oh_my_posh_prints_the_layout() {
    let out = midgard_theme("export-omp", &["export", "oh-my-posh"]);
    assert!(out.status.success());
    assert!(text(&out.stdout).contains("type = \"session\""));
    assert_eq!(text(&out.stderr), "");

    let out = midgard_theme(
        "export-omp-claude",
        &["export", "oh-my-posh", "--layout", "claude"],
    );
    assert!(out.status.success());
    assert!(text(&out.stdout).contains("type = \"claude\""));

    let out = midgard_theme("omp-mode", &["export", "oh-my-posh", "--mode", "dark"]);
    assert!(!out.status.success());
    assert_eq!(text(&out.stdout), "");
    let stderr = text(&out.stderr);
    assert!(
        stderr.starts_with("midgard-theme: unexpected argument \"--mode\"\nUsage: "),
        "{stderr}"
    );
}

#[test]
fn the_top_level_usage_lists_every_exporter() {
    for args in [&["--help"][..], &["-h"], &["export", "--help"]] {
        let out = midgard_theme("top", args);
        assert!(out.status.success(), "{args:?}");
        let stdout = text(&out.stdout);
        assert!(stdout.starts_with(USAGE_LINE), "{args:?}: {stdout}");
        assert!(stdout.contains(GHOSTTY_LINE), "{args:?}: {stdout}");
        assert!(stdout.contains(NIRI_LINE), "{args:?}: {stdout}");
        assert!(stdout.contains(OH_MY_POSH_LINE), "{args:?}: {stdout}");
    }
}

#[test]
fn each_exporter_names_its_own_command() {
    let names = ["alacritty", "ghostty", "niri"];
    for name in names {
        let others = names.into_iter().filter(|other| *other != name);
        let usage = format!("Usage: midgard-theme export {name} [--theme <id>]");
        let out = midgard_theme("own-help", &["export", name, "--help"]);
        assert!(out.status.success(), "{name}");
        assert!(text(&out.stdout).starts_with(&usage), "{name}");
        for other in others.clone() {
            let line = format!("export {other}");
            assert!(!text(&out.stdout).contains(&line), "{name}");
        }

        let out = midgard_theme("own-error", &["export", name, "--mode", "sepia"]);
        assert!(!out.status.success(), "{name}");
        assert_eq!(text(&out.stdout), "", "{name}");
        assert!(text(&out.stderr).contains(&usage), "{name}");
        for other in others {
            let line = format!("export {other}");
            assert!(!text(&out.stderr).contains(&line), "{name}");
        }
    }
}

#[test]
fn help_prints_the_usage_and_succeeds() {
    for args in [
        &["--help"][..],
        &["export", "-h"],
        &["export", "alacritty", "--help"],
    ] {
        let out = midgard_theme("help", args);
        assert!(out.status.success(), "{args:?}");
        assert!(text(&out.stdout).starts_with(USAGE_LINE), "{args:?}");
        assert_eq!(text(&out.stderr), "", "{args:?}");
    }
}

#[test]
fn a_missing_command_prints_the_usage_and_fails() {
    for args in [&[][..], &["export"]] {
        let out = midgard_theme("missing", args);
        assert!(!out.status.success(), "{args:?}");
        assert_eq!(text(&out.stdout), "", "{args:?}");
        assert!(text(&out.stderr).starts_with(USAGE_LINE), "{args:?}");
    }
}

#[test]
fn an_unknown_command_is_named_and_fails() {
    for args in [
        &["import"][..],
        &["export", "kitty"],
        &["--theme", "classic"],
    ] {
        let out = midgard_theme("unknown", args);
        assert!(!out.status.success(), "{args:?}");
        assert_eq!(text(&out.stdout), "", "{args:?}");
        let stderr = text(&out.stderr);
        assert!(
            stderr.starts_with("midgard-theme: unexpected argument "),
            "{args:?}: {stderr}"
        );
        assert!(stderr.contains(USAGE_LINE), "{args:?}: {stderr}");
    }
}

#[test]
fn an_exporter_error_is_prefixed_with_the_command_name() {
    let out = midgard_theme("error", &["export", "alacritty", "--theme", "nope"]);
    assert!(!out.status.success());
    assert!(text(&out.stderr).starts_with("midgard-theme: cannot load theme \"nope\": "));
}
