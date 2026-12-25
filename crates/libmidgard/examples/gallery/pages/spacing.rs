//! Spacing page: radius, stroke and size visualizers.
//!
//! Like the Typography page, radii and sizes don't have a chrome-specific
//! *shape*, so the chrome here again controls where the whole page is
//! drawn (directly on the shell, or inside a `container::window` card).

use iced::widget::{column, container, row, scrollable, text, Space};
use iced::{Background, Border, Center, Element, Fill};
use midgard::theme::{Ground, TypeRole};
use midgard::{style, Chrome, ColorExt, Theme};

use crate::Message;

/// The Spacing page.
pub fn view(t: &Theme, surface: Chrome) -> Element<'static, Message> {
    let g: Ground = *t.ground(surface);
    let on = &g;
    let heading_size = t.typography.role(TypeRole::Section).size;
    let label_size = t.typography.role(TypeRole::Secondary).size;

    let content = column![
        text("Spacing")
            .size(heading_size)
            .color(on.text.primary.into_iced()),
        text("Corner radii — every corner radius in the theme")
            .size(label_size)
            .color(on.text.secondary.into_iced()),
        radii_section(t, on),
        text("Strokes")
            .size(label_size)
            .color(on.text.secondary.into_iced()),
        strokes_section(t, on),
        text("Hit targets — minimum tappable area")
            .size(label_size)
            .color(on.text.secondary.into_iced()),
        hit_targets_section(t, on),
        text("Icon sizes")
            .size(label_size)
            .color(on.text.secondary.into_iced()),
        icon_sizes_section(t, on),
    ]
    .spacing(20)
    .width(Fill);

    // Nine radius tiles plus two visualizer rows can run taller than the
    // gallery window, so this page scrolls like the Typography page does.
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

/// A fixed-size (72×72) box with a *varying* corner radius — the shape that
/// actually demonstrates what a radius token looks like. A 999 radius
/// renders as a full circle here, because a radius bigger than half
/// the box gets clamped by the renderer — exactly how the pill shape works
/// everywhere else in Midgard (buttons, chips, inputs).
fn radius_tile(
    t: &Theme,
    on: &Ground,
    name: &'static str,
    radius: f32,
) -> Element<'static, Message> {
    let fill = on.fill.default.into_iced();
    let border_color = on.rule.hairline.into_iced();
    let tile = container(Space::new())
        .width(72)
        .height(72)
        .style(move |_: &iced::Theme| iced::widget::container::Style {
            background: Some(Background::Color(fill)),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: radius.into(),
            },
            ..Default::default()
        });

    column![
        tile,
        text(format!("{name} · {radius:.0}px"))
            .size(t.typography.role(TypeRole::Label).size)
            .color(on.text.secondary.into_iced()),
    ]
    .spacing(6)
    .align_x(Center)
    .into()
}

/// A box sized to the token's actual pixel value, with a small constant
/// corner radius (borrowed from `radius.selection` purely as "a modest
/// rounding," not to imply a selected state) — the shape that demonstrates
/// *relative scale* between tokens, as opposed to `radius_tile`'s fixed
/// box / varying radius.
fn size_tile(t: &Theme, on: &Ground, name: &'static str, size: f32) -> Element<'static, Message> {
    let fill = on.fill.default.into_iced();
    let border_color = on.rule.hairline.into_iced();
    let radius = t.geometry.radius.selection;
    let tile = container(Space::new())
        .width(size)
        .height(size)
        .style(move |_: &iced::Theme| iced::widget::container::Style {
            background: Some(Background::Color(fill)),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: radius.into(),
            },
            ..Default::default()
        });

    column![
        tile,
        text(format!("{name} · {size:.0}px"))
            .size(t.typography.role(TypeRole::Label).size)
            .color(on.text.secondary.into_iced()),
    ]
    .spacing(6)
    .align_x(Center)
    .into()
}

/// Every corner radius in the theme, in `geometry.radius` order.
fn radii_section(t: &Theme, on: &Ground) -> Element<'static, Message> {
    let r = t.geometry.radius;
    let entries: [(&str, f32); 13] = [
        ("control", r.control),
        ("row", r.row),
        ("checkbox", r.checkbox),
        ("knob", r.knob),
        ("tile", r.tile),
        ("inset", r.inset),
        ("card", r.card),
        ("popover", r.popover),
        ("popover_wide", r.popover_wide),
        ("window", r.window),
        ("selection", r.selection),
        ("indicator", r.indicator),
        ("avatar", r.avatar),
    ];
    let tiles: Vec<Element<'static, Message>> = entries
        .into_iter()
        .map(|(name, radius)| radius_tile(t, on, name, radius))
        .collect();
    wrap_rows(tiles, 5)
}

