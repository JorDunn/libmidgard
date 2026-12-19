use super::*;
use crate::resolved::{ResolveOptions, CLASSIC_TOML};
use crate::Mode;
use crate::ThemeFile;

fn rule_warnings<'a>(w: &'a [Warning], id: &str) -> Vec<&'a Warning> {
    w.iter()
        .filter(|w| matches!(w, Warning::Rule { rule, .. } if *rule == id))
        .collect()
}

/// Not an assertion on the built-ins: they may carry warnings (spec 2.6).
/// Run with `--nocapture` to see what they report.
#[test]
fn rules_run_over_all_four_built_in_combinations() {
    for theme in built_ins() {
        let warnings = check(&theme);
        println!(
            "{} {:?}: {} warning(s)",
            theme.id,
            theme.mode,
            warnings.len()
        );
        for w in &warnings {
            println!("  {w}");
            assert!(matches!(w, Warning::Rule { .. }));
        }
    }
}

#[test]
fn a_text_value_below_its_minimum_warns_with_the_rule_and_the_ratio() {
    let mut theme = Theme::classic(Mode::Dark);
    theme.window.text.secondary = theme.window.surface.base; // 1:1
    let warnings = check(&theme);
    let a1 = rule_warnings(&warnings, "A1");
    assert!(!a1.is_empty());
    let text = a1[0].to_string();
    assert!(text.contains("A1"), "{text}");
    assert!(text.contains("text.secondary"), "{text}");
    assert!(text.contains(":1, minimum 4.5:1"), "{text}");
}

#[test]
fn control_text_status_and_focus_rules_each_fire() {
    let mut theme = Theme::index(Mode::Light);
    let g = &mut theme.shell;
    g.control.rest_text = g.control.rest;
    g.interaction.on_active = g.interaction.active;
    g.status.danger = g.surface.base;
    g.control.border = g.surface.base;
    g.interaction.focus = g.surface.base;
    g.category.c1 = g.surface.base;
    let w = check(&theme);
    for rule in ["A2", "A3", "A4", "A5", "A6", "A8"] {
        assert!(!rule_warnings(&w, rule).is_empty(), "{rule} missing");
    }
}

#[test]
fn a_lock_rest_stop_below_the_minimum_warns_with_the_clock_minimum() {
    let mut theme = Theme::classic(Mode::Light);
    assert!(rule_warnings(&check(&theme), "A12").is_empty());
    theme.shell.scrim.lock_rest.stops[1].color.a = 5;
    let warnings = check(&theme);
    let a12 = rule_warnings(&warnings, "A12");
    assert_eq!(a12.len(), 1);
    let text = a12[0].to_string();
    assert!(text.contains("scrim.lock_rest[1]"), "{text}");
    assert!(text.contains("minimum 3:1"), "{text}");
    match a12[0] {
        Warning::Rule { measured, .. } => assert!(*measured < 3.0),
        _ => unreachable!(),
    }
}

#[test]
fn lock_rest_at_the_spec_minimum_passes() {
    // Spec 4.4: Classic needs byte 111 (0.436); byte 110 fails.
    let mut theme = Theme::classic(Mode::Dark);
    theme.shell.scrim.lock_rest.stops[0].color.a = 111;
    assert!(rule_warnings(&check(&theme), "A12").is_empty());
    theme.shell.scrim.lock_rest.stops[0].color.a = 110;
    assert_eq!(rule_warnings(&check(&theme), "A12").len(), 1);
}

#[test]
fn a_boot_scrim_below_4_5_warns() {
    let mut theme = Theme::index(Mode::Dark);
    theme.shell.scrim.boot.a = 10;
    let w = check(&theme);
    let a12 = rule_warnings(&w, "A12");
    assert_eq!(a12.len(), 1);
    assert!(a12[0].to_string().contains("minimum 4.5:1"));
}

