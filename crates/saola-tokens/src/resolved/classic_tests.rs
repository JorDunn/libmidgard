//! Classic is v1 (spec section 4.3): `Theme::classic(...)` must equal
//! `crate::Theme::saola()` role by role, except the roles section 4.3
//! marks as changed. Every exception is named in the test that checks it.

use super::*;
use crate::{AnsiColors, Color, Theme as V1};

fn alpha(c: Color, a: u8) -> Color {
    c.with_alpha(a)
}

/// Roles every Classic ink ground shares with v1's `on_ink` ladder.
fn check_ink_ladder(g: &Ground, v1: &V1) {
    let on = &v1.on_ink;
    assert_eq!(g.surface.base, v1.palette.ink);
    assert_eq!(g.surface.raised, v1.palette.ink);
    assert_eq!(g.text.primary, on.primary);
    assert_eq!(g.text.secondary, on.secondary);
    assert_eq!(g.text.tertiary, on.tertiary);
    assert_eq!(g.text.disabled, on.disabled);
    assert_eq!(g.rule.hairline, on.divider);
    assert_eq!(g.fill.subtle, on.fill_subtle);
    assert_eq!(g.fill.default, on.fill);
    assert_eq!(g.fill.strong, on.fill_strong);
    assert_eq!(g.fill.track, on.track);
    // New in v2 (section 4.3), taking v1's neighbouring ladder steps.
    assert_eq!(g.surface.sunken, on.fill_subtle); // ivory 0.07
    assert_eq!(g.rule.strong, on.tertiary); // ivory 0.55
                                            // Changed (4.3): quaternary 0.40 fails 4.5:1, so placeholder is 0.46.
    assert_eq!(g.text.placeholder, alpha(on.primary, 117));
    // Changed (4.3): v1 ring 0.30 fails 3:1, so control.border is 0.40.
    assert_eq!(g.control.border, alpha(on.primary, 102));
    // Changed (4.3, "The terracotta problem"): #C67139 -> #A85A28.
    let accent = Color::rgb(0xA8, 0x5A, 0x28);
    assert_ne!(accent, v1.palette.accent);
    for c in [
        g.interaction.focus,
        g.interaction.active,
        g.interaction.selection,
    ] {
        assert_eq!(c, accent);
    }
    assert_eq!(g.interaction.text_highlight, alpha(accent, 77)); // 0.30
                                                                 // No v1 or spec value: the derived rule (spec 3.1), `text.primary`.
    assert_eq!(g.interaction.on_text_highlight, g.text.primary);
    assert_eq!(g.interaction.on_active, v1.palette.paper);
    assert_eq!(g.interaction.on_selection, v1.palette.paper);
    assert_eq!(g.interaction.accent_text, v1.palette.accent_light);
    // v1's hover recipe for a terracotta fill, over the new accent.
    assert_eq!(g.interaction.active_hover, on.fill_subtle.over(accent));
    assert_eq!(g.interaction.active_pressed, on.fill.over(accent));
    // The semaphore hues are v1's; only their state assignment moves.
    assert_eq!(g.status.info, v1.palette.status_done);
    assert_eq!(g.status.success, v1.palette.status_idle);
    assert_eq!(g.status.warning, v1.palette.status_working);
    assert_eq!(g.status.danger, v1.palette.status_attention);
    for c in [
        g.status.on_info,
        g.status.on_success,
        g.status.on_warning,
        g.status.on_danger,
    ] {
        assert_eq!(c, v1.palette.ink);
    }
    assert_eq!(g.category.c1, v1.terminal.bright.green);
    assert_eq!(g.category.c2, v1.terminal.bright.blue);
    assert_eq!(g.category.c3, v1.terminal.bright.magenta);
    check_scrim_and_shadows(g, v1);
}

fn check_scrim_and_shadows(g: &Ground, v1: &V1) {
    let s = &g.scrim;
    assert_eq!(s.tint, v1.palette.ink);
    assert_eq!(s.boot, v1.scrim.boot);
    assert_eq!(s.shutdown, v1.scrim.shutdown);
    assert_eq!(s.lock_awake, v1.scrim.lock_awake);
    assert_eq!(s.launcher, v1.scrim.launcher);
    assert_eq!(s.overview, v1.scrim.overview);
    assert_eq!(s.capture, v1.scrim.capture);
    assert_eq!(s.modal, v1.scrim.modal);
    assert_eq!(s.canvas, v1.scrim.canvas);
    assert_eq!(s.translucent_panel, v1.scrim.translucent_panel);
    let sh = &g.elevation;
    for (level, v1_shadow) in [
        (&sh.popover, &v1.shadows.popover),
        (&sh.overlay, &v1.shadows.overlay),
        (&sh.window, &v1.shadows.window),
    ] {
        let shadow = level.shadow.expect("Classic has v1's shadows");
        assert_eq!(shadow.color, v1_shadow.color);
        assert_eq!(shadow.y, v1_shadow.offset_y);
        assert_eq!(shadow.blur, v1_shadow.blur);
        // v1 drew no outlines.
        assert_eq!(level.outline, Color::rgba(0, 0, 0, 0));
    }
}

