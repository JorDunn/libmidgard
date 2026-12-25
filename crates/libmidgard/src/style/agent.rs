//! The three looks of an agent session in the panel's AI island: the
//! agent's brand icon tinted (`tint`), with a status dot on its corner
//! (`badge`), or on a filled square (`tile`).
//!
//! **For the panel's AI island only.** The maintainer approved the rule on
//! 2026-12-25 (issue #214): the status colors may tint an agent's brand
//! icon or fill its session tile there, and are still never used on
//! controls, buttons, rows or borders. No other surface uses these helpers.
//! Everywhere else a session is [`status_dot`].
//!
//! All three looks map [`SessionStatus`] as [`status_dot`] does, and take
//! the same `breath`: feed it from [`crate::motion::breath`] for the two
//! running states and pass `1.0` for the three settled ones. It is clamped
//! as [`status_dot`] clamps it.
//!
//! The brand icons belong to the panel. Build one with the color from
//! [`tint`], [`badge_icon`] or [`tile_icon`] at `sizes.icon_bar`, then
//! hand it to [`crate::widget::agent_badge`] or
//! [`crate::widget::agent_tile`], which place the dot and size the tile.
//!
//! [`status_dot`]: super::container::status_dot

use iced::widget::container::Style;
use iced::{Background, Border};
use midgard_theme::{Chrome, Color, Theme};

use super::container::SessionStatus;
use crate::convert::ColorExt;

/// The lowest fill opacity of a session tile, at the bottom of a breath.
///
/// A tile carries its icon in the ground color, so the fill cannot fade as
/// far as a dot does: at the breath floor of 0.45 the icon falls to between
/// 1.8:1 and 2.8:1 against it in the built-in themes. From 0.75 up it keeps
/// at least 3:1 in both of them, in both modes. [`tile`] maps the breath
/// onto this range, so a tile and a dot fed the same `breath` stay in step.
pub const TILE_BREATH_FLOOR: f32 = 0.75;

/// Maps a breath in `floor..=1.0`, `floor` being the theme's
/// `motion.breathe.floor`, linearly onto [`TILE_BREATH_FLOOR`]`..=1.0`.
/// Reading the floor from the theme keeps the reduced-motion curve, which
/// starts higher, over the whole range too.
fn tile_breath(t: &Theme, breath: f32) -> f32 {
    let breath = super::clamp_alpha(breath);
    let floor = t.motion.breathe.floor;
    // Both ends are answered first, so a floor of 1.0 or more never divides.
    if breath >= 1.0 {
        1.0
    } else if breath <= floor {
        TILE_BREATH_FLOOR
    } else {
        TILE_BREATH_FLOOR + (1.0 - TILE_BREATH_FLOOR) * (breath - floor) / (1.0 - floor)
    }
}

/// `color` at `breath` opacity, laid over `ground`: an opaque paint, for a
/// mark that sits on an icon and must hide it.
fn over_ground(color: Color, breath: f32, ground: Color) -> iced::Color {
    let alpha = (f32::from(color.a) * breath).round() as u8;
    color.with_alpha(alpha).over(ground).into_iced()
}

/// The `tint` look: the color of the brand icon. The status role of
/// `status` at `breath` opacity; idle is `text.tertiary`. The result is a
/// color, not a style, because an icon takes its tint when it is built.
///
/// For the panel's AI island only (see the [module docs](self)).
///
/// ```no_run
/// use midgard::style::{agent, container::SessionStatus};
/// use midgard::{icon, Chrome, Icon, Theme};
///
/// let t = Theme::default();
/// let color = agent::tint(&t, Chrome::Shell, SessionStatus::Done, 1.0);
/// // `Icon::Play` stands in for the panel's brand icon.
/// let _icon = icon::icon(&t, Icon::Play, t.sizes.icon_bar, color);
/// ```
pub fn tint(t: &Theme, cx: Chrome, status: SessionStatus, breath: f32) -> iced::Color {
    let g = t.ground(cx);
    status
        .role(g)
        .unwrap_or(g.text.tertiary)
        .with_opacity(super::clamp_alpha(breath))
}

/// The `badge` look: the color of the brand icon, `text.primary` in every
/// state. The icon is steady; only the dot says the status and breathes.
///
/// For the panel's AI island only (see the [module docs](self)).
pub fn badge_icon(t: &Theme, cx: Chrome) -> iced::Color {
    t.ground(cx).text.primary.into_iced()
}

