//! Window tab styles: [`tab`] and its [`close`] button.
//!
//! A tab is bare at rest and `fill.strong` when it is the open one. It never
//! takes `interaction.selection`: the content under a tab bar has a selected
//! row of its own, and that row stays the only strong color in the window
//! (style guide §8, "Tab bar").
//!
//! [`crate::widget::tab_bar`] assembles both into a tab bar.

use iced::widget::button::{Status, Style};
use iced::Background;
use midgard_theme::{Chrome, Color, Theme};

use crate::convert::ColorExt;

/// Whether a tab is the open one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabState {
    /// Any tab but the open one.
    Rest,
    /// The tab whose content is showing.
    Active,
}

/// One tab at `radius.control`.
///
/// - [`TabState::Rest`]: no fill and a `text.secondary` title, with
///   `fill.subtle` on hover and `fill.default` on press.
/// - [`TabState::Active`]: `fill.strong` and a `text.primary` title. Hover
///   and press change nothing: there is no stronger neutral fill, and a click
///   on the open tab does nothing.
///
/// `Status::Disabled` draws the look at rest. The title color never depends
/// on the status, so a glyph beside the title can take a fixed tint.
///
/// `focused` is the keyboard cursor, which iced buttons do not track: the
/// consumer passes it, and the tab draws [`crate::style::focus_border`]. The
/// ring is inside the tab in every theme, so a scrolling tab bar cannot clip
/// it. Its outer edge meets the ground, where it keeps at least 3:1 in both
/// built-in themes. Against the fill of the active tab on its inner side it
/// is lower in Classic: 2.58:1 on ink and 3.66:1 on ivory.
pub fn tab(
    t: &Theme,
    cx: Chrome,
    state: TabState,
    focused: bool,
) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    let g = t.ground(cx);
    let radius = t.geometry.radius.control;
    let (subtle, default, strong) = (g.fill.subtle, g.fill.default, g.fill.strong);
    let label = match state {
        TabState::Rest => g.text.secondary,
        TabState::Active => g.text.primary,
    };
    let border = if focused {
        super::focus_border(t, cx, radius)
    } else {
        super::border_none(radius)
    };
    move |_, status| {
        let fill = match (state, status) {
            (TabState::Active, _) => Some(strong),
            (TabState::Rest, Status::Hovered) => Some(subtle),
            (TabState::Rest, Status::Pressed) => Some(default),
            (TabState::Rest, Status::Active | Status::Disabled) => None,
        };
        styled(fill, label, border)
    }
}

/// The close button inside a tab: a bare element, with `fill.subtle` on hover
/// and `fill.default` on press. The fills are translucent, so each step shows
/// on top of the tab's own fill.
pub fn close(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    let g = t.ground(cx);
    let border = super::border_none(t.geometry.radius.control);
    let (subtle, default) = (g.fill.subtle, g.fill.default);
    let label = g.text.primary;
    move |_, status| {
        let fill = match status {
            Status::Hovered => Some(subtle),
            Status::Pressed => Some(default),
            Status::Active | Status::Disabled => None,
        };
        styled(fill, label, border)
    }
}