/// Changed (4.3 and 4.4): `lock_rest` was 0.18 / 0.02 / 0.34 in v1, which
/// left the clock on a nearly clear band; Classic's shell is now 0.45 flat.
fn check_lock_rest_changed(g: &Ground, v1: &V1) {
    assert_ne!(g.scrim.lock_rest, v1.scrim.lock_rest);
    let positions: Vec<f32> = g.scrim.lock_rest.stops.iter().map(|s| s.position).collect();
    assert_eq!(positions, [0.0, 0.34, 1.0]);
    for stop in g.scrim.lock_rest.stops {
        assert_eq!(stop.color, alpha(v1.palette.ink, 115)); // 0.45
    }
}

#[test]
fn ink_shell_equals_v1_except_the_changed_roles() {
    let v1 = V1::saola();
    for mode in [Mode::Light, Mode::Dark] {
        let t = Theme::classic(mode);
        let g = &t.shell;
        check_ink_ladder(g, &v1);
        check_lock_rest_changed(g, &v1);
        // v1 `Chrome::Shell` on ink: a full-ivory pill with an ink label...
        assert_eq!(g.control.rest, v1.palette.paper);
        assert_eq!(g.control.rest_text, v1.palette.ink);
        // ...hovering and pressing through the on-paper steps over paper.
        assert_eq!(
            g.control.rest_hover,
            v1.on_paper.fill_subtle.over(v1.palette.paper)
        );
        assert_eq!(
            g.control.rest_pressed,
            v1.on_paper.fill.over(v1.palette.paper)
        );
        // Written as hex because the file format cannot composite.
        assert_eq!(g.control.rest_hover, Color::rgb(0xF5, 0xF5, 0xE7));
        assert_eq!(g.control.rest_pressed, Color::rgb(0xEC, 0xEC, 0xDD));
    }
}

#[test]
fn ink_window_equals_v1_except_the_changed_roles() {
    let v1 = V1::saola();
    let t = Theme::classic(Mode::Dark);
    let g = &t.window;
    check_ink_ladder(g, &v1);
    check_lock_rest_changed(g, &v1);
    // v1 `Chrome::Window` on ink: the translucent ivory ladder.
    assert_eq!(g.control.rest, v1.on_ink.fill);
    assert_eq!(g.control.rest_text, v1.on_ink.primary);
    assert_eq!(g.control.rest_hover, v1.on_ink.fill_strong);
    assert_eq!(g.control.rest_pressed, v1.on_ink.track);
}

