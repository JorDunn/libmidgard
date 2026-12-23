//! Each built-in theme in each mode exports to its checked-in niri fixture,
//! byte for byte. The fixtures were written from `themes/index.toml` and
//! `themes/classic.toml` by hand, not snapshotted from `render`.
//!
//! niri is not needed: `niri validate` accepted the four fixtures with niri
//! 26.04. Every test points `Env` at a temp config directory, so none of them
//! reads the real user config.

use std::path::{Path, PathBuf};

use midgard_theme::export::niri::{render, run, USAGE};
use midgard_theme::paths::Env;
use midgard_theme::{Color, Mode, Shadow, Theme};

/// A unique temp config directory, removed on drop.
struct TempConfig(PathBuf);

impl TempConfig {
    fn new(name: &str) -> TempConfig {
        let dir = std::env::temp_dir().join(format!("midgard-niri-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempConfig(dir)
    }

    fn write(&self, rel: &str, text: &str) {
        std::fs::write(self.0.join(rel), text).unwrap();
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
        .join("tests/fixtures/niri")
        .join(format!("{name}.kdl"));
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

/// niri refuses a config with a number outside its range, and a theme file
/// does not limit these.
#[test]
fn numbers_stay_inside_the_ranges_niri_accepts() {
    let mut theme = Theme::classic(Mode::Dark);
    theme.geometry.stroke.window_border = -1.0;
    theme.geometry.radius.window = f32::NAN;
    theme.shell.elevation.window.shadow = Some(Shadow {
        color: Color::rgb(1, 2, 3),
        y: f32::INFINITY,
        blur: 5000.0,
    });
    let out = render(&theme);
    for line in [
        "width 0",
        "geometry-corner-radius 0",
        "softness 1024",
        "offset x=0 y=65535",
        "color \"#010203ff\"",
    ] {
        assert!(out.lines().any(|l| l.trim() == line), "{line}: {out}");
    }
}

#[test]
fn fractions_are_kept() {
    let mut theme = Theme::index(Mode::Light);
    theme.geometry.stroke.window_border = 2.5;
    assert!(render(&theme).contains("\n        width 2.5\n"));
}

/// The overview ignores the backdrop's alpha, so it is written opaque, and the
/// insert hint is half as opaque as the focus color.
#[test]
fn alpha_of_the_backdrop_and_the_insert_hint() {
    let mut theme = Theme::index(Mode::Dark);
    theme.shell.surface.base = Color::rgba(0x11, 0x22, 0x33, 0x40);
    theme.shell.interaction.focus = Color::rgba(0x44, 0x55, 0x66, 0x80);
    let out = render(&theme);
    assert!(out.contains("backdrop-color \"#112233ff\""), "{out}");
    assert!(out.contains("color \"#44556640\""), "{out}");
}

/// A theme id is a file name, so it must not be able to leave the comment.
#[test]
fn the_theme_id_cannot_leave_the_header_comment() {
    let mut theme = Theme::index(Mode::Light);
    theme.id = "a\nspawn-at-startup \"x\"".to_string();
    assert!(!render(&theme)
        .lines()
        .any(|l| l.starts_with("spawn-at-startup")));
}

#[test]
fn theme_toml_is_read_by_default_and_flags_override_it() {
    let cfg = TempConfig::new("selection");
    cfg.write(
        "theme.toml",
        "schema = 2\ntheme = \"classic\"\nmode = \"dark\"\n",
    );
    let out = run(Vec::<&str>::new(), &cfg.env()).unwrap();
    assert_eq!(out.text, fixture("classic-dark"));
    let out = run(["--mode=light"], &cfg.env()).unwrap();
    assert_eq!(out.text, fixture("classic-light"));
}

#[test]
fn notices_and_errors_are_reported() {
    let cfg = TempConfig::new("notices");
    cfg.write("theme.toml", "theme = \"nope\"\n");
    let out = run(Vec::<&str>::new(), &cfg.env()).unwrap();
    assert_eq!(out.text, fixture("index-light"));
    assert_eq!(out.notices.len(), 1);
    let err = run(["--theme", "nope"], &cfg.env()).unwrap_err();
    assert!(err.0.contains("nope"), "{err}");
}

#[test]
fn help_is_the_niri_usage() {
    let cfg = TempConfig::new("help");
    let out = run(["--help"], &cfg.env()).unwrap();
    assert_eq!(out.text, USAGE);
    assert!(USAGE.starts_with("Usage: midgard-theme export niri "));
}
