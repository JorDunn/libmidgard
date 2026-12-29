//! Style helpers — the heart of the crate.
//!
//! Every helper takes `(&midgard_theme::Theme, Chrome)`: the
//! theme already carries its mode, and [`Chrome`] says which of its two
//! grounds the widget sits on ([`Theme::ground`]). The helper copies the
//! handful of `Copy` role values it needs out of that ground and returns a
//! `'static` closure in the exact shape iced's `.style(...)` methods want.
//! Copying up front is what makes the closure `'static`: it owns plain
//! colors and numbers instead of borrowing the theme, so the returned
//! widget can outlive the `&Theme` borrow.
//!
//! The rules every helper follows: a control at rest takes
//! `control.rest` with `control.rest_text`; on, selected and live take
//! `interaction.active` (or `interaction.selection`) with its `on_*` text;
//! hover and press move through `fill.subtle → fill.default → fill.strong`
//! or the resolver's finished `*_hover`/`*_pressed` colors, never new hues;
//! keyboard focus is the `interaction.focus` ring at `stroke.ring`, and on a
//! selected row or tile a ring in `interaction.on_selection` inside it.
//!
//! Every helper's return type is `impl Fn(...) -> Style + Clone`: the
//! closures capture only `Copy` values, so the `Clone` bound is free —
//! and without it, a consumer building a list could not reuse one closure
//! across rows (`.style(...)` takes it by value), forcing a rebuild per row
//! (saola-panel documented that cost three separate times before the bound
//! existed).

pub mod agent;
pub mod braid;
pub mod button;
pub mod combo_box;
pub mod container;
pub mod dialog;
pub mod notification;
pub mod pane_grid;
pub mod pick_list;
pub mod progress;
pub mod radio;
pub mod rule;
pub mod scrollable;
pub mod segmented;
pub mod slider;
pub mod tab;
pub mod table;
pub mod text_editor;
pub mod text_input;
pub mod toggles;

use midgard_theme::{Chrome, Color};
use midgard_theme::{ElevationLevel, Ground, Theme};

use crate::convert::{ColorExt, ShadowExt};

/// The transparent no-op border every borderless Midgard shape carries: iced
/// styles have no "no border" — the closest thing is a zero-width
/// transparent border that still owns the shape's corner `radius`. This
/// eight-line literal was re-derived in at least three consumers (and by
/// the private `pill` assembler in [`button`]) before it was a helper.
pub fn border_none(radius: f32) -> iced::Border {
    iced::Border {
        color: iced::Color::TRANSPARENT,
        width: 0.0,
        radius: radius.into(),
    }
}

/// `line` laid over `fill`: the color for a border on a shape with that fill.
///
/// iced's GPU renderer paints a border's color in place of the fill, not on
/// top of it, so a translucent line would show what is behind the shape.
/// Laid over the fill first, it is the tint that the software renderer draws,
/// and an opaque fill stays opaque to its edge. An opaque line, and a line on
/// no fill, come back unchanged. Both colors come from the theme, so they lose
/// nothing on the way back to a token color.
fn line_over(line: iced::Color, fill: iced::Color) -> iced::Color {
    let token = |color: iced::Color| {
        let [r, g, b, a] = color.into_rgba8();
        Color::rgba(r, g, b, a)
    };
    token(line).over(token(fill)).into_iced()
}

/// The color and width of a `line` of `width` round a shape of `fill`.
///
/// Over a translucent fill, a line in the color of the fill (a disabled
/// checkbox), or a fully clear one, means "no outline", and gets no width.
/// Laid over the fill it would double it into a ring, and so would the
/// software renderer, which draws a border on top of the fill. Any other line
/// is [`line_over`] the fill. A focus ring is never "no outline": it takes
/// [`ring_over`].
pub(crate) fn outline(line: iced::Color, fill: iced::Color, width: f32) -> (iced::Color, f32) {
    let translucent = fill.a > 0.0 && fill.a < 1.0;
    if translucent && (line == fill || line.a <= 0.0) {
        (line, 0.0)
    } else {
        (line_over(line, fill), width)
    }
}

/// `border` as the [`outline`] of a shape of `fill`. A border with no width is
/// not drawn, so it keeps its color.
pub(crate) fn border_over(mut border: iced::Border, fill: iced::Color) -> iced::Border {
    if border.width > 0.0 {
        (border.color, border.width) = outline(border.color, fill, border.width);
    }
    border
}

/// A focus or error `ring` on a shape of `fill`: laid over the fill, and always
/// drawn. Unlike [`border_over`] it keeps its width when it has the color of a
/// translucent fill, because keyboard focus is always visible.
pub(crate) fn ring_over(mut ring: iced::Border, fill: iced::Color) -> iced::Border {
    if ring.width > 0.0 {
        ring.color = line_over(ring.color, fill);
    }
    ring
}