#[test]
fn paper_equals_v1_except_the_changed_roles() {
    let v1 = V1::saola();
    let t = Theme::classic(Mode::Light);
    let g = &t.window;
    let on = &v1.on_paper;
    assert_eq!(g.surface.base, v1.palette.paper);
    assert_eq!(g.surface.raised, v1.palette.paper);
    assert_eq!(g.text.primary, on.primary);
    assert_eq!(g.text.secondary, on.secondary);
    assert_eq!(g.text.disabled, on.disabled);
    assert_eq!(g.rule.hairline, on.divider);
    assert_eq!(g.fill.subtle, on.fill_subtle);
    assert_eq!(g.fill.default, on.fill);
    assert_eq!(g.fill.strong, on.fill_strong);
    assert_eq!(g.fill.track, on.track);
    assert_eq!(g.surface.sunken, on.fill_subtle); // ink 0.04
    assert_eq!(g.rule.strong, alpha(on.primary, 143)); // ink 0.56
                                                       // Changed (4.3): tertiary 0.55 and quaternary 0.45 fail 4.5:1.
    assert_eq!(g.text.tertiary, alpha(on.primary, 145)); // 0.57
    assert_eq!(g.text.placeholder, alpha(on.primary, 145));
    // Changed (4.3): v1 ring 0.30 fails 3:1, so control.border is 0.45.
    assert_eq!(g.control.border, alpha(on.primary, 115));
    // v1 on paper: a translucent ink pill, hovering through the two
    // strongest steps.
    assert_eq!(g.control.rest, on.fill);
    assert_eq!(g.control.rest_text, v1.palette.ink);
    assert_eq!(g.control.rest_hover, on.fill_strong);
    assert_eq!(g.control.rest_pressed, on.track);
    // Changed (4.3): the terracotta fill.
    let accent = Color::rgb(0xA8, 0x5A, 0x28);
    assert_eq!(g.interaction.focus, accent);
    assert_eq!(g.interaction.active, accent);
    assert_eq!(g.interaction.on_active, v1.palette.paper);
    assert_eq!(g.interaction.accent_text, v1.palette.accent_dark);
    // The paper statuses and categories.
    assert_eq!(g.status.info, Color::rgb(0x3F, 0x6E, 0x94));
    assert_eq!(g.status.success, Color::rgb(0x4F, 0x70, 0x46));
    assert_eq!(g.status.warning, Color::rgb(0x8A, 0x64, 0x16));
    assert_eq!(g.status.danger, Color::rgb(0xA9, 0x3A, 0x30));
    assert_eq!(g.status.on_danger, v1.palette.paper);
    assert_eq!(g.category.c1, v1.terminal.normal.green);
    assert_eq!(g.category.c2, v1.terminal.normal.blue);
    assert_eq!(g.category.c3, v1.terminal.normal.magenta);
    assert_eq!(g.interaction.selection, accent);
    assert_eq!(g.interaction.on_selection, v1.palette.paper);
    assert_eq!(g.interaction.text_highlight, alpha(accent, 77)); // 0.30
                                                                 // No v1 or spec value: the derived rule (spec 3.1), `text.primary`.
    assert_eq!(g.interaction.on_text_highlight, g.text.primary);
    // v1's terracotta hover recipe (ivory steps over the accent).
    assert_eq!(
        g.interaction.active_hover,
        v1.on_ink.fill_subtle.over(accent)
    );
    assert_eq!(g.interaction.active_pressed, v1.on_ink.fill.over(accent));
    // v1 put an ivory label on every semaphore hue.
    for c in [g.status.on_info, g.status.on_success, g.status.on_warning] {
        assert_eq!(c, v1.palette.paper);
    }
    // v1: scrims are ink even over ivory windows; the shadows are v1's too.
    // Every scrim but `lock_rest` is v1's ladder.
    check_scrim_and_shadows(g, &v1);
    // Spec 4.3 sets 0.45 for the ink grounds only; paper takes the spec 3.1
    // default of 0.55 flat (window grounds never draw it).
    for stop in g.scrim.lock_rest.stops {
        assert_eq!(stop.color, alpha(v1.palette.ink, 140));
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
fn type_geometry_motion_and_motifs_equal_v1() {
    let v1 = V1::saola();
    let t = Theme::classic(Mode::Light);
    let ty = &t.typography;
    assert_eq!(ty.families.ui, v1.typography.family_ui);
    assert_eq!(ty.families.display, v1.typography.family_display);
    assert_eq!(ty.families.mono, v1.typography.family_mono);
    assert_eq!(ty.line_height, v1.typography.line_height);
    let (sz, w) = (&v1.typography.size, &v1.typography.weight);
    let roles: [(TypeRole, f32, FamilyRole, u16); 15] = [
        (
            TypeRole::Clock,
            sz.lock_clock,
            FamilyRole::Display,
            w.display,
        ),
        (
            TypeRole::Title,
            sz.screen_title,
            FamilyRole::Display,
            w.display,
        ),
        (
            TypeRole::Heading,
            sz.panel_heading,
            FamilyRole::Display,
            w.display,
        ),
        (
            TypeRole::DialogTitle,
            sz.dialog_title,
            FamilyRole::Display,
            w.display,
        ),
        (
            TypeRole::Section,
            sz.section_heading,
            FamilyRole::Display,
            w.display,
        ),
        (
            TypeRole::InputLarge,
            sz.launcher_input,
            FamilyRole::Ui,
            w.regular,
        ),
        (TypeRole::Body, sz.body, FamilyRole::Ui, w.regular),
        (TypeRole::BodyStrong, sz.body, FamilyRole::Ui, w.medium),
        (TypeRole::Bar, sz.bar, FamilyRole::Ui, w.medium),
        (TypeRole::Secondary, sz.secondary, FamilyRole::Ui, w.regular),
        (TypeRole::Meta, sz.meta, FamilyRole::Ui, w.regular),
        (TypeRole::Label, sz.label, FamilyRole::Mono, w.medium),
        (TypeRole::Keycap, sz.keycap, FamilyRole::Mono, w.medium),
        (TypeRole::Code, 12.5, FamilyRole::Mono, w.regular),
        (TypeRole::Date, sz.lock_date, FamilyRole::Ui, w.regular),
    ];
    for (role, size, family, weight) in roles {
        let s = ty.role(role);
        assert_eq!(
            (s.size, s.family, s.weight),
            (size, family, weight),
            "{role:?}"
        );
    }
    assert_eq!(ty.role(TypeRole::Clock).tracking, -0.025);
    assert_eq!(ty.role(TypeRole::Label).tracking, 0.12);
    assert_eq!(ty.role(TypeRole::Label).case, Case::Upper);

    let (r, v) = (&t.geometry.radius, &v1.radii);
    assert_eq!(
        [r.control, r.row, r.knob, r.indicator, r.avatar],
        [v.pill; 5]
    );
    assert_eq!(
        [
            r.checkbox,
            r.tile,
            r.inset,
            r.card,
            r.popover,
            r.popover_wide,
            r.window,
            r.selection
        ],
        [
            v.checkbox,
            v.tile,
            v.inset,
            v.card,
            v.popover,
            v.popover_wide,
            v.window,
            v.selection
        ]
    );
    let st = &t.geometry.stroke;
    assert_eq!(st.hairline, v1.sizes.hairline);
    assert_eq!(st.rule_strong, v1.sizes.hairline);
    assert_eq!(st.ring, v1.sizes.ring);
    assert_eq!(st.ring_offset, -2.0);
    assert_eq!(st.window_border, v1.sizes.window_border);
    assert_eq!(st.control_border, 0.0);
    assert_eq!(st.checkbox_border, 2.0);
    assert_eq!(st.icon, v1.sizes.icon_stroke);

    let m = &t.motion;
    assert_eq!(m.hover.duration, v1.motion.hover);
    assert_eq!(m.popover.duration, v1.motion.popover);
    assert_eq!(m.wake.duration, v1.motion.wake);
    assert_eq!(m.toast_in.duration, v1.motion.toast_in);
    assert_eq!(m.toast_out.duration, v1.motion.toast_out);
    assert_eq!(m.flash.duration, v1.motion.flash);
    assert_eq!(m.toast_total(), v1.motion.toast_total);
    assert_eq!((m.popover.travel, m.popover.scale), (6.0, 0.985));
    assert_eq!(m.wake.scale, 0.97);

    assert_eq!(t.motifs.section_mark, "");
    assert_eq!(t.motifs.label_case, Case::Upper);
}

#[test]
fn dark_terminal_is_v1_except_the_normal_blue() {
    let v1 = V1::saola();
    let t = Theme::classic(Mode::Dark).terminal;
    // Changed (4.4, A14): v1's normal blue is 4.37:1 on ink.
    assert_eq!(t.normal.blue, Color::rgb(0x62, 0x80, 0x8F));
    let mut normal = t.normal;
    normal.blue = v1.terminal.normal.blue;
    assert_eq!(normal, v1.terminal.normal);
    assert_eq!(t.bright, v1.terminal.bright);
    assert_eq!(t.background, v1.terminal.background);
    assert_eq!(t.foreground, v1.terminal.foreground);
    assert_eq!(t.cursor, v1.terminal.cursor);
    assert_eq!(t.cursor_text, v1.terminal.cursor_text);
    // The one place v1's terracotta survives (Q11 sign-off, V33).
    assert_eq!(t.selection, v1.terminal.selection);
}

#[test]
fn light_terminal_is_the_section_4_5_palette() {
    let t = Theme::classic(Mode::Light).terminal;
    let hex = |s: &str| Color::parse_hex(s).unwrap();
    assert_eq!(t.background, hex("#FFFFF0"));
    assert_eq!(t.foreground, hex("#0C0A00"));
    assert_eq!(t.cursor, hex("#0C0A00"));
    // Spec 4.5 gives no cursor text; v1's convention is the background.
    assert_eq!(t.cursor_text, t.background);
    assert_eq!(t.selection, hex("#A85A284D"));
    let slots = |c: &AnsiColors| {
        [
            c.black, c.red, c.green, c.yellow, c.blue, c.magenta, c.cyan, c.white,
        ]
    };
    let normal = [
        "#0C0A00", "#A3432A", "#4F6B3C", "#7E5F16", "#3F6274", "#7E4D5C", "#3E6A60", "#555448",
    ];
    let bright = [
        "#79786C", "#8E3A24", "#455E35", "#6E5313", "#375666", "#6E4350", "#365D54", "#3A342A",
    ];
    assert_eq!(slots(&t.normal), normal.map(hex));
    assert_eq!(slots(&t.bright), bright.map(hex));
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
