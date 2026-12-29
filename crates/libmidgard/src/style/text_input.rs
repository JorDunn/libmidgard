//! Text input styles: [`rest`], [`rejected`], [`prompt`],
//! [`prompt_rejected`], and [`search`].
//!
//! A text input is a control at rest, so it takes the same fill as
//! [`crate::style::button::rest`]: `control.rest` with `control.rest_text`
//! for the value. Its boundary is `control.border` at
//! `stroke.control_border` (a hairline in Index, whose fields have no
//! fill; none in Classic, whose fields are filled). Unlike a button it has
//! a real focus state (`text_input::Status::Focused` carries a payload in
//! iced 0.14), so focus draws the `interaction.focus` ring at `stroke.ring`
//! inline instead of leaving it to [`crate::style::focus_border`].
//!
//! Hover strengthens the boundary to at least a hairline (a field's fill
//! doesn't need to visibly "press"); focus is what earns the ring.
//! Disabled is `fill.subtle` with `text.disabled`. Selected text is
//! `interaction.text_highlight`.
//!
//! [`prompt`]/[`prompt_rejected`] are the *quiet* pair: the same borders and
//! states over a translucent `fill.subtle` field instead of the control
//! fill — for fields that sit on a scrim (the lock screen's password
//! prompt) rather than in a form.

use iced::widget::text_input::{Status, Style};
use iced::{Background, Border, Color};
use midgard_theme::Theme;
use midgard_theme::{Chrome, Color as TokenColor};

use crate::convert::ColorExt;

/// The colors a field paints, shared by every helper here so the five
/// recipes differ only in what they say they differ in.
#[derive(Clone, Copy)]
struct Fill {
    background: TokenColor,
    value: TokenColor,
    icon: TokenColor,
    placeholder: TokenColor,
    disabled_bg: TokenColor,
    disabled_text: TokenColor,
    selection: TokenColor,
    border: TokenColor,
    focus: TokenColor,
    danger: TokenColor,
}

/// The control fill [`rest`] and [`rejected`] use. Icon and placeholder
/// read the ground's tiers through [`super::on_control`], so on an opaque
/// control fill (Classic's ivory shell field) they take the field's own
/// label color instead of vanishing.
fn control_fill(t: &Theme, cx: Chrome) -> Fill {
    let g = t.ground(cx);
    let (rest, rest_text) = (g.control.rest, g.control.rest_text);
    Fill {
        background: rest,
        value: rest_text,
        icon: super::on_control(g.text.secondary, rest, rest_text),
        placeholder: super::on_control(g.text.placeholder, rest, rest_text),
        disabled_bg: g.fill.subtle,
        disabled_text: g.text.disabled,
        selection: g.interaction.text_highlight,
        border: g.control.border,
        focus: g.interaction.focus,
        danger: g.status.danger,
    }
}

/// The quiet fill [`prompt`], [`prompt_rejected`] and [`search`] use: the
/// ground's `fill.subtle` with its own text tiers — a translucent recess,
/// not the control fill. The disabled background *is* the resting one: see
/// [`prompt`]'s no-jump rule.
fn quiet_fill(t: &Theme, cx: Chrome) -> Fill {
    let g = t.ground(cx);
    Fill {
        background: g.fill.subtle,
        value: g.text.primary,
        icon: g.text.secondary,
        placeholder: g.text.placeholder,
        disabled_bg: g.fill.subtle,
        disabled_text: g.text.disabled,
        selection: g.interaction.text_highlight,
        border: g.control.border,
        focus: g.interaction.focus,
        danger: g.status.danger,
    }
}

/// Resting and hovered boundary widths: `stroke.control_border` at rest,
/// at least `stroke.hairline` on hover.
fn border_widths(t: &Theme) -> (f32, f32) {
    let rest = t.geometry.stroke.control_border;
    (rest, rest.max(t.geometry.stroke.hairline))
}

/// The style over `background`. `border` is already laid over it.
fn style(f: Fill, background: TokenColor, text: Option<TokenColor>, border: Border) -> Style {
    Style {
        background: Background::Color(background.into_iced()),
        border,
        icon: text.unwrap_or(f.icon).into_iced(),
        placeholder: text.unwrap_or(f.placeholder).into_iced(),
        value: text.unwrap_or(f.value).into_iced(),
        selection: f.selection.into_iced(),
    }
}

