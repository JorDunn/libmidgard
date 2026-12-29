//! Split view styles: the [`divider`] between two panes, the
//! `iced::widget::pane_grid` style built from it ([`rest`]), and the theme
//! that dims an unfocused pane ([`PaneTheme`]).
//!
//! **iced has no divider at rest.** `pane_grid::Style` colors the split under
//! the pointer, the split that is being dragged and the region under a
//! dragged pane, and nothing else. The hairline at rest is therefore not in
//! [`rest`]: [`crate::widget::split_view`] draws it.

use std::borrow::Cow;
use std::ops::Deref;

use iced::widget::button::{self, Status};
use iced::widget::pane_grid::{Highlight, Line, Style};
use iced::{Background, Element};
use midgard_theme::{Chrome, Color, Theme};

use super::button::{self as button_style, SelectedLook};
use crate::convert::ColorExt;
use crate::widget::{self, DisclosureRow};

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

/// The theme to build the content of one pane with. In the pane with the
/// keyboard focus it is the window's theme. In any other pane `text.primary`
/// is lowered to `text.secondary`, and a selected row is softer.
///
/// It dereferences to [`Theme`], so it goes wherever a helper takes one.
/// [`crate::widget::split_view`] makes it for you.
///
/// **Text.** A container's text color reaches only text that sets no color of
/// its own, and `button::list_row`, `widget::text::body` and most other
/// helpers set `text.primary`. Built with this theme they all dim, and so does
/// an icon that you tint with its `text.primary`. The rule is the role:
/// whatever draws in `text.primary` dims, and no other role changes.
///
/// - **Dims:** the name in a row or tile that is not selected
///   (`button::list_row`, `selection_tile`, `menu_row`), `button::bare` and
///   `bare_icon`, the label of a checkbox, radio or toggle, the typed text of
///   `text_input::search` and `text_input::prompt`, the options of an open
///   `pick_list::menu`, the title of the active `tab::tab`, `text::body`, and
///   text inside a container such as `container::card` or `container::inset`.
/// - **Does not dim:** a selected segment, breadcrumb or hovered menu row
///   (`selection` with `on_selection`); what is labelled in
///   `control.rest_text`, which is `button::rest`, a segment at rest,
///   `text_input::rest`, `text_editor::rest`, and the fields of a pick list
///   and a combo box; anything `active`; accent text; status and category
///   colors; disabled text; and the text tiers below `text.primary`, such as
///   `button::muted`.
///
/// The other context's ground does not change either.
///
/// **Selected rows and tiles.** Style them with [`PaneTheme::list_row`] and
/// [`PaneTheme::selection_tile`], and color the icon and the metadata of a
/// selected one with [`PaneTheme::selected_text`]. A tree row comes from
/// [`PaneTheme::disclosure_row`]. `button::list_row` knows
/// nothing of panes and keeps the full `selection` in all of them. The softer
/// look is not a change to the `selection` role, because segments, breadcrumbs
/// and menus read that role too and stay as they are.
///
/// ```
/// use midgard::style::pane_grid::PaneTheme;
/// use midgard::{Chrome, Theme};
///
/// let t = Theme::default();
/// let pane = PaneTheme::new(&t, Chrome::Window, false);
/// let _row = pane.list_row(true, false);
/// assert_eq!(pane.window.text.primary, t.window.text.secondary);
/// assert_eq!(pane.selected_text(), t.window.text.primary);
/// ```
#[derive(Debug, Clone)]
pub struct PaneTheme<'a> {
    theme: Cow<'a, Theme>,
    cx: Chrome,
    focused: bool,
    selected: SelectedLook,
}

impl<'a> PaneTheme<'a> {
    /// The theme of a pane in `cx`. `focused` says whether the pane has the
    /// keyboard focus.
    pub fn new(t: &'a Theme, cx: Chrome, focused: bool) -> Self {
        let g = t.ground(cx);
        if focused {
            return Self {
                theme: Cow::Borrowed(t),
                cx,
                focused,
                selected: SelectedLook::selection(g),
            };
        }
        let mut dimmed = t.clone();
        let text = match cx {
            Chrome::Shell => &mut dimmed.shell.text,
            Chrome::Window => &mut dimmed.window.text,
        };
        text.primary = text.secondary;
        Self {
            theme: Cow::Owned(dimmed),
            cx,
            focused,
            selected: SelectedLook::soft(g),
        }
    }

