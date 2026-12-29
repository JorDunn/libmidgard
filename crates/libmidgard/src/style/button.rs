//! Button styles: `rest`, `active`, `emphasis`, `muted`, `bare`,
//! `list_row`, `selection_tile`, `app_tile`, `menu_row`, `breadcrumb`,
//! `bare_icon`.
//!
//! The one rule, applied to buttons:
//!
//! - [`rest`] — a control at rest: `control.rest` with `control.rest_text`,
//!   outlined in `rule.hairline` at `stroke.control_border` (0 in Classic,
//!   a hairline in Index). The theme file says what a rest control looks
//!   like in each chrome (Classic: a solid ivory pill in the shell, a
//!   translucent fill in an ink or paper window).
//! - [`active`] — on / live / the primary action: `interaction.active` with
//!   `interaction.on_active`.
//! - [`emphasis`] — [`rest`] or [`active`] behind one closure type, picked
//!   by a `bool`, for consumers that flip a button between the two.
//! - [`rest_faded`]/[`emphasis_faded`] — [`rest`]/[`emphasis`] at an `alpha`
//!   opacity, for a button drawn inside a fading toast or card (iced 0.14 has
//!   no subtree opacity, so the fade has to reach every painted color).
//!   `rest`/`emphasis` are thin `alpha: 1.0` wrappers over these.
//! - [`muted`] — muted / off-ish: a `fill.subtle` control with a
//!   `text.secondary` label, quieter than `rest`.
//! - [`bare`] — label only; hover/press surface it through the fill steps.
//! - [`list_row`] — a content row (file listing, sidebar place): [`bare`]'s
//!   progression at rest, `interaction.selection` when `selected`.
//! - [`selection_tile`] — [`list_row`]'s exact recipe at `radius.tile`, for
//!   grid-view tiles.
//! - [`app_tile`] — a launcher grid cell: [`selection_tile`]'s shape and
//!   rest/hover, but the selection on press too, because tapping a tile
//!   launches the app — the press *is* the selection (Index keeps a neutral
//!   press).
//! - [`menu_row`] — a menu option: quiet at rest, the selection the moment
//!   it is hovered ("hover is the selection preview").
//! - [`breadcrumb`] — a file-picker path segment (style guide §8): quiet
//!   (`text.secondary` label, `fill.subtle` hover) for a segment you can
//!   still navigate to; the current segment ignores `Status` entirely and
//!   always draws the selection.
//! - [`bare_icon`] — a click target with **no background at any state**
//!   (style guide §8's power/boot menu: "Icons sit directly on the surface").
//!   Hover rides the glyph's own tint, which a button style closure can't
//!   reach — see [`crate::widget::bare_icon_item`]. The one thing this style
//!   draws is the keyboard-focus ring, where `stroke.ring_offset` is not
//!   above zero.
//!
//! There is deliberately no `danger` variant: controls use
//! `interaction.active` for the live action, including a destructive
//! confirm. Destructive confirmation is a consumer *pattern* (wording,
//! placement, a second step); a dialog may add a `status.danger` icon.
//!
//! ## How hover/press are derived
//!
//! State layering moves through the fill steps, never new hues. Controls
//! read the resolver's finished colors (`control.rest_hover`,
//! `interaction.active_hover`, ...), which already composite the step over
//! the rest fill. Bare elements pick a translucent fill step and let iced
//! blend it. A selected row or tile has no derived hover role, so its
//! hover and press lay `on_selection` at 0.07 / 0.12 over
//! `interaction.selection` — spec section 3.1's `active_hover` recipe (see
//! `style::selected_states`).
//!
//! ## Focus
//!
//! iced 0.14's `button::Status` is exactly `Active | Hovered | Pressed |
//! Disabled` — there is no focus variant, so the focus ring cannot be
//! expressed here. Use [`crate::style::focus_border`] from consumer code
//! that tracks keyboard focus itself.
//!
//! [`list_row`], [`selection_tile`] and [`app_tile`] draw that border when
//! `focused`. On a `selected` one it cannot be seen where the theme has one
//! color for `focus` and `selection`, as both built-in themes do. Put
//! [`crate::widget::row_cursor_ring`] or [`crate::widget::tile_cursor_ring`]
//! round the button to show the cursor there too.