fn border(color: Color, width: f32, radius: f32) -> Border {
    Border {
        color,
        width,
        radius: radius.into(),
    }
}

/// A text field at rest — the default look a Midgard text input has (there is
/// no "active/selected" text input, unlike buttons and toggles).
pub fn rest(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    field(control_fill(t, cx), t, false)
}

/// A rejected text field — the lock screen's third field state (concept
/// 5c: "wrong password"). Same fill and geometry as [`rest`]; the ring is
/// drawn in `status.danger` at `stroke.ring` in *every* interactive state
/// (focus included), so the field keeps saying "that was wrong" while the
/// user retypes. Hint text is the consumer's job.
pub fn rejected(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    field(control_fill(t, cx), t, true)
}

/// A prompt field — the lock screen's password input (style guide §8), and
/// any other lone field sitting on a scrim rather than in a form. Same
/// borders and state progression as [`rest`], over the quiet `fill.subtle`
/// recess with `text.primary` value text.
///
/// The intended field height for this look is `sizes.field_lock`.
///
/// **The no-jump disabled rule**: `Status::Disabled` keeps the resting
/// fill — only the text drops to `text.disabled`. The lock screen disables
/// the field while PAM verifies a password, and a fill jump on every submit
/// would read as flicker, not state.
pub fn prompt(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    field(quiet_fill(t, cx), t, false)
}

/// A rejected prompt field — [`prompt`] after a wrong password. Exactly
/// [`rejected`]'s relationship to [`rest`]. `Status::Disabled` keeps
/// [`prompt`]'s no-jump fill and drops the ring — resubmitting is the
/// moment the verdict is void.
pub fn prompt_rejected(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    field(quiet_fill(t, cx), t, true)
}

/// The shared field recipe. `rejected` draws the danger ring in every
/// interactive state.
fn field(f: Fill, t: &Theme, rejected: bool) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    let radius = t.geometry.radius.control;
    let ring_width = t.geometry.stroke.ring;
    let (rest_width, hover_width) = border_widths(t);
    move |_, status| {
        let (background, text) = match status {
            Status::Disabled => (f.disabled_bg, Some(f.disabled_text)),
            _ => (f.background, None),
        };
        let fill = background.into_iced();
        let ring = |color: TokenColor| {
            super::ring_over(border(color.into_iced(), ring_width, radius), fill)
        };
        let boundary =
            |width: f32| super::border_over(border(f.border.into_iced(), width, radius), fill);
        let border = match status {
            Status::Disabled => boundary(rest_width),
            _ if rejected => ring(f.danger),
            Status::Active => boundary(rest_width),
            Status::Hovered => boundary(hover_width),
            Status::Focused { .. } => ring(f.focus),
        };
        style(f, background, text, border)
    }
}

