//! Text role constructors: pre-sized, pre-fonted, pre-colored [`Text`]
//! widgets, one per named role in the design language.
//!
//! Every consumer was writing the same font + size + color triple by hand
//! (~38 in saola-files, ~40 in saola-panel, a handful in saola-lockscreen)
//! — three chances per call site to drift from the style guide. Each
//! constructor here returns the plain `iced::widget::Text`, so call sites
//! keep chaining (`.wrapping(...)`, `.width(...)`) as usual.
//!
//! Naming note: this module is `widget::text` while iced's own is
//! `iced::widget::text` — inside this crate the import is aliased
//! (`use iced::widget::text as text_widget;`), the same treatment
//! CLAUDE.md prescribes for the `checkbox` module/function clash.
//!
//! Each constructor reads its size and font from one type role and its
//! color from one role of the ground of the given [`Chrome`].
//!
//! Roles deliberately *not* here: display/heading text (one-off enough
//! that the triple is the clearer spelling), and anything colored by a
//! wrapping button's style — a label inside a [`crate::style::button`]
//! helper must **not** carry its own `.color(...)`, or the style's
//! per-status text color (hover swaps, disabled dimming) can never apply.

use iced::widget::text as text_widget;
use iced::widget::text::IntoFragment;
use iced::widget::Text;
use saola_tokens::resolved::{Theme, TypeRole};
use saola_tokens::{Chrome, Color};

use crate::convert::{font, ColorExt};

/// A type role's size and font in `color`.
fn role_text<'a>(
    t: &Theme,
    role: TypeRole,
    color: Color,
    content: impl IntoFragment<'a>,
) -> Text<'a> {
    text_widget(content)
        .size(t.typography.role(role).size)
        .font(font(t, role))
        .color(color.into_iced())
}

/// Which `text.*` tier a [`role`] draws in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextTier {
    Primary,
    Secondary,
    Tertiary,
}

impl TextTier {
    fn color(self, t: &Theme, cx: Chrome) -> Color {
        let text = &t.ground(cx).text;
        match self {
            TextTier::Primary => text.primary,
            TextTier::Secondary => text.secondary,
            TextTier::Tertiary => text.tertiary,
        }
    }
}

/// Any type role in any text tier: the role's size and font, the ground's
/// `text.*` color. The named constructors below cover the common pairs;
/// use this for the rest, such as a dialog title
/// (`role(t, cx, TypeRole::DialogTitle, TextTier::Primary, "Discard?")`).
pub fn role<'a>(
    t: &Theme,
    cx: Chrome,
    role: TypeRole,
    tier: TextTier,
    content: impl IntoFragment<'a>,
) -> Text<'a> {
    role_text(t, role, tier.color(t, cx), content)
}

/// Body copy: the `body` type role in `text.primary`.
pub fn body<'a>(t: &Theme, cx: Chrome, content: impl IntoFragment<'a>) -> Text<'a> {
    role_text(t, TypeRole::Body, t.ground(cx).text.primary, content)
}

/// Supporting copy: the `secondary` type role in `text.secondary` — the
/// detail line under a title, a status readout.
pub fn secondary<'a>(t: &Theme, cx: Chrome, content: impl IntoFragment<'a>) -> Text<'a> {
    role_text(t, TypeRole::Secondary, t.ground(cx).text.secondary, content)
}

/// A label/annotation: the `label` type role in `text.tertiary` — section
/// headings ([`crate::widget::section_label`] wraps this), keycap-adjacent
/// captions, technical annotations. iced has no letter-spacing; this
/// constructor applies no case transform (`section_label` does).
pub fn label<'a>(t: &Theme, cx: Chrome, content: impl IntoFragment<'a>) -> Text<'a> {
    role_text(t, TypeRole::Label, t.ground(cx).text.tertiary, content)
}

/// Metadata: the `meta` type role in `text.tertiary` — counts, sizes and
/// readouts in ambient chrome such as [`crate::widget::status_bar`]. IBM
/// Plex figures are already tabular, so counting values need no extra
/// feature.
pub fn meta<'a>(t: &Theme, cx: Chrome, content: impl IntoFragment<'a>) -> Text<'a> {
    role_text(t, TypeRole::Meta, t.ground(cx).text.tertiary, content)
}

/// A hint: the `secondary` type role in `interaction.accent_text` (spec
/// section 6.2) — inline guidance and prompt highlights.
pub fn hint<'a>(t: &Theme, cx: Chrome, content: impl IntoFragment<'a>) -> Text<'a> {
    role_text(
        t,
        TypeRole::Secondary,
        t.ground(cx).interaction.accent_text,
        content,
    )
}

/// Error copy: the `body` type role in `status.danger` (spec section 6.2).
/// The color marks the copy as an error; the wording still carries the
/// severity — write the sentence so it reads right without the color.
pub fn error<'a>(t: &Theme, cx: Chrome, content: impl IntoFragment<'a>) -> Text<'a> {
    role_text(t, TypeRole::Body, t.ground(cx).status.danger, content)
}

#[cfg(test)]
mod tests {
    use super::*;
    use saola_tokens::Mode;

    /// The role constructors accept every fragment shape iced's own `text`
    /// does — `&str`, `String`, and a displayable value via `.to_string()`.
    #[test]
    fn roles_accept_common_fragments() {
        let t = Theme::classic(Mode::Light);
        let _: Text<'_> = body(&t, Chrome::Shell, "borrowed");
        let _: Text<'_> = secondary(&t, Chrome::Window, String::from("owned"));
        let _: Text<'_> = label(&t, Chrome::Window, format!("{:>3}%", 87));
        let _: Text<'_> = hint(&t, Chrome::Shell, "Press Enter");
        let _: Text<'_> = meta(&t, Chrome::Window, "12 items");
        let _: Text<'_> = error(&t, Chrome::Shell, "That password wasn't right");
    }

    #[test]
    fn role_pairs_a_type_role_with_a_text_tier() {
        for (t, cx) in crate::style::every_theme_and_chrome() {
            let g = t.ground(cx);
            assert_eq!(TextTier::Primary.color(&t, cx), g.text.primary);
            assert_eq!(TextTier::Secondary.color(&t, cx), g.text.secondary);
            assert_eq!(TextTier::Tertiary.color(&t, cx), g.text.tertiary);
            let _: Text<'_> = role(&t, cx, TypeRole::DialogTitle, TextTier::Primary, "Title");
        }
    }
}
