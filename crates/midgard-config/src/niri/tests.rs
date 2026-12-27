use serde::de::DeserializeOwned;

use super::*;
use crate::testing::Tmp;
use crate::{Config, ConfigError};

const USER: &str = "home/.config/midgard/config.toml";

/// The settings of a file that can be used.
fn load<T: DeserializeOwned + Default>(table: &str, text: &str) -> T {
    let tmp = Tmp::new();
    tmp.write(USER, text);
    let loaded = Config::from_env(&tmp.env()).load(table);
    assert!(loaded.error.is_none(), "{text}: {:?}", loaded.error);
    loaded.settings
}

fn input(text: &str) -> Input {
    load(Input::TABLE, text)
}

fn displays(text: &str) -> Displays {
    load(Displays::TABLE, text)
}

fn layout(text: &str) -> Layout {
    load(Layout::TABLE, text)
}

fn key_bindings(text: &str) -> KeyBindings {
    load(KeyBindings::TABLE, text)
}

fn shown(warnings: &[Warning]) -> Vec<String> {
    warnings.iter().map(Warning::to_string).collect()
}

fn keys_of(warnings: &[Warning]) -> Vec<&str> {
    warnings.iter().map(|w| w.key.as_str()).collect()
}

fn action(name: &str, args: &[&str]) -> Action {
    Action::new(name, args.iter().map(|arg| Arg::from(*arg)).collect()).unwrap()
}

#[test]
fn everything_is_unset_by_default() {
    for text in [
        "",
        "[panel]\n",
        "[input]\n[displays]\n[layout]\n[key-bindings]\n",
        "[input.keyboard.xkb]\n[input.touchpad]\n[input.mouse]\n[displays.eDP-1]\n",
    ] {
        assert_eq!(input(text), Input::default(), "{text}");
        assert_eq!(displays(text), Displays::default(), "{text}");
        assert_eq!(layout(text), Layout::default(), "{text}");
        assert_eq!(key_bindings(text), KeyBindings::default(), "{text}");
    }
    let input = Input::default();
    assert!(input.keyboard.xkb.is_unset());
    assert!(input.touchpad.is_unset());
    assert!(input.mouse.is_unset());
}

#[test]
fn a_table_of_another_type_is_an_error_of_that_table_alone() {
    let tmp = Tmp::new();
    tmp.write(USER, "input = 3\nlayout = { gaps = 4 }\n");
    let config = Config::from_env(&tmp.env());
    let loaded = config.load::<Input>(Input::TABLE);
    assert_eq!(loaded.settings, Input::default());
    assert!(
        matches!(&loaded.error, Some(ConfigError::Value { line: 1, table, .. }) if table == "input"),
        "{:?}",
        loaded.error
    );
    assert_eq!(
        config.load::<Layout>(Layout::TABLE).settings.gaps,
        Some(4.0)
    );
}

#[test]
fn every_input_key_is_read() {
    let input = input(
        r#"
        [input.keyboard]
        repeat-delay = 300
        repeat-rate = 40
        numlock = false
        [input.keyboard.xkb]
        layout = "us,de"
        variant = ",nodeadkeys"
        options = "compose:ralt"
        [input.touchpad]
        tap = true
        dwt = false
        natural-scroll = true
        accel-speed = -0.5
        accel-profile = "flat"
        scroll-method = "two-finger"
        [input.mouse]
        natural-scroll = false
        accel-speed = 1
        accel-profile = "adaptive"
        scroll-method = "on-button-down"
        "#,
    );
    assert_eq!(shown(&input.warnings), [""; 0]);
    assert_eq!(
        input.keyboard,
        Keyboard {
            xkb: Xkb {
                layout: Some("us,de".into()),
                variant: Some(",nodeadkeys".into()),
                options: Some("compose:ralt".into()),
            },
            repeat_delay: Some(300),
            repeat_rate: Some(40),
            numlock: Some(false),
        }
    );
    assert_eq!(
        input.touchpad,
        Touchpad {
            tap: Some(true),
            dwt: Some(false),
            natural_scroll: Some(true),
            accel_speed: Some(-0.5),
            accel_profile: Some(AccelProfile::Flat),
            scroll_method: Some(ScrollMethod::TwoFinger),
        }
    );
    assert_eq!(
        input.mouse,
        Mouse {
            natural_scroll: Some(false),
            accel_speed: Some(1.0),
            accel_profile: Some(AccelProfile::Adaptive),
            scroll_method: Some(ScrollMethod::OnButtonDown),
        }
    );
}