#[test]
fn geometry_type_and_delta_e_rules_fire() {
    let mut theme = Theme::index(Mode::Light);
    theme.geometry.stroke.ring = 1.0;
    theme.geometry.stroke.window_border = 1.0;
    theme.typography.roles.bar.size = 12.0;
    theme.typography.roles.meta.size = 10.0;
    theme.shell.status.success = theme.shell.status.info;
    theme.shell.category.c2 = theme.shell.category.c1;
    theme.terminal.foreground = theme.terminal.background;
    theme.terminal.bright.red = theme.terminal.background;
    let w = check(&theme);
    assert_eq!(rule_warnings(&w, "A9").len(), 2);
    assert_eq!(rule_warnings(&w, "A10").len(), 2); // bar (13 px) and meta (11 px)
    assert!(!rule_warnings(&w, "A11").is_empty());
    assert!(!rule_warnings(&w, "A13").is_empty());
    assert_eq!(rule_warnings(&w, "A14").len(), 2);
}

#[test]
fn a_ground_shared_by_both_contexts_is_checked_once() {
    let mut theme = Theme::index(Mode::Light);
    assert_eq!(theme.shell, theme.window);
    theme.shell.text.primary = theme.shell.surface.base;
    theme.window.text.primary = theme.window.surface.base;
    let once = rule_warnings(&check(&theme), "A1").len();
    theme.window.surface.base = Color::rgb(1, 2, 3); // now two grounds
    theme.window.text.primary = Color::rgb(1, 2, 3);
    assert!(rule_warnings(&check(&theme), "A1").len() > once);
}

#[test]
fn a_theme_that_fails_the_rules_still_loads_and_resolves() {
    // Index text at the surface colour: unreadable, but only advisory.
    let edited = CLASSIC_TOML.replace(
        "[grounds.paper.text]\nprimary = \"@ink\"",
        "[grounds.paper.text]\nprimary = \"@ivory\"",
    );
    assert_ne!(edited, CLASSIC_TOML);
    let file = ThemeFile::from_toml_str(&edited).expect("loads");
    let theme = Theme::resolve(
        &file,
        ResolveOptions {
            mode: Mode::Light,
            reduce_motion: false,
        },
    )
    .expect("resolves");
    assert!(!rule_warnings(&check(&theme), "A1").is_empty());
}

#[test]
fn an_active_colour_below_3_to_1_on_base_warns_a7() {
    let mut theme = Theme::index(Mode::Light);
    theme.shell.interaction.active = theme.shell.surface.base;
    let w = check(&theme);
    let a7 = rule_warnings(&w, "A7");
    assert_eq!(a7.len(), 1);
    let text = a7[0].to_string();
    assert!(
        text.contains("interaction.active on surface.base"),
        "{text}"
    );
    assert!(text.contains("1.00:1, minimum 3:1"), "{text}");
}

fn mentions_selection(w: &[Warning]) -> usize {
    rule_warnings(w, "A5")
        .iter()
        .filter(|w| w.to_string().contains("on interaction.selection"))
        .count()
}

#[test]
fn a_ring_offset_at_or_below_zero_measures_focus_on_selection() {
    let theme = Theme::classic(Mode::Light);
    assert_eq!(theme.geometry.stroke.ring_offset, -2.0);
    // Classic: focus and selection are the same terracotta.
    assert_eq!(
        theme.shell.interaction.focus,
        theme.shell.interaction.selection
    );
    assert_eq!(mentions_selection(&check(&theme)), 2); // shell and window

    let mut theme = Theme::index(Mode::Light);
    theme.geometry.stroke.ring_offset = 0.0;
    theme.shell.interaction.focus = theme.shell.interaction.selection;
    assert_eq!(mentions_selection(&check(&theme)), 1);
}

#[test]
fn a_positive_ring_offset_skips_the_selection_clause() {
    let mut theme = Theme::index(Mode::Light);
    assert_eq!(theme.geometry.stroke.ring_offset, 2.0);
    theme.shell.interaction.focus = theme.shell.interaction.selection;
    assert_eq!(mentions_selection(&check(&theme)), 0);
}

#[test]
fn a_bar_size_under_11_px_warns_a10_once() {
    let mut theme = Theme::index(Mode::Light);
    theme.typography.roles.bar.size = 10.0;
    assert_eq!(rule_warnings(&check(&theme), "A10").len(), 1);
}