use iced::widget::button::{Status, Style};
use iced::Background;
use midgard_theme::{Chrome, Color};
use midgard_theme::{Ground, Theme};

use crate::convert::ColorExt;

/// Assemble a [`Style`] from an optional background, a label color and a
/// border. `..Style::default()` keeps iced's own defaults for shadow and
/// pixel snapping.
fn styled(background: Option<iced::Color>, text_color: iced::Color, border: iced::Border) -> Style {
    Style {
        background: background.map(Background::Color),
        text_color,
        border,
        ..Style::default()
    }
}

/// [`styled`] with no border at `radius`.
fn pill(background: Option<iced::Color>, text_color: iced::Color, radius: f32) -> Style {
    styled(background, text_color, super::border_none(radius))
}

/// The resting control's four colors and outline, shared by [`rest_faded`]
/// and [`emphasis_faded`] so the two recipes cannot drift apart.
#[derive(Clone, Copy)]
struct RestRecipe {
    rest: Color,
    hover: Color,
    press: Color,
    label: Color,
    outline: Color,
    outline_width: f32,
}

fn rest_recipe(t: &Theme, cx: Chrome) -> RestRecipe {
    let g = t.ground(cx);
    RestRecipe {
        rest: g.control.rest,
        hover: g.control.rest_hover,
        press: g.control.rest_pressed,
        label: g.control.rest_text,
        outline: g.rule.hairline,
        outline_width: t.geometry.stroke.control_border,
    }
}

/// A control at rest — off, unselected, available: `control.rest` with
/// `control.rest_text`, hovering to `control.rest_hover` and pressing to
/// `control.rest_pressed`, outlined in `rule.hairline` at
/// `stroke.control_border`. Disabled is `fill.subtle` with `text.disabled`.
pub fn rest(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    rest_faded(t, cx, 1.0)
}

/// [`rest`] at `alpha` opacity: the identical recipe, with every arm's
/// background, label *and* outline color — [`Status::Disabled`] included —
/// scaled by [`crate::convert::ColorExt::with_opacity`]. [`rest`] is the
/// thin `alpha: 1.0` wrapper over this function, so the two recipes cannot
/// drift apart.
///
/// Exists for a control drawn inside a fading toast or card: iced 0.14 has
/// no subtree opacity, so a view fading the card around a button must also
/// fade the button itself, the same reason
/// [`crate::style::container::notification_card`] takes `alpha`.
///
/// `alpha` is clamped to `0.0..=1.0` (a non-finite value reads as `1.0`).
pub fn rest_faded(
    t: &Theme,
    cx: Chrome,
    alpha: f32,
) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    emphasis_faded(t, cx, false, alpha)
}

/// On, live, the primary action — `interaction.active` with
/// `interaction.on_active`, hovering and pressing through the resolver's
/// `active_hover` / `active_pressed`. Disabled is `fill.subtle` with
/// `text.disabled`.
pub fn active(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    let g = t.ground(cx);
    let radius = t.geometry.radius.control;
    let (fill, hover, press, label) = (
        g.interaction.active,
        g.interaction.active_hover,
        g.interaction.active_pressed,
        g.interaction.on_active,
    );
    let (disabled_bg, disabled_fg) = (g.fill.subtle, g.text.disabled);
    move |_, status| match status {
        Status::Active => pill(Some(fill.into_iced()), label.into_iced(), radius),
        Status::Hovered => pill(Some(hover.into_iced()), label.into_iced(), radius),
        Status::Pressed => pill(Some(press.into_iced()), label.into_iced(), radius),
        Status::Disabled => pill(
            Some(disabled_bg.into_iced()),
            disabled_fg.into_iced(),
            radius,
        ),
    }
}

