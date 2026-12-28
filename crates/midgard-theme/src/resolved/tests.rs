//! Tests for resolving a theme file into a [`Theme`]: required roles,
//! derived roles, scrims, motion under reduced motion, and the fixed
//! constants.

use super::*;
use crate::{Color, Warning};

/// Only what a theme must write: every required role and value, no
/// derived role, no scrim alpha, no motif. Each color is distinct so a
/// derivation that reads the wrong role shows up.
const MINIMAL: &str = r##"
schema = 2
id = "minimal"
name = "Minimal"
default_mode = "light"

[families]
ui = "Sans"
display = "Serif"
mono = "Mono"

[palette]
ink = "#0C0A00"
ivory = "#FFFFF0"

[grounds.day.surface]
base = "@ivory"

[grounds.day.text]
primary = "#101010"
secondary = "#202020"
tertiary = "#303030"
disabled = "#A0A0A0"

[grounds.day.rule]
hairline = "#E0E0E0"
strong = "#111111"

[grounds.day.fill]
subtle = "@ink/0.04"
default = "@ink/0.08"
strong = "@ink/0.14"
track = "#DDDDDD"

[grounds.day.control]
rest = "#F0E0D0"
rest_text = "#0A0B0C"
border = "#808080"

[grounds.day.interaction]
focus = "#A85A28"
active = "#A85A28"
on_active = "#FFFFF0"
accent_text = "#8C491A"

[grounds.day.status]
info = "#3F6E94"
success = "#4F7046"
warning = "#8A6416"
danger = "#A93A30"

[grounds.day.category]
c1 = "#7A8A5E"
c2 = "#5E7A8A"
c3 = "#9E6B7A"

[grounds.day.scrim]
tint = "@ink"

[grounds.day.elevation.popover]
shadow = "none"
outline = "#E0E0E0"
[grounds.day.elevation.overlay]
shadow = { color = "@ink/0.5", y = 12, blur = 32 }
outline = "none"
[grounds.day.elevation.window]
shadow = "none"
outline = "none"

[grounds.night]
extends = "day"

[grounds.night.surface]
base = "@ink"

[grounds.night.control]
rest = "none"

[grounds.glass]
extends = "day"

[grounds.glass.control]
rest = "@ivory/0.12"

[modes.light]
shell = "night"
window = "day"
terminal = "t"

[modes.dark]
shell = "night"
window = "glass"
terminal = "t"

[type.clock]
family = "display"
size = 168
weight = 400
[type.title]
family = "display"
size = 44
weight = 400
[type.heading]
family = "display"
size = 22
weight = 400
[type.dialog_title]
family = "display"
size = 24
weight = 400
[type.section]
family = "display"
size = 20
weight = 400
[type.input_large]
family = "ui"
size = 22
weight = 400
[type.body]
family = "ui"
size = 13.5
weight = 400
[type.body_strong]
family = "ui"
size = 13.5
weight = 500
[type.bar]
family = "ui"
size = 13
weight = 500
[type.secondary]
family = "ui"
size = 12.5
weight = 400
[type.meta]
family = "ui"
size = 12
weight = 400
[type.label]
family = "mono"
size = 11
weight = 500
[type.keycap]
family = "mono"
size = 11
weight = 500
[type.code]
family = "mono"
size = 12.5
weight = 400
[type.date]
family = "ui"
size = 22
weight = 400
[type.metrics]
line_height = 1.25

[geometry.radius]
control = 999
row = 999
checkbox = 7
knob = 999
tile = 13
inset = 20
card = 26
popover = 30
popover_wide = 34
window = 24
selection = 6
indicator = 999
avatar = 999

[geometry.stroke]
hairline = 1
rule_strong = 1
ring = 2
ring_offset = -2
window_border = 2
control_border = 0
checkbox_border = 2
icon = 2.75

[motion]
hover = { duration = 140, easing = "ease" }
popover = { duration = 160, easing = "ease-out", travel = 6, scale = 0.985 }
wake = { duration = 450, easing = "ease", scale = 0.97 }
toast_in = { duration = 350, easing = "ease-out" }
toast_out = { duration = 1000, easing = "linear" }
flash = { duration = 150, easing = "linear" }

[terminals.t]
background = "#0C0A00"
foreground = "#E8E0CE"
cursor = "#FFFFF0"
cursor_text = "#0C0A00"
selection = "#C671394D"
normal = { black = "#0C0A00", red = "#C05B3C", green = "#7A8A5E", yellow = "#C69139", blue = "#62808F", magenta = "#9E6B7A", cyan = "#6E9188", white = "#E8E0CE" }
bright = { black = "#3A342A", red = "#E07A57", green = "#9CB077", yellow = "#E0B25C", blue = "#7C9CAE", magenta = "#C08A99", cyan = "#8FB3A8", white = "#FFFFF0" }
"##;

/// Every optional value written out too: every derived role, every scrim
/// alpha, tracking, case and the motifs. Used to show that written values
/// win over derivations, and as the schema drift guard: it sets every key
/// the schema knows except `extends` (which needs a parent).
fn full() -> String {
    let extra = r##"
[grounds.day.surface]
base = "@ivory"
raised = "#FAFAFA"
sunken = "#F1F1F1"

[grounds.day.text]
primary = "#101010"
secondary = "#202020"
tertiary = "#303030"
placeholder = "#404040"
disabled = "#A0A0A0"

[grounds.day.control]
rest = "#F0E0D0"
rest_text = "#0A0B0C"
rest_hover = "#E1E1E1"
rest_pressed = "#E2E2E2"
border = "#808080"

[grounds.day.interaction]
focus = "#A85A28"
active = "#A85A28"
on_active = "#FFFFF0"
active_hover = "#B1B1B1"
active_pressed = "#B2B2B2"
selection = "#B3B3B3"
on_selection = "#B4B4B4"
text_highlight = "#B5B5B5"
on_text_highlight = "#B6B6B6"
accent_text = "#8C491A"

[grounds.day.status]
info = "#3F6E94"
success = "#4F7046"
warning = "#8A6416"
danger = "#A93A30"
on_info = "#C1C1C1"
on_success = "#C2C2C2"
on_warning = "#C3C3C3"
on_danger = "#C4C4C4"

[grounds.day.scrim]
tint = "@ink"
boot = 0.1
shutdown = 0.2
lock_awake = 0.3
launcher = 0.4
overview = 0.5
capture = 0.6
modal = 0.7
canvas = 0.8
translucent_panel = 0.9
lock_rest = [0.4, 0.5, 0.6]

[motifs]
section_mark = "§"
label_case = "upper"
"##;
    // Replace the minimal tables the extra block rewrites in full.
    let mut base = MINIMAL.to_string();
    for table in [
        "[grounds.day.surface]\nbase = \"@ivory\"\n",
        "[grounds.day.text]\nprimary = \"#101010\"\nsecondary = \"#202020\"\ntertiary = \"#303030\"\ndisabled = \"#A0A0A0\"\n",
        "[grounds.day.control]\nrest = \"#F0E0D0\"\nrest_text = \"#0A0B0C\"\nborder = \"#808080\"\n",
        "[grounds.day.interaction]\nfocus = \"#A85A28\"\nactive = \"#A85A28\"\non_active = \"#FFFFF0\"\naccent_text = \"#8C491A\"\n",
        "[grounds.day.status]\ninfo = \"#3F6E94\"\nsuccess = \"#4F7046\"\nwarning = \"#8A6416\"\ndanger = \"#A93A30\"\n",
        "[grounds.day.scrim]\ntint = \"@ink\"\n",
    ] {
        assert!(base.contains(table), "fixture drifted: {table}");
        base = base.replace(table, "");
    }
    base = base.replace(
        "[type.label]\nfamily = \"mono\"\nsize = 11\nweight = 500\n",
        "[type.label]\nfamily = \"mono\"\nsize = 11\nweight = 500\ntracking = 0.12\ncase = \"upper\"\n",
    );
    base = base.replace(
        "name = \"Minimal\"\n",
        "name = \"Minimal\"\ndescription = \"Every key\"\n",
    );
    base + extra
}

