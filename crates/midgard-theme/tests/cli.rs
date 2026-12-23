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
