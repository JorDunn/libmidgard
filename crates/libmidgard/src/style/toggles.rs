//! Toggle styles: [`checkbox`] and [`toggler`].
//!
//! Both draw the same split: **off = a control at rest**
//! (`control.rest`, hovering to `control.rest_hover`, with
//! `control.rest_text` content), **on = `interaction.active`** (hovering to
//! `active_hover`, with `on_active` content), the same as
//! [`crate::style::button::rest`] and [`crate::style::button::active`].
//! Neither widget's `Status` has a `Pressed`/`Dragged` variant (only
//! `Active`/`Hovered`/`Disabled`, each carrying the checked/toggled flag), so
//! there is one hover step instead of button's hover-then-press pair.
//!
//! The off state's boundary is `control.border`: a checkbox draws it at
//! `stroke.checkbox_border`, a toggler track at `stroke.control_border`
//! (Index's unfilled tracks need it to be seen at all; Classic's are
//! filled and draw none). The checkbox sits at `radius.checkbox`, the
//! toggler at `radius.control`.
//!
//! The small elements each widget draws on top of its fill, a checkbox's
//! check-mark glyph and a toggler's knob, take the rest label on the rest
//! fill and `on_active` on the active fill — exactly like a button's label.
//!
//! Style guide §8 asks for `radius.knob` on a toggle's knob, and [`toggler`]
//! cannot give it: `toggler::Style` has one `border_radius` for the track and
//! the knob. Both take `radius.control`.

// `iced::widget::checkbox`/`toggler` name both a module (Status/Style live
// there) *and*, via iced's helper functions, a value in the widget
// constructor's namespace — importing either with `use` collides with the
// `pub fn checkbox`/`toggler` this module defines below, so the widget
// modules are referred to by their full path instead.
use iced::widget::checkbox as checkbox_widget;
use iced::widget::toggler as toggler_widget;
use iced::{Background, Border};
use midgard_theme::Theme;
use midgard_theme::{Chrome, Color as TokenColor};

use crate::convert::ColorExt;

/// Off/on backgrounds (with one hover step each) plus the "content" color
/// that sits on each, shared by checkbox and toggler. `pub(crate)` so
/// [`crate::style::radio`] can reuse the exact same recipe — a radio button
/// is the same off/on split again, just drawn circular.
#[derive(Clone, Copy)]
pub(crate) struct ToggleColors {
    pub(crate) off: TokenColor,
    pub(crate) off_hovered: TokenColor,
    pub(crate) off_content: TokenColor,
    pub(crate) on: TokenColor,
    pub(crate) on_hovered: TokenColor,
    pub(crate) on_content: TokenColor,
    /// `control.border` — the off-state boundary.
    pub(crate) off_border: TokenColor,
    pub(crate) disabled_bg: TokenColor,
    pub(crate) disabled_content: TokenColor,
    /// `text.primary` — the label beside the widget.
    pub(crate) label: TokenColor,
}

pub(crate) fn toggle_colors(t: &Theme, cx: Chrome) -> ToggleColors {
    let g = t.ground(cx);
    ToggleColors {
        off: g.control.rest,
        off_hovered: g.control.rest_hover,
        off_content: g.control.rest_text,
        on: g.interaction.active,
        on_hovered: g.interaction.active_hover,
        on_content: g.interaction.on_active,
        off_border: g.control.border,
        disabled_bg: g.fill.subtle,
        disabled_content: g.text.disabled,
        label: g.text.primary,
    }
}

/// A checkbox at `radius.checkbox`, its boundary `stroke.checkbox_border`
/// wide.
pub fn checkbox(
    t: &Theme,
    cx: Chrome,
) -> impl Fn(&iced::Theme, checkbox_widget::Status) -> checkbox_widget::Style + Clone {
    let radius = t.geometry.radius.checkbox;
    let width = t.geometry.stroke.checkbox_border;
    let colors = toggle_colors(t, cx);

    move |_, status| {
        use checkbox_widget::Status;
        let c = colors;
        let (background, icon_color, border_color, text_color) = match status {
            Status::Active { is_checked: true } => (c.on, c.on_content, c.on, c.label),
            Status::Active { is_checked: false } => (c.off, c.off_content, c.off_border, c.label),
            Status::Hovered { is_checked: true } => {
                (c.on_hovered, c.on_content, c.on_hovered, c.label)
            }
            Status::Hovered { is_checked: false } => {
                (c.off_hovered, c.off_content, c.off_border, c.label)
            }
            Status::Disabled { .. } => (
                c.disabled_bg,
                c.disabled_content,
                c.disabled_bg,
                c.disabled_content,
            ),
        };
        let background = background.into_iced();
        let border = Border {
            color: border_color.into_iced(),
            width,
            radius: radius.into(),
        };
        checkbox_widget::Style {
            background: Background::Color(background),
            icon_color: icon_color.into_iced(),
            border: super::border_over(border, background),
            text_color: Some(text_color.into_iced()),
        }
    }
}