fn file(s: &str) -> ThemeFile {
    ThemeFile::from_toml_str(s).expect("fixture loads")
}

fn light() -> ResolveOptions {
    ResolveOptions {
        mode: Mode::Light,
        reduce_motion: false,
    }
}

fn resolve(s: &str, opts: ResolveOptions) -> Theme {
    Theme::resolve(&file(s), opts).expect("fixture resolves")
}

fn hex(s: &str) -> Color {
    Color::parse_hex(s).unwrap()
}

const INK: Color = Color::rgb(0x0C, 0x0A, 0x00);
const IVORY: Color = Color::rgb(0xFF, 0xFF, 0xF0);

// ---- The acceptance check ----------------------------------------------

#[test]
fn a_minimal_file_resolves_with_every_derived_role_following_its_rule() {
    let t = resolve(MINIMAL, light());
    let g = t.window; // "day"

    // Surfaces: raised is base; sunken is fill.subtle over base.
    assert_eq!(g.surface.base, IVORY);
    assert_eq!(g.surface.raised, g.surface.base);
    assert_eq!(g.surface.sunken, g.fill.subtle.over(g.surface.base));
    assert_eq!(g.surface.sunken.a, 255, "composited over an opaque base");

    // Text: placeholder is tertiary.
    assert_eq!(g.text.placeholder, g.text.tertiary);
    assert_eq!(g.text.placeholder, hex("#303030"));

    // Controls: hover and pressed are fill.subtle and fill.default over
    // the opaque rest, composited (opaque results).
    assert_eq!(g.control.rest_hover, g.fill.subtle.over(g.control.rest));
    assert_eq!(g.control.rest_pressed, g.fill.default.over(g.control.rest));
    assert_eq!(g.control.rest_hover.a, 255);
    assert_ne!(g.control.rest_hover, g.control.rest);

    // Interaction: on_active at 0.07 and 0.12 over active (bytes 18, 31).
    let i = g.interaction;
    assert_eq!(i.active_hover, i.on_active.with_alpha(18).over(i.active));
    assert_eq!(i.active_pressed, i.on_active.with_alpha(31).over(i.active));
    assert_eq!(i.selection, i.active);
    assert_eq!(i.on_selection, i.on_active);
    // selection at 0.30: 0.30 × 255 = 76.5, rounds to 77.
    assert_eq!(i.text_highlight, i.selection.with_alpha(77));
    assert_eq!(i.on_text_highlight, g.text.primary);

    // Status: every on_<status> is surface.base.
    for on in [
        g.status.on_info,
        g.status.on_success,
        g.status.on_warning,
        g.status.on_danger,
    ] {
        assert_eq!(on, g.surface.base);
    }

    // Scrims: the tint at the v1 ladder, lock_rest flat at 0.55.
    let s = g.scrim;
    assert_eq!(s.tint, INK);
    for (scrim, alpha) in [
        (s.boot, 0.78),
        (s.shutdown, 0.88),
        (s.lock_awake, 0.62),
        (s.launcher, 0.52),
        (s.overview, 0.55),
        (s.capture, 0.62),
        (s.modal, 0.62),
        (s.canvas, 0.55),
        (s.translucent_panel, 0.60),
    ] {
        assert_eq!(scrim, INK.with_alpha((alpha * 255.0f64).round() as u8));
    }
    assert_eq!(s.lock_rest.angle_deg, 180.0);
    for (stop, position) in s.lock_rest.stops.iter().zip([0.0, 0.34, 1.0]) {
        assert_eq!(stop.color, INK.with_alpha(140)); // 0.55 × 255 = 140.25
        assert_eq!(stop.position, position);
    }

    // Motifs default to no mark and labels as written.
    assert_eq!(t.motifs.section_mark, "");
    assert_eq!(t.motifs.label_case, Case::None);
}

#[test]
fn a_transparent_rest_hovers_through_the_bare_fill_steps() {
    // `night` has rest = "none": hover and pressed are the fill steps.
    let g = resolve(MINIMAL, light()).shell;
    assert_eq!(g.control.rest.a, 0);
    assert_eq!(g.control.rest_hover, g.fill.subtle);
    assert_eq!(g.control.rest_pressed, g.fill.default);
}

#[test]
fn a_translucent_rest_hovers_deeper_than_it_rests() {
    // `glass` has rest = ivory 0.12; layering the ink steps over it gives
    // a translucent result more opaque than the rest fill.
    let dark = ResolveOptions {
        mode: Mode::Dark,
        reduce_motion: false,
    };
    let g = resolve(MINIMAL, dark).window;
    assert_eq!(g.control.rest_hover, g.fill.subtle.over(g.control.rest));
    assert!(g.control.rest_hover.a > g.control.rest.a);
    assert!(g.control.rest_pressed.a > g.control.rest_hover.a);
    assert!(g.control.rest_pressed.a < 255);
}

#[test]
fn derived_roles_follow_their_own_ground() {
    // `night` only changes surface.base, so its sunken and on_<status>
    // follow the new base, not day's.
    let g = resolve(MINIMAL, light()).shell;
    assert_eq!(g.surface.base, INK);
    assert_eq!(g.surface.raised, INK);
    assert_eq!(g.surface.sunken, g.fill.subtle.over(INK));
    assert_eq!(g.status.on_danger, INK);
}