#[test]
fn turning_a_touchpad_key_off_is_not_the_same_as_unset() {
    assert!(!input("[input.touchpad]\ntap = false\n").touchpad.is_unset());
}

#[test]
fn a_wrong_input_value_costs_only_itself() {
    let input = input(
        r#"
        [input]
        mouse = "fast"
        [input.keyboard]
        repeat-delay = 65536
        repeat-rate = 256
        numlock = "on"
        xkb.layout = ["us"]
        xkb.options = "compose:ralt"
        [input.touchpad]
        tap = true
        accel-speed = 1.1
        accel-profile = "Flat"
        "#,
    );
    assert_eq!(input.keyboard.xkb.options.as_deref(), Some("compose:ralt"));
    assert_eq!(input.touchpad.tap, Some(true));
    assert_eq!(
        shown(&input.warnings),
        [
            "input.mouse: must be a table",
            "input.keyboard.xkb.layout: must be a text in quotes",
            "input.keyboard.repeat-delay: must be a whole number from 0 to 65535",
            "input.keyboard.repeat-rate: must be a whole number from 0 to 255",
            "input.keyboard.numlock: must be true or false",
            "input.touchpad.accel-speed: must be a number from -1 to 1",
            "input.touchpad.accel-profile: must be one of \"adaptive\" \"flat\"",
        ]
    );
    let mut rest = input;
    rest.keyboard.xkb.options = None;
    rest.touchpad.tap = None;
    rest.warnings.clear();
    assert_eq!(rest, Input::default());
}

/// serde fails on some of these before any key is checked.
#[test]
fn a_value_that_is_hard_to_read_costs_only_itself() {
    for value in [
        "9999999999999999999",
        "-9999999999999999999",
        "99999999999999999999999999999999999999999999",
        "nan",
        "inf",
        "2026-12-27",
        "[[1], { a = 99999999999999999999999999999999999999999999 }]",
    ] {
        let text = format!(
            "[input.keyboard]\nrepeat-rate = {value}\nnumlock = true\n[input.mouse]\naccel-speed = {value}\n"
        );
        let input = input(&text);
        assert_eq!(input.keyboard.numlock, Some(true), "{value}");
        assert_eq!(
            keys_of(&input.warnings),
            ["input.keyboard.repeat-rate", "input.mouse.accel-speed"],
            "{value}"
        );
    }
}

/// niri stops when it hands one to libxkbcommon.
#[test]
fn a_nul_character_is_refused() {
    let input = input("[input.keyboard]\nxkb.layout = \"us\\u0000\"\n");
    assert_eq!(keys_of(&input.warnings), ["input.keyboard.xkb.layout"]);
    assert!(Action::new("spawn", vec!["a\0".into()]).is_err());
}

#[test]
fn every_display_key_is_read() {
    let displays = displays(
        r#"
        [displays.eDP-1]
        off = true
        [displays."Dell Inc. U2720Q 1234"]
        off = false
        mode = "3840x2160@59.997"
        scale = 1.5
        position = { x = -1280, y = 0 }
        transform = "flipped-90"
        "#,
    );
    assert_eq!(shown(&displays.warnings), [""; 0]);
    assert_eq!(
        displays.list,
        [
            Display {
                name: "Dell Inc. U2720Q 1234".into(),
                off: Some(false),
                mode: Some(Mode {
                    width: 3840,
                    height: 2160,
                    refresh_millihertz: Some(59_997),
                }),
                scale: Some(1.5),
                position: Some(Position { x: -1280, y: 0 }),
                transform: Some(Transform::Flipped90),
            },
            Display {
                name: "eDP-1".into(),
                off: Some(true),
                ..Display::default()
            },
        ]
    );
}