/// Muted / off-ish — a quiet control for states like volume muted or Wi-Fi
/// offline: same geometry as [`rest`], but a `fill.subtle` fill with a
/// `text.secondary` label. Hover and press step the fill deeper
/// (`fill.subtle → fill.default → fill.strong`); the fills are
/// translucent, so iced blends them over the ground.
pub fn muted(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    let g = t.ground(cx);
    let radius = t.geometry.radius.control;
    let (subtle, default, strong) = (g.fill.subtle, g.fill.default, g.fill.strong);
    let (label, disabled) = (g.text.secondary, g.text.disabled);
    move |_, status| match status {
        Status::Active => pill(Some(subtle.into_iced()), label.into_iced(), radius),
        Status::Hovered => pill(Some(default.into_iced()), label.into_iced(), radius),
        Status::Pressed => pill(Some(strong.into_iced()), label.into_iced(), radius),
        Status::Disabled => pill(Some(subtle.into_iced()), disabled.into_iced(), radius),
    }
}

/// A list/sidebar row — the style guide's §8 "Lists, menus and grids" row at
/// `radius.row`: **transparent at rest** (the row is content sitting
/// directly on its ground, not a control), `fill.subtle` on hover,
/// `fill.default` on press, `text.primary` label.
///
/// With `selected`, the row takes `interaction.selection` with
/// `interaction.on_selection` across every state:
/// - selected hover: `on_selection` at 0.07 over `selection` (the ground's
///   `active_hover` when the selection is the active color);
/// - selected press: `on_selection` at 0.12 over `selection` (the ground's
///   `active_pressed` when the selection is the active color).
///
/// Rows are content, not controls, so `Status::Disabled` (which is also
/// what a row without `.on_press` reports) draws exactly the rest state.
///
/// `focused` is the keyboard cursor: iced buttons have no
/// `Status::Focused`, so the consumer tracks the cursor itself and passes it
/// here, and the row draws the [`crate::style::focus_border`] ring in place
/// of its transparent border. It has to be a parameter rather than an
/// overlay because `button::Style` has exactly one `border` field.
///
/// A row that can be `selected` and `focused` at once also needs
/// [`crate::widget::row_cursor_ring`] round it, or the ring cannot be seen on
/// the selection in either built-in theme.
pub fn list_row(
    t: &Theme,
    cx: Chrome,
    selected: bool,
    focused: bool,
) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    let look = SelectedLook::selection(t.ground(cx));
    selectable(t, cx, selected, focused, t.geometry.radius.row, false, look)
}

/// A grid-view tile — [`list_row`]'s exact recipe at `radius.tile`: a grid
/// tile is the two-dimensional analogue of a list row. Pair it with the
/// `sizes.grid_tile*` sizes for geometry.
///
/// - selected hover: `on_selection` at 0.07 over `selection` (the ground's
///   `active_hover` when the selection is the active color);
/// - selected press: `on_selection` at 0.12 over `selection` (the ground's
///   `active_pressed` when the selection is the active color).
///
/// A tile that can be `selected` and `focused` at once also needs
/// [`crate::widget::tile_cursor_ring`] round it; see [`list_row`].
pub fn selection_tile(
    t: &Theme,
    cx: Chrome,
    selected: bool,
    focused: bool,
) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    let look = SelectedLook::selection(t.ground(cx));
    selectable(
        t,
        cx,
        selected,
        focused,
        t.geometry.radius.tile,
        false,
        look,
    )
}

/// One app cell in the launcher's grid layout (style guide §7, "Launcher
/// (grid)"): [`selection_tile`]'s shape and rest/hover, but the selection
/// fill on press too, because tapping a tile launches the app — the press
/// *is* the selection. Pair it with the `sizes.launcher_tile*` sizes.
///
/// Where the selection is the color of `text.primary` (Index), an
/// unselected tile presses with `fill.default` instead: content drawn in
/// `text.primary`, such as the missing-icon glyph, cannot follow the press
/// and would disappear on the selection.
///
/// - selected hover: `on_selection` at 0.07 over `selection` (the ground's
///   `active_hover` when the selection is the active color);
/// - selected press: `on_selection` at 0.12 over `selection` (the ground's
///   `active_pressed` when the selection is the active color).
///
/// `focused` draws the [`crate::style::focus_border`] ring, as in
/// [`list_row`]; a tile that can be both also needs
/// [`crate::widget::tile_cursor_ring`]. `Status::Disabled` draws the rest state: an app that can't
/// launch is removed from the grid rather than grayed out.
pub fn app_tile(
    t: &Theme,
    cx: Chrome,
    selected: bool,
    focused: bool,
) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    let look = SelectedLook::selection(t.ground(cx));
    selectable(t, cx, selected, focused, t.geometry.radius.tile, true, look)
}