#[test]
fn written_values_win_over_every_derivation() {
    let t = resolve(&full(), light());
    let g = t.window;
    assert_eq!(g.surface.raised, hex("#FAFAFA"));
    assert_eq!(g.surface.sunken, hex("#F1F1F1"));
    assert_eq!(g.text.placeholder, hex("#404040"));
    assert_eq!(g.control.rest_hover, hex("#E1E1E1"));
    assert_eq!(g.control.rest_pressed, hex("#E2E2E2"));
    let i = g.interaction;
    assert_eq!(
        [
            i.active_hover,
            i.active_pressed,
            i.selection,
            i.on_selection,
            i.text_highlight,
            i.on_text_highlight
        ],
        ["#B1B1B1", "#B2B2B2", "#B3B3B3", "#B4B4B4", "#B5B5B5", "#B6B6B6"].map(hex)
    );
    let s = g.status;
    assert_eq!(
        [s.on_info, s.on_success, s.on_warning, s.on_danger],
        ["#C1C1C1", "#C2C2C2", "#C3C3C3", "#C4C4C4"].map(hex)
    );
    assert_eq!(g.scrim.boot, INK.with_alpha(26)); // 0.1 × 255 = 25.5
    assert_eq!(g.scrim.translucent_panel, INK.with_alpha(230)); // 229.5
    let alphas: Vec<u8> = g.scrim.lock_rest.stops.iter().map(|s| s.color.a).collect();
    assert_eq!(alphas, [102, 128, 153]); // 0.4, 0.5, 0.6
    assert_eq!(t.motifs.section_mark, "§");
    assert_eq!(t.motifs.label_case, Case::Upper);
    assert_eq!(t.typography.roles.label.tracking, 0.12);
    assert_eq!(t.typography.roles.label.case, Case::Upper);
}

// ---- Required values -----------------------------------------------------

fn missing(edit: impl FnOnce(&mut ThemeFile)) -> String {
    let mut f = file(MINIMAL);
    edit(&mut f);
    match Theme::resolve(&f, light()) {
        Err(ThemeError::MissingKey { path }) => path,
        other => panic!("expected MissingKey, got {other:?}"),
    }
}

fn day(f: &mut ThemeFile) -> &mut schema::Ground {
    f.grounds.get_mut("day").unwrap()
}

#[test]
fn a_missing_required_role_is_refused_with_its_path() {
    assert_eq!(
        missing(|f| day(f).surface.base = None),
        "grounds.day.surface.base"
    );
    assert_eq!(
        missing(|f| day(f).text.disabled = None),
        "grounds.day.text.disabled"
    );
    assert_eq!(
        missing(|f| day(f).fill.track = None),
        "grounds.day.fill.track"
    );
    assert_eq!(
        missing(|f| day(f).control.border = None),
        "grounds.day.control.border"
    );
    assert_eq!(
        missing(|f| day(f).interaction.focus = None),
        "grounds.day.interaction.focus"
    );
    assert_eq!(
        missing(|f| day(f).status.danger = None),
        "grounds.day.status.danger"
    );
    assert_eq!(
        missing(|f| day(f).category.c3 = None),
        "grounds.day.category.c3"
    );
    assert_eq!(
        missing(|f| day(f).scrim.tint = None),
        "grounds.day.scrim.tint"
    );
    assert_eq!(
        missing(|f| day(f).elevation.window = None),
        "grounds.day.elevation.window"
    );
    assert_eq!(
        missing(|f| day(f).elevation.overlay.as_mut().unwrap().outline = None),
        "grounds.day.elevation.overlay.outline"
    );
}

#[test]
fn missing_type_geometry_motion_or_terminal_values_are_refused() {
    assert_eq!(
        missing(|f| f.typography.dialog_title = None),
        "type.dialog_title"
    );
    assert_eq!(
        missing(|f| f.typography.bar.as_mut().unwrap().weight = None),
        "type.bar.weight"
    );
    assert_eq!(
        missing(|f| f.typography.metrics = None),
        "type.metrics.line_height"
    );
    assert_eq!(
        missing(|f| f.geometry.stroke.ring = None),
        "geometry.stroke.ring"
    );
    assert_eq!(
        missing(|f| f.geometry.radius.avatar = None),
        "geometry.radius.avatar"
    );
    assert_eq!(
        missing(|f| f.motion.flash.as_mut().unwrap().easing = None),
        "motion.flash.easing"
    );
    assert_eq!(
        missing(|f| f
            .terminals
            .get_mut("t")
            .unwrap()
            .normal
            .as_mut()
            .unwrap()
            .cyan = None),
        "terminals.t.normal.cyan"
    );
}

#[test]
fn an_unused_ground_is_not_resolved() {
    // Only the grounds the requested mode names must be complete.
    let mut f = file(MINIMAL);
    f.grounds.get_mut("glass").unwrap().surface.base = None;
    // The glass ground extends day in the file, but here it is edited
    // after merging; light mode never reads it.
    assert!(Theme::resolve(&f, light()).is_ok());
    let dark = ResolveOptions {
        mode: Mode::Dark,
        reduce_motion: false,
    };
    assert!(matches!(
        Theme::resolve(&f, dark),
        Err(ThemeError::MissingKey { path }) if path == "grounds.glass.surface.base"
    ));
}

#[test]
fn a_scrim_alpha_outside_zero_to_one_is_refused() {
    for (edit, path) in [
        (
            Box::new(|g: &mut schema::Ground| g.scrim.lock_awake = Some(1.2))
                as Box<dyn Fn(&mut schema::Ground)>,
            "grounds.day.scrim.lock_awake",
        ),
        (
            Box::new(|g: &mut schema::Ground| g.scrim.lock_rest = Some([0.5, -0.1, 0.5])),
            "grounds.day.scrim.lock_rest[1]",
        ),
    ] {
        let mut f = file(MINIMAL);
        edit(day(&mut f));
        match Theme::resolve(&f, light()) {
            Err(ThemeError::InvalidValue { path: p, .. }) => assert_eq!(p, path),
            other => panic!("expected InvalidValue, got {other:?}"),
        }
    }
}

/// Text drawn at such a size or line height panics or never returns.
const UNUSABLE: [f32; 5] = [0.0, -4.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY];

fn invalid(f: &ThemeFile) -> String {
    match Theme::resolve(f, light()) {
        Err(ThemeError::InvalidValue { path, .. }) => path,
        other => panic!("expected InvalidValue, got {other:?}"),
    }
}

