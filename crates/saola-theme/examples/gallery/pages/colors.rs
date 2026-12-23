//! Colors page: every color role of the theme, as labeled swatches.
//!
//! Three sections:
//! 1. The roles of each ground (shell and window), *each rendered on its
//!    own ground* — that's the only way a translucent color actually shows
//!    what it looks like.
//! 2. Wallpaper scrims.
//! 3. The terminal's 16 ANSI colors.

use iced::widget::{column, container, row, text, Space};
use iced::{Background, Border, Color as IcedColor, Element, Fill};
use saola_theme::tokens::Color;
use saola_theme::tokens::{Ground, TypeRole};
use saola_theme::{convert, style, terminal_palette, Chrome, ColorExt, Theme};

use crate::Message;

/// The Colors page. `primary` is which chrome's role section is shown
/// first — it's `self.surface` from the sidebar toggle, so flipping the
/// toggle visibly reorders this page while both sets stay on screen
/// together for comparison.
pub fn view(t: &Theme, primary: Chrome) -> Element<'static, Message> {
    let heading_size = t.typography.role(TypeRole::Section).size;
    let label_size = t.typography.role(TypeRole::Secondary).size;
    // Everything on this page that isn't explicitly wrapped in its own
    // ground container sits directly on the app shell, so secondary labels
    // default to the shell's role.
    let ambient_label = t.shell.text.secondary.into_iced();

    let (first, second) = match primary {
        Chrome::Shell => (
            ground_section(t, Chrome::Shell),
            ground_section(t, Chrome::Window),
        ),
        Chrome::Window => (
            ground_section(t, Chrome::Window),
            ground_section(t, Chrome::Shell),
        ),
    };

    column![
        text("Colors").size(heading_size),
        text(format!("{} — {:?}", t.name, t.mode))
            .size(label_size)
            .color(ambient_label),
        text("Ground roles — rendered on their own ground")
            .size(label_size)
            .color(ambient_label),
        first,
        second,
        text("Scrims (shell ground)")
            .size(label_size)
            .color(ambient_label),
        scrims_section(t),
        text("Terminal — the 16 ANSI colors")
            .size(label_size)
            .color(ambient_label),
        terminal_section(t),
    ]
    .spacing(20)
    .width(Fill)
    .into()
}

/// One named color swatch: a rounded tile filled with `color`, its token
/// name, and its literal hex value (including alpha, for the translucent
/// on-surface roles and scrims — that's the real token value, not what it
/// looks like once composited onto a surface).
fn swatch(
    t: &Theme,
    color: Color,
    name: &'static str,
    label_color: IcedColor,
) -> Element<'static, Message> {
    swatch_tile(t, color.into_iced(), color, name, label_color)
}

/// [`swatch`] with the tile's fill already an iced color. `color` is the token
/// the label prints.
fn swatch_tile(
    t: &Theme,
    iced_color: IcedColor,
    color: Color,
    name: &'static str,
    label_color: IcedColor,
) -> Element<'static, Message> {
    let tile_radius = t.geometry.radius.tile;
    let tile = container(Space::new())
        .width(88)
        .height(40)
        .style(move |_: &iced::Theme| iced::widget::container::Style {
            background: Some(Background::Color(iced_color)),
            border: Border {
                color: IcedColor::TRANSPARENT,
                width: 0.0,
                radius: tile_radius.into(),
            },
            ..Default::default()
        });

    column![
        tile,
        text(name)
            .size(t.typography.role(TypeRole::Label).size)
            .color(label_color),
        text(color.to_string())
            .size(t.typography.role(TypeRole::Label).size)
            .font(convert::mono_font(t))
            .color(label_color),
    ]
    .spacing(4)
    .width(88)
    .into()
}