/// The colors of a selected row or tile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SelectedLook {
    pub(crate) fill: Color,
    pub(crate) hover: Color,
    pub(crate) press: Color,
    pub(crate) text: Color,
}

impl SelectedLook {
    /// `interaction.selection` with `interaction.on_selection`.
    pub(crate) fn selection(g: &Ground) -> Self {
        let (hover, press) = super::selected_states(g);
        Self {
            fill: g.interaction.selection,
            hover,
            press,
            text: g.interaction.on_selection,
        }
    }

    /// The softer look in a pane without the keyboard focus: `fill.strong`
    /// with `text.primary`, and the lower fill steps laid over it.
    pub(crate) fn soft(g: &Ground) -> Self {
        let fill = g.fill.strong;
        Self {
            fill,
            hover: g.fill.subtle.over(fill),
            press: g.fill.default.over(fill),
            text: g.text.primary,
        }
    }
}

/// The shared body of [`list_row`], [`selection_tile`] and [`app_tile`]:
/// one recipe, two radiuses, `press_selects` for the launcher tile, and the
/// `look` when selected.
/// The press keeps the neutral fill where the selection would hide
/// `text.primary` content (see [`app_tile`]).
pub(crate) fn selectable(
    t: &Theme,
    cx: Chrome,
    selected: bool,
    focused: bool,
    radius: f32,
    press_selects: bool,
    look: SelectedLook,
) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    let g = t.ground(cx);
    let (subtle, default) = (g.fill.subtle, g.fill.default);
    let label = g.text.primary;
    let press_selects = press_selects && look.fill != label;
    let border = if focused {
        super::focus_border(t, cx, radius)
    } else {
        super::border_none(radius)
    };
    move |_, status| {
        // The focus ring is this button's border, so it goes over this fill.
        let styled = |background: Option<iced::Color>, text| {
            let fill = background.unwrap_or(iced::Color::TRANSPARENT);
            styled(background, text, super::border_over(border, fill))
        };
        let selected_look =
            |background: Color| styled(Some(background.into_iced()), look.text.into_iced());
        if selected {
            return selected_look(match status {
                Status::Hovered => look.hover,
                Status::Pressed => look.press,
                Status::Active | Status::Disabled => look.fill,
            });
        }
        match status {
            Status::Pressed if press_selects => selected_look(look.fill),
            Status::Hovered => styled(Some(subtle.into_iced()), label.into_iced()),
            Status::Pressed => styled(Some(default.into_iced()), label.into_iced()),
            Status::Active | Status::Disabled => styled(None, label.into_iced()),
        }
    }
}

/// A label-only button: transparent at rest, surfacing through
/// `fill.subtle` → `fill.default` on hover/press, `text.primary` label.
pub fn bare(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    let g = t.ground(cx);
    let radius = t.geometry.radius.control;
    let (subtle, default) = (g.fill.subtle, g.fill.default);
    let (label, disabled) = (g.text.primary, g.text.disabled);
    move |_, status| match status {
        Status::Active => pill(None, label.into_iced(), radius),
        Status::Hovered => pill(Some(subtle.into_iced()), label.into_iced(), radius),
        Status::Pressed => pill(Some(default.into_iced()), label.into_iced(), radius),
        Status::Disabled => pill(None, disabled.into_iced(), radius),
    }
}

