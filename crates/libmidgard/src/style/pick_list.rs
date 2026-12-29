//! Pick list style: [`field`] for the closed control, [`menu()`] for its
//! dropdown overlay (`.style(...)` and `.menu_style(...)` on the widget,
//! respectively — two separate `Catalog`s in iced 0.14).
//!
//! [`widget::pick_list`](crate::widget::pick_list) draws itself with these
//! two, opens with the keyboard and shortens long labels. iced's own widget
//! does neither.
//!
//! The field follows [`crate::style::text_input::rest`]: the control fill
//! and boundary at rest, the `interaction.focus` ring in `Status::Opened`
//! doubling as the field's focus indicator (`pick_list::Status` has no
//! separate `Focused` — the menu can only be open while focused). The
//! menu's hovered option is the `interaction.selection` fill; iced uses
//! the menu's `border.radius` to round each highlighted row too, so the
//! menu sits at `radius.popover`.

use iced::overlay::menu;
use iced::widget::pick_list::{Status, Style};
use iced::{Background, Border};
use midgard_theme::Chrome;
use midgard_theme::Theme;

use crate::convert::ColorExt;

/// The closed pick-list field.
pub fn field(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    let g = t.ground(cx);
    let radius = t.geometry.radius.control;
    let ring_width = t.geometry.stroke.ring;
    let rest_width = t.geometry.stroke.control_border;
    let hover_width = rest_width.max(t.geometry.stroke.hairline);
    let (rest, rest_text) = (g.control.rest, g.control.rest_text);
    let background = rest.into_iced();
    let text_color = rest_text.into_iced();
    // Same opaque-fill rule as `text_input::rest`: on an opaque control
    // fill the ground's tiers take the control's label color.
    let handle_color = super::on_control(g.text.secondary, rest, rest_text).into_iced();
    let placeholder_color = super::on_control(g.text.placeholder, rest, rest_text).into_iced();
    let boundary = g.control.border.into_iced();
    let focus = g.interaction.focus.into_iced();

    move |_, status| {
        let border = |color, width: f32| Border {
            color,
            width,
            radius: radius.into(),
        };
        let border = match status {
            Status::Active => super::border_over(border(boundary, rest_width), background),
            Status::Hovered => super::border_over(border(boundary, hover_width), background),
            // The menu can only be open while the field is effectively
            // focused, so this doubles as the focus ring.
            Status::Opened { .. } => super::ring_over(border(focus, ring_width), background),
        };
        Style {
            text_color,
            placeholder_color,
            handle_color,
            background: Background::Color(background),
            border,
        }
    }
}

/// The dropdown menu's own style: `surface.raised` with `text.primary`, a
/// `rule.hairline` outline at `stroke.hairline`, the ground's `popover`
/// elevation shadow, and the `interaction.selection` hovered-option
/// highlight. iced takes one radius for both the menu box and its row
/// highlight; the dropdown is a popover, so it is `radius.popover` (spec
/// section 3.3), which also keeps the highlight in step with the theme's
/// row shape (a pill in Classic, square in Index).
pub fn menu(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme) -> menu::Style + Clone {
    let g = t.ground(cx);
    let radius = t.geometry.radius.popover;
    let width = t.geometry.stroke.hairline;
    let background = g.surface.raised.into_iced();
    let text_color = g.text.primary.into_iced();
    let border = super::border_over(
        Border {
            color: g.rule.hairline.into_iced(),
            width,
            radius: radius.into(),
        },
        background,
    );
    let selected_background = g.interaction.selection.into_iced();
    let selected_text_color = g.interaction.on_selection.into_iced();
    let shadow = super::elevation_shadow(g.elevation.popover);

    move |_| menu::Style {
        background: Background::Color(background),
        border,
        text_color,
        selected_text_color,
        selected_background: Background::Color(selected_background),
        shadow,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::convert::ShadowExt;

    #[test]
    fn field_is_the_rest_control_with_a_focus_ring_when_open() {
        for (t, cx) in crate::style::every_theme_and_chrome() {
            let g = t.ground(cx);
            let style = field(&t, cx);
            let th = iced::Theme::Dark;
            let rest = style(&th, Status::Active);
            assert_eq!(
                rest.background,
                Background::Color(g.control.rest.into_iced())
            );
            assert_eq!(rest.text_color, g.control.rest_text.into_iced());
            assert_eq!(rest.border.color, g.control.border.into_iced());
            assert_eq!(rest.border.width, t.geometry.stroke.control_border);
            assert_eq!(rest.border.radius, t.geometry.radius.control.into());
            let open = style(&th, Status::Opened { is_hovered: false });
            assert_eq!(open.border.color, g.interaction.focus.into_iced());
            assert_eq!(open.border.width, t.geometry.stroke.ring);
        }
    }

    #[test]
    fn menu_is_a_raised_popover_with_the_selection_highlight() {
        for (t, cx) in crate::style::every_theme_and_chrome() {
            let g = t.ground(cx);
            let s = menu(&t, cx)(&iced::Theme::Dark);
            assert_eq!(
                s.background,
                Background::Color(g.surface.raised.into_iced())
            );
            assert_eq!(s.text_color, g.text.primary.into_iced());
            assert_eq!(
                s.border.color,
                crate::style::line_over(g.rule.hairline.into_iced(), g.surface.raised.into_iced())
            );
            assert_eq!(s.border.width, t.geometry.stroke.hairline);
            assert_eq!(s.border.radius, t.geometry.radius.popover.into());
            assert_eq!(
                s.selected_background,
                Background::Color(g.interaction.selection.into_iced())
            );
            assert_eq!(
                s.selected_text_color,
                g.interaction.on_selection.into_iced()
            );
            assert_eq!(
                s.shadow,
                g.elevation
                    .popover
                    .shadow
                    .map(ShadowExt::into_iced)
                    .unwrap_or_default()
            );
        }
    }
}