#[test]
fn an_unusable_text_size_is_refused_with_its_key() {
    for size in UNUSABLE {
        let mut f = file(MINIMAL);
        f.typography.bar.as_mut().unwrap().size = Some(size);
        assert_eq!(invalid(&f), "type.bar.size", "{size}");
    }
}

#[test]
fn an_unusable_line_height_is_refused_with_its_key() {
    for line_height in UNUSABLE {
        let mut f = file(MINIMAL);
        f.typography.metrics.as_mut().unwrap().line_height = Some(line_height);
        assert_eq!(invalid(&f), "type.metrics.line_height", "{line_height}");
    }
}

#[test]
fn every_text_size_is_limited_to_200_px() {
    let mut f = file(MINIMAL);
    f.typography.clock.as_mut().unwrap().size = Some(200.0);
    let theme = Theme::resolve(&f, light()).expect("200 px is allowed");
    assert_eq!(theme.typography.role(TypeRole::Clock).size, 200.0);

    for role in [TypeRole::Clock, TypeRole::Meta, TypeRole::Date] {
        let mut f = file(MINIMAL);
        let written = match role {
            TypeRole::Clock => &mut f.typography.clock,
            TypeRole::Meta => &mut f.typography.meta,
            _ => &mut f.typography.date,
        };
        written.as_mut().unwrap().size = Some(200.01);
        match Theme::resolve(&f, light()) {
            Err(ThemeError::InvalidValue { path, reason }) => {
                assert_eq!(path, format!("type.{}.size", role.key()));
                assert!(reason.contains("200 px"), "{reason}");
            }
            other => panic!("expected InvalidValue, got {other:?}"),
        }
    }
}

/// The limit is for text sizes. The line height is a ratio.
#[test]
fn the_line_height_has_no_200_limit() {
    let mut f = file(MINIMAL);
    f.typography.metrics.as_mut().unwrap().line_height = Some(201.0);
    Theme::resolve(&f, light()).expect("no upper limit");
}

// ---- Numbers a renderer cannot draw (issue #238) ------------------------

/// The path of the refusal after `edit`, which gets the whole file.
fn refused(edit: impl FnOnce(&mut ThemeFile)) -> String {
    let mut f = file(MINIMAL);
    edit(&mut f);
    invalid(&f)
}

#[test]
fn an_unusable_radius_is_refused_with_its_key() {
    for value in [-1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        for key in [
            "control",
            "row",
            "checkbox",
            "knob",
            "tile",
            "inset",
            "card",
            "popover",
            "popover_wide",
            "window",
            "selection",
            "indicator",
            "avatar",
        ] {
            let path = refused(|f| *radius_mut(&mut f.geometry.radius, key) = Some(value));
            assert_eq!(path, format!("geometry.radius.{key}"), "{value}");
        }
    }
}

fn radius_mut<'a>(r: &'a mut schema::Radius, key: &str) -> &'a mut Option<f32> {
    match key {
        "control" => &mut r.control,
        "row" => &mut r.row,
        "checkbox" => &mut r.checkbox,
        "knob" => &mut r.knob,
        "tile" => &mut r.tile,
        "inset" => &mut r.inset,
        "card" => &mut r.card,
        "popover" => &mut r.popover,
        "popover_wide" => &mut r.popover_wide,
        "window" => &mut r.window,
        "selection" => &mut r.selection,
        "indicator" => &mut r.indicator,
        "avatar" => &mut r.avatar,
        other => panic!("no radius {other}"),
    }
}

/// Renderers cut a radius to half of the widget, so no size is too large.
#[test]
fn a_zero_or_very_large_radius_loads() {
    for value in [0.0, 999.0, 1e30, f32::MAX] {
        let mut f = file(MINIMAL);
        f.geometry.radius.avatar = Some(value);
        let theme = Theme::resolve(&f, light()).expect("the radius is usable");
        assert_eq!(theme.geometry.radius.avatar, value);
    }
}

fn stroke_mut<'a>(s: &'a mut schema::Stroke, key: &str) -> &'a mut Option<f32> {
    match key {
        "hairline" => &mut s.hairline,
        "rule_strong" => &mut s.rule_strong,
        "ring" => &mut s.ring,
        "ring_offset" => &mut s.ring_offset,
        "window_border" => &mut s.window_border,
        "control_border" => &mut s.control_border,
        "checkbox_border" => &mut s.checkbox_border,
        other => panic!("no stroke {other}"),
    }
}

#[test]
fn a_stroke_outside_its_limit_is_refused_with_its_key() {
    for value in [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1000.5,
        -1000.5,
        3e38,
    ] {
        for key in [
            "hairline",
            "rule_strong",
            "ring",
            "ring_offset",
            "window_border",
            "control_border",
            "checkbox_border",
        ] {
            let path = refused(|f| *stroke_mut(&mut f.geometry.stroke, key) = Some(value));
            assert_eq!(path, format!("geometry.stroke.{key}"), "{value}");
        }
    }
}

/// A negative stroke draws nothing and a negative ring offset draws the ring
/// inside, so both still load. The icon stroke is clamped where it is drawn.
#[test]
fn an_unusual_but_drawable_stroke_loads() {
    let mut f = file(MINIMAL);
    f.geometry.stroke.hairline = Some(-1.0);
    f.geometry.stroke.ring = Some(1000.0);
    f.geometry.stroke.ring_offset = Some(-1000.0);
    f.geometry.stroke.icon = Some(f32::INFINITY);
    let theme = Theme::resolve(&f, light()).expect("the strokes are usable");
    assert_eq!(theme.geometry.stroke.ring_offset, -1000.0);
}

/// The overlay shadow of the light ground, set to `y` and `blur`.
fn with_shadow(y: f32, blur: f32) -> ThemeFile {
    let mut f = file(MINIMAL);
    let overlay = day(&mut f).elevation.overlay.as_mut().unwrap();
    overlay.shadow = Some(schema::Shadow::Drop {
        color: INK,
        y,
        blur,
    });
    f
}

#[test]
fn a_shadow_outside_its_limits_is_refused_with_its_key() {
    for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1000.5, -1000.5] {
        assert_eq!(
            invalid(&with_shadow(value, 8.0)),
            "grounds.day.elevation.overlay.shadow.y",
            "{value}"
        );
    }
    for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 200.5, -200.5] {
        assert_eq!(
            invalid(&with_shadow(4.0, value)),
            "grounds.day.elevation.overlay.shadow.blur",
            "{value}"
        );
    }
    for (y, blur) in [(1000.0, 200.0), (-1000.0, 0.0), (0.0, -200.0)] {
        Theme::resolve(&with_shadow(y, blur), light()).expect("the shadow is usable");
    }
}