    /// [`crate::style::button::list_row`] for a row in this pane.
    ///
    /// In an unfocused pane a selected row takes `fill.strong` with the
    /// `text.primary` of the focused pane. The fill is translucent, so
    /// `fill.subtle` on hover and `fill.default` on press lie over it.
    ///
    /// `cursor` is the keyboard cursor. Its ring shows in the focused pane
    /// only; an unfocused pane ignores it. On a selected row it needs
    /// [`PaneTheme::row_cursor_ring`] round the button to show.
    pub fn list_row(
        &self,
        selected: bool,
        cursor: bool,
    ) -> impl Fn(&iced::Theme, Status) -> button::Style + Clone {
        self.selectable(selected, cursor, self.theme.geometry.radius.row)
    }

    /// [`crate::style::button::selection_tile`] for a tile in this pane; see
    /// [`PaneTheme::list_row`]. The ring of a selected tile is
    /// [`PaneTheme::tile_cursor_ring`].
    pub fn selection_tile(
        &self,
        selected: bool,
        cursor: bool,
    ) -> impl Fn(&iced::Theme, Status) -> button::Style + Clone {
        self.selectable(selected, cursor, self.theme.geometry.radius.tile)
    }

    /// [`crate::widget::disclosure_row`] for a tree row in this pane: a
    /// selected row looks as with [`PaneTheme::list_row`], its chevron takes
    /// [`PaneTheme::selected_text`], and the ring of `row.focused` shows in
    /// the focused pane only.
    pub fn disclosure_row<'e, M: Clone + 'e>(
        &self,
        mut row: DisclosureRow<M>,
        content: impl Into<Element<'e, M>>,
    ) -> Element<'e, M> {
        row.focused &= self.focused;
        widget::disclosure_row_with(&self.theme, self.cx, self.selected, row, content.into())
    }

    /// [`crate::widget::row_cursor_ring`] for a row in this pane: put it round
    /// the button that has [`PaneTheme::list_row`], with the same `selected`
    /// and `cursor`. An unfocused pane draws no ring.
    pub fn row_cursor_ring<'e, M: 'e>(
        &self,
        selected: bool,
        cursor: bool,
        row: impl Into<Element<'e, M>>,
    ) -> Element<'e, M> {
        let cursor = cursor && self.focused;
        widget::row_cursor_ring(&self.theme, self.cx, selected, cursor, row)
    }

    /// [`crate::widget::tile_cursor_ring`] for a tile in this pane, round the
    /// button that has [`PaneTheme::selection_tile`]; see
    /// [`PaneTheme::row_cursor_ring`].
    pub fn tile_cursor_ring<'e, M: 'e>(
        &self,
        selected: bool,
        cursor: bool,
        tile: impl Into<Element<'e, M>>,
    ) -> Element<'e, M> {
        let cursor = cursor && self.focused;
        widget::tile_cursor_ring(&self.theme, self.cx, selected, cursor, tile)
    }

    /// The color of text and icons on a selected row or tile of this pane:
    /// `interaction.on_selection` in the focused pane, and the `text.primary`
    /// of the focused pane in any other.
    pub fn selected_text(&self) -> Color {
        self.selected.text
    }

    fn selectable(
        &self,
        selected: bool,
        cursor: bool,
        radius: f32,
    ) -> impl Fn(&iced::Theme, Status) -> button::Style + Clone {
        button_style::selectable(
            &self.theme,
            self.cx,
            selected,
            cursor && self.focused,
            radius,
            false,
            self.selected,
        )
    }
}

