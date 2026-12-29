//! The modal dialog kit: one container-shaped style helper, plus the
//! assembly recipe every consumer needs around it.
//!
//! `sizes.dialog_width`, the `dialog_title` type role, and
//! [`crate::style::container::ScrimKind::Modal`] have existed since earlier
//! stages, but nothing ever tied them together into an actual dialog — this
//! module is that assembly.
//!
//! ## Assembly recipe
//!
//! [`surface`] only styles the dialog card itself — `container::Style` has
//! no width, position, or blur fields, so it can't place the dialog on
//! screen or blur what's behind it. A consumer builds the full modal like
//! this:
//!
//! 1. **Scrim behind**: a full-bleed backdrop with
//!    [`crate::style::container::scrim`] and
//!    [`crate::style::container::ScrimKind::Modal`] (`scrim.modal`) sized
//!    to the window. The style guide (§7) also calls
//!    for a 7px compositor blur behind it (`sizes.scrim_blur_modal`) — iced
//!    0.14 cannot blur content behind a window, so that value is data for
//!    the consumer's own compositor effect, not something either `scrim` or
//!    `surface` renders.
//! 2. **Dialog centered**: [`surface`] on a `container` sized
//!    `.width(t.sizes.dialog_width)`, laid over the scrim with
//!    `.width(Fill).height(Fill).align_x(Center).align_y(Center)` on the
//!    backdrop container that holds it.
//! 3. **Title**: [`crate::widget::text::role`] with
//!    [`midgard_theme::TypeRole::DialogTitle`] and
//!    [`crate::widget::text::TextTier::Primary`], at the top of the dialog's
//!    content column.
//! 4. **Footer**: [`crate::widget::footer_strip`] holding the actions —
//!    [`crate::style::button::rest`] for the dismissing/secondary action,
//!    [`crate::style::button::active`] for the primary one. There is no
//!    `danger` button variant: destructive confirmation is a consumer
//!    pattern (wording, ordering, a second step).
//!
//! The gallery's "Dialog" section in the Widgets page renders exactly this
//! recipe as a static specimen.

use iced::widget::container::Style;
use midgard_theme::Chrome;
use midgard_theme::Theme;

use crate::convert::ColorExt;

/// The dialog card: `surface.raised` at `radius.card` with `text.primary`,
/// outlined and shadowed by the ground's `overlay` elevation level (spec
/// section 3.4 lists dialogs under `overlay`). On a dark ground, a level with
/// no outline gets an edge in `rule.hairline` at `stroke.hairline`, laid over
/// the surface. A dialog floats over a scrim,
/// so shell dialogs pass [`Chrome::Shell`] and in-app dialogs
/// [`Chrome::Window`].
pub fn surface(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme) -> Style + Clone {
    let g = t.ground(cx);
    let background = g.surface.raised.into_iced();
    let text = g.text.primary.into_iced();
    let radius = t.geometry.radius.card;
    let border = super::overlay_edge(t, g, g.elevation.overlay, radius);
    let border = super::border_over(border, background);
    let shadow = super::elevation_shadow(g.elevation.overlay);
    move |_| Style {
        text_color: Some(text),
        background: Some(iced::Background::Color(background)),
        border,
        shadow,
        ..Style::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::convert::{ColorExt, ShadowExt};

    #[test]
    fn dialog_is_raised_at_the_card_radius_with_the_overlay_elevation() {
        for (t, cx) in crate::style::every_theme_and_chrome() {
            let g = t.ground(cx);
            let s = surface(&t, cx)(&iced::Theme::Dark);
            let level = g.elevation.overlay;
            assert_eq!(
                s.background,
                Some(iced::Background::Color(g.surface.raised.into_iced()))
            );
            assert_eq!(s.text_color, Some(g.text.primary.into_iced()));
            // A dark ground gives an edge where the theme has no outline.
            let dark = g.surface.base.relative_luminance() < 0.5;
            let (color, width) = if level.outline.a > 0 {
                (level.outline, t.geometry.stroke.hairline)
            } else if dark {
                let edge = g.rule.hairline.over(g.surface.raised);
                (edge, t.geometry.stroke.hairline)
            } else {
                (level.outline, 0.0)
            };
            assert_eq!(s.border.color, color.into_iced());
            assert_eq!(s.border.width, width);
            assert_eq!(s.border.radius, t.geometry.radius.card.into());
            assert_eq!(
                s.shadow,
                level.shadow.map(ShadowExt::into_iced).unwrap_or_default()
            );
        }
    }
}