/// A renderer multiplies the text size by the line height. A huge product
/// panics it.
#[test]
fn a_text_size_or_line_height_outside_its_limits_is_refused() {
    for tiny in [1e-45, 0.001, 0.999] {
        let size = refused(|f| f.typography.body.as_mut().unwrap().size = Some(tiny));
        assert_eq!(size, "type.body.size", "{tiny}");
    }
    for value in [1e-45, 1e-30, 1000.5, 1e30, 3e38] {
        let line_height =
            refused(|f| f.typography.metrics.as_mut().unwrap().line_height = Some(value));
        assert_eq!(line_height, "type.metrics.line_height", "{value}");
    }
    let mut f = file(MINIMAL);
    f.typography.body.as_mut().unwrap().size = Some(200.0);
    f.typography.metrics.as_mut().unwrap().line_height = Some(1000.0);
    Theme::resolve(&f, light()).expect("the text is usable");
}

#[test]
fn a_refused_text_size_names_both_limits() {
    for size in [f32::NAN, 0.0, -4.0] {
        let mut f = file(MINIMAL);
        f.typography.body.as_mut().unwrap().size = Some(size);
        match Theme::resolve(&f, light()) {
            Err(ThemeError::InvalidValue { reason, .. }) => {
                assert_eq!(reason, format!("{size} is not a number from 1 to 200 px"));
            }
            other => panic!("expected InvalidValue, got {other:?}"),
        }
    }
}

/// Every role at `size`, so that one product decides.
fn with_lines(size: f32, line_height: f32) -> ThemeFile {
    let mut f = file(MINIMAL);
    let t = &mut f.typography;
    for role in [
        &mut t.clock,
        &mut t.title,
        &mut t.heading,
        &mut t.dialog_title,
        &mut t.section,
        &mut t.input_large,
        &mut t.body,
        &mut t.body_strong,
        &mut t.bar,
        &mut t.secondary,
        &mut t.meta,
        &mut t.label,
        &mut t.keycap,
        &mut t.code,
        &mut t.date,
    ] {
        role.as_mut().unwrap().size = Some(size);
    }
    t.metrics.as_mut().unwrap().line_height = Some(line_height);
    f
}

/// A text editor moves by a page with a division by the line height, cut to
/// a whole number of px. A line under 1 px high makes that a division by
/// zero.
#[test]
fn a_line_under_1_px_high_is_refused() {
    // The last number below 1 and the first at it, as `f32` computes them.
    let below = 1.0_f32.next_down();
    for (size, line_height) in [(14.0, 0.07), (1.0, below), (200.0, 0.004_99)] {
        assert_eq!(
            invalid(&with_lines(size, line_height)),
            "type.metrics.line_height",
            "{size} x {line_height}"
        );
    }
    for (size, line_height) in [(1.0, 1.0), (14.0, 0.072), (200.0, 0.005)] {
        Theme::resolve(&with_lines(size, line_height), light()).expect("a line of 1 px or more");
    }
}

/// The line height is shared, so one small role is enough.
#[test]
fn a_line_under_1_px_names_the_role_and_both_numbers() {
    let mut f = file(MINIMAL);
    f.typography.meta.as_mut().unwrap().size = Some(2.0);
    f.typography.metrics.as_mut().unwrap().line_height = Some(0.25);
    match Theme::resolve(&f, light()) {
        Err(ThemeError::InvalidValue { path, reason }) => {
            assert_eq!(path, "type.metrics.line_height");
            assert_eq!(
                reason,
                "0.25 makes a line of type.meta (size 2) 0.5 px high, under 1 px"
            );
        }
        other => panic!("expected InvalidValue, got {other:?}"),
    }
}

/// `travel` and `scale` of the popover transition.
fn with_popover(travel: f32, scale: f32) -> ThemeFile {
    let mut f = file(MINIMAL);
    let popover = f.motion.popover.as_mut().unwrap();
    popover.travel = Some(travel);
    popover.scale = Some(scale);
    f
}

#[test]
fn a_travel_or_scale_outside_its_limit_is_refused_with_its_key() {
    for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1000.5, -1000.5] {
        assert_eq!(
            invalid(&with_popover(value, 1.0)),
            "motion.popover.travel",
            "{value}"
        );
    }
    for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 10.5, -10.5] {
        assert_eq!(
            invalid(&with_popover(4.0, value)),
            "motion.popover.scale",
            "{value}"
        );
    }
    // Reduced motion drops both values, and the file is refused all the same.
    let reduced = ResolveOptions {
        mode: Mode::Light,
        reduce_motion: true,
    };
    assert!(Theme::resolve(&with_popover(f32::NAN, 1.0), reduced).is_err());
    for (travel, scale) in [(1000.0, 10.0), (-1000.0, 0.0)] {
        Theme::resolve(&with_popover(travel, scale), light()).expect("the motion is usable");
    }
}

#[test]
fn a_small_but_usable_text_size_loads_with_its_warning() {
    let mut f = file(MINIMAL);
    f.typography.meta.as_mut().unwrap().size = Some(1.0);
    let theme = Theme::resolve(&f, light()).expect("a small size is advisory");
    assert!(crate::rules::check(&theme)
        .iter()
        .any(|w| w.to_string().contains("type.meta.size")));
}

// ---- Modes and contexts --------------------------------------------------

#[test]
fn the_mode_picks_each_contexts_ground() {
    let f = file(MINIMAL);
    let light = Theme::resolve(&f, light()).unwrap();
    let dark = Theme::resolve(
        &f,
        ResolveOptions {
            mode: Mode::Dark,
            reduce_motion: false,
        },
    )
    .unwrap();
    assert_eq!(light.mode, Mode::Light);
    assert_eq!(dark.mode, Mode::Dark);
    assert_eq!(light.id, "minimal");
    assert_eq!(light.name, "Minimal");
    // Light: night shell, day window. Dark: night shell, glass window.
    assert_eq!(light.ground(Chrome::Shell), &light.shell);
    assert_eq!(light.ground(Chrome::Window), &light.window);
    assert_eq!(light.shell, dark.shell);
    assert_eq!(light.window.control.rest, hex("#F0E0D0"));
    assert_eq!(
        dark.ground(Chrome::Window).control.rest,
        IVORY.with_alpha(31)
    );
    assert_eq!(light.terminal.normal.blue, hex("#62808F"));
    assert_eq!(light.terminal.selection, hex("#C671394D"));
}

// ---- Type, geometry, elevation -------------------------------------------

