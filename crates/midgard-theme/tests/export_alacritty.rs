//! Each built-in theme in each mode exports to its checked-in fixture, byte
//! for byte. The fixtures were derived from the `[terminals.*]` tables of
//! `themes/index.toml` and `themes/classic.toml` by an independent script
//! (selection composited over the background), not snapshotted from `render`.
//!
//! Every test points `Env` at a temp config directory, so none of them reads
//! the real user config.

use std::path::{Path, PathBuf};

use midgard_theme::export::alacritty::{render, run};
use midgard_theme::export::{export, parse_args};
use midgard_theme::paths::Env;

/// A unique temp config directory, removed on drop.
struct TempConfig(PathBuf);

impl TempConfig {
    fn new(name: &str) -> TempConfig {
        let dir =
            std::env::temp_dir().join(format!("midgard-export-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempConfig(dir)
    }

    fn write(&self, rel: &str, text: &str) {
        let path = self.0.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// An environment where only this directory exists.
    fn env(&self) -> Env {
        Env {
            midgard_config_dir: Some(self.0.clone().into()),
            ..Env::default()
        }
    }
}

impl Drop for TempConfig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/alacritty")
        .join(format!("{name}.toml"));
    std::fs::read_to_string(path).expect("fixture exists")
}

#[test]
fn every_theme_in_every_mode_matches_its_fixture() {
    let cfg = TempConfig::new("matrix");
    for theme in ["index", "classic"] {
        for mode in ["light", "dark"] {
            let out = run(["--theme", theme, "--mode", mode], &cfg.env()).unwrap();
            assert_eq!(
                out.text,
                fixture(&format!("{theme}-{mode}")),
                "{theme} {mode}"
            );
            assert!(out.notices.is_empty(), "{:?}", out.notices);
        }
    }
}

#[test]
fn no_flags_and_no_theme_toml_exports_index_in_its_default_mode() {
    let cfg = TempConfig::new("empty");
    let out = run(Vec::<&str>::new(), &cfg.env()).unwrap();
    assert_eq!(out.text, fixture("index-light"));
}

#[test]
fn theme_toml_is_read_by_default() {
    let cfg = TempConfig::new("selection");
    cfg.write(
        "theme.toml",
        "schema = 2\ntheme = \"classic\"\nmode = \"dark\"\n",
    );
    let out = run(Vec::<&str>::new(), &cfg.env()).unwrap();
    assert_eq!(out.text, fixture("classic-dark"));
}

#[test]
fn flags_override_theme_toml() {
    let cfg = TempConfig::new("override");
    cfg.write("theme.toml", "theme = \"classic\"\nmode = \"dark\"\n");
    let out = run(["--theme", "index"], &cfg.env()).unwrap();
    assert_eq!(out.text, fixture("index-dark"));
    let out = run(["--mode", "light"], &cfg.env()).unwrap();
    assert_eq!(out.text, fixture("classic-light"));
}

#[test]
fn auto_mode_uses_the_themes_default_mode() {
    let cfg = TempConfig::new("auto");
    // Both built-ins declare default_mode = "light".
    let out = run(["--theme", "classic", "--mode", "auto"], &cfg.env()).unwrap();
    assert_eq!(out.text, fixture("classic-light"));
}

#[test]
fn a_user_theme_is_found_in_the_config_dir() {
    let cfg = TempConfig::new("user");
    // A user theme that extends Classic and changes nothing the exporter
    // reads exports like Classic.
    cfg.write(
        "themes/mine.toml",
        "schema = 2\nid = \"mine\"\nname = \"Mine\"\nextends = \"classic\"\n",
    );
    let out = run(["--theme", "mine", "--mode", "dark"], &cfg.env()).unwrap();
    assert_eq!(out.text, fixture("classic-dark"));
}

#[test]
fn an_unknown_explicit_theme_is_an_error() {
    let cfg = TempConfig::new("unknown");
    let err = run(["--theme", "nope"], &cfg.env()).unwrap_err();
    assert!(err.0.contains("nope"), "{err}");
}

#[test]
fn an_unknown_theme_in_theme_toml_falls_back_to_index_with_a_notice() {
    let cfg = TempConfig::new("fallback");
    cfg.write("theme.toml", "theme = \"nope\"\n");
    let out = export(&parse_args(Vec::<&str>::new()).unwrap(), &cfg.env(), render).unwrap();
    assert_eq!(out.text, fixture("index-light"));
    assert_eq!(out.notices.len(), 1);
}

#[test]
fn a_broken_theme_toml_is_ignored_with_a_notice() {
    let cfg = TempConfig::new("broken");
    cfg.write("theme.toml", "mode = \"sepia\"\n");
    let out = run(Vec::<&str>::new(), &cfg.env()).unwrap();
    assert_eq!(out.text, fixture("index-light"));
    assert_eq!(out.notices.len(), 1);
}