/// The accent ring: `interaction.active` at `stroke.ring` (2 px in both
/// built-in themes) at the given radius — the emphasis stroke for urgency
/// ([`container::card_urgent`]) and needs-attention (the panel's tray badge
/// ring). Consumers that need the ring as a raw [`iced::Border`] take it
/// from here instead of re-deriving the color and width.
///
/// The color is the role as the theme has it. On a shape with its own fill,
/// a theme whose role has alpha needs it laid over that fill
/// (`Color::over`), or iced's GPU renderer shows what is behind the shape.
/// The style helpers here do so.
pub fn accent_ring(t: &Theme, cx: Chrome, radius: f32) -> iced::Border {
    iced::Border {
        color: t.ground(cx).interaction.active.into_iced(),
        width: t.geometry.stroke.ring,
        radius: radius.into(),
    }
}

/// The keyboard-focus ring: `interaction.focus` at `stroke.ring` at the
/// given radius. Never a platform default.
///
/// iced 0.14's per-widget `Status` enums do not carry a focus state for
/// buttons, so this is a building block for consumers that track focus
/// themselves (and for the widgets whose `Status` *does* include focus,
/// like `text_input`). The ring is drawn as the widget's own border, so it
/// sits inside the widget's bounds whatever `stroke.ring_offset` says;
/// an outset ring needs a wrapper (spec section 6.2's `focus_frame`).
///
/// As with [`accent_ring`], the color is not laid over any fill.
pub fn focus_border(t: &Theme, cx: Chrome, radius: f32) -> iced::Border {
    iced::Border {
        color: t.ground(cx).interaction.focus.into_iced(),
        width: t.geometry.stroke.ring,
        radius: radius.into(),
    }
}

/// Clamp a fade factor to `0.0..=1.0`; a non-finite value reads as `1.0`.
/// Fade factors come from animation clocks, and one overshooting frame (or
/// a `NaN` from a bad division) should look right, not glitch.
pub(crate) fn clamp_alpha(alpha: f32) -> f32 {
    if alpha.is_finite() {
        alpha.clamp(0.0, 1.0)
    } else {
        1.0
    }
}

/// The hover and press fills of a *selected* row, tile or segment.
///
/// Spec section 3.1's `active_hover` recipe applied to the selection:
/// `on_selection` at 0.07 (hover) and 0.12 (press) laid over `selection`.
/// When the selection is the active color, the ground's finished
/// `active_hover` / `active_pressed` are reused, so a theme that writes
/// them (Classic, to match v1) keeps its values. Laying the ground's own
/// fill steps over the selection would not work: in Index they are the
/// selection's hue at low alpha, so they would change nothing.
pub(crate) fn selected_states(g: &Ground) -> (Color, Color) {
    let i = &g.interaction;
    if i.selection == i.active && i.on_selection == i.on_active {
        return (i.active_hover, i.active_pressed);
    }
    let step = |alpha: f32| {
        i.on_selection
            .with_alpha((alpha * 255.0).round() as u8)
            .over(i.selection)
    };
    (step(0.07), step(0.12))
}

/// A text tier for content drawn *on a control's fill* rather than on the
/// ground.
///
/// The ground's text tiers are made for the ground. Where `control.rest` is
/// translucent or `none`, the ground shows through and they still read.
/// Where it is opaque (Classic's ivory shell controls), the control is a
/// small surface of its own whose label is `control.rest_text`; a
/// translucent ground tier (ivory on ink) laid on it would vanish, so the
/// tier keeps its opacity but takes the control's label color.
pub(crate) fn on_control(tier: Color, rest: Color, rest_text: Color) -> Color {
    if rest.a == u8::MAX {
        rest_text.with_alpha(tier.a)
    } else {
        tier
    }
}

/// An elevation level's shadow as an iced shadow; no shadow when the theme
/// says `shadow = "none"`.
pub(crate) fn elevation_shadow(level: ElevationLevel) -> iced::Shadow {
    level.shadow.map(ShadowExt::into_iced).unwrap_or_default()
}

/// An elevation level's outline as an iced border at `stroke.hairline`
/// (spec section 3.4); no width when the outline is fully transparent, as
/// with `outline = "none"`. iced's GPU renderer paints the border color in
/// place of the fill, so a transparent border with a width would leave the
/// surface's edge see-through.
pub(crate) fn elevation_outline(t: &Theme, level: ElevationLevel, radius: f32) -> iced::Border {
    // Decided on the theme's color, so a caller that fades the border keeps
    // one width for the whole fade.
    let width = if level.outline.a > 0 {
        t.geometry.stroke.hairline
    } else {
        0.0
    };
    iced::Border {
        color: level.outline.into_iced(),
        width,
        radius: radius.into(),
    }
}

/// Whether a ground is dark: its text is lighter than its surface. Read
/// from the colors, so it needs no theme name and no setting.
fn is_dark(g: &Ground) -> bool {
    let base = g.surface.base;
    g.text.primary.over(base).relative_luminance() > base.relative_luminance()
}

