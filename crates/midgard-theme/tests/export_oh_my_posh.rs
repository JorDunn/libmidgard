//! The oh-my-posh configs: valid TOML, only the terminal's color names, and a
//! shape that follows the theme's control radius.
//!
//! oh-my-posh is not needed: oh-my-posh 33.4.2 printed both layouts in the
//! four combinations of theme and mode. Every test points `Env` at a temp
//! config directory, so none of them reads the real user config.

use std::collections::BTreeSet;
use std::path::PathBuf;

use midgard_theme::export::oh_my_posh::{render, run, Layout, USAGE};
use midgard_theme::paths::Env;
use midgard_theme::{AnsiColors, Color, Mode, Theme};
use toml::{Table, Value};

/// A unique temp config directory, removed on drop.
struct TempConfig(PathBuf);

impl TempConfig {
    fn new(name: &str) -> TempConfig {
        let dir = std::env::temp_dir().join(format!("midgard-omp-{name}-{}", std::process::id()));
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

const LAYOUTS: [Layout; 2] = [Layout::Prompt, Layout::Claude];

fn themes() -> [Theme; 4] {
    [
        Theme::index(Mode::Light),
        Theme::index(Mode::Dark),
        Theme::classic(Mode::Light),
        Theme::classic(Mode::Dark),
    ]
}

fn parse(text: &str) -> Table {
    text.parse().unwrap_or_else(|e| panic!("{e}\n{text}"))
}

fn segments(config: &Table) -> Vec<&Table> {
    config["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|block| block["segments"].as_array().unwrap())
        .map(|segment| segment.as_table().unwrap())
        .collect()
}

fn segment<'a>(config: &'a Table, kind: &str) -> &'a Table {
    segments(config)
        .into_iter()
        .find(|s| s["type"].as_str() == Some(kind))
        .unwrap_or_else(|| panic!("no {kind} segment"))
}

/// Every string anywhere in `value`.
fn strings<'a>(value: &'a Value, out: &mut Vec<&'a str>) {
    match value {
        Value::String(s) => out.push(s),
        Value::Array(items) => items.iter().for_each(|v| strings(v, out)),
        Value::Table(table) => table.values().for_each(|v| strings(v, out)),
        _ => {}
    }
}

/// The text between each `open` and the next `close`.
fn between<'a>(text: &'a str, open: &str, close: char) -> Vec<&'a str> {
    text.split(open)
        .skip(1)
        .filter_map(|rest| rest.split_once(close).map(|(inside, _)| inside))
        .collect()
}

/// Every color the config asks for: the color keys, the color templates and
/// the `<name>` tags inside templates.
fn colors_used(config: &Table) -> BTreeSet<String> {
    let mut used = BTreeSet::new();
    for segment in segments(config) {
        for key in ["foreground", "background"] {
            if let Some(color) = segment.get(key).and_then(Value::as_str) {
                used.insert(color.to_string());
            }
        }
        for key in ["foreground_templates", "background_templates"] {
            for template in segment
                .get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                for name in between(template.as_str().unwrap(), "}}", '{') {
                    used.insert(name.to_string());
                }
            }
        }
        let template = segment["template"].as_str().unwrap();
        for tag in between(template, "<", '>') {
            // `</>` closes a tag; a level's color is a template variable.
            if !tag.starts_with('/') && !tag.starts_with('{') {
                used.insert(tag.to_string());
            }
        }
        for variable in ["$c", "$r"] {
            for assign in [format!("{variable} := \""), format!("{variable} = \"")] {
                for name in between(template, &assign, '"') {
                    used.insert(name.to_string());
                }
            }
        }
    }
    used
}

/// The terminal's color for one of oh-my-posh's names.
fn terminal_color(theme: &Theme, name: &str) -> Color {
    let t = &theme.terminal;
    let AnsiColors {
        red,
        green,
        yellow,
        blue,
        magenta,
        cyan,
        white,
        ..
    } = t.normal;
    match name {
        "default" => t.foreground,
        "red" => red,
        "green" => green,
        "yellow" => yellow,
        "blue" => blue,
        "magenta" => magenta,
        "cyan" => cyan,
        "white" => white,
        other => panic!("{other:?} is not a color this export may use"),
    }
}

