//! Notification toast internals (style guide §8): the two pieces
//! [`crate::style::container::notification_card`] doesn't style — the
//! bottom-edge lifetime countdown ([`life_rule`]) and the leading icon tile
//! ([`icon_tile`], or [`icon_tile_colored`] when the tile *is* the payload —
//! a colour-picker swatch — rather than a recess for a glyph).
//!
//! Both take the [`Chrome`] the toast sits in — [`Chrome::Shell`] for a
//! toast on the shell layer — like
//! [`notification_card`](crate::style::container::notification_card).
//!
//! Both also take `alpha`, for the same reason
//! [`notification_card`](crate::style::container::notification_card) does:
//! iced 0.14 has no subtree opacity, so a toast fading in or out has to
//! scale the alpha of every color it paints — the track and bar, the tile
//! background and text — not just the card behind them.

use iced::widget::{container, progress_bar};
use iced::{Background, Border, Color};
use midgard_theme::Chrome;
use midgard_theme::Theme;

use crate::convert::ColorExt;

/// The card's bottom-edge lifetime rule: styles an iced `progress_bar` as a
/// `sizes.life_rule` (3 px) straight rule — `fill.subtle` track,
/// `interaction.active` bar, square corners (a rule, matching
/// [`crate::style::rule::rest`]'s shape rather than
/// [`super::progress::bar`]'s).
///
/// On a card, use [`crate::widget::life_rule`], which also keeps the rule
/// inside rounded corners. This style alone does not.
///
/// A style closure can't express a *shrinking fraction* — that's the
/// `progress_bar` widget's own `value` — so pair this with
/// [`crate::motion::life_fraction`] as the value, and set the girth from
/// `sizes.life_rule` yourself:
///
/// ```no_run
/// use midgard::{style, Chrome, Theme};
/// use std::time::Duration;
///
/// let t = Theme::default();
/// let elapsed = Duration::from_millis(400);
/// let value = midgard::motion::life_fraction(&t, elapsed);
/// let _rule: iced::Element<'_, ()> = iced::widget::progress_bar(0.0..=1.0, value)
///     .length(iced::Fill)
///     .girth(t.sizes.life_rule)
///     .style(style::notification::life_rule(&t, Chrome::Shell, 1.0))
///     .into();
/// ```
///
/// The urgent variant ([`crate::style::container::notification_card_urgent`])
/// never gets this rule ("a ring and no life rule") — don't compose the two.
///
/// `alpha` is clamped to `0.0..=1.0` (a non-finite value reads as `1.0`)
/// and scales both the track and the bar, so the rule fades with its card.
pub fn life_rule(
    t: &Theme,
    cx: Chrome,
    alpha: f32,
) -> impl Fn(&iced::Theme) -> progress_bar::Style + Clone {
    let alpha = super::clamp_alpha(alpha);
    let g = t.ground(cx);
    let track = g.fill.subtle.with_opacity(alpha);
    let fill = g.interaction.active.with_opacity(alpha);

    move |_| progress_bar::Style {
        background: Background::Color(track),
        bar: Background::Color(fill),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 0.0.into(),
        },
    }
}

/// The toast's leading icon tile: a `sizes.icon_tile` square at
/// `radius.tile`, `fill.subtle` fill and `text.primary` text color.
///
/// The square footprint is the caller's `.width(t.sizes.icon_tile)`
/// `.height(t.sizes.icon_tile)`; the icon's own tint is the caller's job
/// too (an `Svg`'s color can't ride a container style).
///
/// `alpha` is clamped like [`life_rule`]'s and fades both the background
/// and the `text_color`, so the tile fades with the card it sits on.
pub fn icon_tile(
    t: &Theme,
    cx: Chrome,
    alpha: f32,
) -> impl Fn(&iced::Theme) -> container::Style + Clone {
    let alpha = super::clamp_alpha(alpha);
    let g = t.ground(cx);
    let background = g.fill.subtle.with_opacity(alpha);
    let text = g.text.primary.with_opacity(alpha);
    let radius = t.geometry.radius.tile;

    move |_| container::Style {
        text_color: Some(text),
        background: Some(Background::Color(background)),
        border: super::border_none(radius),
        ..container::Style::default()
    }
}