/// One option row in a menu (a tray menu, a context menu) at `radius.row`
/// — quiet at rest, and the full `interaction.selection` fill with its
/// `on_selection` label the moment it is hovered or pressed: **hover is the
/// selection preview** in a menu.
///
/// `enabled` picks the resting label: `text.primary` when the item is
/// actionable, `text.disabled` when not. It is a parameter (not derived
/// from `Status::Disabled`) because a button without `.on_press` reports
/// `Status::Disabled` unconditionally, so the status alone cannot tell a
/// disabled item from an enabled one.
pub fn menu_row(
    t: &Theme,
    cx: Chrome,
    enabled: bool,
) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    let g = t.ground(cx);
    let radius = t.geometry.radius.row;
    let selection = g.interaction.selection;
    let on_selection = g.interaction.on_selection;
    let rest_label = if enabled {
        g.text.primary
    } else {
        g.text.disabled
    };
    move |_, status| match status {
        Status::Hovered | Status::Pressed => pill(
            Some(selection.into_iced()),
            on_selection.into_iced(),
            radius,
        ),
        Status::Active | Status::Disabled => pill(None, rest_label.into_iced(), radius),
    }
}

/// [`rest`] or [`active`], picked by `emphasized`, behind **one** closure
/// type.
///
/// `rest` and `active` each return their own opaque `impl Fn` type, so an
/// `if`/`else` over the two can't unify on the style argument. This helper
/// does the branching *inside* a single closure instead: both recipes are
/// computed into locals up front, and `emphasized` selects between them per
/// status.
pub fn emphasis(
    t: &Theme,
    cx: Chrome,
    emphasized: bool,
) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    emphasis_faded(t, cx, emphasized, 1.0)
}

/// [`emphasis`] at `alpha` opacity: the identical branching, with every
/// arm's background, label and outline color — [`Status::Disabled`]
/// included — scaled by [`crate::convert::ColorExt::with_opacity`].
/// [`emphasis`] and [`rest_faded`] are thin wrappers over this function.
///
/// `alpha` is clamped to `0.0..=1.0` (a non-finite value reads as `1.0`).
pub fn emphasis_faded(
    t: &Theme,
    cx: Chrome,
    emphasized: bool,
    alpha: f32,
) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    let alpha = super::clamp_alpha(alpha);
    let g = t.ground(cx);
    let radius = t.geometry.radius.control;
    let r = rest_recipe(t, cx);
    let (active, active_hover, active_press, active_label) = (
        g.interaction.active,
        g.interaction.active_hover,
        g.interaction.active_pressed,
        g.interaction.on_active,
    );
    let (disabled_bg, disabled_fg) = (g.fill.subtle, g.text.disabled);
    move |_, status| {
        let (background, label) = match (emphasized, status) {
            (_, Status::Disabled) => (disabled_bg, disabled_fg),
            (true, Status::Active) => (active, active_label),
            (true, Status::Hovered) => (active_hover, active_label),
            (true, Status::Pressed) => (active_press, active_label),
            (false, Status::Active) => (r.rest, r.label),
            (false, Status::Hovered) => (r.hover, r.label),
            (false, Status::Pressed) => (r.press, r.label),
        };
        // Only the resting control carries the outline; the active fill is
        // its own boundary.
        let border = if emphasized {
            super::border_none(radius)
        } else {
            let mut border = super::border_over(
                iced::Border {
                    color: r.outline.into_iced(),
                    width: r.outline_width,
                    radius: radius.into(),
                },
                background.into_iced(),
            );
            border.color.a *= alpha;
            border
        };
        styled(
            Some(background.with_opacity(alpha)),
            label.with_opacity(alpha),
            border,
        )
    }
}