fn contrast(a: Color, b: Color) -> f64 {
    let (a, b) = (a.relative_luminance(), b.relative_luminance());
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[test]
fn both_layouts_are_toml_with_no_hex_color() {
    for theme in themes() {
        for layout in LAYOUTS {
            let text = render(&theme, layout);
            let config = parse(&text);
            let mut all = Vec::new();
            config.values().for_each(|v| strings(v, &mut all));
            for s in all {
                let hex = s
                    .split('#')
                    .skip(1)
                    .any(|rest| rest.chars().take_while(char::is_ascii_hexdigit).count() >= 3);
                assert!(!hex, "{layout:?}: {s}");
            }
            assert!(config.get("palette").is_none(), "{layout:?}");
        }
    }
}

/// Glyphs are written as escapes, so the file survives copying.
#[test]
fn the_output_is_plain_ascii() {
    for layout in LAYOUTS {
        assert!(render(&Theme::classic(Mode::Dark), layout).is_ascii());
    }
}

/// Text on a filled block is drawn in the terminal's background color, so
/// every color used, as a fill or as text, has to reach 4.5:1 against it.
/// darkGray does not, so it may only draw a divider.
#[test]
fn every_color_is_a_terminal_name_and_readable() {
    for theme in themes() {
        for layout in LAYOUTS {
            let text = render(&theme, layout);
            for divider in between(&text, "<darkGray>", '<') {
                assert!(divider == "|" || divider == "-", "{layout:?}: {divider:?}");
            }
            let mut used = colors_used(&parse(&text));
            used.remove("transparent");
            used.remove("darkGray");
            assert!(used.len() >= 5, "{layout:?}: {used:?}");
            for name in used {
                let ratio = contrast(terminal_color(&theme, &name), theme.terminal.background);
                assert!(
                    ratio >= 4.5,
                    "{} {:?} {layout:?} {name}: {ratio:.3}",
                    theme.id,
                    theme.mode
                );
            }
        }
    }
}

#[test]
fn filled_blocks_take_the_background_as_their_text_color() {
    let config = parse(&render(&Theme::index(Mode::Light), Layout::Prompt));
    for segment in segments(&config) {
        if segment.contains_key("background") {
            assert_eq!(segment["foreground"].as_str(), Some("transparent"));
        }
    }
}

fn diamonds(config: &Table) -> Vec<(&str, &str)> {
    segments(config)
        .into_iter()
        .filter(|s| s["style"].as_str() == Some("diamond"))
        .map(|s| {
            (
                s["leading_diamond"].as_str().unwrap(),
                s["trailing_diamond"].as_str().unwrap(),
            )
        })
        .collect()
}

/// A plain space would take the next block's fill, so the square gap names a
/// transparent background.
const SQUARE_GAP: &str = "<default,transparent> </>";

#[test]
fn pill_controls_give_rounded_blocks_and_others_square_ones() {
    for (theme, shape) in [
        (Theme::classic(Mode::Light), ("\u{e0b6}", "\u{e0b4} ")),
        (Theme::index(Mode::Light), ("", SQUARE_GAP)),
    ] {
        let config = parse(&render(&theme, Layout::Prompt));
        assert_eq!(diamonds(&config), [shape; 3], "{}", theme.id);
    }
}

/// A pill is a radius of at least half the lowest control, 32 px.
#[test]
fn a_radius_of_half_a_control_is_a_pill() {
    let mut theme = Theme::index(Mode::Light);
    theme.geometry.radius.control = 16.0;
    assert!(render(&theme, Layout::Prompt).contains("\\uE0B6"));
    theme.geometry.radius.control = 15.5;
    assert!(!render(&theme, Layout::Prompt).contains("\\uE0B6"));
}

/// Only the header's theme id and the block shape may differ.
#[test]
fn nothing_else_differs_between_themes_and_modes() {
    let plain = |theme: &Theme, layout| {
        render(theme, layout)
            .replace(&format!("\"{}\"", theme.id), "")
            .replace(SQUARE_GAP, " ")
            .replace("\\uE0B6", "")
            .replace("\\uE0B4", "")
    };
    for layout in LAYOUTS {
        let first = plain(&Theme::index(Mode::Light), layout);
        for theme in themes() {
            assert_eq!(plain(&theme, layout), first, "{} {layout:?}", theme.id);
        }
    }
}

#[test]
fn the_prompt_shows_what_the_shell_needs() {
    let config = parse(&render(&Theme::index(Mode::Dark), Layout::Prompt));
    for kind in [
        "session",
        "path",
        "git",
        "status",
        "node",
        "python",
        "rust",
        "go",
        "executiontime",
        "time",
    ] {
        segment(&config, kind);
    }
    let session = segment(&config, "session")["template"].as_str().unwrap();
    for field in [".UserName", ".SSHSession", ".HostName", ".Root"] {
        assert!(session.contains(field), "{field}");
    }
    assert_eq!(
        segment(&config, "git")["options"]["fetch_status"].as_bool(),
        Some(true)
    );
}

/// The status line's levels, and its silence when there are no rate limits.
#[test]
fn the_status_line_keeps_its_thresholds() {
    let text = render(&Theme::index(Mode::Dark), Layout::Claude);
    let config = parse(&text);
    let by_alias = |alias: &str| {
        segments(&config)
            .into_iter()
            .find(|s| s.get("alias").and_then(Value::as_str) == Some(alias))
            .unwrap_or_else(|| panic!("no {alias} segment"))["template"]
            .as_str()
            .unwrap()
    };
    assert!(by_alias("model").contains(".Model.DisplayName"));
    for (alias, parts) in [
        ("context", &["gt (int .TokenUsagePercent) 50", ") 30"][..]),
        (
            "five-hour",
            &[
                "if .RateLimits.FiveHour.UsedPercentage",
                "gt (int .FiveHourUsage) 85",
                ") 60",
                "ge $m 180",
                "ge $m 60",
            ],
        ),
        (
            "seven-day",
            &[
                "if .RateLimits.SevenDay.UsedPercentage",
                "gt (int .SevenDayUsage) 85",
                ") 60",
                "ge $h 48",
                "ge $h 24",
            ],
        ),
    ] {
        for part in parts {
            assert!(by_alias(alias).contains(part), "{alias}: {part}");
        }
    }
    let git = segment(&config, "git")["template"].as_str().unwrap();
    for field in [".RepoName", ".HEAD", ".Commit.Sha", ".Working", ".Staging"] {
        assert!(git.contains(field), "{field}");
    }
    assert_eq!(config["blocks"][1]["alignment"].as_str(), Some("right"));
}

/// A tool that is not installed has no version, and then its name says nothing.
#[test]
fn a_tool_with_no_version_shows_nothing() {
    let config = parse(&render(&Theme::index(Mode::Dark), Layout::Prompt));
    for kind in ["node", "python", "rust", "go"] {
        let template = segment(&config, kind)["template"].as_str().unwrap();
        assert!(template.starts_with("{{ if .Full }}"), "{kind}: {template}");
        assert!(template.ends_with("{{ end }}"), "{kind}: {template}");
    }
}

/// A repository without a commit has no divider or glyph for one.
#[test]
fn the_commit_and_its_divider_need_a_commit() {
    let config = parse(&render(&Theme::index(Mode::Dark), Layout::Claude));
    let git = segment(&config, "git")["template"].as_str().unwrap();
    assert!(
        git.contains("{{ if .Commit.Sha }} <darkGray>|</> <magenta>\u{f0718}</>"),
        "{git}"
    );
}

/// Under a day the 7 day reset counts hours and minutes, so it cannot read
/// `0d 0h` with time left.
#[test]
fn the_seven_day_reset_shows_minutes_on_its_last_day() {
    let text = render(&Theme::index(Mode::Dark), Layout::Claude);
    assert!(text.contains("{{ if ge $h 24 }}{{ div $h 24 }}d {{ mod $h 24 }}h\\\n"));
    assert!(text.contains("{{ else }}{{ $h }}h {{ mod $m 60 }}m{{ end }}"));
}

/// A theme id is a file name, so it must not be able to leave the comment.
#[test]
fn the_theme_id_cannot_leave_the_header_comment() {
    let mut theme = Theme::index(Mode::Light);
    theme.id = "a\nfinal_space = false #\u{e9}".to_string();
    let text = render(&theme, Layout::Prompt);
    assert!(text.is_ascii());
    assert_eq!(parse(&text)["final_space"].as_bool(), Some(true));
}

#[test]
fn the_layout_flag_picks_the_layout_and_the_prompt_is_the_default() {
    let cfg = TempConfig::new("layout");
    let prompt = render(&Theme::index(Mode::Light), Layout::Prompt);
    let claude = render(&Theme::index(Mode::Light), Layout::Claude);
    assert_ne!(prompt, claude);
    let text = |args: &[&str]| run(args, &cfg.env()).unwrap().text;
    assert_eq!(text(&[]), prompt);
    assert_eq!(text(&["--layout", "prompt"]), prompt);
    assert_eq!(text(&["--layout=claude"]), claude);
}

#[test]
fn theme_toml_is_read_by_default_and_the_flag_overrides_it() {
    let cfg = TempConfig::new("selection");
    cfg.write("theme.toml", "schema = 2\ntheme = \"classic\"\n");
    let out = run(["--layout", "claude"], &cfg.env()).unwrap();
    assert_eq!(
        out.text,
        render(&Theme::classic(Mode::Light), Layout::Claude)
    );
    let out = run(["--theme", "index"], &cfg.env()).unwrap();
    assert_eq!(out.text, render(&Theme::index(Mode::Light), Layout::Prompt));
}

/// The terminal picks the colors, so there is no mode to choose.
#[test]
fn bad_arguments_are_refused() {
    let cfg = TempConfig::new("errors");
    let error = |args: &[&str]| run(args, &cfg.env()).unwrap_err().0;
    for args in [&["--mode", "dark"][..], &["--mode=dark"]] {
        assert_eq!(error(args), "unexpected argument \"--mode\"");
    }
    assert_eq!(error(&["--layout"]), "--layout needs a value");
    assert_eq!(
        error(&["--layout", "tmux"]),
        "--layout expects prompt or claude, not \"tmux\""
    );
    assert_eq!(error(&["--theme"]), "--theme needs a value");
    assert!(error(&["--theme", "nope"]).contains("nope"));
}

#[test]
fn help_is_the_oh_my_posh_usage() {
    let cfg = TempConfig::new("help");
    assert_eq!(run(["--help"], &cfg.env()).unwrap().text, USAGE);
    assert!(USAGE.starts_with("Usage: midgard-theme export oh-my-posh "));
}
