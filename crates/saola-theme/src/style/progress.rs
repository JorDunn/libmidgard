//! Progress bar style: [`bar`] and [`meter`].
//!
//! `progress_bar::Style` has no `Status` — a progress bar is never hovered
//! or pressed — so, like [`crate::style::container`], the closure takes only
//! `&iced::Theme`. The track reads `fill.track`; the filled portion is
//! `interaction.active`, the same pairing as [`crate::style::slider`].

use iced::widget::progress_bar::Style;
use iced::{Background, Border, Color};
use saola_tokens::resolved::Theme;
use saola_tokens::Chrome;

use crate::convert::ColorExt;

/// A determinate progress bar at `radius.control`.
pub fn bar(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme) -> Style + Clone {
    let g = t.ground(cx);
    let track = g.fill.track.into_iced();
    let fill = g.interaction.active.into_iced();
    let radius = t.geometry.radius.control;

    move |_| Style {
        background: Background::Color(track),
        bar: Background::Color(fill),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: radius.into(),
        },
    }
}

/// A static capacity meter: the same track-and-fill shape as [`bar`], but
/// the fill is **neutral** (`fill.strong`) rather than `interaction.active`.
///
/// Active means on/selected/live; "how full is this disk" is none of
/// those, so a capacity readout must not borrow it. The track steps down to
/// `fill.subtle` so the neutral fill still separates from it.
pub fn meter(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme) -> Style + Clone {
    let g = t.ground(cx);
    let track = g.fill.subtle.into_iced();
    let fill = g.fill.strong.into_iced();
    let radius = t.geometry.radius.control;

    move |_| Style {
        background: Background::Color(track),
        bar: Background::Color(fill),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: radius.into(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use saola_tokens::Mode;

    #[test]
    fn meter_fill_is_neutral_not_active() {
        for t in [Theme::classic(Mode::Light), Theme::index(Mode::Dark)] {
            for cx in [Chrome::Shell, Chrome::Window] {
                let g = t.ground(cx);
                let style = meter(&t, cx)(&iced::Theme::Dark);
                assert_eq!(style.bar, Background::Color(g.fill.strong.into_iced()));
                assert_ne!(
                    style.bar,
                    Background::Color(g.interaction.active.into_iced())
                );
                assert_eq!(
                    style.background,
                    Background::Color(g.fill.subtle.into_iced())
                );
            }
        }
    }

    #[test]
    fn bar_fills_with_the_active_role_over_the_track() {
        let t = Theme::index(Mode::Light);
        let g = t.ground(Chrome::Window);
        let style = bar(&t, Chrome::Window)(&iced::Theme::Dark);
        assert_eq!(
            style.bar,
            Background::Color(g.interaction.active.into_iced())
        );
        assert_eq!(
            style.background,
            Background::Color(g.fill.track.into_iced())
        );
    }
}