/// A file-picker breadcrumb segment (style guide §8): quiet at rest — no
/// fill, `text.secondary` label — surfacing `fill.subtle`/`fill.default`
/// on hover/press like [`bare`]. Pair with `PADDINGS.breadcrumb` via
/// [`crate::widget::breadcrumb`].
///
/// `is_current` is the crumb for the folder you're already in: it has no
/// `.on_press`, so iced would report `Status::Disabled` and the crumb would
/// draw as dead. `is_current` short-circuits `Status` instead, always
/// drawing the `interaction.selection` fill with its `on_selection` label.
/// A non-current crumb draws the same quiet rest look for `Active` and
/// `Disabled`.
pub fn breadcrumb(
    t: &Theme,
    cx: Chrome,
    is_current: bool,
) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    let g = t.ground(cx);
    let radius = t.geometry.radius.control;
    let selection = g.interaction.selection;
    let on_selection = g.interaction.on_selection;
    let (subtle, default) = (g.fill.subtle, g.fill.default);
    let label = g.text.secondary;
    move |_, status| {
        if is_current {
            return pill(
                Some(selection.into_iced()),
                on_selection.into_iced(),
                radius,
            );
        }
        match status {
            Status::Hovered => pill(Some(subtle.into_iced()), label.into_iced(), radius),
            Status::Pressed => pill(Some(default.into_iced()), label.into_iced(), radius),
            Status::Active | Status::Disabled => pill(None, label.into_iced(), radius),
        }
    }
}

/// A click target with **no background at any state** — the power/boot
/// menu's icon items (style guide §8: "Icons sit directly on the surface").
/// The icon glyph carries the whole state change via a caller-supplied
/// tint, because an `Svg`'s color is fixed at build time;
/// [`crate::widget::bare_icon_item`] computes it from
/// [`crate::widget::role`]/[`crate::widget::Emphasis`].
///
/// iced buttons have no focus status, so pass `focused` from your own focus
/// tracking. Where `stroke.ring_offset` is not above zero it draws the focus
/// ring inside the target, at `radius.tile`. Above zero it draws nothing,
/// because the ring goes outside; [`crate::widget::bare_icon_item`] draws
/// that one.
pub fn bare_icon(
    t: &Theme,
    cx: Chrome,
    focused: bool,
) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    let label = t.ground(cx).text.primary.into_iced();
    let border = if focused && t.geometry.stroke.ring_offset <= 0.0 {
        super::focus_border(t, cx, t.geometry.radius.tile)
    } else {
        super::border_none(0.0)
    };
    move |_, _status| styled(None, label, border)
}

#[cfg(test)]
mod tests {
    use iced::widget::button::Status;
    use midgard_theme::Theme;
    use midgard_theme::{Chrome, Mode};

    use crate::convert::ColorExt;

    fn background(style: &super::Style) -> Option<iced::Color> {
        match style.background {
            Some(iced::Background::Color(c)) => Some(c),
            None => None,
            Some(other) => panic!("expected a flat color, got {other:?}"),
        }
    }

    fn themes() -> [Theme; 2] {
        [Theme::classic(Mode::Light), Theme::index(Mode::Dark)]
    }

    fn all_themes() -> [Theme; 4] {
        [
            Theme::classic(Mode::Light),
            Theme::classic(Mode::Dark),
            Theme::index(Mode::Light),
            Theme::index(Mode::Dark),
        ]
    }

    #[test]
    fn rest_reads_the_control_roles_and_outline() {
        for t in themes() {
            for cx in [Chrome::Shell, Chrome::Window] {
                let g = t.ground(cx);
                let style = super::rest(&t, cx);
                let th = iced::Theme::Dark;
                let rest = style(&th, Status::Active);
                assert_eq!(background(&rest), Some(g.control.rest.into_iced()));
                assert_eq!(rest.text_color, g.control.rest_text.into_iced());
                assert_eq!(rest.border.width, t.geometry.stroke.control_border);
                assert_eq!(rest.border.color, g.rule.hairline.into_iced());
                let hover = style(&th, Status::Hovered);
                assert_eq!(background(&hover), Some(g.control.rest_hover.into_iced()));
                let press = style(&th, Status::Pressed);
                assert_eq!(background(&press), Some(g.control.rest_pressed.into_iced()));
                let disabled = style(&th, Status::Disabled);
                assert_eq!(background(&disabled), Some(g.fill.subtle.into_iced()));
                assert_eq!(disabled.text_color, g.text.disabled.into_iced());
            }
        }
    }

