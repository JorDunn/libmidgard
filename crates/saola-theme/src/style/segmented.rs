//! Segmented control styles: [`track`] and [`segment`].
//!
//! A segmented control (concept 9d's Files | Folders | All; 4b's workspace
//! chips — "ivory keys; the one you're on is lit") is built from existing
//! widgets, not a custom one: a `row` of buttons sitting inside a
//! container. [`track`] styles that container (`fill.track` at
//! `radius.control`); [`segment`] styles each button: the rest control for
//! an unlit key, `interaction.selection` for the lit one.
//!
//! `segment`'s selected/unselected choice is a plain `bool` the consumer
//! already knows (which key is current), not something iced's `Status`
//! carries — `button::Status` has no notion of "this is the selected
//! segment", so the two recipes are inlined here rather than delegated to
//! `button::rest`/`button::list_row` directly: `-> impl Fn(...)` requires a
//! single concrete closure type per function, and an `if/else` returning
//! two different helpers' closures wouldn't unify.

use iced::widget::{button, container};
use iced::{Background, Border, Color};
use saola_tokens::resolved::Theme;
use saola_tokens::Chrome;

use crate::convert::ColorExt;

/// The track a row of segments sits inside — `fill.track` at
/// `radius.control`, with `text.primary` as the inherited text color
/// (each segment sets its own via [`segment`]).
pub fn track(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme) -> container::Style + Clone {
    let g = t.ground(cx);
    let radius = t.geometry.radius.control;
    let (text, fill) = (g.text.primary, g.fill.track);
    move |_| container::Style {
        text_color: Some(text.into_iced()),
        background: Some(Background::Color(fill.into_iced())),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: radius.into(),
        },
        ..container::Style::default()
    }
}

/// One segment (key) in the row. `is_selected` picks the look: the lit
/// segment is `interaction.selection` with `on_selection`; every other
/// segment is the rest control (`control.rest`, `rest_hover`,
/// `rest_pressed`, `rest_text`).
///
/// - selected hover: `on_selection` at 0.07 over `selection` (the ground's
///   `active_hover` when the selection is the active color);
/// - selected press: `on_selection` at 0.12 over `selection` (the ground's
///   `active_pressed` when the selection is the active color).
///
/// The label color is constant across `Active`/`Hovered`/`Pressed`, which
/// [`crate::widget::segmented_row_icons`] relies on for its baked glyph
/// tint.
pub fn segment(
    t: &Theme,
    cx: Chrome,
    is_selected: bool,
) -> impl Fn(&iced::Theme, button::Status) -> button::Style + Clone {
    let g = t.ground(cx);
    let radius = t.geometry.radius.control;
    let (rest_bg, rest_hover, rest_press, rest_label) = (
        g.control.rest,
        g.control.rest_hover,
        g.control.rest_pressed,
        g.control.rest_text,
    );
    let selected_bg = g.interaction.selection;
    let (selected_hover, selected_press) = super::selected_states(g);
    let selected_label = g.interaction.on_selection;
    let (disabled_bg, disabled_fg) = (g.fill.subtle, g.text.disabled);

    move |_, status| {
        let (background, label) = match (is_selected, status) {
            (_, button::Status::Disabled) => (disabled_bg, disabled_fg),
            (true, button::Status::Active) => (selected_bg, selected_label),
            (true, button::Status::Hovered) => (selected_hover, selected_label),
            (true, button::Status::Pressed) => (selected_press, selected_label),
            (false, button::Status::Active) => (rest_bg, rest_label),
            (false, button::Status::Hovered) => (rest_hover, rest_label),
            (false, button::Status::Pressed) => (rest_press, rest_label),
        };
        button::Style {
            background: Some(Background::Color(background.into_iced())),
            text_color: label.into_iced(),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: radius.into(),
            },
            ..button::Style::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bg(style: &button::Style) -> Option<Background> {
        style.background
    }

    #[test]
    fn track_is_the_track_fill_at_the_control_radius() {
        for (t, cx) in crate::style::every_theme_and_chrome() {
            let s = track(&t, cx)(&iced::Theme::Dark);
            let g = t.ground(cx);
            assert_eq!(
                s.background,
                Some(Background::Color(g.fill.track.into_iced()))
            );
            assert_eq!(s.border.radius, t.geometry.radius.control.into());
        }
    }

    #[test]
    fn unselected_segment_is_the_rest_control() {
        for (t, cx) in crate::style::every_theme_and_chrome() {
            let g = t.ground(cx);
            let style = segment(&t, cx, false);
            let th = iced::Theme::Dark;
            for (status, fill) in [
                (button::Status::Active, g.control.rest),
                (button::Status::Hovered, g.control.rest_hover),
                (button::Status::Pressed, g.control.rest_pressed),
            ] {
                let s = style(&th, status);
                assert_eq!(bg(&s), Some(Background::Color(fill.into_iced())));
                assert_eq!(s.text_color, g.control.rest_text.into_iced());
                assert_eq!(s.border.radius, t.geometry.radius.control.into());
            }
        }
    }

    /// The lit segment answers hover and press in every theme and mode,
    /// on both chromes, with a constant label.
    #[test]
    fn selected_segment_hover_and_press_differ_from_rest_everywhere() {
        for (t, cx) in crate::style::every_theme_and_chrome() {
            let g = t.ground(cx);
            let style = segment(&t, cx, true);
            let th = iced::Theme::Dark;
            let rest = style(&th, button::Status::Active);
            let hover = style(&th, button::Status::Hovered);
            let press = style(&th, button::Status::Pressed);
            assert_eq!(
                bg(&rest),
                Some(Background::Color(g.interaction.selection.into_iced()))
            );
            assert_ne!(
                bg(&hover),
                bg(&rest),
                "{} {:?} {cx:?}: hover",
                t.name,
                t.mode
            );
            assert_ne!(
                bg(&press),
                bg(&rest),
                "{} {:?} {cx:?}: press",
                t.name,
                t.mode
            );
            assert_ne!(bg(&hover), bg(&press), "{} {:?} {cx:?}", t.name, t.mode);
            for s in [rest, hover, press] {
                assert_eq!(s.text_color, g.interaction.on_selection.into_iced());
            }
        }
    }
}