#[test]
fn type_roles_resolve_with_tracking_and_case_defaults() {
    let t = resolve(MINIMAL, light()).typography;
    let d = t.role(TypeRole::DialogTitle);
    assert_eq!(
        *d,
        TypeStyle {
            family: FamilyRole::Display,
            size: 24.0,
            weight: 400,
            tracking: 0.0,
            case: Case::None,
        }
    );
    assert_eq!(t.family_name(d.family), "Serif");
    assert_eq!(t.family_name(t.roles.code.family), "Mono");
    assert_eq!(t.line_height, 1.25);
    // Every role name maps to its own field.
    let sizes: Vec<f32> = TypeRole::ALL.iter().map(|r| t.role(*r).size).collect();
    assert_eq!(
        sizes,
        [
            168.0, 44.0, 22.0, 24.0, 20.0, 22.0, 13.5, 13.5, 13.0, 12.5, 12.0, 11.0, 11.0, 12.5,
            22.0
        ]
    );
    assert_eq!(t.role(TypeRole::BodyStrong).weight, 500);
}

#[test]
fn geometry_and_elevation_carry_the_written_values() {
    let t = resolve(MINIMAL, light());
    assert_eq!(t.geometry.radius.checkbox, 7.0);
    assert_eq!(t.geometry.radius.popover_wide, 34.0);
    assert_eq!(t.geometry.stroke.ring_offset, -2.0);
    assert_eq!(t.geometry.stroke.icon, 2.75);
    let e = t.window.elevation;
    assert_eq!(e.popover.shadow, None);
    assert_eq!(e.popover.outline, hex("#E0E0E0"));
    assert_eq!(
        e.overlay.shadow,
        Some(Shadow {
            color: INK.with_alpha(128),
            y: 12.0,
            blur: 32.0
        })
    );
    assert_eq!(e.overlay.outline.a, 0, "outline = none is transparent");
}

// ---- Motion and behaviour ------------------------------------------------

#[test]
fn motion_keeps_the_theme_values_without_reduced_motion() {
    let m = resolve(MINIMAL, light()).motion;
    assert_eq!(
        m.popover,
        Transition {
            duration: 160,
            easing: Easing::EaseOut,
            travel: 6.0,
            scale: 0.985
        }
    );
    assert_eq!(m.wake.scale, 0.97);
    // travel and scale default to none where the theme leaves them out.
    assert_eq!((m.hover.travel, m.hover.scale), (0.0, 1.0));
    assert_eq!(m.breathe, BEHAVIOUR.breathe);
    assert_eq!(
        m.marquee,
        Marquee::Scroll {
            speed: 24.0,
            dwell: 2000
        }
    );
    assert_eq!(m.indeterminate, Indeterminate::Sweep(BEHAVIOUR.boot_rule));
    // 350 + 5000 + 1000, as v1's toast_total.
    assert_eq!(m.toast_total(), 6350);
}

#[test]
fn reduced_motion_zeroes_durations_and_breathes_gentler_never_static() {
    let t = resolve(
        MINIMAL,
        ResolveOptions {
            mode: Mode::Light,
            reduce_motion: true,
        },
    );
    assert!(t.reduce_motion);
    let m = t.motion;
    for (name, tr) in [
        ("hover", m.hover),
        ("popover", m.popover),
        ("wake", m.wake),
        ("toast_in", m.toast_in),
        ("toast_out", m.toast_out),
        ("flash", m.flash),
    ] {
        assert_eq!(tr.duration, 0, "{name}");
        assert_eq!(tr.travel, 0.0, "{name}");
        assert_eq!(tr.scale, 1.0, "{name}");
    }
    // The easing is kept: it is harmless at 0 ms and keeps the type total.
    assert_eq!(m.popover.easing, Easing::EaseOut);
    // The semaphore still breathes, on the gentler curve.
    assert_eq!(
        m.breathe,
        Breathe {
            period: 4800,
            floor: 0.70
        }
    );
    assert!(
        m.breathe.period > 0 && m.breathe.floor < 1.0,
        "never static"
    );
    assert_eq!(m.marquee, Marquee::Truncate);
    assert_eq!(m.indeterminate, Indeterminate::Static);
    // Notification timing is not motion: the rest time is unchanged.
    assert_eq!(m.toast_total(), BEHAVIOUR.toast_idle);
}

#[test]
fn behaviour_constants_match_the_spec() {
    let b = BEHAVIOUR;
    assert_eq!(b.frame, 32);
    assert_eq!(b.toast_idle, 5000);
    assert_eq!(b.toast_max_stack, 3);
    assert!(b.toast_pause_on_hover);
    assert!(!b.urgent_auto_dismiss);
    assert_eq!(
        b.breathe,
        Breathe {
            period: 2400,
            floor: 0.45
        }
    );
    assert_eq!(
        b.breathe_reduced,
        Breathe {
            period: 4800,
            floor: 0.70
        }
    );
    assert_eq!((b.marquee_speed, b.marquee_dwell), (24.0, 2000));
    assert_eq!(
        b.progress,
        Timing {
            duration: 1000,
            easing: Easing::Linear
        }
    );
    assert_eq!(
        b.boot_rule,
        Timing {
            duration: 1800,
            easing: Easing::EaseInOut
        }
    );
}

