//! Typography page: the theme's three families, and every type role, as
//! live specimens.
//!
//! Unlike the Colors page (which *must* show both grounds side by side), a
//! font doesn't have a chrome-specific look — so this page instead uses the
//! chrome as *where the whole page is drawn*: directly on the shell, or
//! inside a real `container::window` card.

use iced::widget::{column, container, row, scrollable, text};
use iced::{Element, Fill};
use saola_theme::tokens::resolved::{TextRoles, TypeRole};
use saola_theme::tokens::schema::FamilyRole;
use saola_theme::{convert, style, Chrome, ColorExt, Theme};

use crate::Message;

/// The Typography page.
pub fn view(t: &Theme, surface: Chrome) -> Element<'static, Message> {
    let on: TextRoles = t.ground(surface).text;
    let heading_size = t.typography.role(TypeRole::Section).size;

    let content = column![
        text("Typography")
            .size(heading_size)
            .color(on.primary.into_iced()),
        families_section(t, &on),
        text("Tabular numerals")
            .size(t.typography.role(TypeRole::Secondary).size)
            .color(on.secondary.into_iced()),
        tabular_numerals_section(t, surface, &on),
        text("Type roles")
            .size(t.typography.role(TypeRole::Secondary).size)
            .color(on.secondary.into_iced()),
        role_scale_section(t, &on),
    ]
    .spacing(20)
    .width(Fill);

    // The role scale runs from 11px labels up to the lock-screen clock — taller than the gallery window — so this page scrolls.
    let scrolled = scrollable(content)
        .style(style::scrollable::rest(t, surface))
        .height(Fill);

    match surface {
        Chrome::Shell => scrolled.into(),
        Chrome::Window => container(scrolled)
            .style(style::container::window(t, Chrome::Window))
            .padding(24)
            .width(Fill)
            .height(Fill)
            .into(),
    }
}

/// One specimen per type family: its name, itself set in its own face at a
/// readable size, and a short pangram-ish sample line at body size.
fn family_specimen(
    t: &Theme,
    on: &TextRoles,
    label: &str,
    family_name: &str,
    font: iced::Font,
) -> Element<'static, Message> {
    column![
        text(label.to_string())
            .size(t.typography.role(TypeRole::Label).size)
            .color(on.secondary.into_iced()),
        text(family_name.to_string())
            .font(font)
            .size(t.typography.role(TypeRole::DialogTitle).size)
            .color(on.primary.into_iced()),
        text("The quick brown fox jumps over 0123456789")
            .font(font)
            .size(t.typography.role(TypeRole::Body).size)
            .color(on.primary.into_iced()),
    ]
    .spacing(4)
    .into()
}

/// The theme's three families: ui (everything you scan), display
/// (wordmark, clock, headings), mono (keycaps, paths, hex, terminal).
fn families_section(t: &Theme, on: &TextRoles) -> Element<'static, Message> {
    column![
        family_specimen(
            t,
            on,
            "families.ui",
            t.typography.family_name(FamilyRole::Ui),
            convert::ui_font(t),
        ),
        family_specimen(
            t,
            on,
            "families.display",
            t.typography.family_name(FamilyRole::Display),
            convert::display_font(t),
        ),
        family_specimen(
            t,
            on,
            "families.mono",
            t.typography.family_name(FamilyRole::Mono),
            convert::mono_font(t),
        ),
    ]
    .spacing(16)
    .into()
}

/// Tabular numerals: IBM Plex ships tabular lining figures as its *default*
/// (and only) figure widths — every digit is 600/1000 em in every family
/// and weight we use — so same-slot numeric strings (a clock, a battery
/// percentage) never reflow as their digits change. iced 0.14 exposes no
/// OpenType feature API (no `tnum`), and none is needed; the full
/// verification lives in `docs/decisions/tabular-numerals.md`.
///
/// The proof specimen: each string sits in its own shrink-width keycap
/// chip. Because every digit occupies the same advance width, the chips in
/// each column stack flush — a proportional figure set would leave the
/// columns ragged (`7%` is deliberately one digit shorter: exactly one
/// slot narrower, not "a bit" narrower).
fn tabular_numerals_section(
    t: &Theme,
    surface: Chrome,
    on: &TextRoles,
) -> Element<'static, Message> {
    let ui_font = convert::ui_font(t);
    let size = t.typography.role(TypeRole::Heading).size;

    let chip_column = |strings: &[&str]| -> Element<'static, Message> {
        let chips: Vec<Element<'static, Message>> = strings
            .iter()
            .map(|s| {
                container(
                    text(s.to_string())
                        .font(ui_font)
                        .size(size)
                        .color(on.primary.into_iced()),
                )
                .style(style::container::keycap(t, surface))
                .padding([2, 10])
                .into()
            })
            .collect();
        column(chips).spacing(4).into()
    };

    column![
        row![
            chip_column(&["09:41", "11:11", "23:59", "00:00"]),
            chip_column(&["78%", "17%", "41%", "7%"]),
        ]
        .spacing(24),
        text("Plex figures are tabular by default — equal-slot strings stay flush; the clock never reflows.")
            .size(t.typography.role(TypeRole::Label).size)
            .color(on.tertiary.into_iced()),
    ]
    .spacing(8)
    .into()
}

/// Every type role, each specimen set in its own family, size and weight,
/// in spec order (largest first).
fn role_scale_section(t: &Theme, on: &TextRoles) -> Element<'static, Message> {
    let rows: Vec<Element<'static, Message>> = TypeRole::ALL
        .into_iter()
        .map(|role| {
            let style = t.typography.role(role);
            text(format!("{} · {}px — Saola", role.key(), style.size))
                .font(convert::font(t, role))
                .size(style.size)
                .color(on.primary.into_iced())
                .into()
        })
        .collect();

    column(rows).spacing(10).into()
}