#[test]
fn a_wrong_display_value_costs_only_itself() {
    let displays = displays(
        r#"
        [displays]
        DP-2 = "off"
        [displays.DP-1]
        off = true
        mode = "1920"
        scale = 10.5
        position = { x = 1 }
        transform = 90
        [displays."A B 1"]
        position = { x = 1, y = 0.5 }
        "#,
    );
    let names: Vec<_> = displays.list.iter().map(|each| &each.name).collect();
    assert_eq!(names, ["DP-1"]);
    assert_eq!(
        displays.list[0],
        Display {
            name: "DP-1".into(),
            off: Some(true),
            ..Display::default()
        }
    );
    assert_eq!(
        shown(&displays.warnings),
        [
            "displays.\"A B 1\".position: y must be a whole number from -2147483648 to 2147483647",
            "displays.DP-1.mode: must be a resolution such as \"1920x1080\" or \"1920x1080@59.997\"",
            "displays.DP-1.scale: must be a number from 0 to 10",
            "displays.DP-1.position: needs both x and y",
            "displays.DP-1.transform: must be one of \"normal\" \"90\" \"180\" \"270\" \"flipped\" \"flipped-90\" \"flipped-180\" \"flipped-270\"",
            "displays.DP-2: must be a table",
        ]
    );
}

#[test]
fn a_monitor_with_only_unset_keys_is_not_listed() {
    let displays = displays("[displays.DP-1]\n[displays.dp-1]\nscale = 2\n");
    assert_eq!(displays.list.len(), 1);
    assert_eq!(displays.list[0].name, "dp-1");
    assert_eq!(shown(&displays.warnings), [""; 0]);
}

#[test]
fn a_monitor_that_is_named_twice_counts_once() {
    let displays = displays("[displays.dp-1]\nscale = 1\n[displays.DP-1]\nscale = 2\n");
    assert_eq!(displays.list.len(), 1);
    assert_eq!(displays.get("Dp-1").unwrap().scale, Some(2.0));
    assert_eq!(
        shown(&displays.warnings),
        ["displays.dp-1: is the same monitor as \"DP-1\", which is used"]
    );
}

#[test]
fn a_mode_is_read_and_written_as_niri_does() {
    for (text, written) in [
        ("1920x1080", "1920x1080"),
        ("1920x1080@144", "1920x1080@144.000"),
        ("2560x1440@143.912", "2560x1440@143.912"),
        ("2560x1440@59.9509", "2560x1440@59.951"),
    ] {
        assert_eq!(text.parse::<Mode>().unwrap().to_string(), written);
    }
    for text in [
        "",
        "x",
        "1920x",
        "1920X1080",
        "0x1080",
        "65536x1080",
        "1920x1080@",
        "1920x1080@0",
        "1920x1080@-60",
        "1920x1080@nan",
        "1920x1080@inf",
        "1920x1080@60Hz",
    ] {
        assert!(text.parse::<Mode>().is_err(), "{text}");
    }
}

#[test]
fn every_layout_key_is_read() {
    let layout = layout(
        r#"
        [layout]
        gaps = 12.5
        center-focused-column = "on-overflow"
        preset-column-widths = [{ proportion = 0.5 }, { proportion = 1 }, { fixed = 1280 }]
        default-column-width = { fixed = 900 }
        "#,
    );
    assert_eq!(
        layout,
        Layout {
            gaps: Some(12.5),
            center_focused_column: Some(CenterFocusedColumn::OnOverflow),
            preset_column_widths: Some(vec![
                ColumnWidth::Proportion(0.5),
                ColumnWidth::Proportion(1.0),
                ColumnWidth::Fixed(1280),
            ]),
            default_column_width: Some(DefaultColumnWidth::Width(ColumnWidth::Fixed(900))),
            warnings: Vec::new(),
        }
    );
}

#[test]
fn an_empty_list_of_widths_and_a_width_by_the_window_are_values() {
    let layout = layout("[layout]\npreset-column-widths = []\ndefault-column-width = \"window\"\n");
    assert_eq!(layout.preset_column_widths, Some(Vec::new()));
    assert_eq!(
        layout.default_column_width,
        Some(DefaultColumnWidth::Window)
    );
}

