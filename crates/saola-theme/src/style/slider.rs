//! Slider style: [`rest`].
//!
//! `slider::Status` is `Active | Hovered | Dragged` — no `Disabled` variant
//! exists in iced 0.14 (a slider with no `on_change` still reports one of
//! these three). The rail is two backgrounds side by side: the filled
//! portion (how far the value has traveled, in `interaction.active`) and
//! the unfilled portion, in `fill.track`. The handle is a small disc in
//! `interaction.on_active` with an `active` ring, so it reads clearly on
//! either fill. Style guide §8 asks for `radius.knob` on the handle; this
//! module does not read it yet, and the handle is always a circle.

use iced::widget::slider::{Handle, HandleShape, Rail, Status, Style};
use iced::{Background, Border, Color};
use saola_tokens::Chrome;
use saola_tokens::Theme;

use crate::convert::ColorExt;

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
    let handle_border = g.interaction.active.into_iced();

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
                shape: HandleShape::Circle { radius: 8.0 },
                background: Background::Color(handle_bg),
                border_width: 2.0,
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
}