fn styled(fill: Option<Color>, label: Color, border: iced::Border) -> Style {
    let fill = fill.map(ColorExt::into_iced);
    Style {
        background: fill.map(Background::Color),
        text_color: label.into_iced(),
        border: super::border_over(border, fill.unwrap_or(iced::Color::TRANSPARENT)),
        ..Style::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::every_theme_and_chrome;

    const STATUSES: [Status; 4] = [
        Status::Active,
        Status::Hovered,
        Status::Pressed,
        Status::Disabled,
    ];

    fn draw(style: impl Fn(&iced::Theme, Status) -> Style, status: Status) -> Style {
        style(&iced::Theme::Dark, status)
    }

    fn flat(c: Color) -> Option<Background> {
        Some(Background::Color(c.into_iced()))
    }

    #[test]
    fn a_resting_tab_is_bare_and_steps_through_the_fills() {
        for (t, cx) in every_theme_and_chrome() {
            let g = t.ground(cx);
            for (status, fill) in [
                (Status::Active, None),
                (Status::Hovered, flat(g.fill.subtle)),
                (Status::Pressed, flat(g.fill.default)),
                (Status::Disabled, None),
            ] {
                let s = draw(tab(&t, cx, TabState::Rest, false), status);
                assert_eq!(s.background, fill, "{status:?}");
                assert_eq!(s.text_color, g.text.secondary.into_iced());
                assert_eq!(s.border.radius, t.geometry.radius.control.into());
                assert_eq!(s.border.width, 0.0);
            }
        }
    }

    #[test]
    fn the_active_tab_is_the_strong_fill_and_never_the_selection() {
        for (t, cx) in every_theme_and_chrome() {
            let g = t.ground(cx);
            for status in STATUSES {
                let s = draw(tab(&t, cx, TabState::Active, false), status);
                assert_eq!(s.background, flat(g.fill.strong), "{status:?}");
                assert_eq!(s.text_color, g.text.primary.into_iced());
                assert_ne!(s.background, flat(g.interaction.selection));
                assert_ne!(s.background, flat(g.interaction.active));
            }
        }
    }

    #[test]
    fn a_focused_tab_has_the_ring_in_both_states() {
        for (t, cx) in every_theme_and_chrome() {
            for state in [TabState::Rest, TabState::Active] {
                for status in STATUSES {
                    let s = draw(tab(&t, cx, state, true), status);
                    let ring = crate::style::focus_border(&t, cx, t.geometry.radius.control);
                    assert_eq!(s.border, ring);
                }
            }
        }
    }

    #[test]
    fn the_close_button_shows_only_under_the_pointer() {
        for (t, cx) in every_theme_and_chrome() {
            let g = t.ground(cx);
            for (status, fill) in [
                (Status::Active, None),
                (Status::Hovered, flat(g.fill.subtle)),
                (Status::Pressed, flat(g.fill.default)),
                (Status::Disabled, None),
            ] {
                assert_eq!(draw(close(&t, cx), status).background, fill);
            }
        }
    }

    /// WCAG relative luminance of an opaque color.
    fn luminance(c: Color) -> f64 {
        let linear = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
    }

    fn contrast(fg: Color, bg: Color) -> f64 {
        let (a, b) = (luminance(fg.over(bg)), luminance(bg));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn tab_titles_and_crosses_keep_their_contrast() {
        for (t, cx) in every_theme_and_chrome() {
            let g = t.ground(cx);
            let base = g.surface.base;
            let at = format!("{} {:?} {cx:?}", t.name, t.mode);
            // A title at rest, hovered and pressed, then the active one.
            for (text, fill) in [
                (g.text.secondary, base),
                (g.text.secondary, g.fill.subtle.over(base)),
                (g.text.secondary, g.fill.default.over(base)),
                (g.text.primary, g.fill.strong.over(base)),
            ] {
                let ratio = contrast(text, fill);
                assert!(ratio >= 4.5, "{at}: {ratio:.2} on {fill:?}");
            }
            // The cross on its own hover and pressed fill, over the tab's.
            for (glyph, under) in [
                (g.text.secondary, g.fill.subtle.over(base)),
                (g.text.primary, g.fill.strong.over(base)),
            ] {
                for fill in [g.fill.subtle, g.fill.default] {
                    let ratio = contrast(glyph, fill.over(under));
                    assert!(ratio >= 3.0, "{at}: cross {ratio:.2}");
                }
            }
        }
    }

    /// The fills are translucent, so a step of the close button shows on a
    /// tab that has a fill already.
    #[test]
    fn the_close_button_steps_show_on_the_fill_of_the_tab() {
        for (t, cx) in every_theme_and_chrome() {
            let g = t.ground(cx);
            for tab_fill in [g.fill.subtle, g.fill.strong] {
                let under = tab_fill.over(g.surface.base);
                let hover = contrast(g.fill.subtle.over(under), under);
                let press = contrast(g.fill.default.over(under), under);
                let at = format!("{} {:?} {cx:?}", t.name, t.mode);
                assert!(hover > 1.05, "{at}: hover {hover:.3}");
                assert!(press > hover, "{at}: press {press:.3}");
            }
        }
    }

    /// The ring's outer edge meets the ground, whatever the tab's own fill.
    #[test]
    fn the_focus_ring_stands_out_from_the_ground_round_the_tab() {
        for (t, cx) in every_theme_and_chrome() {
            let g = t.ground(cx);
            let ring = contrast(g.interaction.focus, g.surface.base);
            assert!(ring >= 3.0, "{} {:?} {cx:?}: {ring:.2}", t.name, t.mode);
        }
    }
}