#[test]
fn a_wrong_layout_value_costs_only_itself() {
    let layout = layout(
        r#"
        [layout]
        gaps = -1
        center-focused-column = "always"
        preset-column-widths = [{ proportion = 0.5 }, { fixed = 0 }]
        default-column-width = {}
        "#,
    );
    assert_eq!(
        layout.center_focused_column,
        Some(CenterFocusedColumn::Always)
    );
    assert_eq!(layout.gaps, None);
    assert_eq!(layout.preset_column_widths, None);
    assert_eq!(layout.default_column_width, None);
    assert_eq!(
        shown(&layout.warnings),
        [
            "layout.gaps: must be a number from 0 to 65535",
            "layout.preset-column-widths: width 2 fixed must be a whole number from 1 to 100000",
            "layout.default-column-width: must be { proportion = ... } or { fixed = ... }",
        ]
    );
}

#[test]
fn a_column_width_is_one_width_above_zero() {
    for width in [
        "{ proportion = 0 }",
        "{ proportion = -0.5 }",
        "{ proportion = nan }",
        "{ proportion = 10001 }",
        "{ proportion = 0.5, fixed = 800 }",
        "{ fixed = 0.5 }",
        "0.5",
        "\"wide\"",
    ] {
        let layout = layout(&format!("[layout]\ndefault-column-width = {width}\n"));
        assert_eq!(layout.default_column_width, None, "{width}");
        assert_eq!(layout.warnings.len(), 1, "{width}");
    }
}

#[test]
fn bindings_are_read_with_their_arguments() {
    let bindings = key_bindings(
        r#"
        [key-bindings]
        "Mod+T" = { action = "spawn", args = ["alacritty", "--hold"] }
        "Mod+3" = { action = "focus-workspace", args = [3] }
        Print = { action = "screenshot" }
        "#,
    );
    assert_eq!(shown(&bindings.warnings), [""; 0]);
    let list: Vec<_> = bindings
        .list
        .iter()
        .map(|each| (each.written.as_str(), each.keys.to_string(), &each.action))
        .collect();
    assert_eq!(
        list,
        [
            (
                "Mod+3",
                "Mod+3".into(),
                &Action::new("focus-workspace", vec![3.into()]).unwrap()
            ),
            (
                "Mod+T",
                "Mod+T".into(),
                &action("spawn", &["alacritty", "--hold"])
            ),
            ("Print", "Print".into(), &action("screenshot", &[])),
        ]
    );
}

#[test]
fn a_wrong_binding_costs_only_itself() {
    let bindings = key_bindings(
        r#"
        [key-bindings]
        "Mod+A" = { action = "close-window" }
        "Mod+B" = { action = "close-windw" }
        "Mod+C" = { args = ["x"] }
        "Mod+D" = "close-window"
        "Mod+E" = { action = "spawn" }
        "Mod+F" = { action = "close-window", args = ["x"] }
        "Mod+G" = { action = "spawn", args = "alacritty" }
        "Mod+H" = { action = 3 }
        "Mod+/" = { action = "close-window" }
        "Hyper+I" = { action = "close-window" }
        "#,
    );
    let written: Vec<_> = bindings.list.iter().map(|each| &each.written).collect();
    assert_eq!(written, ["Mod+A"]);
    assert_eq!(
        shown(&bindings.warnings),
        [
            "key-bindings.\"Hyper+I\": \"Hyper\" is not a modifier, such as \"Mod\"",
            "key-bindings.\"Mod+/\": \"/\" is not the name of a key, such as \"Slash\" for \"/\"",
            "key-bindings.\"Mod+B\".action: \"close-windw\" is not a niri action",
            "key-bindings.\"Mod+C\".action: is missing",
            "key-bindings.\"Mod+D\": must be a table",
            "key-bindings.\"Mod+E\".args: this action takes a program and its arguments, all as texts",
            "key-bindings.\"Mod+F\".args: this action takes nothing",
            "key-bindings.\"Mod+G\".args: must be a list",
            "key-bindings.\"Mod+H\".action: must be a text in quotes",
        ]
    );
}

