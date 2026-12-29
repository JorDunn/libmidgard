//! Slider style: [`rest`].
//!
//! `slider::Status` is `Active | Hovered | Dragged` — no `Disabled` variant
//! exists in iced 0.14 (a slider with no `on_change` still reports one of
//! these three). The rail is two backgrounds side by side: the filled
//! portion (how far the value has traveled, in `interaction.active`) and
//! the unfilled portion, in `fill.track`. The handle is drawn in
//! `interaction.on_active` with an `active` ring, so it reads clearly on
//! either fill. The handle takes `radius.knob` (style guide §8): a circle
//! where that rounds it fully, else a square with that corner radius.
//!
//! iced gives a rectangular handle a width but no height. It is as tall as
//! the slider (as wide as a vertical slider), so it is square at iced's
//! default of 16 px and stretches with a consumer's `.height(..)` (or
//! `.width(..)` when vertical).

use iced::widget::slider::{Handle, HandleShape, Rail, Status, Style};
use iced::{Background, Border, Color};
use midgard_theme::Chrome;
use midgard_theme::Theme;

use crate::convert::ColorExt;

/// Handle size in px, equal to iced's default slider height and vertical
/// slider width so that a rectangular handle comes out square.
pub(crate) const HANDLE_SIZE: u16 = 16;

/// A radius of at least half the handle draws a circle, which keeps its
/// shape at any slider size. A smaller one needs iced's rectangle.
fn handle_shape(knob_radius: f32) -> HandleShape {
    let half = f32::from(HANDLE_SIZE) / 2.0;
    if knob_radius >= half {
        HandleShape::Circle { radius: half }
    } else {
        HandleShape::Rectangle {
            width: HANDLE_SIZE,
            border_radius: knob_radius.into(),
        }
    }
}

/// Styles [`slider`](iced::widget::slider()) *and*
/// [`vertical_slider`](iced::widget::vertical_slider()) — `iced_widget`'s
/// `vertical_slider` module re-exports the horizontal module's `Catalog`,
/// `Status`, and `Style` verbatim (`pub use crate::slider::{Catalog,
/// Handle, HandleShape, Status, Style, StyleFn, default};` in
/// `vertical_slider.rs`), so this one closure already satisfies both
/// widgets' `.style(...)` — no vertical-specific code needed.
///
/// `sizes.track_inset` (the inset of the handle's travel inside the rail)
/// has no hook here: iced computes a slider's travel range itself from the
/// rail length and handle size, and `slider::Style` exposes no inset field
/// to override it. The token's intended reading for this widget is
/// therefore documentary, not wired code.
pub fn rest(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    let g = t.ground(cx);
    let track = g.fill.track.into_iced();
    // The filled portion of the rail hovers and drags through the
    // resolver's active steps, same recipe as `button::active`.
    let fill = g.interaction.active.into_iced();
    let fill_hovered = g.interaction.active_hover.into_iced();
    let fill_dragged = g.interaction.active_pressed.into_iced();
    let handle_bg = g.interaction.on_active.into_iced();
    let (handle_border, handle_border_width) =
        super::outline(g.interaction.active.into_iced(), handle_bg, 2.0);
    let shape = handle_shape(t.geometry.radius.knob);

    move |_, status| {
        let fill = match status {
            Status::Active => fill,
            Status::Hovered => fill_hovered,
            Status::Dragged => fill_dragged,
        };
        Style {
            rail: Rail {
                backgrounds: (Background::Color(fill), Background::Color(track)),
                width: 4.0,
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 2.0.into(),
                },
            },
            handle: Handle {
                shape,
                background: Background::Color(handle_bg),
                border_width: handle_border_width,
                border_color: handle_border,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_fills_with_the_active_steps_over_the_track() {
        for (t, cx) in crate::style::every_theme_and_chrome() {
            let g = t.ground(cx);
            let style = rest(&t, cx);
            let th = iced::Theme::Dark;
            for (status, fill) in [
                (Status::Active, g.interaction.active),
                (Status::Hovered, g.interaction.active_hover),
                (Status::Dragged, g.interaction.active_pressed),
            ] {
                let s = style(&th, status);
                assert_eq!(
                    s.rail.backgrounds,
                    (
                        Background::Color(fill.into_iced()),
                        Background::Color(g.fill.track.into_iced())
                    )
                );
                assert_eq!(
                    s.handle.background,
                    Background::Color(g.interaction.on_active.into_iced())
                );
                assert_eq!(s.handle.border_color, g.interaction.active.into_iced());
            }
        }
    }

    #[test]
    fn slider_handle_takes_the_knob_radius_in_every_status() {
        for (t, cx) in crate::style::every_theme_and_chrome() {
            let style = rest(&t, cx);
            let knob = t.geometry.radius.knob;
            // Classic's pill radius keeps the circle; Index's 1 px is a square.
            let shape = if knob >= 8.0 {
                HandleShape::Circle { radius: 8.0 }
            } else {
                HandleShape::Rectangle {
                    width: 16,
                    border_radius: knob.into(),
                }
            };
            for status in [Status::Active, Status::Hovered, Status::Dragged] {
                assert_eq!(style(&iced::Theme::Dark, status).handle.shape, shape);
            }
        }
    }

    #[test]
    fn slider_handle_turns_round_at_half_its_size() {
        let mut t = Theme::index(midgard_theme::Mode::Light);
        let shape = |t: &Theme| {
            rest(t, Chrome::Shell)(&iced::Theme::Dark, Status::Active)
                .handle
                .shape
        };

        t.geometry.radius.knob = 7.5;
        assert_eq!(
            shape(&t),
            HandleShape::Rectangle {
                width: 16,
                border_radius: 7.5.into(),
            }
        );

        t.geometry.radius.knob = 8.0;
        assert_eq!(shape(&t), HandleShape::Circle { radius: 8.0 });
    }
}