/// The `badge` look: the status dot, `sizes.agent_badge_dot` across, at
/// `radius.indicator`. A disc in the status role; idle a ring in
/// `text.tertiary`, `stroke.ring` wide.
///
/// The dot sits on the icon, so its paint is opaque: the breathing color is
/// laid over `surface.base`, and the idle ring is filled with
/// `surface.base`. [`crate::widget::agent_badge`] places it and cuts the
/// [`badge_gap`] around it.
///
/// For the panel's AI island only (see the [module docs](self)).
pub fn badge_dot(
    t: &Theme,
    cx: Chrome,
    status: SessionStatus,
    breath: f32,
) -> impl Fn(&iced::Theme) -> Style + Clone {
    let g = t.ground(cx);
    let breath = super::clamp_alpha(breath);
    let radius = t.geometry.radius.indicator;
    let ground = g.surface.base;
    let (background, border) = match status.role(g) {
        None => (
            ground.into_iced(),
            Border {
                color: over_ground(g.text.tertiary, breath, ground),
                width: t.geometry.stroke.ring,
                radius: radius.into(),
            },
        ),
        Some(fill) => (
            over_ground(fill, breath, ground),
            super::border_none(radius),
        ),
    };
    move |_| Style {
        background: Some(Background::Color(background)),
        border,
        ..Style::default()
    }
}

/// The `badge` look: the ground-colored disc behind the dot, which cuts a
/// gap in the icon so the two shapes stay apart. It is `stroke.ring` wider
/// than the dot on every side.
///
/// For the panel's AI island only (see the [module docs](self)).
pub fn badge_gap(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme) -> Style + Clone {
    let ground = t.ground(cx).surface.base.into_iced();
    let radius = t.geometry.radius.indicator;
    move |_| Style {
        background: Some(Background::Color(ground)),
        border: super::border_none(radius),
        ..Style::default()
    }
}

/// The `tile` look: the session tile, `sizes.agent_tile` square, at
/// `radius.checkbox`, the theme's radius for a small square. (Not
/// `radius.tile`: at 13 in Classic it would turn the tile into a disc, which
/// reads as the semaphore dot.) Filled with the status role; idle an outline in
/// `text.tertiary`, `stroke.ring` wide. The icon on it takes [`tile_icon`].
///
/// The fill breathes over a shallower range than the other looks, from
/// [`TILE_BREATH_FLOOR`] to `1.0`, so the icon stays readable. Pass the
/// plain [`crate::motion::breath`] value: the mapping happens here.
///
/// For the panel's AI island only (see the [module docs](self)). This is
/// the one place where a status role fills or outlines anything.
pub fn tile(
    t: &Theme,
    cx: Chrome,
    status: SessionStatus,
    breath: f32,
) -> impl Fn(&iced::Theme) -> Style + Clone {
    let g = t.ground(cx);
    let breath = tile_breath(t, breath);
    let radius = t.geometry.radius.checkbox;
    let (background, border) = match status.role(g) {
        None => (
            None,
            Border {
                color: g.text.tertiary.with_opacity(breath),
                width: t.geometry.stroke.ring,
                radius: radius.into(),
            },
        ),
        Some(fill) => (
            Some(Background::Color(fill.with_opacity(breath))),
            super::border_none(radius),
        ),
    };
    move |_| Style {
        background,
        border,
        ..Style::default()
    }
}

/// The `tile` look: the color of the brand icon on the tile, `surface.base`
/// on a filled tile and `text.tertiary` inside the idle outline. The icon
/// does not breathe; the tile under it does.
///
/// For the panel's AI island only (see the [module docs](self)).
pub fn tile_icon(t: &Theme, cx: Chrome, status: SessionStatus) -> iced::Color {
    let g = t.ground(cx);
    match status.role(g) {
        None => g.text.tertiary.into_iced(),
        Some(_) => g.surface.base.into_iced(),
    }
}

#[cfg(test)]
mod tests {
    use iced::Background;
    use midgard_theme::{Color, Mode, ResolveOptions, ThemeFile};

    use super::*;
    use crate::convert::ColorExt;
    use crate::style::every_theme_and_chrome;

    const TH: iced::Theme = iced::Theme::Dark;

    /// The status role of every state but idle, written out again here so
    /// the test does not read the mapping it checks.
    fn filled(t: &Theme, cx: Chrome) -> [(SessionStatus, Color); 4] {
        let s = t.ground(cx).status;
        [
            (SessionStatus::Working, s.warning),
            (SessionStatus::Subagents, s.info),
            (SessionStatus::Attention, s.danger),
            (SessionStatus::Done, s.success),
        ]
    }