#[test]
fn two_spellings_of_the_same_keys_count_once() {
    let bindings = key_bindings(
        r#"
        [key-bindings]
        "Shift+Mod+a" = { action = "close-window" }
        "Mod+Shift+A" = { action = "center-column" }
        "#,
    );
    assert_eq!(bindings.list.len(), 1);
    assert_eq!(bindings.list[0].action.name(), "center-column");
    assert_eq!(
        shown(&bindings.warnings),
        ["key-bindings.\"Shift+Mod+a\": is the same keys as \"Mod+Shift+A\", which is used"]
    );
}

#[test]
fn a_wrong_binding_does_not_hide_the_same_keys_spelled_differently() {
    let bindings = key_bindings(
        "[key-bindings]\n\"Mod+A\" = { action = \"x\" }\n\"Mod+a\" = { action = \"close-window\" }\n",
    );
    assert_eq!(bindings.list.len(), 1);
    assert_eq!(
        keys_of(&bindings.warnings),
        ["key-bindings.\"Mod+A\".action"]
    );
}

#[test]
fn keys_are_equal_when_niri_takes_them_as_equal() {
    let keys = |text: &str| text.parse::<Keys>().unwrap();
    assert_eq!(keys("Win + CONTROL+Page_Up"), keys("ctrl+super+page_up"));
    assert_eq!(
        keys("Mod5+Mod3+a"),
        keys("ISO_Level5_Shift+ISO_Level3_Shift+A")
    );
    assert_eq!(keys("Shift+Shift+A"), keys("Shift+A"));
    assert_eq!(keys("xf86screensaver"), keys("XF86ScreenSaver"));
    assert_ne!(keys("XF86Screensaver"), keys("XF86ScreenSaver"));
    assert_ne!(keys("Mod+A"), keys("Super+A"));
    assert_eq!(
        keys("Mod+A").with_mod(Modifier::Super),
        keys("Super+A").with_mod(Modifier::Super)
    );
    assert_eq!(keys("shift+Mod+slash").to_string(), "Mod+Shift+slash");
    for text in ["", "+", "Mod+", "Mod++", "Mod+ A", "Mod+Ctrl+,", "A+Mod"] {
        assert!(text.parse::<Keys>().is_err(), "{text:?}");
    }
}

#[test]
fn an_action_takes_only_the_arguments_that_niri_accepts() {
    let ok = |name: &str, args: &[Arg]| Action::new(name, args.to_vec()).is_ok();
    let text = |text: &str| Arg::from(text);
    for name in ["set-column-width", "set-window-height"] {
        for size in ["50%", "+10%", "-10.5%", "800", "-50"] {
            assert!(ok(name, &[text(size)]), "{name} {size}");
        }
        for size in ["", "%", "x", "10%%", "0.5", "inf%"] {
            assert!(!ok(name, &[text(size)]), "{name} {size}");
        }
    }
    assert!(ok("switch-layout", &[text("next")]));
    assert!(ok("switch-layout", &[text("0")]));
    assert!(!ok("switch-layout", &[Arg::Number(0)]));
    assert!(ok("focus-workspace", &[text("web")]));
    assert!(ok("focus-workspace", &[Arg::Number(255)]));
    assert!(!ok("focus-workspace", &[Arg::Number(256)]));
    assert!(ok("focus-column", &[Arg::Number(256)]));
    assert!(!ok("focus-column", &[Arg::Number(-1)]));
    assert!(!ok("focus-window-in-column", &[Arg::Number(256)]));
    assert!(ok("set-column-display", &[text("tabbed")]));
    assert!(!ok("set-column-display", &[text("tabs")]));
    assert!(ok("set-dynamic-cast-monitor", &[]));
    assert!(ok("set-dynamic-cast-monitor", &[text("DP-1")]));
    assert!(!ok("focus-monitor", &[]));
    assert!(!ok("spawn", &[text("a"), Arg::Number(1)]));
    assert!(!ok("spawn-sh", &[text("a"), text("b")]));
}

#[test]
fn a_quoted_name_is_one_part_of_a_toml_key() {
    assert_eq!(quoted("eDP-1"), "eDP-1");
    for name in ["", "a.b c", "say \"hi\" \\", "tab\tnul\0del\u{7f}", "é+'"] {
        let table: toml::Table = toml::from_str(&format!("{} = 1", quoted(name))).unwrap();
        assert_eq!(table.keys().collect::<Vec<_>>(), [name]);
    }
}

