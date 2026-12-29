//! Radio button style: [`radio`].
//!
//! Follows the [`crate::style::toggles`] pattern literally — **off = the
//! rest control**, **on = `interaction.active` with an `on_active` dot** —
//! reusing the
//! exact same `super::toggles::toggle_colors` recipe checkbox and toggler
//! use, since a radio button is the same off/on split again, just drawn
//! circular instead of square/pill.
//!
//! Circular is free: `radio::Style` in iced 0.14 has no `radius` field at
//! all — the widget always fills a circle sized to its own bounds (`size /
//! 2.0`), so there's nothing to set here for shape.
//!
//! **Surprise vs. checkbox/toggler**: `radio::Status` is *only* `Active {
//! is_selected } | Hovered { is_selected }` — there is no `Disabled` variant
//! whatsoever (checkbox/toggler both have one). A disabled-looking radio row
//! is therefore a consumer concern (e.g. not attaching `on_click`), not
//! something this style closure can special-case.

// `iced::widget::radio` names both a module (`Status`/`Style` live there)
// and, via iced's helper function, a value — the same collision as
// checkbox/toggler (see `toggles.rs`), so it's aliased on import.
use iced::widget::radio as radio_widget;
use iced::Background;
use midgard_theme::Chrome;
use midgard_theme::Theme;

use super::toggles::toggle_colors;
use crate::convert::ColorExt;

/// A radio button — one option in a single-choice group (e.g. concept 9d's
/// Ascending/Descending rows). Unselected = the rest fill with no dot
/// (iced only draws the dot when `is_selected`, so `dot_color` is inert in
/// that state); selected = `interaction.active` with an `on_active` dot.
/// Hover steps exactly like checkbox/toggler; the ring is
/// `stroke.checkbox_border` wide ("Checkbox and radio ring").
pub fn radio(
    t: &Theme,
    cx: Chrome,
) -> impl Fn(&iced::Theme, radio_widget::Status) -> radio_widget::Style + Clone {
    let colors = toggle_colors(t, cx);
    let border_width = t.geometry.stroke.checkbox_border;

    move |_, status| {
        use radio_widget::Status;
        let (background, dot_color, border_color) = match status {
            Status::Active { is_selected } => {
                if is_selected {
                    (colors.on, colors.on_content, colors.on)
                } else {
                    (colors.off, colors.off_content, colors.off_border)
                }
            }
            Status::Hovered { is_selected } => {
                if is_selected {
                    (colors.on_hovered, colors.on_content, colors.on_hovered)
                } else {
                    (colors.off_hovered, colors.off_content, colors.off_border)
                }
            }
        };
        let background = background.into_iced();
        let (border_color, border_width) =
            super::outline(border_color.into_iced(), background, border_width);
        radio_widget::Style {
            background: Background::Color(background),
            dot_color: dot_color.into_iced(),
            border_width,
            border_color,
            text_color: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use radio_widget::Status;

    #[test]
    fn radio_reads_the_toggle_roles_at_the_checkbox_border() {
        for (t, cx) in crate::style::every_theme_and_chrome() {
            let g = t.ground(cx);
            let style = radio(&t, cx);
            let th = iced::Theme::Dark;
            let off = style(&th, Status::Active { is_selected: false });
            assert_eq!(
                off.background,
                Background::Color(g.control.rest.into_iced())
            );
            assert_eq!(
                off.border_color,
                crate::style::line_over(g.control.border.into_iced(), g.control.rest.into_iced())
            );
            assert_eq!(off.border_width, t.geometry.stroke.checkbox_border);
            let on = style(&th, Status::Active { is_selected: true });
            assert_eq!(
                on.background,
                Background::Color(g.interaction.active.into_iced())
            );
            assert_eq!(on.dot_color, g.interaction.on_active.into_iced());
            assert_eq!(on.border_width, t.geometry.stroke.checkbox_border);
        }
    }
}