#[test]
fn sizes_are_the_fixed_constant_with_v1_values() {
    assert_eq!(resolve(MINIMAL, light()).sizes, SIZES);
    // The values v1's `Sizes::default()` shipped for every field that
    // stays, written out so removing v1 cannot move them. The
    // destructuring names every field it checks.
    let v1: [(&str, f32); 69] = [
        ("panel_pill", 40.0),
        ("panel_bar", 48.0),
        ("panel_margin_islands", 20.0),
        ("panel_margin_ledger", 20.0),
        ("island_gap", 10.0),
        ("pill_gap", 8.0),
        ("pill_max_width", 280.0),
        ("dash_height", 16.0),
        ("dash_width_rest", 16.0),
        ("dash_width_focused", 34.0),
        ("dash_width_stub", 10.0),
        ("dash_gap", 5.0),
        ("popover_top", 72.0),
        ("shell_edge_gap", 26.0),
        ("popover_width", 440.0),
        ("popover_padding", 20.0),
        ("notification_centre_width", 460.0),
        ("notification_centre_padding", 20.0),
        ("notification_centre_group_gap", 10.0),
        ("notification_centre_row", 38.0),
        ("notification_centre_card_gap", 4.0),
        ("launcher_width", 640.0),
        ("launcher_tile", 84.0),
        ("launcher_tile_icon", 48.0),
        ("launcher_tile_label", 32.0),
        ("launcher_tile_gap", 16.0),
        ("notification_card_width", 440.0),
        ("list_row", 38.0),
        ("list_row_touch", 48.0),
        ("hit_target_bar", 40.0),
        ("hit_target_touch", 44.0),
        ("icon_bar", 16.0),
        ("icon_row", 16.0),
        ("icon_menu", 19.0),
        ("icon_bare", 32.0),
        ("window_header", 46.0),
        ("window_sidebar", 200.0),
        ("panel_pill_clock", 32.0),
        ("panel_margin_ledger_top", 18.0),
        ("bar_element_gap", 14.0),
        ("bar_cluster_gap", 15.0),
        ("bar_icon_gap", 7.0),
        ("segment_inset", 4.0),
        ("gap_tight", 4.0),
        ("ops_strip", 56.0),
        ("grid_tile", 96.0),
        ("grid_tile_label", 34.0),
        ("grid_tile_gap", 12.0),
        ("menu_width", 250.0),
        ("dialog_width", 380.0),
        ("progress_girth", 6.0),
        ("icon_tile", 36.0),
        ("life_rule", 3.0),
        ("avatar_lock", 88.0),
        ("avatar_glyph", 40.0),
        ("field_lock", 62.0),
        ("lock_stack_gap", 20.0),
        ("popover_separator_gap", 5.0),
        ("track_inset", 4.0),
        ("handle_radius", 5.0),
        ("readout_width", 136.0),
        ("selection_dash_fill", 6.0),
        ("selection_dash_gap", 4.0),
        ("edge_strip", 8.0),
        ("swipe_threshold", 48.0),
        ("tap_tolerance", 10.0),
        ("scrim_blur_launcher", 4.0),
        ("scrim_blur_overview", 6.0),
        ("scrim_blur_modal", 7.0),
    ];
    let Sizes {
        panel_pill,
        panel_bar,
        panel_margin_islands,
        panel_margin_ledger,
        island_gap,
        pill_gap,
        pill_max_width,
        dash_height,
        dash_width_rest,
        dash_width_focused,
        dash_width_stub,
        dash_gap,
        popover_top,
        shell_edge_gap,
        popover_width,
        popover_padding,
        notification_centre_width,
        notification_centre_padding,
        notification_centre_group_gap,
        notification_centre_row,
        notification_centre_card_gap,
        launcher_width,
        launcher_tile,
        launcher_tile_icon,
        launcher_tile_label,
        launcher_tile_gap,
        notification_card_width,
        list_row,
        list_row_touch,
        hit_target_bar,
        hit_target_touch,
        icon_bar,
        icon_row,
        icon_menu,
        icon_bare,
        window_header,
        window_sidebar,
        panel_pill_clock,
        panel_margin_ledger_top,
        bar_element_gap,
        bar_cluster_gap,
        bar_icon_gap,
        segment_inset,
        gap_tight,
        ops_strip,
        grid_tile,
        grid_tile_label,
        grid_tile_gap,
        menu_width,
        dialog_width,
        progress_girth,
        icon_tile,
        life_rule,
        avatar_lock,
        avatar_glyph,
        field_lock,
        lock_stack_gap,
        popover_separator_gap,
        track_inset,
        handle_radius,
        readout_width,
        selection_dash_fill,
        selection_dash_gap,
        edge_strip,
        swipe_threshold,
        tap_tolerance,
        scrim_blur_launcher,
        scrim_blur_overview,
        scrim_blur_modal,
        bare_icon_target,
        tab_min_width,
        tab_max_width,
        split_handle,
        pane_min_width,
        zoom,
        zoom_default,
        tree_indent,
        panel_side_default,
        panel_side_min,
        panel_bottom_default,
        panel_bottom_min,
        meter_width,
        agent_badge_dot,
        agent_tile,
        braid_height,
        braid_span,
        braid_strand,
        braid_strand_focused,
        braid_column,
        braid_column_focused,
        braid_column_beard,
        braid_crossing_gap,
        icon_bar_mark,
        mark_stroke,
        field_height,
        toggle_height,
        toggle_knob,
    } = SIZES;
    // Added since v1, so not in the v1 list above (style guide, "Bare-icon
    // menu").
    assert_eq!(bare_icon_target, 84.0);
    // Added since v1 too (style guide §5, tab widths).
    assert_eq!(tab_min_width, 120.0);
    assert_eq!(tab_max_width, 240.0);
    // And these (style guide §5, split view sizes).
    assert_eq!(split_handle, 8.0);
    assert_eq!(pane_min_width, 240.0);
    // And the tree indent (style guide §5).
    assert_eq!(tree_indent, 20.0);
    // And the docked panel sizes (style guide §5).
    assert_eq!(panel_side_default, 240.0);
    assert_eq!(panel_side_min, 180.0);
    assert_eq!(panel_bottom_default, 220.0);
    assert_eq!(panel_bottom_min, 120.0);
    // And the capacity meter's width in a status bar (style guide §5).
    assert_eq!(meter_width, 96.0);
    // And the toggle and form field sizes (style guide §5).
    assert_eq!(toggle_height, 28.0);
    assert_eq!(toggle_knob, 22.0);
    assert_eq!(field_height, 38.0);
    // And the panel's agent icon sizes (style guide §5).
    assert_eq!(agent_badge_dot, 8.0);
    assert_eq!(agent_tile, 24.0);
    // And the braid and the mark in the bar (style guide §9).
    assert_eq!(braid_height, 16.0);
    assert_eq!(braid_span, 12.4);
    assert_eq!(braid_strand, 2.2);
    assert_eq!(braid_strand_focused, 3.1);
    assert_eq!(braid_column, 19.0);
    assert_eq!(braid_column_focused, 27.0);
    assert_eq!(braid_column_beard, 18.0);
    assert_eq!(braid_crossing_gap, 1.3);
    assert_eq!(icon_bar_mark, 24.0);
    assert_eq!(mark_stroke, 3.5);
    // And the file-view zoom steps (style guide §5, "Zoom steps"), in the
    // order list row, list icon, grid tile, grid label, grid gap, thumbnail.
    assert_eq!(zoom_default, 1);
    assert_eq!(
        zoom.map(|z| (
            [
                z.list_row,
                z.list_icon,
                z.grid_tile,
                z.grid_label,
                z.grid_gap
            ],
            z.thumb_px
        )),
        [
            ([30.0, 16.0, 72.0, 34.0, 8.0], 256),
            ([38.0, 16.0, 96.0, 34.0, 12.0], 256),
            ([44.0, 24.0, 128.0, 34.0, 12.0], 256),
            ([52.0, 32.0, 160.0, 34.0, 16.0], 512),
            ([64.0, 48.0, 224.0, 34.0, 16.0], 512),
        ]
    );
    let now = [
        panel_pill,
        panel_bar,
        panel_margin_islands,
        panel_margin_ledger,
        island_gap,
        pill_gap,
        pill_max_width,
        dash_height,
        dash_width_rest,
        dash_width_focused,
        dash_width_stub,
        dash_gap,
        popover_top,
        shell_edge_gap,
        popover_width,
        popover_padding,
        notification_centre_width,
        notification_centre_padding,
        notification_centre_group_gap,
        notification_centre_row,
        notification_centre_card_gap,
        launcher_width,
        launcher_tile,
        launcher_tile_icon,
        launcher_tile_label,
        launcher_tile_gap,
        notification_card_width,
        list_row,
        list_row_touch,
        hit_target_bar,
        hit_target_touch,
        icon_bar,
        icon_row,
        icon_menu,
        icon_bare,
        window_header,
        window_sidebar,
        panel_pill_clock,
        panel_margin_ledger_top,
        bar_element_gap,
        bar_cluster_gap,
        bar_icon_gap,
        segment_inset,
        gap_tight,
        ops_strip,
        grid_tile,
        grid_tile_label,
        grid_tile_gap,
        menu_width,
        dialog_width,
        progress_girth,
        icon_tile,
        life_rule,
        avatar_lock,
        avatar_glyph,
        field_lock,
        lock_stack_gap,
        popover_separator_gap,
        track_inset,
        handle_radius,
        readout_width,
        selection_dash_fill,
        selection_dash_gap,
        edge_strip,
        swipe_threshold,
        tap_tolerance,
        scrim_blur_launcher,
        scrim_blur_overview,
        scrim_blur_modal,
    ];
    for ((name, want), got) in v1.iter().zip(now) {
        assert_eq!(got, *want, "{name}");
    }
}

