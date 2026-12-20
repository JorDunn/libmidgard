//! Text editor style: [`rest`] — the multi-line counterpart of
//! [`crate::style::text_input::rest`], for notes/compose fields.
//!
//! `iced::widget::text_editor::Catalog` (`text_editor.rs`,
//! `iced_widget-0.14.2/src/text_editor.rs`) is its **own** trait
//! (`pub trait Catalog: theme::Base`) — *not* `text_input::Catalog`
//! composed the way `combo_box`'s is — so unlike
//! [`crate::style::combo_box`] this module can't just hand back
//! `text_input::rest`. The shapes are near-twins, verified against the
//! source:
//!
//! - `text_editor::Status` is `Active` / `Hovered` /
//!   `Focused { is_hovered: bool }` / `Disabled` — identical to
//!   `text_input::Status`, payload included.
//! - `text_editor::Style` is `text_input::Style` minus the `icon` field:
//!   `background: Background`, `border: Border`, `placeholder: Color`,
//!   `value: Color`, `selection: Color`.
//!
//! So [`rest`] mirrors `text_input::rest`'s *values* through the editor's
//! own types: the same control fill and boundary, the same hover and focus
//! progression (`Focused`'s `is_hovered` payload is ignored, exactly as
//! `text_input::rest` ignores its own), `interaction.text_highlight`
//! selection, and the same opaque-fill rule for the placeholder tier, so
//! it stays visible on an opaque control fill.
//!
//! One deliberate deviation: **radius is `radius.inset`, not
//! `radius.control`.** A multi-line editor is a window-scale recess
//! ([`crate::style::container::inset`]'s radius); a fully round control
//! radius on a box several lines tall would turn the sides into
//! semicircles that eat the first and last lines' leading edges.
//!
//! There is no `rejected` variant: no consumer pattern needs a "rejected
//! notes field" yet.
//!
//! ```no_run
//! use iced::widget::text_editor::{self, TextEditor};
//! use saola_theme::{style, Chrome, Theme};
//!
//! let t = Theme::default();
//! let content = text_editor::Content::new();
//! let _editor: iced::Element<'_, text_editor::Action> = TextEditor::new(&content)
//!     .placeholder("Notes…")
//!     .style(style::text_editor::rest(&t, Chrome::Window))
//!     .on_action(|action| action)
//!     .into();
//! ```

use iced::widget::text_editor::{Status, Style};
use iced::{Background, Border};
use saola_tokens::resolved::Theme;
use saola_tokens::Chrome;

use crate::convert::ColorExt;

/// A multi-line text editor at rest — [`crate::style::text_input::rest`]'s
/// look at `radius.inset`. See the module docs.
pub fn rest(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    let g = t.ground(cx);
    let radius = t.geometry.radius.inset;
    let ring_width = t.geometry.stroke.ring;
    let rest_width = t.geometry.stroke.control_border;
    let hover_width = rest_width.max(t.geometry.stroke.hairline);
    let background = g.control.rest.into_iced();
    let value = g.control.rest_text.into_iced();
    let placeholder =
        super::on_control(g.text.placeholder, g.control.rest, g.control.rest_text).into_iced();
    let boundary = g.control.border.into_iced();
    let focus = g.interaction.focus.into_iced();
    let selection = g.interaction.text_highlight.into_iced();
    let disabled_bg = g.fill.subtle.into_iced();
    let disabled_text = g.text.disabled.into_iced();

    move |_, status| {
        let border = |color, width| Border {
            color,
            width,
            radius: radius.into(),
        };
        match status {
            Status::Active => Style {
                background: Background::Color(background),
                border: border(boundary, rest_width),
                placeholder,
                value,
                selection,
            },
            Status::Hovered => Style {
                background: Background::Color(background),
                border: border(boundary, hover_width),
                placeholder,
                value,
                selection,
            },
            // The focus ring, drawn inline for the same reason
            // `text_input::rest` draws it: this `Status` carries a real
            // focus state.
            Status::Focused { .. } => Style {
                background: Background::Color(background),
                border: border(focus, ring_width),
                placeholder,
                value,
                selection,
            },
            Status::Disabled => Style {
                background: Background::Color(disabled_bg),
                border: border(boundary, rest_width),
                placeholder: disabled_text,
                value: disabled_text,
                selection,
            },
        }
    }
}