/// A grid of swatches, wrapped into rows of `per_row` — `row!`/`column!`
/// don't wrap on their own, so long swatch lists (such as the role steps)
/// are chunked by hand into several `row`s stacked in a `column`.
fn swatch_grid(
    t: &Theme,
    entries: &[(&'static str, Color)],
    label_color: IcedColor,
    per_row: usize,
) -> Element<'static, Message> {
    let rows: Vec<Element<'static, Message>> = entries
        .chunks(per_row)
        .map(|chunk| {
            let swatches: Vec<Element<'static, Message>> = chunk
                .iter()
                .map(|(name, color)| swatch(t, *color, name, label_color))
                .collect();
            row(swatches).spacing(12).into()
        })
        .collect();
    column(rows).spacing(12).into()
}

/// Every color role of one ground, grouped by family, rendered inside a
/// real container styled for that chrome — so the translucent steps
/// actually alpha-composite against the right background.
///
/// The two match arms are intentionally not merged behind a boxed closure:
/// `style::container::surface` and `style::container::window` return two
/// *different* concrete (if opaque) closure types.
fn ground_section(t: &Theme, cx: Chrome) -> Element<'static, Message> {
    let g: &Ground = t.ground(cx);
    let label_color = g.text.secondary.into_iced();
    let label_size = t.typography.role(TypeRole::Secondary).size;
    let groups: [(&'static str, Vec<(&'static str, Color)>); 8] = [
        (
            "surface",
            vec![
                ("base", g.surface.base),
                ("raised", g.surface.raised),
                ("sunken", g.surface.sunken),
            ],
        ),
        (
            "text",
            vec![
                ("primary", g.text.primary),
                ("secondary", g.text.secondary),
                ("tertiary", g.text.tertiary),
                ("placeholder", g.text.placeholder),
                ("disabled", g.text.disabled),
            ],
        ),
        (
            "rule and fill",
            vec![
                ("hairline", g.rule.hairline),
                ("strong", g.rule.strong),
                ("subtle", g.fill.subtle),
                ("default", g.fill.default),
                ("strong", g.fill.strong),
                ("track", g.fill.track),
            ],
        ),
        (
            "control",
            vec![
                ("rest", g.control.rest),
                ("rest_text", g.control.rest_text),
                ("rest_hover", g.control.rest_hover),
                ("rest_pressed", g.control.rest_pressed),
                ("border", g.control.border),
            ],
        ),
        (
            "interaction",
            vec![
                ("focus", g.interaction.focus),
                ("active", g.interaction.active),
                ("on_active", g.interaction.on_active),
                ("active_hover", g.interaction.active_hover),
                ("active_pressed", g.interaction.active_pressed),
            ],
        ),
        (
            "selection and text",
            vec![
                ("selection", g.interaction.selection),
                ("on_selection", g.interaction.on_selection),
                ("text_highlight", g.interaction.text_highlight),
                ("on_text_highlight", g.interaction.on_text_highlight),
                ("accent_text", g.interaction.accent_text),
            ],
        ),
        (
            "status",
            vec![
                ("info", g.status.info),
                ("success", g.status.success),
                ("warning", g.status.warning),
                ("danger", g.status.danger),
            ],
        ),
        (
            "category",
            vec![
                ("c1", g.category.c1),
                ("c2", g.category.c2),
                ("c3", g.category.c3),
            ],
        ),
    ];

    let mut body = column![text(match cx {
        Chrome::Shell => "Shell ground",
        Chrome::Window => "Window ground",
    })
    .size(label_size)
    .color(label_color)]
    .spacing(10);
    for (name, entries) in groups {
        body = body.push(text(name).size(label_size).color(label_color));
        body = body.push(swatch_grid(t, &entries, label_color, 6));
    }

    match cx {
        Chrome::Shell => container(body)
            .style(style::container::surface(t, Chrome::Shell))
            .padding(20)
            .width(Fill)
            .into(),
        Chrome::Window => container(body)
            .style(style::container::window(t, Chrome::Window))
            .padding(20)
            .width(Fill)
            .into(),
    }
}

/// The *flat* wallpaper scrims of the shell ground, varying only in how
/// much of the wallpaper they let through. Shown as flat swatches (the
/// gallery has no live wallpaper to composite them onto); the hex alpha
/// value is the informative part. The tenth scrim, `lock_rest`, is a
/// three-stop gradient rather than one color, so it has no single swatch —
/// the Widgets page's Scrims section paints it for real.
fn scrims_section(t: &Theme) -> Element<'static, Message> {
    let s = &t.shell.scrim;
    let entries = [
        ("tint", s.tint),
        ("boot", s.boot),
        ("shutdown", s.shutdown),
        ("lock_awake", s.lock_awake),
        ("launcher", s.launcher),
        ("overview", s.overview),
        ("capture", s.capture),
        ("modal", s.modal),
        ("translucent_panel", s.translucent_panel),
        ("canvas", s.canvas),
    ];
    swatch_grid(t, &entries, t.shell.text.secondary.into_iced(), 5)
}

/// The 16 terminal ANSI colors: the 8 `normal` colors, then the 8 `bright`
/// variants. The tiles are filled from [`terminal_palette`], as an app with an
/// embedded terminal gets them; the labels print the tokens. Each theme and
/// mode picks its own terminal palette.
///
/// These tiles document token values. They are not an allowed use of the
/// terminal colors outside a character grid.
fn terminal_section(t: &Theme) -> Element<'static, Message> {
    let term = t.terminal;
    let normal = [
        ("black", term.normal.black),
        ("red", term.normal.red),
        ("green", term.normal.green),
        ("yellow", term.normal.yellow),
        ("blue", term.normal.blue),
        ("magenta", term.normal.magenta),
        ("cyan", term.normal.cyan),
        ("white", term.normal.white),
    ];
    let bright = [
        ("bright_black", term.bright.black),
        ("bright_red", term.bright.red),
        ("bright_green", term.bright.green),
        ("bright_yellow", term.bright.yellow),
        ("bright_blue", term.bright.blue),
        ("bright_magenta", term.bright.magenta),
        ("bright_cyan", term.bright.cyan),
        ("bright_white", term.bright.white),
    ];
    let label_color = t.shell.text.secondary.into_iced();
    let palette = terminal_palette(t);
    let (normal_fills, bright_fills) = palette.ansi.split_at(8);
    let ansi_row = |entries: &[(&'static str, Color)], fills: &[IcedColor]| {
        row(entries
            .iter()
            .zip(fills)
            .map(|((name, color), fill)| swatch_tile(t, *fill, *color, name, label_color)))
        .spacing(12)
    };

    column![
        ansi_row(&normal, normal_fills),
        ansi_row(&bright, bright_fills),
    ]
    .spacing(12)
    .into()
}