    #[test]
    fn classic_rest_matches_v1_in_the_shell() {
        // Classic's ink-shell writes v1's solid ivory pill and its
        // pre-composited hover/press as finished colors.
        let t = Theme::classic(Mode::Light);
        let style = super::rest(&t, Chrome::Shell)(&iced::Theme::Dark, Status::Hovered);
        assert_eq!(
            background(&style),
            Some(midgard_theme::Color::rgb(0xF5, 0xF5, 0xE7).into_iced())
        );
        assert_eq!(style.border.width, 0.0);
    }

    #[test]
    fn active_reads_the_interaction_roles() {
        for t in themes() {
            for cx in [Chrome::Shell, Chrome::Window] {
                let g = t.ground(cx);
                let style = super::active(&t, cx);
                let th = iced::Theme::Dark;
                let rest = style(&th, Status::Active);
                assert_eq!(background(&rest), Some(g.interaction.active.into_iced()));
                assert_eq!(rest.text_color, g.interaction.on_active.into_iced());
                let hover = style(&th, Status::Hovered);
                assert_eq!(
                    background(&hover),
                    Some(g.interaction.active_hover.into_iced())
                );
                let press = style(&th, Status::Pressed);
                assert_eq!(
                    background(&press),
                    Some(g.interaction.active_pressed.into_iced())
                );
            }
        }
    }