/// The border of a menu or a dialog: the theme's outline of its elevation
/// level. A level with no outline gets a hairline edge in `rule.hairline` on
/// a dark ground, where a shadow cannot be seen. The color is the role as the
/// theme has it: the caller lays it over the surface with [`border_over`].
pub(crate) fn overlay_edge(
    t: &Theme,
    g: &Ground,
    level: ElevationLevel,
    radius: f32,
) -> iced::Border {
    if level.outline.a > 0 || !is_dark(g) {
        return elevation_outline(t, level, radius);
    }
    iced::Border {
        color: g.rule.hairline.into_iced(),
        width: t.geometry.stroke.hairline,
        radius: radius.into(),
    }
}

/// Every built-in theme and mode, paired with both chromes, for role
/// tests that must hold everywhere.
#[cfg(test)]
pub(crate) fn every_theme_and_chrome() -> Vec<(Theme, Chrome)> {
    use midgard_theme::Mode;
    let mut out = Vec::new();
    for t in [
        Theme::classic(Mode::Light),
        Theme::classic(Mode::Dark),
        Theme::index(Mode::Light),
        Theme::index(Mode::Dark),
    ] {
        for cx in [Chrome::Shell, Chrome::Window] {
            out.push((t.clone(), cx));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use midgard_theme::Theme;
    use midgard_theme::{Chrome, Color, Mode};

    use super::container::{DashState, ScrimKind, SessionStatus};

    /// Asserts at compile time that `f` is `Clone` and borrows nothing
    /// (`'static`), then clones it once at run time.
    fn reusable<F: Clone + 'static>(f: F) {
        let _copies = [f.clone(), f];
    }

    /// The border widths of every style that draws an elevation outline:
    /// window, popover, tooltip, dialog, and the notification card faded
    /// to `alpha`.
    fn outline_widths(t: &Theme, cx: Chrome, alpha: f32) -> [f32; 5] {
        use super::{container, dialog};
        let th = iced::Theme::Dark;
        [
            container::window(t, cx)(&th).border.width,
            container::popover(t, cx)(&th).border.width,
            container::tooltip(t, cx)(&th).border.width,
            dialog::surface(t, cx)(&th).border.width,
            container::notification_card(t, cx, alpha)(&th).border.width,
        ]
    }

    /// iced's GPU renderer paints the border color in place of the fill, so
    /// a level with no outline must draw no border at all. Menus and dialogs
    /// on a dark ground are the exception: they get a hairline edge. In
    /// Classic the only light ground is the window in light mode.
    #[test]
    fn a_level_with_no_outline_draws_no_border() {
        for mode in [Mode::Light, Mode::Dark] {
            for cx in [Chrome::Shell, Chrome::Window] {
                let classic = Theme::classic(mode);
                let edge = if (mode, cx) == (Mode::Light, Chrome::Window) {
                    0.0
                } else {
                    classic.geometry.stroke.hairline
                };
                assert_eq!(
                    outline_widths(&classic, cx, 1.0),
                    [0.0, edge, 0.0, edge, 0.0],
                    "{mode:?} {cx:?}"
                );
                // Index outlines popovers and overlays, not windows.
                let index = Theme::index(mode);
                assert_eq!(outline_widths(&index, cx, 1.0), [0.0, 1.0, 1.0, 1.0, 1.0]);
            }
        }
    }

    /// The border colors of the menu surface and the dialog surface.
    fn menu_and_dialog_borders(t: &Theme, cx: Chrome) -> [iced::Border; 2] {
        use super::{container, dialog};
        let th = iced::Theme::Dark;
        [
            container::popover(t, cx)(&th).border,
            dialog::surface(t, cx)(&th).border,
        ]
    }

    /// The edge is `rule.hairline` laid over the surface's own fill, so that
    /// it is opaque on both of iced's renderers.
    #[test]
    fn menus_and_dialogs_on_a_dark_ground_have_an_opaque_hairline_edge() {
        for (mode, cx) in [
            (Mode::Light, Chrome::Shell),
            (Mode::Dark, Chrome::Shell),
            (Mode::Dark, Chrome::Window),
        ] {
            let t = Theme::classic(mode);
            let g = t.ground(cx);
            let edge = g.rule.hairline.over(g.surface.raised);
            assert_eq!(edge.a, u8::MAX);
            assert_ne!(edge, g.surface.raised);
            for border in menu_and_dialog_borders(&t, cx) {
                assert_eq!(border.color, edge.into_iced(), "{mode:?} {cx:?}");
                assert_eq!(border.width, t.geometry.stroke.hairline);
            }
        }
    }

    /// On a translucent surface the edge is laid over the fill once, and a clear
    /// `rule.hairline` means no edge.
    #[test]
    fn the_dark_ground_edge_is_laid_over_a_translucent_surface_once() {
        let mut t = Theme::classic(Mode::Dark);
        t.window.surface.raised = t.window.surface.raised.with_alpha(200);
        let g = &t.window;
        let (line, raised) = (g.rule.hairline, g.surface.raised);
        for border in menu_and_dialog_borders(&t, Chrome::Window) {
            assert_over(border.color, line, raised, "edge");
            assert_eq!(border.width, t.geometry.stroke.hairline);
        }
        t.window.rule.hairline = line.with_alpha(0);
        for border in menu_and_dialog_borders(&t, Chrome::Window) {
            assert_no_outline(border.color, border.width, raised, "clear edge");
        }
    }

    /// "Dark" is read from the ground's colors, so a theme of the user's own
    /// gets the edge too, whatever its mode is called.
    #[test]
    fn a_ground_is_dark_when_its_text_is_lighter_than_its_surface() {
        let mut t = Theme::classic(Mode::Light);
        let width = t.geometry.stroke.hairline;
        t.window.surface.base = Color::rgb(0x20, 0x24, 0x30);
        t.window.surface.raised = Color::rgb(0x20, 0x24, 0x30);
        t.window.text.primary = Color::rgb(0xE0, 0xE0, 0xE0);
        for border in menu_and_dialog_borders(&t, Chrome::Window) {
            assert_eq!(border.width, width);
        }
    }

    /// A theme's own outline stays as it is: no second edge replaces it.
    #[test]
    fn an_outline_of_the_theme_wins_over_the_dark_ground_edge() {
        let mut t = Theme::classic(Mode::Dark);
        let outline = Color::rgb(0x80, 0x20, 0x20);
        t.window.elevation.popover.outline = outline;
        t.window.elevation.overlay.outline = outline;
        for border in menu_and_dialog_borders(&t, Chrome::Window) {
            assert_eq!(border.color, outline.into_iced());
        }
    }

    /// The width follows the theme's outline, not the faded color, so a
    /// card does not change its border in the middle of a fade.
    #[test]
    fn a_fading_notification_card_keeps_its_border_width() {
        for mode in [Mode::Light, Mode::Dark] {
            for cx in [Chrome::Shell, Chrome::Window] {
                for alpha in [0.0, 0.5, 1.0] {
                    assert_eq!(outline_widths(&Theme::classic(mode), cx, alpha)[4], 0.0);
                    assert_eq!(outline_widths(&Theme::index(mode), cx, alpha)[4], 1.0);
                }
            }
        }
    }

    /// No level of Classic has an outline, so this gives it some.
    #[test]
    fn a_classic_level_with_an_outline_draws_a_hairline() {
        for mode in [Mode::Light, Mode::Dark] {
            let mut t = Theme::classic(mode);
            for g in [&mut t.shell, &mut t.window] {
                let line = g.rule.hairline;
                g.elevation.window.outline = line;
                g.elevation.popover.outline = line;
                g.elevation.overlay.outline = line;
            }
            for cx in [Chrome::Shell, Chrome::Window] {
                assert_eq!(outline_widths(&t, cx, 0.5), [t.geometry.stroke.hairline; 5]);
            }
        }
    }

    /// Every built-in theme and chrome, and each again with an alpha on every
    /// color that a helper draws a border in, over opaque fills.
    fn themes_with_alpha_lines() -> Vec<(Theme, Chrome)> {
        let mut out = super::every_theme_and_chrome();
        for (mut t, cx) in super::every_theme_and_chrome() {
            for g in [&mut t.shell, &mut t.window] {
                let faint = |c: &mut Color| *c = c.with_alpha(40);
                faint(&mut g.rule.hairline);
                faint(&mut g.control.border);
                faint(&mut g.interaction.focus);
                faint(&mut g.interaction.active);
                faint(&mut g.status.info);
                for level in [
                    &mut g.elevation.window,
                    &mut g.elevation.popover,
                    &mut g.elevation.overlay,
                ] {
                    level.outline = g.rule.hairline;
                }
            }
            t.geometry.stroke.control_border = 1.0;
            out.push((t, cx));
        }
        out
    }

    /// Asserts that `border` has the color of `line` laid over `fill`.
    #[track_caller]
    fn assert_over(border: iced::Color, line: Color, fill: Color, what: &str) {
        let want = line.over(fill).into_iced();
        for (got, want) in [
            (border.r, want.r),
            (border.g, want.g),
            (border.b, want.b),
            (border.a, want.a),
        ] {
            assert!(
                (got - want).abs() <= 1.0 / 255.0,
                "{what}: {border:?} is not {line:?} over {fill:?}"
            );
        }
    }

    /// iced's GPU renderer paints the border color in place of the fill, so a
    /// translucent line must be laid over the fill beforehand.
    #[test]
    fn a_border_on_a_filled_surface_is_its_line_over_the_fill() {
        use super::container::BannerStatus;
        use super::{button, container, dialog, pick_list, scrollable, tab, text_editor};
        use super::{radio, slider, text_input, toggles};
        use iced::widget::{checkbox, scrollable::Status as Scroll, slider::Status as Slide};
        let th = iced::Theme::Dark;
        for (t, cx) in themes_with_alpha_lines() {
            let g = t.ground(cx);
            let (line, raised) = (g.rule.hairline, g.surface.raised);
            let (rest, edge) = (g.control.rest, g.control.border);

            let card = container::card(&t, cx)(&th).border.color;
            assert_over(card, line, raised, "card");
            let menu = pick_list::menu(&t, cx)(&th).border.color;
            assert_over(menu, line, raised, "menu");
            let key = container::keycap(&t, cx)(&th).border.color;
            assert_over(key, g.fill.default, g.fill.subtle, "keycap");
            let scroll = scrollable::rest(&t, cx)(
                &th,
                Scroll::Active {
                    is_horizontal_scrollbar_disabled: false,
                    is_vertical_scrollbar_disabled: false,
                },
            );
            assert_over(scroll.auto_scroll.border.color, line, raised, "auto-scroll");

            let banner = container::banner(&t, cx, BannerStatus::Info)(&th);
            assert_over(banner.border.color, g.status.info, raised, "banner");
            let urgent = container::card_urgent(&t, cx)(&th).border.color;
            assert_over(urgent, g.interaction.active, raised, "urgent card");

            let level = g.elevation.popover.outline;
            if level.a > 0 {
                let popover = container::popover(&t, cx)(&th).border.color;
                assert_over(popover, level, raised, "popover");
                let tooltip = container::tooltip(&t, cx)(&th).border.color;
                assert_over(tooltip, level, raised, "tooltip");
            }
            let level = g.elevation.window.outline;
            if level.a > 0 {
                let window = container::window(&t, cx)(&th).border.color;
                assert_over(window, level, g.surface.base, "window");
            }
            let level = g.elevation.overlay.outline;
            if level.a > 0 {
                let surface = dialog::surface(&t, cx)(&th).border.color;
                assert_over(surface, level, raised, "dialog");
                let card = container::notification_card(&t, cx, 1.0)(&th);
                assert_over(card.border.color, level, raised, "notification");
            }

            let button = button::rest(&t, cx)(&th, iced::widget::button::Status::Active);
            if button.border.width > 0.0 {
                assert_over(button.border.color, line, rest, "button");
            }
            let field = pick_list::field(&t, cx)(&th, iced::widget::pick_list::Status::Active);
            if field.border.width > 0.0 {
                assert_over(field.border.color, edge, rest, "pick list");
            }
            let input = text_input::rest(&t, cx)(&th, iced::widget::text_input::Status::Hovered);
            assert_over(input.border.color, edge, rest, "text input");
            let editor = text_editor::rest(&t, cx)(&th, iced::widget::text_editor::Status::Hovered);
            assert_over(editor.border.color, edge, rest, "text editor");

            let off =
                toggles::checkbox(&t, cx)(&th, checkbox::Status::Active { is_checked: false });
            assert_over(off.border.color, edge, rest, "checkbox");
            let off = radio::radio(&t, cx)(
                &th,
                iced::widget::radio::Status::Active { is_selected: false },
            );
            assert_over(off.border_color, edge, rest, "radio");
            let off = toggles::toggler(&t, cx)(
                &th,
                iced::widget::toggler::Status::Active { is_toggled: false },
            );
            assert_over(off.background_border_color, edge, rest, "toggler");
            let knob = slider::rest(&t, cx)(&th, Slide::Active).handle;
            assert_over(
                knob.border_color,
                g.interaction.active,
                g.interaction.on_active,
                "slider handle",
            );

            let row =
                button::list_row(&t, cx, true, true)(&th, iced::widget::button::Status::Active);
            let focus = g.interaction.focus;
            assert_over(row.border.color, focus, g.interaction.selection, "row");
            let open = tab::tab(&t, cx, tab::TabState::Active, true)(
                &th,
                iced::widget::button::Status::Active,
            );
            assert_over(open.border.color, focus, g.fill.strong, "tab");

            {
                use iced::widget::button::Status as Press;
                let selection = g.interaction.selection;
                let (hover, press) = super::selected_states(g);
                let row = button::list_row(&t, cx, true, true);
                assert_over(row(&th, Press::Hovered).border.color, focus, hover, "hover");
                assert_over(row(&th, Press::Pressed).border.color, focus, press, "press");
                assert_over(
                    row(&th, Press::Active).border.color,
                    focus,
                    selection,
                    "row",
                );
                let row = button::list_row(&t, cx, false, true);
                let got = row(&th, Press::Hovered).border.color;
                assert_over(got, focus, g.fill.subtle, "unselected hover");
                let got = row(&th, Press::Pressed).border.color;
                assert_over(got, focus, g.fill.default, "unselected press");
            }
            let opened = iced::widget::pick_list::Status::Opened { is_hovered: false };
            let field = pick_list::field(&t, cx)(&th, opened);
            assert_over(field.border.color, focus, rest, "opened pick list");
            let focused = iced::widget::text_input::Status::Focused { is_hovered: false };
            let input = text_input::rest(&t, cx)(&th, focused);
            assert_over(input.border.color, focus, rest, "focused input");
            let focused = iced::widget::text_editor::Status::Focused { is_hovered: false };
            let editor = text_editor::rest(&t, cx)(&th, focused);
            assert_over(editor.border.color, focus, rest, "focused editor");
        }
    }

    /// Asserts that a shape whose line is its own fill looks uniform on both
    /// renderers: no border at all, or an opaque one in the fill's color.
    #[track_caller]
    fn assert_no_outline(color: iced::Color, width: f32, fill: Color, what: &str) {
        assert!(
            width == 0.0 || (fill.a == u8::MAX && color == fill.into_iced()),
            "{what}: a {width} px border of {color:?} on {fill:?}"
        );
    }

    /// A border in the color of the fill says "no outline". Over a translucent
    /// fill it must not be drawn: laid over the fill, or drawn on top of it by
    /// the software renderer, it shows as a ring.
    #[test]
    fn a_line_that_is_its_fill_draws_no_ring() {
        use super::toggles;
        use iced::widget::{checkbox, radio as radio_status, toggler};
        let th = iced::Theme::Dark;
        for (t, cx) in themes_with_alpha_lines() {
            let g = t.ground(cx);
            let (on, off) = (g.interaction.active, g.fill.subtle);
            let hover = g.interaction.active_hover;
            for checked in [false, true] {
                let status = checkbox::Status::Disabled {
                    is_checked: checked,
                };
                let b = toggles::checkbox(&t, cx)(&th, status).border;
                assert_no_outline(b.color, b.width, off, "disabled checkbox");
                let status = toggler::Status::Disabled {
                    is_toggled: checked,
                };
                let s = toggles::toggler(&t, cx)(&th, status);
                let (c, w) = (s.background_border_color, s.background_border_width);
                assert_no_outline(c, w, off, "disabled toggler");
            }

            let status = checkbox::Status::Active { is_checked: true };
            let b = toggles::checkbox(&t, cx)(&th, status).border;
            assert_no_outline(b.color, b.width, on, "checked checkbox");
            let status = checkbox::Status::Hovered { is_checked: true };
            let b = toggles::checkbox(&t, cx)(&th, status).border;
            assert_no_outline(b.color, b.width, hover, "hovered checked checkbox");
            let status = toggler::Status::Active { is_toggled: true };
            let s = toggles::toggler(&t, cx)(&th, status);
            let (c, w) = (s.background_border_color, s.background_border_width);
            assert_no_outline(c, w, on, "toggled toggler");
            let status = radio_status::Status::Active { is_selected: true };
            let s = super::radio::radio(&t, cx)(&th, status);
            assert_no_outline(s.border_color, s.border_width, on, "selected radio");
        }
    }

    /// The same for a fully transparent line, and for one that a theme makes
    /// equal to the fill of another helper.
    #[test]
    fn a_clear_line_or_a_line_like_its_fill_draws_no_ring() {
        use super::{container, text_editor, text_input, toggles};
        use iced::widget::{checkbox, text_editor as editor, text_input as input};
        for (mut t, cx) in super::every_theme_and_chrome() {
            for g in [&mut t.shell, &mut t.window] {
                g.control.border = g.control.border.with_alpha(0);
                g.control.rest = g.fill.subtle;
                g.fill.default = g.fill.subtle;
            }
            t.geometry.stroke.control_border = 1.0;
            let th = iced::Theme::Dark;
            let fill = t.ground(cx).fill.subtle;
            let status = checkbox::Status::Active { is_checked: false };
            let b = toggles::checkbox(&t, cx)(&th, status).border;
            assert_no_outline(b.color, b.width, fill, "clear control border");
            let b = container::keycap(&t, cx)(&th).border;
            assert_no_outline(b.color, b.width, fill, "keycap");
            for status in [
                editor::Status::Active,
                editor::Status::Hovered,
                editor::Status::Disabled,
            ] {
                let b = text_editor::rest(&t, cx)(&th, status).border;
                assert_no_outline(b.color, b.width, fill, "text editor");
            }
            for status in [
                input::Status::Active,
                input::Status::Hovered,
                input::Status::Disabled,
            ] {
                let b = text_input::rest(&t, cx)(&th, status).border;
                assert_no_outline(b.color, b.width, fill, "text input");
            }
        }
    }

    /// Keyboard focus is always visible, so the "no outline" rule does not
    /// apply to its ring: in the color of a translucent fill it is still drawn,
    /// and laid over that fill it is stronger than it.
    #[test]
    fn a_focus_ring_like_its_translucent_fill_is_still_drawn() {
        use super::{button, pick_list, tab, text_editor, text_input};
        use iced::widget::button::Status as Press;
        use iced::widget::{pick_list as list, text_editor as editor, text_input as input};
        let th = iced::Theme::Dark;
        for (mut t, cx) in super::every_theme_and_chrome() {
            for g in [&mut t.shell, &mut t.window] {
                let faint = g.interaction.focus.with_alpha(40);
                g.interaction.focus = faint;
                g.interaction.selection = faint;
                g.control.rest = faint;
                g.fill.subtle = faint;
                g.fill.strong = faint;
            }
            let faint = t.ground(cx).interaction.focus;
            let rings = [
                button::list_row(&t, cx, true, true)(&th, Press::Active).border,
                button::selection_tile(&t, cx, true, true)(&th, Press::Active).border,
                tab::tab(&t, cx, tab::TabState::Active, true)(&th, Press::Active).border,
                pick_list::field(&t, cx)(&th, list::Status::Opened { is_hovered: false }).border,
                text_input::rest(&t, cx)(&th, input::Status::Focused { is_hovered: false }).border,
                text_input::search(&t, cx)(&th, input::Status::Focused { is_hovered: false })
                    .border,
                text_editor::rest(&t, cx)(&th, editor::Status::Focused { is_hovered: false })
                    .border,
            ];
            for (i, ring) in rings.into_iter().enumerate() {
                assert_eq!(ring.width, t.geometry.stroke.ring, "ring {i}");
                assert_over(ring.color, faint, faint, "focus ring");
                assert!(ring.color.a > faint.into_iced().a, "ring {i}");
            }
        }
    }

    /// The border fades with its card, from the line over the fill, and is
    /// gone at the end.
    #[test]
    fn a_fading_card_fades_its_border_from_the_tinted_fill() {
        use super::container;
        let th = iced::Theme::Dark;
        for (t, cx) in themes_with_alpha_lines() {
            let g = t.ground(cx);
            for alpha in [0.0, 0.5, 1.0] {
                let urgent = container::notification_card_urgent(&t, cx, alpha)(&th);
                let mut want = g.interaction.active.over(g.surface.raised).into_iced();
                want.a *= alpha;
                assert!((urgent.border.color.a - want.a).abs() <= 1.0 / 255.0);
                let level = g.elevation.overlay.outline;
                if level.a > 0 {
                    let card = container::notification_card(&t, cx, alpha)(&th);
                    let mut want = level.over(g.surface.raised).into_iced();
                    want.a *= alpha;
                    assert!((card.border.color.a - want.a).abs() <= 1.0 / 255.0);
                }
            }
        }
    }

    /// A theme whose selection differs from its active color takes the
    /// fallback: `on_selection` at 0.07 (hover) and 0.12 (press) laid over
    /// `selection`. No built-in theme does, so this builds one.
    #[test]
    fn selected_states_fall_back_to_on_selection_over_a_distinct_selection() {
        use iced::widget::button::Status;

        let mut t = Theme::index(midgard_theme::Mode::Light);
        let selection = Color::rgb(0x1F, 0x4E, 0x8C);
        let on_selection = Color::rgb(0xF2, 0xF2, 0xEE);
        t.window.interaction.selection = selection;
        t.window.interaction.on_selection = on_selection;
        let g = t.ground(Chrome::Window);
        assert_ne!(g.interaction.selection, g.interaction.active);

        let hover = on_selection.with_alpha(18).over(selection);
        let press = on_selection.with_alpha(31).over(selection);
        assert_eq!(super::selected_states(g), (hover, press));
        assert_ne!(hover, selection);
        assert_ne!(press, selection);
        assert_ne!(hover, press);

        let th = iced::Theme::Dark;
        let flat = |c: Color| Some(iced::Background::Color(c.into_iced()));
        let row = super::button::list_row(&t, Chrome::Window, true, false);
        assert_eq!(row(&th, Status::Active).background, flat(selection));
        assert_eq!(row(&th, Status::Hovered).background, flat(hover));
        assert_eq!(row(&th, Status::Pressed).background, flat(press));

        let segment = super::segmented::segment(&t, Chrome::Window, true);
        assert_eq!(segment(&th, Status::Active).background, flat(selection));
        assert_eq!(segment(&th, Status::Hovered).background, flat(hover));
        assert_eq!(segment(&th, Status::Pressed).background, flat(press));
        assert_eq!(
            segment(&th, Status::Hovered).text_color,
            on_selection.into_iced()
        );
    }

    /// The whole point of the `+ Clone` bound on every helper's return
    /// type: one closure, built once, reused across a list of rows. This
    /// compiles only while the bound (and `'static`) holds for **every**
    /// public style helper, and runs each one on both chromes of a theme
    /// whose shell and window grounds differ in each mode.
    #[test]
    fn style_closures_are_clone() {
        use super::*;
        let picked = Color::rgb(40, 120, 200);
        for t in [
            Theme::index(Mode::Light),
            Theme::index(Mode::Dark),
            Theme::classic(Mode::Light),
            Theme::classic(Mode::Dark),
        ] {
            for cx in [Chrome::Shell, Chrome::Window] {
                reusable(agent::badge_dot(&t, cx, SessionStatus::Working, 1.0));
                reusable(agent::badge_gap(&t, cx));
                reusable(agent::tile(&t, cx, SessionStatus::Idle, 1.0));
                reusable(button::rest(&t, cx));
                reusable(button::rest_faded(&t, cx, 0.5));
                reusable(button::active(&t, cx));
                reusable(button::muted(&t, cx));
                reusable(button::list_row(&t, cx, true, false));
                reusable(button::selection_tile(&t, cx, false, true));
                reusable(button::app_tile(&t, cx, false, false));
                reusable(button::bare(&t, cx));
                reusable(button::menu_row(&t, cx, true));
                reusable(button::emphasis(&t, cx, true));
                reusable(button::emphasis_faded(&t, cx, false, 0.5));
                reusable(button::breadcrumb(&t, cx, false));
                reusable(button::bare_icon(&t, cx, true));

                reusable(combo_box::field(&t, cx));
                reusable(combo_box::menu(&t, cx));

                reusable(container::surface(&t, cx));
                reusable(container::window(&t, cx));
                reusable(container::status_bar(&t, cx));
                reusable(container::card(&t, cx));
                reusable(container::translucent_panel(&t, cx));
                reusable(container::top_scrim(&t, cx));
                reusable(container::bar_pill(&t, cx));
                reusable(container::popover(&t, cx));
                reusable(container::tile(&t, cx));
                reusable(container::icon_placeholder(&t, cx));
                reusable(container::inset(&t, cx));
                reusable(container::card_urgent(&t, cx));
                reusable(container::banner(&t, cx, container::BannerStatus::Info));
                reusable(container::keycap(&t, cx));
                reusable(container::badge(&t, cx));
                reusable(container::dash(&t, cx, DashState::Focused));
                reusable(container::status_dot(&t, cx, SessionStatus::Idle, 1.0));
                reusable(container::tooltip(&t, cx));
                reusable(container::indicator(
                    &t,
                    cx,
                    container::Indicator::Category(2),
                ));
                reusable(container::focus_frame(&t, cx, true));
                reusable(container::scrim(&t, cx, ScrimKind::LockRest));
                reusable(container::disc(&t, cx));
                reusable(container::chip(&t, cx));
                reusable(container::pane(&t, cx, false));
                reusable(container::notification_card(&t, cx, 0.5));
                reusable(container::notification_card_urgent(&t, cx, 0.5));

                reusable(dialog::surface(&t, cx));

                reusable(notification::life_rule(&t, cx, 0.5));
                reusable(notification::icon_tile(&t, cx, 0.5));
                reusable(notification::icon_tile_colored(&t, cx, picked, 0.5));

                reusable(pane_grid::rest(&t, cx));
                reusable(pick_list::field(&t, cx));
                reusable(pick_list::menu(&t, cx));
                reusable(progress::bar(&t, cx));
                reusable(progress::meter(&t, cx));
                reusable(radio::radio(&t, cx));
                reusable(rule::rest(&t, cx));
                reusable(scrollable::rest(&t, cx));
                reusable(segmented::track(&t, cx));
                reusable(segmented::segment(&t, cx, true));
                reusable(slider::rest(&t, cx));
                reusable(tab::tab(&t, cx, tab::TabState::Active, true));
                reusable(tab::close(&t, cx));
                reusable(table::rest(&t, cx));
                reusable(text_editor::rest(&t, cx));
                reusable(text_input::rest(&t, cx));
                reusable(text_input::rejected(&t, cx));
                reusable(text_input::prompt(&t, cx));
                reusable(text_input::prompt_rejected(&t, cx));
                reusable(text_input::search(&t, cx));
                reusable(toggles::checkbox(&t, cx));
                reusable(toggles::toggler(&t, cx));
            }
        }
    }

    #[test]
    fn focus_and_accent_rings_read_their_roles_at_the_ring_stroke() {
        let t = Theme::classic(Mode::Light);
        for cx in [Chrome::Shell, Chrome::Window] {
            let g = t.ground(cx);
            let focus = super::focus_border(&t, cx, 4.0);
            assert_eq!(focus.color, g.interaction.focus.into_iced());
            assert_eq!(focus.width, t.geometry.stroke.ring);
            let ring = super::accent_ring(&t, cx, 4.0);
            assert_eq!(ring.color, g.interaction.active.into_iced());
            assert_eq!(ring.width, t.geometry.stroke.ring);
        }
    }

    use crate::convert::ColorExt;

    #[test]
    fn on_control_keeps_ground_tiers_unless_the_control_is_opaque() {
        let ink = Color::rgb(12, 10, 0);
        let ivory = Color::rgb(255, 255, 240);
        let tier = ivory.with_alpha(117);
        // Translucent or `none` rest: the ground shows through.
        assert_eq!(super::on_control(tier, ink.with_alpha(20), ink), tier);
        assert_eq!(super::on_control(tier, Color::rgba(0, 0, 0, 0), ink), tier);
        // Opaque rest: the tier's opacity in the control's label color.
        assert_eq!(super::on_control(tier, ivory, ink), ink.with_alpha(117));
    }
}