#[test]
fn a_tree_level_indents_by_one_row_icon_and_a_tight_gap() {
    // So that a child's chevron lines up under its parent's icon.
    assert_eq!(SIZES.tree_indent, SIZES.icon_row + SIZES.gap_tight);
}

#[test]
fn each_docked_panel_minimum_is_below_its_default() {
    for (name, min, default) in [
        ("side", SIZES.panel_side_min, SIZES.panel_side_default),
        ("bottom", SIZES.panel_bottom_min, SIZES.panel_bottom_default),
    ] {
        assert!(min < default, "{name}: {min} is not below {default}");
    }
}

#[test]
fn a_zoom_step_index_is_clamped_to_the_last_step() {
    let last = SIZES.zoom.len() - 1;
    for (i, step) in SIZES.zoom.iter().enumerate() {
        assert_eq!(SIZES.zoom_step(i), step);
    }
    for i in [last + 1, 100, usize::MAX] {
        assert_eq!(SIZES.zoom_step(i), &SIZES.zoom[last]);
    }
}

#[test]
fn the_default_zoom_step_equals_the_normal_sizes() {
    // The step repeats five sizes as literals; this keeps the two in step.
    let z = SIZES.zoom_step(SIZES.zoom_default);
    assert_eq!(z.list_row, SIZES.list_row);
    assert_eq!(z.list_icon, SIZES.icon_row);
    assert_eq!(z.grid_tile, SIZES.grid_tile);
    assert_eq!(z.grid_label, SIZES.grid_tile_label);
    assert_eq!(z.grid_gap, SIZES.grid_tile_gap);
}

#[test]
fn zoom_steps_never_shrink() {
    for pair in SIZES.zoom.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        assert!(b.list_row >= a.list_row, "{a:?} then {b:?}");
        assert!(b.list_icon >= a.list_icon, "{a:?} then {b:?}");
        assert!(b.grid_tile >= a.grid_tile, "{a:?} then {b:?}");
        assert!(b.grid_label >= a.grid_label, "{a:?} then {b:?}");
        assert!(b.grid_gap >= a.grid_gap, "{a:?} then {b:?}");
        assert!(b.thumb_px >= a.thumb_px, "{a:?} then {b:?}");
    }
}

// ---- The spec's Index file and the drift guard ---------------------------

// The Index file is the shipped `themes/index.toml`, not the spec's prose,
// so editing the spec cannot break a crate test.
fn spec_index() -> String {
    super::INDEX_TOML.to_string()
}

#[test]
fn the_spec_index_file_resolves_in_both_modes() {
    let f = file(&spec_index());
    for mode in [Mode::Light, Mode::Dark] {
        let t = Theme::resolve(
            &f,
            ResolveOptions {
                mode,
                reduce_motion: false,
            },
        )
        .unwrap();
        // Index writes no on_<status>: they derive from base.
        assert_eq!(t.shell.status.on_danger, t.shell.surface.base);
        assert_eq!(t.shell.control.rest_hover, t.shell.fill.subtle);
    }
    let dark = Theme::resolve(
        &f,
        ResolveOptions {
            mode: Mode::Dark,
            reduce_motion: false,
        },
    )
    .unwrap();
    // lock_awake = 0.64 overrides the ladder; 0.64 × 255 = 163.2.
    assert_eq!(dark.shell.scrim.lock_awake.a, 163);
    assert_eq!(dark.motifs.section_mark, "§");
}

#[test]
fn a_file_with_every_key_loads_without_warnings_and_round_trips() {
    // keys.rs and types.rs must list the same keys: an unknown-key
    // warning means keys.rs lacks one, an unequal round trip means
    // types.rs dropped one.
    let f = file(&full());
    assert_eq!(f.warnings(), &[] as &[Warning]);
    let again = file(&f.to_toml_string().unwrap());
    assert_eq!(again.warnings(), &[] as &[Warning]);
    assert_eq!(again, f);
}

#[test]
fn the_built_in_index_theme_resolves_cleanly_in_both_modes() {
    let f = file(super::INDEX_TOML);
    assert_eq!(f.id, "index");
    assert_eq!(f.warnings(), &[] as &[Warning]);
    for mode in [Mode::Light, Mode::Dark] {
        let t = Theme::index(mode);
        assert_eq!(t.mode, mode);
        assert_eq!(t.id, "index");
        assert!(!t.reduce_motion);
    }
    assert_ne!(
        Theme::index(Mode::Light).shell,
        Theme::index(Mode::Dark).shell
    );
}

#[test]
fn the_default_theme_is_index_light() {
    assert_eq!(Theme::default(), Theme::index(Mode::Light));
}

#[test]
fn paddings_are_the_fixed_constant_with_v1_values() {
    // Spec section 3.3: "Paddings stay fixed too", like SIZES.
    // The values v1's `Paddings::default()` shipped.
    assert_eq!(
        super::PADDINGS,
        crate::Paddings {
            pill_button: [6.0, 14.0],
            icon_button: [6.0, 12.0],
            strip: [6.0, 10.0],
            breadcrumb: [4.0, 10.0],
            dialog_button: [10.0, 16.0],
        }
    );
    assert_eq!(crate::PADDINGS, super::PADDINGS);
}