    #[test]
    fn bare_icon_rings_inside_only_when_the_offset_is_not_positive() {
        for t in all_themes() {
            for cx in [Chrome::Shell, Chrome::Window] {
                let off = super::bare_icon(&t, cx, false);
                let on = super::bare_icon(&t, cx, true);
                for status in [Status::Active, Status::Hovered, Status::Pressed] {
                    let rest = off(&iced::Theme::Dark, status);
                    let focused = on(&iced::Theme::Dark, status);
                    assert_eq!(background(&focused), None);
                    assert_eq!(focused.text_color, rest.text_color);
                    assert_eq!(rest.border.width, 0.0);
                    if t.geometry.stroke.ring_offset > 0.0 {
                        assert_eq!(focused.border.width, 0.0);
                    } else {
                        assert_eq!(
                            focused.border,
                            super::super::focus_border(&t, cx, t.geometry.radius.tile)
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn app_tile_is_transparent_at_rest_and_selected_on_press() {
        for t in themes() {
            for cx in [Chrome::Shell, Chrome::Window] {
                let g = t.ground(cx);
                let style = super::app_tile(&t, cx, false, false);
                let rest = style(&iced::Theme::Dark, Status::Active);
                assert_eq!(background(&rest), None);
                assert_eq!(rest.text_color, g.text.primary.into_iced());

                let hover = style(&iced::Theme::Dark, Status::Hovered);
                assert_eq!(background(&hover), Some(g.fill.subtle.into_iced()));
            }
        }
        // Classic's selection is a color `text.primary` reads on.
        for mode in [Mode::Light, Mode::Dark] {
            let t = Theme::classic(mode);
            for cx in [Chrome::Shell, Chrome::Window] {
                let g = t.ground(cx);
                let style = super::app_tile(&t, cx, false, false);
                let press = style(&iced::Theme::Dark, Status::Pressed);
                assert_eq!(
                    background(&press),
                    Some(g.interaction.selection.into_iced())
                );
                assert_eq!(press.text_color, g.interaction.on_selection.into_iced());
            }
        }
    }

    /// Index selects in the text color. A missing-icon glyph is drawn in
    /// `text.primary` and cannot follow the press, so an unselected tile
    /// takes the neutral press fill there.
    #[test]
    fn app_tile_press_never_hides_text_primary_content() {
        for mode in [Mode::Light, Mode::Dark] {
            let t = Theme::index(mode);
            for cx in [Chrome::Shell, Chrome::Window] {
                let g = t.ground(cx);
                let style = super::app_tile(&t, cx, false, false);
                let press = style(&iced::Theme::Dark, Status::Pressed);
                assert_eq!(background(&press), Some(g.fill.default.into_iced()));
                assert_eq!(press.text_color, g.text.primary.into_iced());
            }
        }
    }

    #[test]
    fn app_tile_selected_is_the_selection_and_focus_draws_the_ring() {
        let t = Theme::classic(Mode::Light);
        let g = t.ground(Chrome::Shell);
        let style = super::app_tile(&t, Chrome::Shell, true, true);
        let rest = style(&iced::Theme::Dark, Status::Active);
        assert_eq!(background(&rest), Some(g.interaction.selection.into_iced()));
        assert_eq!(rest.text_color, g.interaction.on_selection.into_iced());
        assert_eq!(
            rest.border,
            super::super::focus_border(&t, Chrome::Shell, t.geometry.radius.tile)
        );
    }

    /// The rest, hover and press backgrounds of a button style.
    fn states(
        style: impl Fn(&iced::Theme, Status) -> super::Style,
    ) -> (
        Option<iced::Color>,
        Option<iced::Color>,
        Option<iced::Color>,
    ) {
        let th = iced::Theme::Dark;
        (
            background(&style(&th, Status::Active)),
            background(&style(&th, Status::Hovered)),
            background(&style(&th, Status::Pressed)),
        )
    }

    /// A selected row, tile or launcher tile must answer hover and press
    /// in every built-in theme and mode, on both chromes, and the two
    /// steps must differ from each other.
    #[test]
    fn selected_items_hover_and_press_differ_from_rest_everywhere() {
        for t in all_themes() {
            for cx in [Chrome::Shell, Chrome::Window] {
                let g = t.ground(cx);
                let (hover, press) = crate::style::selected_states(g);
                let looks = [
                    states(super::list_row(&t, cx, true, false)),
                    states(super::selection_tile(&t, cx, true, false)),
                    states(super::app_tile(&t, cx, true, false)),
                ];
                for (rest, hovered, pressed) in looks {
                    assert_eq!(rest, Some(g.interaction.selection.into_iced()));
                    assert_eq!(hovered, Some(hover.into_iced()));
                    assert_eq!(pressed, Some(press.into_iced()));
                    assert_ne!(hovered, rest, "{} {:?} {cx:?}: hover", t.name, t.mode);
                    assert_ne!(pressed, rest, "{} {:?} {cx:?}: press", t.name, t.mode);
                    assert_ne!(hovered, pressed, "{} {:?} {cx:?}", t.name, t.mode);
                }
            }
        }
    }

    /// Classic keeps v1's look: a selected item lightens toward ivory on
    /// hover, through the ground's finished `active_hover`.
    #[test]
    fn classic_selected_hover_reuses_the_active_hover_role() {
        let t = Theme::classic(Mode::Light);
        for cx in [Chrome::Shell, Chrome::Window] {
            let g = t.ground(cx);
            assert_eq!(
                crate::style::selected_states(g),
                (g.interaction.active_hover, g.interaction.active_pressed)
            );
        }
    }

    #[test]
    fn list_rows_use_the_row_radius() {
        for t in all_themes() {
            for cx in [Chrome::Shell, Chrome::Window] {
                let style = super::list_row(&t, cx, true, false);
                assert_eq!(
                    style(&iced::Theme::Dark, Status::Active).border.radius,
                    t.geometry.radius.row.into()
                );
            }
        }
    }

    #[test]
    fn menu_row_previews_the_selection_on_hover_at_the_row_radius() {
        let th = iced::Theme::Dark;
        for t in all_themes() {
            for cx in [Chrome::Shell, Chrome::Window] {
                let g = t.ground(cx);
                let style = super::menu_row(&t, cx, true);
                let rest = style(&th, Status::Active);
                assert_eq!(background(&rest), None);
                assert_eq!(rest.text_color, g.text.primary.into_iced());
                assert_eq!(rest.border.radius, t.geometry.radius.row.into());
                for status in [Status::Hovered, Status::Pressed] {
                    let lit = style(&th, status);
                    assert_eq!(background(&lit), Some(g.interaction.selection.into_iced()));
                    assert_eq!(lit.text_color, g.interaction.on_selection.into_iced());
                }
                let disabled = super::menu_row(&t, cx, false)(&th, Status::Active);
                assert_eq!(disabled.text_color, g.text.disabled.into_iced());
            }
        }
    }
}