/// A toggler (switch) at `radius.control`; the off track's boundary is
/// `control.border` at `stroke.control_border`.
///
/// The style does not set the size. Give the toggler
/// `.size(t.sizes.toggle_height)`, and the knob is `sizes.toggle_knob`. iced
/// draws the track twice as wide as it is tall: 56, not the style guide's 48.
///
/// The knob shares the track's radius, not `radius.knob`: iced's
/// `toggler::Style` has a single `border_radius` for both.
pub fn toggler(
    t: &Theme,
    cx: Chrome,
) -> impl Fn(&iced::Theme, toggler_widget::Status) -> toggler_widget::Style + Clone {
    let colors = toggle_colors(t, cx);
    let radius = t.geometry.radius.control;
    let border_width = t.geometry.stroke.control_border;

    move |_, status| {
        use toggler_widget::Status;
        let c = colors;
        let (track, knob, track_border, text_color) = match status {
            Status::Active { is_toggled: true } => (c.on, c.on_content, c.on, c.label),
            Status::Active { is_toggled: false } => (c.off, c.off_content, c.off_border, c.label),
            Status::Hovered { is_toggled: true } => {
                (c.on_hovered, c.on_content, c.on_hovered, c.label)
            }
            Status::Hovered { is_toggled: false } => {
                (c.off_hovered, c.off_content, c.off_border, c.label)
            }
            Status::Disabled { .. } => (
                c.disabled_bg,
                c.disabled_content,
                c.disabled_bg,
                c.disabled_content,
            ),
        };
        let track = track.into_iced();
        let (track_border, border_width) =
            super::outline(track_border.into_iced(), track, border_width);
        toggler_widget::Style {
            background: Background::Color(track),
            background_border_width: border_width,
            background_border_color: track_border,
            foreground: Background::Color(knob.into_iced()),
            foreground_border_width: 0.0,
            foreground_border_color: iced::Color::TRANSPARENT,
            text_color: Some(text_color.into_iced()),
            border_radius: Some(radius.into()),
            padding_ratio: 0.1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use midgard_theme::Mode;

    #[test]
    fn toggler_reads_the_toggle_roles_at_the_control_radius() {
        use toggler_widget::Status;
        for (t, cx) in crate::style::every_theme_and_chrome() {
            let g = t.ground(cx);
            let style = toggler(&t, cx);
            let th = iced::Theme::Dark;
            let off = style(&th, Status::Active { is_toggled: false });
            assert_eq!(
                off.background,
                Background::Color(g.control.rest.into_iced())
            );
            assert_eq!(
                off.foreground,
                Background::Color(g.control.rest_text.into_iced())
            );
            assert_eq!(
                off.background_border_color,
                crate::style::line_over(g.control.border.into_iced(), g.control.rest.into_iced())
            );
            assert_eq!(
                off.background_border_width,
                t.geometry.stroke.control_border
            );
            assert_eq!(off.border_radius, Some(t.geometry.radius.control.into()));
            let on = style(&th, Status::Active { is_toggled: true });
            assert_eq!(
                on.background,
                Background::Color(g.interaction.active.into_iced())
            );
            assert_eq!(
                on.foreground,
                Background::Color(g.interaction.on_active.into_iced())
            );
            let hovered = style(&th, Status::Hovered { is_toggled: true });
            assert_eq!(
                hovered.background,
                Background::Color(g.interaction.active_hover.into_iced())
            );
        }
    }

    /// iced draws a toggler `size` tall, twice as wide, with the knob inside
    /// it by `padding_ratio` of the height, rounded.
    #[test]
    fn a_toggler_at_the_token_height_has_the_token_knob() {
        use toggler_widget::Status;
        for (t, cx) in crate::style::every_theme_and_chrome() {
            let height = t.sizes.toggle_height;
            let status = Status::Active { is_toggled: false };
            let style = toggler(&t, cx)(&iced::Theme::Dark, status);
            let padding = (style.padding_ratio * height).round();
            assert_eq!(height - 2.0 * padding, t.sizes.toggle_knob);
        }
    }

    /// `toggler::Style` has one `border_radius` for the track and the knob, so
    /// the knob cannot take `radius.knob` on its own.
    #[test]
    fn toggler_knob_shares_the_control_radius_in_every_status() {
        use toggler_widget::Status;
        for (t, cx) in crate::style::every_theme_and_chrome() {
            let style = toggler(&t, cx);
            for is_toggled in [false, true] {
                for status in [
                    Status::Active { is_toggled },
                    Status::Hovered { is_toggled },
                    Status::Disabled { is_toggled },
                ] {
                    assert_eq!(
                        style(&iced::Theme::Dark, status).border_radius,
                        Some(t.geometry.radius.control.into())
                    );
                }
            }
        }
    }

    #[test]
    fn checkbox_off_is_the_rest_control_and_on_is_active() {
        for t in [Theme::classic(Mode::Light), Theme::index(Mode::Light)] {
            for cx in [Chrome::Shell, Chrome::Window] {
                let g = t.ground(cx);
                let f = checkbox(&t, cx);
                let th = iced::Theme::Dark;
                let off = f(&th, checkbox_widget::Status::Active { is_checked: false });
                assert_eq!(
                    off.background,
                    Background::Color(g.control.rest.into_iced())
                );
                assert_eq!(
                    off.border.color,
                    crate::style::line_over(
                        g.control.border.into_iced(),
                        g.control.rest.into_iced()
                    )
                );
                assert_eq!(off.border.width, t.geometry.stroke.checkbox_border);
                let on = f(&th, checkbox_widget::Status::Active { is_checked: true });
                assert_eq!(
                    on.background,
                    Background::Color(g.interaction.active.into_iced())
                );
                assert_eq!(on.icon_color, g.interaction.on_active.into_iced());
            }
        }
    }
}
