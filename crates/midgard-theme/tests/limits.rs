//! The limits that an app which edits a theme holds its controls to: each
//! exported constant is the very value that theme resolution or the contrast
//! rules check.

use midgard_theme::schema::Shadow;
use midgard_theme::{
    rules, Mode, ResolveOptions, Theme, ThemeError, ThemeFile, Warning, CLASSIC_TOML, INDEX_TOML,
    MAX_LENGTH, MAX_SCALE, MAX_SHADOW_BLUR, MAX_TEXT_SIZE, MIN_BAR_TEXT_SIZE, MIN_RING_WIDTH,
    MIN_TEXT_SIZE, PILL_RADIUS,
};

/// Index with `edit` applied, resolved in light mode.
fn resolve(edit: impl FnOnce(&mut ThemeFile)) -> Result<Theme, ThemeError> {
    let mut file = ThemeFile::from_toml_str(INDEX_TOML).unwrap();
    edit(&mut file);
    let options = ResolveOptions {
        mode: Mode::Light,
        reduce_motion: false,
    };
    Theme::resolve(&file, options)
}

fn refused_key(edit: impl FnOnce(&mut ThemeFile)) -> String {
    match resolve(edit) {
        Err(ThemeError::InvalidValue { path, .. }) => path,
        other => panic!("expected an invalid value, got {other:?}"),
    }
}

/// The subjects of the warnings that `rule` gives.
fn warned(rule: &str, edit: impl FnOnce(&mut ThemeFile)) -> Vec<String> {
    rules::check(&resolve(edit).unwrap())
        .into_iter()
        .filter_map(|warning| match warning {
            Warning::Rule {
                rule: found,
                subject,
                ..
            } if found == rule => Some(subject),
            _ => None,
        })
        .collect()
}

fn set_text_size(file: &mut ThemeFile, size: f32) {
    file.typography.body.as_mut().unwrap().size = Some(size);
}

#[test]
fn a_text_size_is_refused_outside_its_two_limits() {
    for size in [MIN_TEXT_SIZE, MAX_TEXT_SIZE] {
        assert!(resolve(|f| set_text_size(f, size)).is_ok(), "{size}");
    }
    for size in [MIN_TEXT_SIZE.next_down(), MAX_TEXT_SIZE.next_up(), 0.0] {
        assert_eq!(refused_key(|f| set_text_size(f, size)), "type.body.size");
    }
}

#[test]
fn a_ring_or_window_border_under_its_minimum_loads_with_a_warning() {
    let both = |width: f32| {
        move |f: &mut ThemeFile| {
            f.geometry.stroke.ring = Some(width);
            f.geometry.stroke.window_border = Some(width);
        }
    };
    assert!(warned("A9", both(MIN_RING_WIDTH)).is_empty());
    for width in [MIN_RING_WIDTH.next_down(), 0.0, -1.0] {
        assert_eq!(
            warned("A9", both(width)),
            ["stroke.ring", "stroke.window_border"],
            "{width}"
        );
    }
}

#[test]
fn a_bar_text_size_under_its_minimum_loads_with_a_warning() {
    let bar =
        |size: f32| move |f: &mut ThemeFile| f.typography.bar.as_mut().unwrap().size = Some(size);
    let subject = "type.bar.size".to_string();
    assert!(!warned("A10", bar(MIN_BAR_TEXT_SIZE)).contains(&subject));
    assert!(warned("A10", bar(MIN_BAR_TEXT_SIZE.next_down())).contains(&subject));
}

#[test]
fn a_stroke_shadow_offset_or_travel_is_refused_past_the_longest_length() {
    let stroke = |v| move |f: &mut ThemeFile| f.geometry.stroke.hairline = Some(v);
    let travel = |v| move |f: &mut ThemeFile| f.motion.popover.as_mut().unwrap().travel = Some(v);
    for sign in [1.0, -1.0] {
        let (at, past) = (sign * MAX_LENGTH, sign * MAX_LENGTH.next_up());
        assert!(resolve(stroke(at)).is_ok());
        assert!(resolve(travel(at)).is_ok());
        assert!(resolve(shadow(at, 0.0)).is_ok());
        assert_eq!(refused_key(stroke(past)), "geometry.stroke.hairline");
        assert_eq!(refused_key(travel(past)), "motion.popover.travel");
        assert!(refused_key(shadow(past, 0.0)).ends_with("overlay.shadow.y"));
    }
}

/// Gives the overlay shadow of every ground the offset `y` and `blur`.
fn shadow(y: f32, blur: f32) -> impl FnOnce(&mut ThemeFile) {
    move |f| {
        for ground in f.grounds.values_mut() {
            let level = ground.elevation.overlay.as_mut().unwrap();
            let color = midgard_theme::Color::BLACK;
            level.shadow = Some(Shadow::Drop { color, y, blur });
        }
    }
}

#[test]
fn a_shadow_blur_is_refused_past_its_limit() {
    for sign in [1.0, -1.0] {
        assert!(resolve(shadow(0.0, sign * MAX_SHADOW_BLUR)).is_ok());
        let past = sign * MAX_SHADOW_BLUR.next_up();
        assert!(refused_key(shadow(0.0, past)).ends_with("overlay.shadow.blur"));
    }
}

#[test]
fn a_scale_is_refused_past_its_limit() {
    let scale = |v| move |f: &mut ThemeFile| f.motion.popover.as_mut().unwrap().scale = Some(v);
    for sign in [1.0, -1.0] {
        assert!(resolve(scale(sign * MAX_SCALE)).is_ok());
        let past = sign * MAX_SCALE.next_up();
        assert_eq!(refused_key(scale(past)), "motion.popover.scale");
    }
}

#[test]
fn the_built_in_themes_write_the_pill_radius_for_their_pills() {
    let index = Theme::index(Mode::Light).geometry.radius;
    assert_eq!(index.indicator, PILL_RADIUS);
    let classic = ThemeFile::from_toml_str(CLASSIC_TOML)
        .unwrap()
        .geometry
        .radius;
    for radius in [
        classic.control,
        classic.row,
        classic.knob,
        classic.indicator,
        classic.avatar,
    ] {
        assert_eq!(radius, Some(PILL_RADIUS));
    }
}