#[cfg(feature = "write")]
#[test]
fn what_the_settings_app_saves_reads_back() {
    const MONITOR: &str = "Dell \"Inc.\" U27.20 1234";
    let tmp = Tmp::new();
    tmp.write(USER, "# mine\n[displays.DP-1]\nscale = 2 # big\n");
    let config = Config::from_env(&tmp.env());

    config
        .edit(Input::TABLE)
        .set("keyboard.xkb.layout", "us")
        .set("touchpad.accel-speed", -0.5)
        .set("touchpad.scroll-method", ScrollMethod::Edge)
        .set("mouse.accel-profile", AccelProfile::Flat)
        .save()
        .unwrap();
    let input = config.load::<Input>(Input::TABLE).settings;
    assert_eq!(shown(&input.warnings), [""; 0]);
    assert_eq!(input.keyboard.xkb.layout.as_deref(), Some("us"));
    assert_eq!(input.touchpad.accel_speed, Some(-0.5));
    assert_eq!(input.touchpad.scroll_method, Some(ScrollMethod::Edge));
    assert_eq!(input.mouse.accel_profile, Some(AccelProfile::Flat));

    let mode: Mode = "3840x2160@59.997".parse().unwrap();
    let position = Position { x: 0, y: -10 };
    let key = |key: &str| format!("{}.{key}", quoted(MONITOR));
    config
        .edit(Displays::TABLE)
        .set(&key("mode"), mode)
        .set(&key("position"), position)
        .set(&key("transform"), Transform::Rotate90)
        .set(&key("off"), false)
        .save()
        .unwrap();
    let displays = config.load::<Displays>(Displays::TABLE).settings;
    assert_eq!(shown(&displays.warnings), [""; 0]);
    assert_eq!(displays.get("DP-1").unwrap().scale, Some(2.0));
    let saved = displays.get(MONITOR).unwrap();
    assert_eq!(saved.mode, Some(mode));
    assert_eq!(saved.position, Some(position));
    assert_eq!(saved.transform, Some(Transform::Rotate90));

    // Back to unset, one key at a time.
    config
        .edit(Displays::TABLE)
        .remove(&key("mode"))
        .remove(&key("position"))
        .remove(&key("transform"))
        .remove(&key("off"))
        .save()
        .unwrap();
    let displays = config.load::<Displays>(Displays::TABLE).settings;
    assert_eq!(displays.get(MONITOR), None);

    let widths = vec![ColumnWidth::Proportion(1.0), ColumnWidth::Fixed(800)];
    for default in [
        DefaultColumnWidth::Window,
        DefaultColumnWidth::Width(ColumnWidth::Proportion(0.5)),
    ] {
        config
            .edit(Layout::TABLE)
            .set("preset-column-widths", &widths)
            .set("default-column-width", default)
            .set("center-focused-column", CenterFocusedColumn::Never)
            .save()
            .unwrap();
        let layout = config.load::<Layout>(Layout::TABLE).settings;
        assert_eq!(shown(&layout.warnings), [""; 0]);
        assert_eq!(layout.preset_column_widths.as_ref(), Some(&widths));
        assert_eq!(layout.default_column_width, Some(default));
    }

    let spawn = action("spawn", &["sh", "-c", "echo \"a\""]);
    config
        .edit(KeyBindings::TABLE)
        .set(&quoted("Mod+T"), &spawn)
        .set(&quoted("Mod+Q"), action("close-window", &[]))
        .save()
        .unwrap();
    config
        .edit(KeyBindings::TABLE)
        .remove(&quoted("Mod+Q"))
        .save()
        .unwrap();
    let bindings = config.load::<KeyBindings>(KeyBindings::TABLE).settings;
    assert_eq!(shown(&bindings.warnings), [""; 0]);
    assert_eq!(bindings.list.len(), 1);
    assert_eq!(bindings.list[0].action, spawn);

    let text = std::fs::read_to_string(tmp.path(USER)).unwrap();
    assert!(text.starts_with("# mine\n[displays.DP-1]\nscale = 2 # big\n"));
}