/// Every stroke width in the theme, each drawn as a rule of that
/// thickness beside its name.
fn strokes_section(t: &Theme, on: &Ground) -> Element<'static, Message> {
    let st = t.geometry.stroke;
    let entries: [(&str, f32); 8] = [
        ("hairline", st.hairline),
        ("rule_strong", st.rule_strong),
        ("ring", st.ring),
        ("ring_offset", st.ring_offset),
        ("window_border", st.window_border),
        ("control_border", st.control_border),
        ("checkbox_border", st.checkbox_border),
        ("icon", st.icon),
    ];
    let color = on.text.primary.into_iced();
    let rows: Vec<Element<'static, Message>> = entries
        .into_iter()
        .map(|(name, width)| {
            row![
                container(Space::new())
                    .width(120)
                    .height(width)
                    .style(move |_: &iced::Theme| iced::widget::container::Style {
                        background: Some(Background::Color(color)),
                        ..Default::default()
                    }),
                // The icon stroke is in the units of the icon's view box, so it
                // scales with the icon. Every other stroke is in px.
                text(if name == "icon" {
                    format!("{name} · {width:.2} in a 24 by 24 view box")
                } else {
                    format!("{name} · {width:.2}px")
                })
                .size(t.typography.role(TypeRole::Label).size)
                .color(on.text.secondary.into_iced()),
            ]
            .spacing(12)
            .align_y(Center)
            .into()
        })
        .collect();
    column(rows).spacing(8).into()
}

/// The hit-target sizes, drawn at actual size.
fn hit_targets_section(t: &Theme, on: &Ground) -> Element<'static, Message> {
    let s = t.sizes;
    let entries: [(&str, f32); 3] = [
        ("hit_target_bar", s.hit_target_bar),
        ("hit_target_touch", s.hit_target_touch),
        ("bare_icon_target", s.bare_icon_target),
    ];
    let tiles: Vec<Element<'static, Message>> = entries
        .into_iter()
        .map(|(name, size)| size_tile(t, on, name, size))
        .collect();
    wrap_rows(tiles, 4)
}

/// The icon sizes, drawn at actual size, plus the stroke width the icons
/// share (`geometry.stroke.icon`) and the heavy line of the mark in the bar
/// (`sizes.mark_stroke`), both shown as text.
fn icon_sizes_section(t: &Theme, on: &Ground) -> Element<'static, Message> {
    let s = t.sizes;
    let entries: [(&str, f32); 5] = [
        ("icon_bar", s.icon_bar),
        ("icon_bar_mark", s.icon_bar_mark),
        ("icon_row", s.icon_row),
        ("icon_menu", s.icon_menu),
        ("icon_bare", s.icon_bare),
    ];
    let mut tiles: Vec<Element<'static, Message>> = entries
        .into_iter()
        .map(|(name, size)| size_tile(t, on, name, size))
        .collect();
    tiles.push(
        text(format!(
            "stroke.icon · {:.2} in a 24 by 24 view box",
            t.geometry.stroke.icon
        ))
        .size(t.typography.role(TypeRole::Label).size)
        .color(on.text.secondary.into_iced())
        .into(),
    );
    tiles.push(
        text(format!(
            "mark_stroke · {:.2} in a 24 by 24 view box",
            s.mark_stroke
        ))
        .size(t.typography.role(TypeRole::Label).size)
        .color(on.text.secondary.into_iced())
        .into(),
    );
    wrap_rows(tiles, 4)
}

/// Lay out already-built elements `per_row` at a time.
///
/// This chunks *elements*, not raw data (contrast with the Colors page's
/// `swatch_grid`, which chunks a data slice and builds each swatch inside
/// the loop) — `icon_sizes_section` needs to mix a plain text row in after
/// its tiles, so it has to build its `Vec<Element>` first. `Element` isn't
/// `Clone`, so chunking it has to consume the `Vec` with `into_iter()`
/// rather than borrowing slices the way `swatch_grid` does.
fn wrap_rows(
    elements: Vec<Element<'static, Message>>,
    per_row: usize,
) -> Element<'static, Message> {
    let mut rows = Vec::new();
    let mut current = Vec::new();
    for element in elements {
        current.push(element);
        if current.len() == per_row {
            rows.push(row(std::mem::take(&mut current)).spacing(16).into());
        }
    }
    if !current.is_empty() {
        rows.push(row(current).spacing(16).into());
    }
    column(rows).spacing(16).into()
}