impl Deref for PaneTheme<'_> {
    type Target = Theme;

    fn deref(&self) -> &Theme {
        &self.theme
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{button, container, every_theme_and_chrome};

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
            assert!(*PaneTheme::new(&t, cx, true) == t, "{} {cx:?}", t.name);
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
            let dimmed = PaneTheme::new(&t, cx, false);
            assert!(*dimmed == expected, "{at}");
            // A second pass changes nothing.
            assert!(*PaneTheme::new(&dimmed, cx, false) == expected, "{at}");
        }
    }

    #[test]
    fn rows_and_tiles_dim_unless_they_are_selected() {
        let th = iced::Theme::Dark;
        for (t, cx) in every_theme_and_chrome() {
            let secondary = t.ground(cx).text.secondary.into_iced();
            let dimmed = PaneTheme::new(&t, cx, false);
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
            let dimmed = PaneTheme::new(&t, cx, false);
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

    fn flat(c: Color) -> Option<Background> {
        Some(Background::Color(c.into_iced()))
    }

    #[test]
    fn rows_of_the_focused_pane_are_plain_list_rows() {
        let th = iced::Theme::Dark;
        for (t, cx) in every_theme_and_chrome() {
            let pane = PaneTheme::new(&t, cx, true);
            assert_eq!(pane.selected_text(), t.ground(cx).interaction.on_selection);
            for selected in [false, true] {
                for cursor in [false, true] {
                    for status in STATUSES {
                        assert_eq!(
                            pane.list_row(selected, cursor)(&th, status),
                            button::list_row(&t, cx, selected, cursor)(&th, status)
                        );
                        assert_eq!(
                            pane.selection_tile(selected, cursor)(&th, status),
                            button::selection_tile(&t, cx, selected, cursor)(&th, status)
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_selected_row_of_an_unfocused_pane_is_the_strong_fill_without_a_ring() {
        let th = iced::Theme::Dark;
        for (t, cx) in every_theme_and_chrome() {
            let at = format!("{} {:?} {cx:?}", t.name, t.mode);
            let g = t.ground(cx);
            let strong = g.fill.strong;
            let pane = PaneTheme::new(&t, cx, false);
            assert_eq!(pane.selected_text(), g.text.primary, "{at}");
            for (status, fill) in [
                (Status::Active, strong),
                (Status::Hovered, g.fill.subtle.over(strong)),
                (Status::Pressed, g.fill.default.over(strong)),
                (Status::Disabled, strong),
            ] {
                for cursor in [false, true] {
                    let row = pane.list_row(true, cursor)(&th, status);
                    let tile = pane.selection_tile(true, cursor)(&th, status);
                    for (style, radius) in
                        [(row, t.geometry.radius.row), (tile, t.geometry.radius.tile)]
                    {
                        assert_eq!(style.background, flat(fill), "{at} {status:?}");
                        assert_eq!(style.text_color, g.text.primary.into_iced(), "{at}");
                        assert_eq!(style.border, crate::style::border_none(radius), "{at}");
                    }
                    // A row that is not selected dims and has no ring either.
                    assert_eq!(
                        pane.list_row(false, cursor)(&th, status),
                        button::list_row(&pane, cx, false, false)(&th, status),
                        "{at}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_soft_selected_row_reads_and_stands_apart_from_a_hovered_row() {
        for (t, cx) in every_theme_and_chrome() {
            let at = format!("{} {:?} {cx:?}", t.name, t.mode);
            let g = t.ground(cx);
            let pane = PaneTheme::new(&t, cx, false);
            // Rows lie on the ground or in a sunken panel.
            for ground in [g.surface.base, g.surface.sunken.over(g.surface.base)] {
                let soft = g.fill.strong.over(ground);
                let hover = g.fill.subtle.over(soft);
                let press = g.fill.default.over(soft);
                for fill in [soft, hover, press] {
                    let ratio = contrast(pane.selected_text(), fill);
                    assert!(ratio >= 4.5, "{at}: text {ratio:.2}");
                }
                let step = contrast(hover, soft);
                assert!(step > 1.05, "{at}: hover {step:.3}");
                let step = contrast(press, hover);
                assert!(step > 1.02, "{at}: press {step:.3}");
                // Against the fills of a row that is not selected.
                let step = contrast(soft, g.fill.subtle.over(ground));
                assert!(step > 1.15, "{at}: against hover {step:.3}");
                let step = contrast(soft, g.fill.default.over(ground));
                assert!(step > 1.05, "{at}: against press {step:.3}");
            }
        }
    }

    /// Every case that [`PaneTheme`]'s docs and the style guide list.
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
            ("current breadcrumb", |t, cx| {
                Some(button::breadcrumb(t, cx, true)(&TH, REST).text_color)
            }),
            ("hovered menu row", |t, cx| {
                Some(button::menu_row(t, cx, true)(&TH, Status::Hovered).text_color)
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
            let dimmed = PaneTheme::new(&t, cx, false);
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
