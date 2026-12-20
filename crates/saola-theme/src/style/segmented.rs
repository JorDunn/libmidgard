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
/// segment is `interaction.selection` with `on_selection`, hovering and
/// pressing through `fill.subtle` / `fill.default` laid over it with
/// `Color::over`; every other segment is the rest control
/// (`control.rest`, `rest_hover`, `rest_pressed`, `rest_text`). The label
/// color is constant across `Active`/`Hovered`/`Pressed`, which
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
    let selected_hover = g.fill.subtle.over(selected_bg);
    let selected_press = g.fill.default.over(selected_bg);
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