    fn color(background: Option<Background>) -> iced::Color {
        match background {
            Some(Background::Color(c)) => c,
            other => panic!("expected a flat fill, got {other:?}"),
        }
    }

    /// `color` at `breath`, laid over the ground: what a mark that must
    /// hide what is under it paints.
    fn opaque(color: Color, breath: f32, t: &Theme, cx: Chrome) -> iced::Color {
        color
            .with_alpha((f32::from(color.a) * breath).round() as u8)
            .over(t.ground(cx).surface.base)
            .into_iced()
    }

    #[test]
    fn tint_is_the_status_role_at_the_breath_and_idle_is_tertiary_text() {
        for (t, cx) in every_theme_and_chrome() {
            for breath in [t.motion.breathe.floor, 1.0] {
                for (status, role) in filled(&t, cx) {
                    assert_eq!(tint(&t, cx, status, breath), role.with_opacity(breath));
                }
                assert_eq!(
                    tint(&t, cx, SessionStatus::Idle, breath),
                    t.ground(cx).text.tertiary.with_opacity(breath)
                );
            }
        }
    }

    #[test]
    fn badge_icon_is_steady_primary_text() {
        for (t, cx) in every_theme_and_chrome() {
            assert_eq!(badge_icon(&t, cx), t.ground(cx).text.primary.into_iced());
        }
    }

    #[test]
    fn badge_dot_breathes_in_an_opaque_paint_at_the_indicator_radius() {
        for (t, cx) in every_theme_and_chrome() {
            for breath in [t.motion.breathe.floor, 1.0] {
                for (status, role) in filled(&t, cx) {
                    let s = badge_dot(&t, cx, status, breath)(&TH);
                    let fill = color(s.background);
                    assert_eq!(fill, opaque(role, breath, &t, cx));
                    assert_eq!(fill.a, 1.0);
                    assert_eq!(s.border.width, 0.0);
                    assert_eq!(s.border.radius, t.geometry.radius.indicator.into());
                }
            }
        }
    }

    #[test]
    fn idle_badge_dot_is_a_ring_filled_with_the_ground() {
        for (t, cx) in every_theme_and_chrome() {
            let g = t.ground(cx);
            let s = badge_dot(&t, cx, SessionStatus::Idle, 1.0)(&TH);
            assert_eq!(color(s.background), g.surface.base.into_iced());
            assert_eq!(s.border.color, opaque(g.text.tertiary, 1.0, &t, cx));
            assert_eq!(s.border.color.a, 1.0);
            assert_eq!(s.border.width, t.geometry.stroke.ring);
            assert_eq!(s.border.radius, t.geometry.radius.indicator.into());
        }
    }

    #[test]
    fn badge_gap_is_the_ground_color() {
        for (t, cx) in every_theme_and_chrome() {
            let s = badge_gap(&t, cx)(&TH);
            assert_eq!(color(s.background), t.ground(cx).surface.base.into_iced());
            assert_eq!(s.border.radius, t.geometry.radius.indicator.into());
        }
    }

    #[test]
    fn tile_fills_with_the_status_role_at_the_checkbox_radius() {
        for (t, cx) in every_theme_and_chrome() {
            let floor = t.motion.breathe.floor;
            for (status, role) in filled(&t, cx) {
                for (breath, opacity) in [(floor, 0.75), (1.0, 1.0)] {
                    let s = tile(&t, cx, status, breath)(&TH);
                    assert_eq!(color(s.background), role.with_opacity(opacity));
                    assert_eq!(s.border.width, 0.0);
                    assert_eq!(s.border.radius, t.geometry.radius.checkbox.into());
                }
                assert_eq!(
                    tile_icon(&t, cx, status),
                    t.ground(cx).surface.base.into_iced()
                );
            }
        }
    }

    #[test]
    fn idle_tile_is_an_outline_with_a_tertiary_icon() {
        for (t, cx) in every_theme_and_chrome() {
            let tertiary = t.ground(cx).text.tertiary.into_iced();
            let s = tile(&t, cx, SessionStatus::Idle, 1.0)(&TH);
            assert_eq!(s.background, None);
            assert_eq!(s.border.color, tertiary);
            assert_eq!(s.border.width, t.geometry.stroke.ring);
            assert_eq!(s.border.radius, t.geometry.radius.checkbox.into());
            assert_eq!(tile_icon(&t, cx, SessionStatus::Idle), tertiary);
        }
    }