/// [`icon_tile`] painted with a caller-supplied `fill` — for the one toast
/// whose tile is a *swatch*, not a recess behind a glyph: saola-capture's
/// colour-picker toast shows the picked pixel as the tile itself.
///
/// `fill` is in token space (`midgard_theme::Color`) so a picked pixel maps
/// straight onto it. Any RGB is accepted — a swatch is *content* a toast
/// reports on; it does not make a new color available to controls.
///
/// `text_color` is whichever of the ground's `surface.base` and
/// `text.primary` has the higher WCAG contrast against `fill` (one is
/// light and one dark in every ground), so a glyph that inherits it stays
/// legible on a light pick and a dark pick alike. `alpha` scales both.
pub fn icon_tile_colored(
    t: &Theme,
    cx: Chrome,
    fill: midgard_theme::Color,
    alpha: f32,
) -> impl Fn(&iced::Theme) -> container::Style + Clone {
    let alpha = super::clamp_alpha(alpha);
    let background = fill.with_opacity(alpha);
    let text = text_on(t, cx, fill).with_opacity(alpha);
    let radius = t.geometry.radius.tile;

    move |_| container::Style {
        text_color: Some(text),
        background: Some(Background::Color(background)),
        border: super::border_none(radius),
        ..container::Style::default()
    }
}

/// `surface.base` or `text.primary`, whichever reads better on `fill` —
/// the WCAG contrast ratio `(L_lighter + 0.05) / (L_darker + 0.05)`, higher
/// wins. Ties go to `text.primary`.
fn text_on(t: &Theme, cx: Chrome, fill: midgard_theme::Color) -> midgard_theme::Color {
    let contrast = |a: midgard_theme::Color, b: midgard_theme::Color| {
        let (la, lb) = (a.relative_luminance(), b.relative_luminance());
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    };
    let g = t.ground(cx);
    let (base, text) = (g.surface.base, g.text.primary);
    if contrast(base, fill) > contrast(text, fill) {
        base
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use iced::Background;
    use midgard_theme::{Color, Mode};

    use super::*;

    fn classic() -> Theme {
        Theme::classic(Mode::Light)
    }

    fn style(fill: Color, alpha: f32) -> container::Style {
        icon_tile_colored(&classic(), Chrome::Shell, fill, alpha)(&iced::Theme::Dark)
    }

    fn background(style: &container::Style) -> iced::Color {
        match style.background {
            Some(Background::Color(c)) => c,
            other => panic!("expected a flat colour background, got {other:?}"),
        }
    }

    #[test]
    fn colored_tile_paints_the_supplied_fill() {
        let picked = Color::rgb(40, 120, 200);
        let s = style(picked, 1.0);
        assert_eq!(background(&s), picked.into_iced());
    }

    #[test]
    fn colored_tile_text_is_dark_on_a_light_pick_and_light_on_a_dark_one() {
        let t = classic();
        let light = Color::rgb(250, 240, 200);
        let dark = Color::rgb(30, 20, 60);
        for cx in [Chrome::Shell, Chrome::Window] {
            let g = t.ground(cx);
            let (lighter, darker) =
                if g.surface.base.relative_luminance() > g.text.primary.relative_luminance() {
                    (g.surface.base, g.text.primary)
                } else {
                    (g.text.primary, g.surface.base)
                };
            assert_eq!(text_on(&t, cx, light), darker);
            assert_eq!(text_on(&t, cx, dark), lighter);
        }
    }

    #[test]
    fn colored_tile_alpha_scales_fill_and_text_and_is_clamped() {
        let picked = Color::rgb(200, 100, 50);
        let half = style(picked, 0.5);
        assert!((background(&half).a - 0.5).abs() < 1e-6);
        assert!((half.text_color.unwrap().a - 0.5).abs() < 1e-6);

        let over = style(picked, 7.0);
        assert!((background(&over).a - 1.0).abs() < 1e-6);
        let under = style(picked, -3.0);
        assert!(background(&under).a.abs() < 1e-6);
        let nan = style(picked, f32::NAN);
        assert!((background(&nan).a - 1.0).abs() < 1e-6);
    }

    #[test]
    fn colored_tile_matches_icon_tile_geometry() {
        let t = classic();
        let plain = icon_tile(&t, Chrome::Shell, 1.0)(&iced::Theme::Dark);
        let s = style(t.shell.interaction.active, 1.0);
        assert_eq!(s.border.radius, plain.border.radius);
        assert_eq!(s.border.width, plain.border.width);
    }
}
