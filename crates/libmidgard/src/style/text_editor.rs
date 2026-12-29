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
//! # Give the editor a height limit
//!
//! Give every editor a fixed `height` or a `max_height`. An editor without
//! one, inside a `scrollable` for example, can freeze the app for seconds or
//! longer on Page Down or Page Up, even on a few lines of text.
//! `Length::Fill` is not a limit there.
//!
//! The fault is below iced. cosmic-text 0.15 turns the height of a page into
//! moves of one line each, and an editor with no limit has an infinite page,
//! which makes about 100 million moves.
//!
//! ```no_run
//! use iced::widget::text_editor::{self, TextEditor};
//! use midgard::{style, Chrome, Theme};
//!
//! let t = Theme::default();
//! let content = text_editor::Content::new();
//! let _editor: iced::Element<'_, text_editor::Action> = TextEditor::new(&content)
//!     .placeholder("Notes…")
//!     .max_height(240)
//!     .style(style::text_editor::rest(&t, Chrome::Window))
//!     .on_action(|action| action)
//!     .into();
//! ```

use iced::widget::text_editor::{Status, Style};
use iced::{Background, Border};
use midgard_theme::Chrome;
use midgard_theme::Theme;

use crate::convert::ColorExt;

/// A multi-line text editor at rest — [`crate::style::text_input::rest`]'s
/// look at `radius.inset`. See the module docs.
///
/// Give the editor a fixed `height` or a `max_height`: without one, Page Down
/// can freeze the app.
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
        let fill = match status {
            Status::Disabled => disabled_bg,
            _ => background,
        };
        let line = |color, width| Border {
            color,
            width,
            radius: radius.into(),
        };
        let border = |width| super::border_over(line(boundary, width), fill);
        match status {
            Status::Active => Style {
                background: Background::Color(background),
                border: border(rest_width),
                placeholder,
                value,
                selection,
            },
            Status::Hovered => Style {
                background: Background::Color(background),
                border: border(hover_width),
                placeholder,
                value,
                selection,
            },
            // The focus ring, drawn inline for the same reason
            // `text_input::rest` draws it: this `Status` carries a real
            // focus state.
            Status::Focused { .. } => Style {
                background: Background::Color(background),
                border: super::ring_over(line(focus, ring_width), fill),
                placeholder,
                value,
                selection,
            },
            Status::Disabled => Style {
                background: Background::Color(disabled_bg),
                border: border(rest_width),
                placeholder: disabled_text,
                value: disabled_text,
                selection,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::sync::mpsc;
    use std::time::Duration;

    use iced::advanced::renderer::Headless;
    use iced::advanced::{layout, widget::Tree};
    use iced::widget::text_editor::{Action, Content, Motion};
    use iced::widget::{scrollable, text_editor};
    use iced::{Pixels, Size};

    /// Far more than a page of a limited editor takes, and less than a page
    /// of an unlimited one.
    const PAGE_DEADLINE: Duration = Duration::from_secs(5);

    /// The docs tell an app to give an editor a `height` or a `max_height`.
    /// With either one, Page Down and Page Up return at once in a
    /// scrollable, which gives the editor no height limit of its own.
    #[test]
    fn a_page_returns_at_once_in_an_editor_with_a_height_limit() {
        let renderer = iced::futures::executor::block_on(<iced::Renderer as Headless>::new(
            iced::Font::DEFAULT,
            Pixels(16.0),
            Some("tiny-skia"),
        ))
        .expect("the software renderer needs no display");
        let short_lines = "line\n".repeat(40);
        let long_line = "word ".repeat(40);

        for (lines, text) in [("short lines", short_lines), ("a long line", long_line)] {
            for (fixed, limit) in [(true, "height"), (false, "max_height")] {
                let case = format!("{limit}, {lines}");
                let mut content = Content::<iced::Renderer>::with_text(&text);
                let editor = text_editor(&content).on_action(|_| ());
                let editor = if fixed {
                    editor.height(96)
                } else {
                    editor.max_height(96)
                };
                // The layout is what hands the editor the height of a page.
                let mut element: iced::Element<'_, ()> = scrollable(editor).into();
                let mut tree = Tree::new(&element);
                element.as_widget_mut().layout(
                    &mut tree,
                    &renderer,
                    &layout::Limits::new(Size::ZERO, Size::new(200.0, 200.0)),
                );
                drop(element);

                let start = content.cursor().position;
                press_within_deadline(&mut content, Motion::PageDown, &case);
                assert_ne!(content.cursor().position, start, "Page Down moves");
                press_within_deadline(&mut content, Motion::PageUp, &case);
                assert_eq!(content.cursor().position, start, "Page Up moves back");
            }
        }
    }

    /// Performs `motion`, and ends the test process if it does not return in
    /// time. A page that freezes cannot be interrupted, and it holds the lock
    /// on the font system, so a plain failure would leave the other tests
    /// waiting for it.
    fn press_within_deadline(content: &mut Content<iced::Renderer>, motion: Motion, case: &str) {
        // The thread of a test has its name.
        let test = std::thread::current().name().unwrap_or("?").to_string();
        let message = format!("{test}: {motion:?} did not return in time ({case})");
        let (done, waiting) = mpsc::channel::<()>();
        let watchdog = std::thread::spawn(move || {
            if waiting.recv_timeout(PAGE_DEADLINE) == Err(mpsc::RecvTimeoutError::Timeout) {
                // Written to the stream itself: the test harness would hold
                // back an `eprintln!` until the test ends, which it will not.
                let _ = writeln!(std::io::stderr(), "{message}");
                std::process::abort();
            }
        });
        content.perform(Action::Move(motion));
        drop(done);
        watchdog.join().expect("the watchdog does not panic");
    }
}