    /// A radius of half the side or more would draw a disc, which reads as
    /// the semaphore dot.
    #[test]
    fn tile_is_never_a_circle_in_a_built_in_theme() {
        for (t, cx) in every_theme_and_chrome() {
            for status in [SessionStatus::Working, SessionStatus::Idle] {
                let radius = tile(&t, cx, status, 1.0)(&TH).border.radius;
                assert!(radius.top_left < t.sizes.agent_tile / 2.0, "{radius:?}");
            }
        }
    }

    /// The tile's fill opacity for one incoming breath.
    fn tile_opacity(t: &Theme, breath: f32) -> f32 {
        let fill = color(tile(t, Chrome::Shell, SessionStatus::Working, breath)(&TH).background);
        fill.a / t.shell.status.warning.into_iced().a
    }

    fn reduced_motion() -> Theme {
        let file = ThemeFile::from_toml_str(midgard_theme::INDEX_TOML).expect("Index loads");
        Theme::resolve(
            &file,
            ResolveOptions {
                mode: Mode::Dark,
                reduce_motion: true,
            },
        )
        .expect("Index resolves")
    }

    #[test]
    fn tile_maps_the_breath_from_the_theme_floor_onto_the_shallower_range() {
        for t in [Theme::index(Mode::Dark), reduced_motion()] {
            let floor = t.motion.breathe.floor;
            let near = |breath, expected: f32| {
                let got = tile_opacity(&t, breath);
                assert!(
                    (got - expected).abs() < 1e-5,
                    "floor {floor}, breath {breath}: {got} is not {expected}"
                );
            };
            near(floor, TILE_BREATH_FLOOR);
            near((floor + 1.0) / 2.0, (TILE_BREATH_FLOOR + 1.0) / 2.0);
            near(1.0, 1.0);
            near(floor - 0.2, TILE_BREATH_FLOOR);
            near(-1.0, TILE_BREATH_FLOOR);
            near(7.0, 1.0);
            near(f32::NAN, 1.0);
        }
        // The reduced curve still breathes, from 0.70 rather than 0.45.
        assert!((reduced_motion().motion.breathe.floor - 0.70).abs() < 1e-6);
    }

    #[test]
    fn tile_breath_holds_when_a_theme_leaves_no_range() {
        for floor in [1.0, 1.5] {
            let mut t = Theme::index(Mode::Dark);
            t.motion.breathe.floor = floor;
            assert_eq!(tile_opacity(&t, 1.0), 1.0);
            assert_eq!(tile_opacity(&t, 0.5), TILE_BREATH_FLOOR);
        }
    }

    #[test]
    fn tint_and_badge_clamp_the_breath() {
        let t = Theme::index(Mode::Light);
        let cx = Chrome::Shell;
        let working = SessionStatus::Working;
        for (breath, clamped) in [(f32::NAN, 1.0), (7.0, 1.0), (-1.0, 0.0)] {
            assert_eq!(
                tint(&t, cx, working, breath),
                tint(&t, cx, working, clamped)
            );
            assert_eq!(
                badge_dot(&t, cx, working, breath)(&TH).background,
                badge_dot(&t, cx, working, clamped)(&TH).background
            );
        }
    }

    /// The reason for [`TILE_BREATH_FLOOR`], on a fixed pair: Index's light
    /// warning amber on white, written out so a theme edit cannot fail this.
    #[test]
    fn a_ground_colored_icon_stays_readable_at_the_lowest_tile_breath() {
        let ground = Color::rgb(0xFF, 0xFF, 0xFF);
        let amber = Color::rgb(0x8A, 0x61, 0x00);
        let mut t = Theme::index(Mode::Light);
        t.shell.surface.base = ground;
        t.shell.status.warning = amber;
        let contrast = |opacity: f32| {
            let fill = amber
                .with_alpha((opacity * 255.0).round() as u8)
                .over(ground);
            let icon = tile_icon(&t, Chrome::Shell, SessionStatus::Working);
            assert_eq!(icon, ground.into_iced());
            let (a, b) = (ground.relative_luminance(), fill.relative_luminance());
            (a.max(b) + 0.05) / (a.min(b) + 0.05)
        };
        let lowest = tile_opacity(&t, t.motion.breathe.floor);
        assert!(contrast(lowest) >= 3.0, "{}", contrast(lowest));
        // Without the shallower range the icon would be lost.
        assert!(contrast(t.motion.breathe.floor) < 3.0);
    }
}
