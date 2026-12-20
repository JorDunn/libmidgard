//! Classic is v1's look (spec section 4.3). While v1 existed these tests
//! compared Classic with `Theme::saola()` role by role. v1 is removed, so
//! they pin Classic's own values instead: the identity colors, the
//! controls' rest recipes, and the roles section 4.3 changed.

use super::*;
use crate::Color;

const INK: Color = Color::rgb(0x0C, 0x0A, 0x00);
const PAPER: Color = Color::rgb(0xFF, 0xFF, 0xF0);
const ACCENT: Color = Color::rgb(0xA8, 0x5A, 0x28);

#[test]
fn classic_pins_the_identity_colors() {
    let dark = Theme::classic(Mode::Dark);
    let light = Theme::classic(Mode::Light);

    // Ink shell, in both modes: a full-ivory pill with an ink label,
    // hovering and pressing through the pre-composited paper steps.
    for g in [&dark.shell, &light.shell, &dark.window] {
        assert_eq!(g.surface.base, INK);
        assert_eq!(g.interaction.focus, ACCENT);
        assert_eq!(g.interaction.active, ACCENT);
        assert_eq!(g.interaction.selection, ACCENT);
        assert_eq!(g.interaction.on_active, PAPER);
        assert_eq!(g.interaction.on_selection, PAPER);
        // The three-colors rule: scrims are ink.
        assert_eq!(g.scrim.tint, INK);
    }
    for g in [&dark.shell, &light.shell] {
        assert_eq!(g.control.rest, PAPER);
        assert_eq!(g.control.rest_text, INK);
        assert_eq!(g.control.rest_hover, Color::rgb(0xF5, 0xF5, 0xE7));
        assert_eq!(g.control.rest_pressed, Color::rgb(0xEC, 0xEC, 0xDD));
    }

    // The paper ground (light-mode window).
    let g = &light.window;
    assert_eq!(g.surface.base, PAPER);
    assert_eq!(g.control.rest_text, INK);
    assert_eq!(g.interaction.focus, ACCENT);
    assert_eq!(g.status.info, Color::rgb(0x3F, 0x6E, 0x94));
    assert_eq!(g.status.success, Color::rgb(0x4F, 0x70, 0x46));
    assert_eq!(g.status.warning, Color::rgb(0x8A, 0x64, 0x16));
    assert_eq!(g.status.danger, Color::rgb(0xA9, 0x3A, 0x30));
    assert_eq!(g.status.on_danger, PAPER);
}

fn hex(s: &str) -> Color {
    Color::parse_hex(s).expect("a hex literal")
}

/// One terminal palette as the 16 literal slots of `themes/classic.toml`.
fn check_terminal(t: &crate::Terminal, normal: [&str; 8], bright: [&str; 8]) {
    let slots = |a: &crate::AnsiColors| {
        [
            a.black, a.red, a.green, a.yellow, a.blue, a.magenta, a.cyan, a.white,
        ]
    };
    assert_eq!(slots(&t.normal), normal.map(hex));
    assert_eq!(slots(&t.bright), bright.map(hex));
}

#[test]
fn classic_pins_its_terminal_palettes() {
    let dark = Theme::classic(Mode::Dark).terminal;
    assert_eq!(dark.background, hex("#0C0A00"));
    assert_eq!(dark.foreground, hex("#E8E0CE"));
    assert_eq!(dark.cursor, hex("#FFFFF0"));
    assert_eq!(dark.cursor_text, hex("#0C0A00"));
    assert_eq!(dark.selection, hex("#C671394D"));
    check_terminal(
        &dark,
        [
            "#0C0A00", "#C05B3C", "#7A8A5E", "#C69139", "#62808F", "#9E6B7A", "#6E9188", "#E8E0CE",
        ],
        [
            "#3A342A", "#E07A57", "#9CB077", "#E0B25C", "#7C9CAE", "#C08A99", "#8FB3A8", "#FFFFF0",
        ],
    );

    let light = Theme::classic(Mode::Light).terminal;
    assert_eq!(light.background, hex("#FFFFF0"));
    assert_eq!(light.foreground, hex("#0C0A00"));
    assert_eq!(light.cursor, hex("#0C0A00"));
    assert_eq!(light.cursor_text, hex("#FFFFF0"));
    assert_eq!(light.selection, hex("#A85A284D"));
    check_terminal(
        &light,
        [
            "#0C0A00", "#A3432A", "#4F6B3C", "#7E5F16", "#3F6274", "#7E4D5C", "#3E6A60", "#555448",
        ],
        [
            "#79786C", "#8E3A24", "#455E35", "#6E5313", "#375666", "#6E4350", "#365D54", "#3A342A",
        ],
    );
}

#[test]
fn classic_pins_its_geometry() {
    for mode in [Mode::Light, Mode::Dark] {
        let g = Theme::classic(mode).geometry;
        let r = g.radius;
        assert_eq!(
            [
                r.control,
                r.row,
                r.checkbox,
                r.knob,
                r.tile,
                r.inset,
                r.card,
                r.popover,
                r.popover_wide,
                r.window,
                r.selection,
                r.indicator,
                r.avatar,
            ],
            [999.0, 999.0, 7.0, 999.0, 13.0, 20.0, 26.0, 30.0, 34.0, 24.0, 6.0, 999.0, 999.0]
        );
        let s = g.stroke;
        assert_eq!(
            [
                s.hairline,
                s.rule_strong,
                s.ring,
                s.ring_offset,
                s.window_border,
                s.control_border,
                s.checkbox_border,
                s.icon,
            ],
            [1.0, 1.0, 2.0, -2.0, 2.0, 0.0, 2.0, 2.75]
        );
    }
}

#[test]
fn classic_modes_use_the_grounds_section_4_3_names() {
    let light = Theme::classic(Mode::Light);
    let dark = Theme::classic(Mode::Dark);
    // The shell is ink in both modes, as v1 required.
    assert_eq!(light.shell, dark.shell);
    assert_ne!(light.window, dark.window);
    assert_eq!(light.id, "classic");
    assert_eq!(light.name, "Classic");
}

#[test]
fn classic_resolves_under_reduced_motion_and_loads_without_warnings() {
    let f = ThemeFile::from_toml_str(CLASSIC_TOML).unwrap();
    assert_eq!(f.id, "classic");
    assert_eq!(f.warnings(), &[] as &[crate::Warning]);
    let t = Theme::resolve(
        &f,
        ResolveOptions {
            mode: Mode::Dark,
            reduce_motion: true,
        },
    )
    .unwrap();
    assert_eq!(t.motion.hover.duration, 0);
}

#[test]
fn the_default_theme_stays_index_light() {
    assert_eq!(Theme::default(), Theme::index(Mode::Light));
}