/// The search field's style (style guide §8 "Text fields": subtle fill,
/// focus ring) — the chrome of [`crate::widget::search_field`], where the
/// `text_input` spans the whole shape (glyph and clear button are layered
/// over its padding), so the ring drawn here surrounds the entire
/// composite.
///
/// Unlike [`prompt`], hover is a *fill step*, not a boundary:
/// `fill.subtle` at rest, `fill.default` while hovered (and while focused
/// *and* hovered). The fills are translucent, so iced blends them over the
/// ground. Focus draws the ring and nothing else. `Status::Disabled` keeps
/// the resting fill (the [`prompt`] no-jump rule) and dims the text.
///
/// iced 0.14 draws the caret in `Style::value`, so a caret in the accent
/// color cannot be met by any style here (it would color the typed text).
pub fn search(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    let f = quiet_fill(t, cx);
    let hover_bg = t.ground(cx).fill.default;
    let radius = t.geometry.radius.control;
    let ring_width = t.geometry.stroke.ring;
    move |_, status| {
        let none = border(Color::TRANSPARENT, 0.0, radius);
        match status {
            Status::Active => style(f, f.background, None, none),
            Status::Hovered => style(f, hover_bg, None, none),
            Status::Focused { is_hovered } => {
                let background = if is_hovered { hover_bg } else { f.background };
                let ring = border(f.focus.into_iced(), ring_width, radius);
                let ring = super::ring_over(ring, background.into_iced());
                style(f, background, None, ring)
            }
            Status::Disabled => style(f, f.background, Some(f.disabled_text), none),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use midgard_theme::Mode;

    fn bg(style: &Style) -> Color {
        match style.background {
            Background::Color(c) => c,
            other => panic!("expected a flat color, got {other:?}"),
        }
    }

    fn themes() -> [Theme; 2] {
        [Theme::classic(Mode::Light), Theme::index(Mode::Light)]
    }

    #[test]
    fn search_hover_steps_the_fill_and_focus_draws_the_ring() {
        for t in themes() {
            for cx in [Chrome::Shell, Chrome::Window] {
                let g = t.ground(cx);
                let f = search(&t, cx);
                let th = iced::Theme::Dark;
                let rest = f(&th, Status::Active);
                let hover = f(&th, Status::Hovered);
                let focus = f(&th, Status::Focused { is_hovered: false });
                let focus_hover = f(&th, Status::Focused { is_hovered: true });
                let disabled = f(&th, Status::Disabled);

                assert_eq!(bg(&rest), g.fill.subtle.into_iced());
                assert_eq!(bg(&hover), g.fill.default.into_iced());
                assert_ne!(bg(&rest), bg(&hover));
                assert_eq!(rest.border.width, 0.0);
                assert_eq!(hover.border.width, 0.0);

                assert_eq!(focus.border.width, t.geometry.stroke.ring);
                assert_eq!(focus.border.color, g.interaction.focus.into_iced());
                assert_eq!(bg(&focus), bg(&rest));
                assert_eq!(bg(&focus_hover), bg(&hover));

                // No-jump disabled: same fill, no ring, dimmed text.
                assert_eq!(bg(&disabled), bg(&rest));
                assert_eq!(disabled.border.width, 0.0);
                assert_eq!(disabled.value, g.text.disabled.into_iced());
            }
        }
    }

    #[test]
    fn rest_uses_the_control_fill_and_its_boundary() {
        for t in themes() {
            for cx in [Chrome::Shell, Chrome::Window] {
                let g = t.ground(cx);
                let s = rest(&t, cx)(&iced::Theme::Dark, Status::Active);
                assert_eq!(bg(&s), g.control.rest.into_iced());
                assert_eq!(s.value, g.control.rest_text.into_iced());
                assert_eq!(s.border.color, g.control.border.into_iced());
                assert_eq!(s.border.width, t.geometry.stroke.control_border);
                assert_eq!(s.selection, g.interaction.text_highlight.into_iced());
            }
        }
    }

    #[test]
    fn placeholder_stays_visible_on_classics_opaque_shell_field() {
        // Classic's shell field is opaque ivory; the ink-shell placeholder
        // tier is translucent ivory, which would vanish on it.
        let t = Theme::classic(Mode::Light);
        let g = t.ground(Chrome::Shell);
        let s = rest(&t, Chrome::Shell)(&iced::Theme::Dark, Status::Active);
        assert_eq!(
            s.placeholder,
            g.control
                .rest_text
                .with_alpha(g.text.placeholder.a)
                .into_iced()
        );
    }

    #[test]
    fn rejected_rings_in_danger_in_every_interactive_state() {
        for t in themes() {
            for cx in [Chrome::Shell, Chrome::Window] {
                let danger = t.ground(cx).status.danger.into_iced();
                let (field, quiet) = (rejected(&t, cx), prompt_rejected(&t, cx));
                for status in [
                    Status::Active,
                    Status::Hovered,
                    Status::Focused { is_hovered: false },
                ] {
                    for s in [
                        field(&iced::Theme::Dark, status),
                        quiet(&iced::Theme::Dark, status),
                    ] {
                        assert_eq!(s.border.color, danger);
                        assert_eq!(s.border.width, t.geometry.stroke.ring);
                    }
                }
            }
        }
    }

    #[test]
    fn prompt_keeps_its_fill_when_disabled() {
        for t in themes() {
            let f = prompt(&t, Chrome::Shell);
            let th = iced::Theme::Dark;
            assert_eq!(bg(&f(&th, Status::Disabled)), bg(&f(&th, Status::Active)));
        }
    }
}
