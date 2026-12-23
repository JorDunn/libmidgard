//! Each built-in theme in each mode exports to its checked-in Ghostty
//! fixture, byte for byte. The fixtures were derived from the `[terminals.*]`
//! tables of `themes/index.toml` and `themes/classic.toml` by an independent
//! script (selection composited over the background), not snapshotted from
//! `render`.
//!
//! Every test points `Env` at a temp config directory, so none of them reads
//! the real user config.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use midgard_theme::export::ghostty::{render, run, USAGE};
use midgard_theme::export::{alacritty, composite_over_background};
use midgard_theme::paths::Env;
use midgard_theme::{Color, Mode, Theme};

/// A unique temp config directory, removed on drop.
struct TempConfig(PathBuf);

impl TempConfig {
    fn new(name: &str) -> TempConfig {
        let dir =
            std::env::temp_dir().join(format!("midgard-ghostty-{name}-{}", std::process::id()));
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
        .join("tests/fixtures/ghostty")
        .join(name);
    std::fs::read_to_string(path).expect("fixture exists")
}

fn built_ins() -> [(&'static str, Theme); 4] {
    [
        ("index-light", Theme::index(Mode::Light)),
        ("index-dark", Theme::index(Mode::Dark)),
        ("classic-light", Theme::classic(Mode::Light)),
        ("classic-dark", Theme::classic(Mode::Dark)),
    ]
}

/// A color as Ghostty takes it: `#RRGGBB`, nothing longer or shorter.
fn strict_color(value: &str) -> Color {
    assert_eq!(value.len(), 7, "{value:?}");
    Color::parse_hex(value).expect("a hex color")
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

/// Reads the output back as Ghostty would, but stricter: every line is a
/// known `key = value`, no key but `palette` comes twice, and every color is
/// the theme's own.
#[test]
fn the_output_parses_back_to_the_themes_terminal_palette() {
    for (name, theme) in built_ins() {
        let t = &theme.terminal;
        let mut colors = BTreeMap::new();
        let mut palette = BTreeMap::new();
        for line in render(&theme).lines() {
            let (key, value) = line.split_once(" = ").expect("key = value");
            if key == "palette" {
                let (index, color) = value.split_once('=').expect("N=#RRGGBB");
                let index: usize = index.parse().expect("a palette index");
                assert!(
                    palette.insert(index, strict_color(color)).is_none(),
                    "{name}: palette {index} twice"
                );
            } else {
                assert!(
                    colors
                        .insert(key.to_string(), strict_color(value))
                        .is_none(),
                    "{name}: {key} twice"
                );
            }
        }

        let expected = BTreeMap::from(
            [
                ("background", t.background),
                ("foreground", t.foreground),
                ("cursor-color", t.cursor),
                ("cursor-text", t.cursor_text),
                (
                    "selection-background",
                    composite_over_background(t.selection, t.background),
                ),
                ("selection-foreground", t.foreground),
            ]
            .map(|(key, color)| (key.to_string(), color)),
        );
        assert_eq!(colors, expected, "{name}");

        let indices: BTreeSet<usize> = palette.keys().copied().collect();
        assert_eq!(indices, (0..16).collect(), "{name}");
        let ansi = [t.normal, t.bright].map(|a| {
            [
                a.black, a.red, a.green, a.yellow, a.blue, a.magenta, a.cyan, a.white,
            ]
        });
        assert_eq!(
            palette.into_values().collect::<Vec<_>>(),
            ansi.concat(),
            "{name}"
        );
    }
}

#[test]
fn the_selection_matches_the_alacritty_export() {
    for (name, theme) in built_ins() {
        let selection = render(&theme)
            .lines()
            .find_map(|line| line.strip_prefix("selection-background = "))
            .expect("a selection background")
            .to_string();
        let alacritty: toml::Table = alacritty::render(&theme).parse().unwrap();
        assert_eq!(
            alacritty["colors"]["selection"]["background"].as_str(),
            Some(selection.as_str()),
            "{name}"
        );
    }
}

/// A user theme may give any terminal color an alpha; Ghostty documents none.
#[test]
fn translucent_user_colors_come_out_opaque() {
    let mut theme = Theme::classic(Mode::Dark);
    let t = &mut theme.terminal;
    t.background = t.background.with_alpha(0x80);
    t.foreground = t.foreground.with_alpha(0x80);
    t.cursor = t.cursor.with_alpha(0x80);
    t.cursor_text = t.cursor_text.with_alpha(0x80);
    t.normal.red = t.normal.red.with_alpha(0x80);
    t.bright.white = t.bright.white.with_alpha(0x80);
    let out = render(&theme);
    for line in out.lines() {
        let color = &line[line.find('#').expect("a color")..];
        strict_color(color);
    }
    // The background loses its alpha; the rest is blended onto it.
    let t = &theme.terminal;
    let background = t.background.with_alpha(255);
    assert!(out.starts_with(&format!("background = {background}\n")));
    assert!(out.contains(&format!(
        "\nforeground = {}\n",
        composite_over_background(t.foreground, background)
    )));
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
fn help_is_the_ghostty_usage() {
    let cfg = TempConfig::new("help");
    let out = run(["--help"], &cfg.env()).unwrap();
    assert_eq!(out.text, USAGE);
    assert!(USAGE.starts_with("Usage: midgard-theme export ghostty "));
}
