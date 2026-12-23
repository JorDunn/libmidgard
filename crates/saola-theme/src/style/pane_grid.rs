//! Split view styles: the [`divider`] between two panes, the
//! `iced::widget::pane_grid` style built from it ([`rest`]), and the theme
//! that dims an unfocused pane ([`content_theme`]).
//!
//! **iced has no divider at rest.** `pane_grid::Style` colors the split under
//! the pointer, the split that is being dragged and the region under a
//! dragged pane, and nothing else. The hairline at rest is therefore not in
//! [`rest`]: [`crate::widget::split_view`] draws it.

use std::borrow::Cow;

use iced::widget::pane_grid::{Highlight, Line, Style};
use iced::Background;
use saola_tokens::{Chrome, Theme};

use crate::convert::ColorExt;

/// What a divider that can be dragged is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Divider {
    /// Nothing points at it.
    Rest,
    /// The pointer is over its handle.
    Hovered,
    /// It is being dragged.
    Picked,
}

/// A divider's color and width.
///
/// - [`Divider::Rest`]: `rule.hairline`, `stroke.hairline` wide.
/// - [`Divider::Hovered`]: `fill.default` over the whole handle,
///   `sizes.split_handle` wide.
/// - [`Divider::Picked`]: `fill.strong`, as wide.
///
/// The two fills are translucent and go over the line at rest, which stays
/// visible through them. Reserve `sizes.split_handle` for the divider in every
/// state, with the line in the middle, and nothing moves on hover.
///
/// It is separate from [`rest`] for a divider outside a `pane_grid`, such as
/// the edge of a panel that can be resized.
pub fn divider(t: &Theme, cx: Chrome, state: Divider) -> Line {
    let g = t.ground(cx);
    let (color, width) = match state {
        Divider::Rest => (g.rule.hairline, t.geometry.stroke.hairline),
        Divider::Hovered => (g.fill.default, t.sizes.split_handle),
        Divider::Picked => (g.fill.strong, t.sizes.split_handle),
    };
    Line {
        color: color.into_iced(),
        width,
    }
}

/// The style of a `pane_grid`: the hovered and picked [`divider`], and
/// `fill.default` at `radius.window` for the region under a dragged pane.
///
/// Use [`crate::widget::split_view`] when you can. A `pane_grid` of your own
/// has no line at rest (see the [module docs](self)), and needs
/// `.spacing(sizes.split_handle)`, `.min_size(sizes.pane_min_width)` and
/// `.on_resize(0, ..)`.
pub fn rest(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme) -> Style + Clone {
    let hovered_split = divider(t, cx, Divider::Hovered);
    let picked_split = divider(t, cx, Divider::Picked);
    let hovered_region = Highlight {
        background: Background::Color(t.ground(cx).fill.default.into_iced()),
        border: super::border_none(t.geometry.radius.window),
    };
    move |_| Style {
        hovered_region,
        picked_split,
        hovered_split,
    }
}

/// The theme to build a pane's content with: `t` itself for the pane with the
/// keyboard focus, and a copy with `text.primary` lowered to `text.secondary`
/// for any other pane.
///
/// A container's text color reaches only text that sets no color of its own,
/// and `button::list_row`, `widget::text::body` and most other helpers set
/// `text.primary`. Built with this theme they all dim, and so does an icon
/// that you tint with its `text.primary`.
///
/// The rule is the role: whatever draws in `text.primary` dims, and nothing
/// else changes.
///
/// - **Dims:** the name in a row or tile that is not selected
///   (`button::list_row`, `selection_tile`, `menu_row`), `button::bare` and
///   `bare_icon`, the label of a checkbox, radio or toggle, the typed text of
///   `text_input::search` and `text_input::prompt`, the options of an open
///   `pick_list::menu`, the title of the active `tab::tab`, `text::body`, and
///   text inside a container such as `container::card` or `container::inset`.
/// - **Does not dim:** a selected row, tile or segment (`selection` with
///   `on_selection`); what is labelled in `control.rest_text`, which is
///   `button::rest`, a segment at rest, `text_input::rest`,
///   `text_editor::rest`, and the fields of a pick list and a combo box;
///   anything `active`; accent text; status and category colors; disabled
///   text; and the text tiers below `text.primary`, such as `button::muted`.
///
/// The other context's ground does not change either.
///
/// [`crate::widget::split_view`] calls this for you.
///
/// ```
/// use saola_theme::{style, Chrome, Theme};
///
/// let t = Theme::default();
/// let cx = Chrome::Window;
/// let pane = style::pane_grid::content_theme(&t, cx, false);
/// let _row = style::button::list_row(&pane, cx, false, false);
/// assert_eq!(pane.window.text.primary, t.window.text.secondary);
/// ```
pub fn content_theme(t: &Theme, cx: Chrome, focused: bool) -> Cow<'_, Theme> {
    if focused {
        return Cow::Borrowed(t);
    }
    let mut dimmed = t.clone();
    let text = match cx {
        Chrome::Shell => &mut dimmed.shell.text,
        Chrome::Window => &mut dimmed.window.text,
    };
    text.primary = text.secondary;
    Cow::Owned(dimmed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{button, container, every_theme_and_chrome};
    use iced::widget::button::Status;
    use saola_tokens::Color;

    const STATUSES: [Status; 4] = [
        Status::Active,
        Status::Hovered,
        Status::Pressed,
        Status::Disabled,
    ];

    /// The contrast of `fg` on the opaque `bg`.
    fn contrast(fg: Color, bg: Color) -> f64 {
        let (a, b) = (fg.over(bg).relative_luminance(), bg.relative_luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn a_divider_is_a_hairline_that_fills_its_handle_under_the_pointer() {
        for (t, cx) in every_theme_and_chrome() {
            let g = t.ground(cx);
            for (state, color, width) in [
                (Divider::Rest, g.rule.hairline, t.geometry.stroke.hairline),
                (Divider::Hovered, g.fill.default, t.sizes.split_handle),
                (Divider::Picked, g.fill.strong, t.sizes.split_handle),
            ] {
                let line = divider(&t, cx, state);
                assert_eq!(line.color, color.into_iced(), "{state:?}");
                assert_eq!(line.width, width, "{state:?}");
            }
            let style = rest(&t, cx)(&iced::Theme::Dark);
            assert_eq!(style.hovered_split, divider(&t, cx, Divider::Hovered));
            assert_eq!(style.picked_split, divider(&t, cx, Divider::Picked));
        }
    }

    #[test]
    fn each_step_of_the_divider_shows_on_the_ground_and_over_its_line() {
        for (t, cx) in every_theme_and_chrome() {
            let g = t.ground(cx);
            let at = format!("{} {:?} {cx:?}", t.name, t.mode);
            let base = g.surface.base;
            let line = contrast(g.rule.hairline, base);
            let hovered = contrast(g.fill.default, base);
            let picked = contrast(g.fill.strong, base);
            assert!(line > 1.15, "{at}: line {line:.3}");
            assert!(hovered > 1.15, "{at}: hovered {hovered:.3}");
            assert!(picked > hovered + 0.05, "{at}: picked {picked:.3}");
            // The line stays visible through both fills.
            for fill in [g.fill.default, g.fill.strong] {
                let under = fill.over(base);
                let over_line = fill.over(g.rule.hairline.over(base));
                let ratio = contrast(over_line, under);
                assert!(ratio > 1.08, "{at}: line under a fill {ratio:.3}");
            }
        }
    }

    #[test]
    fn the_focused_pane_keeps_the_theme() {
        for (t, cx) in every_theme_and_chrome() {
            assert!(*content_theme(&t, cx, true) == t, "{} {cx:?}", t.name);
        }
    }

    #[test]
    fn only_primary_text_of_one_context_drops_in_an_unfocused_pane() {
        for (t, cx) in every_theme_and_chrome() {
            let mut expected = t.clone();
            match cx {
                Chrome::Shell => expected.shell.text.primary = t.shell.text.secondary,
                Chrome::Window => expected.window.text.primary = t.window.text.secondary,
            }
            let at = format!("{} {:?} {cx:?}", t.name, t.mode);
            assert!(expected != t, "{at}");
            let dimmed = content_theme(&t, cx, false);
            assert!(*dimmed == expected, "{at}");
            // A second pass changes nothing.
            assert!(*content_theme(&dimmed, cx, false) == expected, "{at}");
        }
    }

    #[test]
    fn rows_and_tiles_dim_unless_they_are_selected() {
        let th = iced::Theme::Dark;
        for (t, cx) in every_theme_and_chrome() {
            let secondary = t.ground(cx).text.secondary.into_iced();
            let dimmed = content_theme(&t, cx, false);
            for status in STATUSES {
                for (style, plain, selected, selected_plain) in [
                    (
                        button::list_row(&dimmed, cx, false, false)(&th, status),
                        button::list_row(&t, cx, false, false)(&th, status),
                        button::list_row(&dimmed, cx, true, false)(&th, status),
                        button::list_row(&t, cx, true, false)(&th, status),
                    ),
                    (
                        button::selection_tile(&dimmed, cx, false, false)(&th, status),
                        button::selection_tile(&t, cx, false, false)(&th, status),
                        button::selection_tile(&dimmed, cx, true, false)(&th, status),
                        button::selection_tile(&t, cx, true, false)(&th, status),
                    ),
                ] {
                    assert_eq!(style.text_color, secondary);
                    assert_ne!(style.text_color, plain.text_color);
                    assert_eq!(style.background, plain.background);
                    assert_eq!(selected, selected_plain);
                }
            }
        }
    }

    #[test]
    fn dimmed_text_keeps_its_contrast_on_every_fill_of_a_row() {
        for (t, cx) in every_theme_and_chrome() {
            let dimmed = content_theme(&t, cx, false);
            let g = dimmed.ground(cx);
            let base = g.surface.base;
            for under in [
                base,
                g.fill.subtle.over(base),
                g.fill.default.over(base),
                g.surface.sunken.over(base),
            ] {
                let ratio = contrast(g.text.primary, under);
                assert!(ratio >= 4.5, "{} {:?} {cx:?}: {ratio:.2}", t.name, t.mode);
            }
        }
    }

    #[test]
    fn the_pane_container_dims_inherited_text_and_draws_nothing() {
        for (t, cx) in every_theme_and_chrome() {
            let text = &t.ground(cx).text;
            for (focused, tier) in [(true, text.primary), (false, text.secondary)] {
                let s = container::pane(&t, cx, focused)(&iced::Theme::Dark);
                assert_eq!(s.text_color, Some(tier.into_iced()));
                assert_eq!(s.background, None);
                assert_eq!(s.border.width, 0.0);
            }
        }
    }

    /// Every case that [`content_theme`]'s docs and the style guide list.
    #[test]
    fn text_primary_dims_and_every_other_role_keeps_its_color() {
        use crate::style::{
            combo_box, pick_list, radio, segmented, tab, text_editor, text_input, toggles,
        };
        use iced::widget::{
            checkbox, radio as radio_widget, text_editor as editor, text_input as input, toggler,
        };

        type Text = fn(&Theme, Chrome) -> Option<iced::Color>;
        const TH: iced::Theme = iced::Theme::Dark;
        const REST: Status = Status::Active;
        let dims: [(&str, Text); 13] = [
            ("list_row", |t, cx| {
                Some(button::list_row(t, cx, false, false)(&TH, REST).text_color)
            }),
            ("selection_tile", |t, cx| {
                Some(button::selection_tile(t, cx, false, false)(&TH, REST).text_color)
            }),
            ("menu_row", |t, cx| {
                Some(button::menu_row(t, cx, true)(&TH, REST).text_color)
            }),
            ("bare", |t, cx| {
                Some(button::bare(t, cx)(&TH, REST).text_color)
            }),
            ("bare_icon", |t, cx| {
                Some(button::bare_icon(t, cx, false)(&TH, REST).text_color)
            }),
            ("checkbox", |t, cx| {
                let status = checkbox::Status::Active { is_checked: true };
                toggles::checkbox(t, cx)(&TH, status).text_color
            }),
            ("toggler", |t, cx| {
                let status = toggler::Status::Active { is_toggled: false };
                toggles::toggler(t, cx)(&TH, status).text_color
            }),
            ("search", |t, cx| {
                Some(text_input::search(t, cx)(&TH, input::Status::Active).value)
            }),
            ("prompt", |t, cx| {
                Some(text_input::prompt(t, cx)(&TH, input::Status::Active).value)
            }),
            ("pick_list menu", |t, cx| {
                Some(pick_list::menu(t, cx)(&TH).text_color)
            }),
            ("active tab", |t, cx| {
                Some(tab::tab(t, cx, tab::TabState::Active, false)(&TH, REST).text_color)
            }),
            ("card", |t, cx| container::card(t, cx)(&TH).text_color),
            ("inset", |t, cx| container::inset(t, cx)(&TH).text_color),
        ];
        let keeps: [(&str, Text); 11] = [
            ("selected row", |t, cx| {
                Some(button::list_row(t, cx, true, false)(&TH, REST).text_color)
            }),
            ("selected tile", |t, cx| {
                Some(button::selection_tile(t, cx, true, false)(&TH, REST).text_color)
            }),
            ("selected segment", |t, cx| {
                Some(segmented::segment(t, cx, true)(&TH, REST).text_color)
            }),
            ("segment at rest", |t, cx| {
                Some(segmented::segment(t, cx, false)(&TH, REST).text_color)
            }),
            ("button at rest", |t, cx| {
                Some(button::rest(t, cx)(&TH, REST).text_color)
            }),
            ("active button", |t, cx| {
                Some(button::active(t, cx)(&TH, REST).text_color)
            }),
            ("muted button", |t, cx| {
                Some(button::muted(t, cx)(&TH, REST).text_color)
            }),
            ("form field", |t, cx| {
                Some(text_input::rest(t, cx)(&TH, input::Status::Active).value)
            }),
            ("text editor", |t, cx| {
                Some(text_editor::rest(t, cx)(&TH, editor::Status::Active).value)
            }),
            ("pick list field", |t, cx| {
                let status = iced::widget::pick_list::Status::Active;
                Some(pick_list::field(t, cx)(&TH, status).text_color)
            }),
            ("combo box field", |t, cx| {
                Some(combo_box::field(t, cx)(&TH, input::Status::Active).value)
            }),
        ];
        for (t, cx) in every_theme_and_chrome() {
            let at = format!("{} {:?} {cx:?}", t.name, t.mode);
            let text = &t.ground(cx).text;
            let dimmed = content_theme(&t, cx, false);
            for (name, color) in dims {
                assert_eq!(color(&t, cx), Some(text.primary.into_iced()), "{at} {name}");
                assert_eq!(
                    color(&dimmed, cx),
                    Some(text.secondary.into_iced()),
                    "{at} {name}"
                );
            }
            for (name, color) in keeps {
                assert_eq!(color(&dimmed, cx), color(&t, cx), "{at} {name}");
            }
            // A radio sets no label color, so its label dims with the pane.
            let status = radio_widget::Status::Active { is_selected: true };
            assert_eq!(radio::radio(&dimmed, cx)(&TH, status).text_color, None);
        }
    }
}
