//! Bridges from `midgard_theme`'s pure-data types to iced's types.
//!
//! Everything iced-specific about the token crate lives here:
//!
//! - [`ColorExt`] — `midgard_theme::Color` (u8 channels) → `iced::Color`
//!   (f32 channels). This is an extension trait rather than a `From` impl
//!   because of Rust's *orphan rule*: both `midgard_theme::Color` and
//!   `iced::Color` are foreign to this crate, and you may only implement a
//!   foreign trait (like `From`) when at least one of the types involved is
//!   your own. An extension trait *is* our own, so we may implement it for
//!   the foreign color type.
//! - [`ShadowExt`] — `midgard_theme::Shadow` → `iced::Shadow`
//!   (same orphan-rule story).
//! - [`terminal_palette`] — the theme's terminal palette as iced colors, for
//!   the character grid of an embedded terminal.
//! - [`to_iced_theme`] — builds an `iced::Theme` for one [`Chrome`] context
//!   via `iced::Theme::custom`,
//!   so consumers keep full interop with third-party widgets and every
//!   `iced_layershell` example (a custom theme *type* would require ~20
//!   per-widget `Catalog` impls; Midgard's identity comes from the style
//!   helpers in [`crate::style`], not from the theme type).
//! - [`font`] + the [`ui_font`]/[`display_font`]/[`mono_font`] helpers —
//!   `iced::Font::with_name` demands a `&'static str`, but our font family
//!   names are `String`s loaded from theme data. The only safe way to make
//!   a runtime string live forever is to leak it. Names go through a
//!   private interner: each distinct family name is leaked once per process
//!   and reused, so calling a font helper in `view()` is cheap. The leak is
//!   isolated to this module.

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

use midgard_theme::schema::FamilyRole;
use midgard_theme::Chrome;
use midgard_theme::{Theme, TypeRole};

/// Set of font-family names already leaked, so each distinct name is leaked
/// once per process however often a font helper runs.
#[derive(Default)]
struct Interner {
    names: HashSet<&'static str>,
}

impl Interner {
    /// The crate's only leak.
    fn intern(&mut self, name: &str) -> &'static str {
        if let Some(existing) = self.names.get(name) {
            return existing;
        }
        let leaked: &'static str = Box::leak(name.to_owned().into_boxed_str());
        self.names.insert(leaked);
        leaked
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.names.len()
    }
}

fn interner() -> &'static Mutex<Interner> {
    static NAMES: OnceLock<Mutex<Interner>> = OnceLock::new();
    NAMES.get_or_init(Default::default)
}

/// Turn a family name into the `&'static str` `iced::Font::with_name`
/// requires. Each distinct name is leaked once per process; later calls
/// return the same string, so calling a font helper in `view()` is cheap.
fn intern_font_name(name: &str) -> &'static str {
    interner().lock().expect("font interner").intern(name)
}

/// Conversion from `midgard_theme::Color` into `iced::Color`.
///
/// `midgard_theme::Color` stores channels as `u8` (0–255);
/// `iced::Color` stores them as `f32` (0.0–1.0).
pub trait ColorExt {
    /// Convert into an `iced::Color` by dividing every channel by 255.
    fn into_iced(self) -> iced::Color;

    /// Convert into an `iced::Color` with the alpha channel multiplied by
    /// `factor` — the fade primitive for iced 0.14, which has no subtree
    /// opacity: a view fading a whole card scales every color it paints
    /// instead (saola-capture's toast and saola-files' undo toast each
    /// carried an identical local `scale_alpha` closure doing exactly
    /// this). `factor` is used as given — animation clocks should clamp to
    /// `0.0..=1.0` before calling (see
    /// [`crate::motion::toast_alpha`], which already returns clamped
    /// values).
    fn with_opacity(self, factor: f32) -> iced::Color;
}

impl ColorExt for midgard_theme::Color {
    fn into_iced(self) -> iced::Color {
        iced::Color {
            r: f32::from(self.r) / 255.0,
            g: f32::from(self.g) / 255.0,
            b: f32::from(self.b) / 255.0,
            a: f32::from(self.a) / 255.0,
        }
    }

    fn with_opacity(self, factor: f32) -> iced::Color {
        let mut color = self.into_iced();
        color.a *= factor;
        color
    }
}

/// Conversion from `midgard_theme::Shadow` into `iced::Shadow`.
///
/// Midgard shadows never have a horizontal offset, so `y` maps to
/// `Vector::new(0.0, y)`.
pub trait ShadowExt {
    /// Convert into an `iced::Shadow`.
    fn into_iced(self) -> iced::Shadow;

    /// Convert into an `iced::Shadow` with the shadow color's alpha
    /// multiplied by `factor` — a fading element's shadow must fade with
    /// it, so this is [`ColorExt::with_opacity`] for the one place a color
    /// hides inside another style value (both consumer `scale_alpha`
    /// derivations scaled `shadow.color.a` by hand alongside their colors).
    fn with_opacity(self, factor: f32) -> iced::Shadow;
}

impl ShadowExt for midgard_theme::Shadow {
    fn into_iced(self) -> iced::Shadow {
        iced::Shadow {
            color: self.color.into_iced(),
            offset: iced::Vector::new(0.0, self.y),
            blur_radius: self.blur,
        }
    }

    fn with_opacity(self, factor: f32) -> iced::Shadow {
        iced::Shadow {
            color: self.color.with_opacity(factor),
            ..self.into_iced()
        }
    }
}

/// Conversion from `midgard_theme::ScrimGradient` into an [`iced::Gradient`].
///
/// The token's `angle_deg` uses the CSS convention (degrees clockwise from
/// pointing up, `180.0` = top → bottom). iced 0.14's gradient angle turns
/// out to use the *same* convention, just in radians: `Radians::to_distance`
/// (in `iced_core::angle`) subtracts `FRAC_PI_2` and works in screen
/// coordinates (+y down), which lands offset `0.0` of an `angle: 0` gradient
/// at the *bottom* edge — exactly CSS's `linear-gradient(0deg, ...)`. So the
/// bridge is a plain degrees→radians conversion, no axis flip.
pub trait GradientExt {
    /// Convert into an `iced::Gradient` (always `Gradient::Linear`).
    fn into_iced(self) -> iced::Gradient;
}

impl GradientExt for midgard_theme::ScrimGradient {
    fn into_iced(self) -> iced::Gradient {
        let mut linear = iced::gradient::Linear::new(iced::Degrees(self.angle_deg));
        for stop in self.stops {
            linear = linear.add_stop(stop.position, stop.color.into_iced());
        }
        iced::Gradient::Linear(linear)
    }
}

/// Map a CSS-numeric font weight (100..=900) onto iced's nearest named
/// [`iced::font::Weight`] variant.
fn iced_weight(weight: u16) -> iced::font::Weight {
    use iced::font::Weight;
    match weight {
        ..150 => Weight::Thin,
        150..250 => Weight::ExtraLight,
        250..350 => Weight::Light,
        350..450 => Weight::Normal,
        450..550 => Weight::Medium,
        550..650 => Weight::Semibold,
        650..750 => Weight::Bold,
        750..850 => Weight::ExtraBold,
        850.. => Weight::Black,
    }
}

/// Build an [`iced::Theme`] from a Midgard [`Theme`] for one chrome context,
/// via `iced::Theme::custom`.
///
/// iced 0.14's `theme::Palette` has exactly six fields. The mapping reads
/// the ground of `cx` ([`Theme::ground`]):
///
/// | iced field   | Midgard role           |
/// |--------------|----------------------|
/// | `background` | `surface.base`       |
/// | `text`       | `text.primary`       |
/// | `primary`    | `interaction.active` |
/// | `success`    | `status.success`     |
/// | `warning`    | `status.warning`     |
/// | `danger`     | `status.danger`      |
///
/// Widgets styled with [`crate::style`] helpers never read this palette;
/// it exists so *unstyled* widgets and third-party code still land inside
/// the theme instead of iced's stock blue/green/red.
pub fn to_iced_theme(t: &Theme, cx: Chrome) -> iced::Theme {
    let g = t.ground(cx);
    iced::Theme::custom(
        t.name.clone(),
        iced::theme::Palette {
            background: g.surface.base.into_iced(),
            text: g.text.primary.into_iced(),
            primary: g.interaction.active.into_iced(),
            success: g.status.success.into_iced(),
            warning: g.status.warning.into_iced(),
            danger: g.status.danger.into_iced(),
        },
    )
}

fn face(t: &Theme, family: FamilyRole, weight: u16) -> iced::Font {
    iced::Font {
        weight: iced_weight(weight),
        ..iced::Font::with_name(intern_font_name(t.typography.family_name(family)))
    }
}

/// The font of one type role: its family at its weight. The family name is
/// interned, so calling this in `view()` is cheap.
///
/// Numerals: IBM Plex's default figures are already tabular (equal-width
/// digits, no reflow), so no `tnum` OpenType feature is needed (iced 0.14
/// couldn't set one anyway). See `docs/decisions/tabular-numerals.md`.
pub fn font(t: &Theme, role: TypeRole) -> iced::Font {
    let style = t.typography.role(role);
    face(t, style.family, style.weight)
}

/// The UI family at `body_strong` weight: the scan-everything default for
/// panel and bar text, body and row titles.
pub fn ui_font(t: &Theme) -> iced::Font {
    font(t, TypeRole::BodyStrong)
}

/// The UI family at `body` weight: secondary row text, metadata and the
/// launcher input.
pub fn ui_font_regular(t: &Theme) -> iced::Font {
    font(t, TypeRole::Body)
}

/// The display family at `title` weight.
pub fn display_font(t: &Theme) -> iced::Font {
    face(
        t,
        FamilyRole::Display,
        t.typography.role(TypeRole::Title).weight,
    )
}

/// The mono family at `code` weight: file paths, hex values, terminal-style
/// text. Keycaps and section labels use [`mono_font_medium`].
pub fn mono_font(t: &Theme) -> iced::Font {
    face(
        t,
        FamilyRole::Mono,
        t.typography.role(TypeRole::Code).weight,
    )
}

/// The mono family at `keycap` weight: keycaps and section labels.
pub fn mono_font_medium(t: &Theme) -> iced::Font {
    face(
        t,
        FamilyRole::Mono,
        t.typography.role(TypeRole::Keycap).weight,
    )
}

/// A theme's terminal palette ([`Theme::terminal`]) as iced colors, for an
/// app that draws an embedded terminal. Build one with [`terminal_palette`].
///
/// **Only for the character grid of an embedded terminal**, never outside it:
/// no control, fill, border or text around the grid takes these colors. That
/// is the "Embedded terminal" exception in `design/MIDGARD-STYLE-GUIDE.md`; what
/// surrounds the grid takes the normal roles.
///
/// The 256-color and 24-bit colors that a program in the terminal asks for are
/// not part of the palette. Draw them in the grid as they are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerminalPalette {
    /// The sixteen ANSI colors in the standard order. 0 to 7 are the `normal`
    /// colors black, red, green, yellow, blue, magenta, cyan and white; 8 to
    /// 15 are the `bright` ones in the same order.
    pub ansi: [iced::Color; 16],
    /// Text with no ANSI color.
    pub foreground: iced::Color,
    /// The cells behind the text.
    pub background: iced::Color,
    /// The cursor.
    pub cursor: iced::Color,
    /// The character under the cursor.
    pub cursor_text: iced::Color,
    /// The wash behind selected text. It keeps the alpha the theme stores, so
    /// where that is translucent, draw it over the cell's background.
    pub selection: iced::Color,
}

/// The terminal palette of `t`, in the theme's mode, as iced colors. Every
/// color keeps its alpha.
///
/// The limits of [`TerminalPalette`] apply: these colors are for the character
/// grid of an embedded terminal only, and the colors a program asks for beyond
/// the sixteen pass through as they are, without this function.
///
/// ```
/// use midgard::{terminal_palette, Theme};
/// use midgard::theme::Mode;
///
/// let palette = terminal_palette(&Theme::classic(Mode::Dark));
/// let red = palette.ansi[1];
/// let bright_red = palette.ansi[9];
/// # assert_ne!(red, bright_red);
/// ```
pub fn terminal_palette(t: &Theme) -> TerminalPalette {
    let term = t.terminal;
    let (normal, bright) = (term.normal, term.bright);
    TerminalPalette {
        ansi: [
            normal.black,
            normal.red,
            normal.green,
            normal.yellow,
            normal.blue,
            normal.magenta,
            normal.cyan,
            normal.white,
            bright.black,
            bright.red,
            bright.green,
            bright.yellow,
            bright.blue,
            bright.magenta,
            bright.cyan,
            bright.white,
        ]
        .map(ColorExt::into_iced),
        foreground: term.foreground.into_iced(),
        background: term.background.into_iced(),
        cursor: term.cursor.into_iced(),
        cursor_text: term.cursor_text.into_iced(),
        selection: term.selection.into_iced(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use midgard_theme::{AnsiColors, Color, Mode, Terminal};

    #[test]
    fn weight_maps_to_nearest_variant() {
        use iced::font::Weight;
        assert_eq!(iced_weight(400), Weight::Normal);
        assert_eq!(iced_weight(500), Weight::Medium);
        assert_eq!(iced_weight(100), Weight::Thin);
        assert_eq!(iced_weight(900), Weight::Black);
        // Off-scale values snap to the nearest hundred's variant.
        assert_eq!(iced_weight(449), Weight::Normal);
        assert_eq!(iced_weight(450), Weight::Medium);
    }

    #[test]
    fn into_iced_scales_channels() {
        let c = Color {
            r: 255,
            g: 0,
            b: 51,
            a: 128,
        }
        .into_iced();
        assert_eq!(c.r, 1.0);
        assert_eq!(c.g, 0.0);
        assert!((c.b - 0.2).abs() < 1e-6);
        assert!((c.a - 128.0 / 255.0).abs() < 1e-6);
    }

    #[test]
    fn with_opacity_scales_only_alpha() {
        let c = Color {
            r: 255,
            g: 0,
            b: 51,
            a: 255,
        };
        let faded = c.with_opacity(0.5);
        let full = c.into_iced();
        assert_eq!(faded.r, full.r);
        assert_eq!(faded.g, full.g);
        assert_eq!(faded.b, full.b);
        assert!((faded.a - 0.5).abs() < 1e-6);
        // Composes with an already-translucent color multiplicatively.
        let half = Color { a: 128, ..c }.with_opacity(0.5);
        assert!((half.a - (128.0 / 255.0) * 0.5).abs() < 1e-6);
    }

    #[test]
    fn shadow_with_opacity_scales_color_keeps_geometry() {
        let t = Theme::classic(Mode::Light);
        let shadow = t
            .shell
            .elevation
            .popover
            .shadow
            .expect("Classic popovers cast a shadow");
        let faded = shadow.with_opacity(0.25);
        let full = shadow.into_iced();
        assert_eq!(faded.offset, full.offset);
        assert_eq!(faded.blur_radius, full.blur_radius);
        assert!((faded.color.a - full.color.a * 0.25).abs() < 1e-6);
    }

    #[test]
    fn scrim_gradient_maps_angle_and_stops() {
        let t = Theme::classic(Mode::Light);
        let lock_rest = t.shell.scrim.lock_rest;
        let gradient = lock_rest.into_iced();
        let iced::Gradient::Linear(linear) = gradient;
        // CSS degrees → iced radians, same convention, no axis flip.
        assert!((linear.angle.0 - lock_rest.angle_deg.to_radians()).abs() < 1e-6);
        let stops: Vec<_> = linear.stops.iter().flatten().collect();
        assert_eq!(stops.len(), 3);
        for (stop, token_stop) in stops.iter().zip(lock_rest.stops.iter()) {
            assert_eq!(stop.offset, token_stop.position);
            assert_eq!(stop.color, token_stop.color.into_iced());
        }
    }

    #[test]
    fn interner_holds_one_entry_per_distinct_name() {
        let mut i = Interner::default();
        let first = i.intern("Test Family");
        for _ in 0..1000 {
            assert!(std::ptr::eq(i.intern("Test Family"), first));
        }
        assert_eq!(i.len(), 1);
        i.intern("Other");
        assert_eq!(i.len(), 2);
    }

    #[test]
    fn ui_font_reuses_one_leaked_name() {
        let mut t = Theme::index(Mode::Light);
        t.typography.families.ui = "Interner Probe Sans".into();
        let name = |f: iced::Font| match f.family {
            iced::font::Family::Name(n) => n,
            other => panic!("expected a named family, got {other:?}"),
        };
        let first = name(ui_font(&t));
        for _ in 0..1000 {
            assert!(std::ptr::eq(name(ui_font(&t)), first));
        }
        // Every font helper shares the interner.
        assert!(std::ptr::eq(intern_font_name("Interner Probe Sans"), first));
    }

    #[test]
    fn to_iced_theme_maps_ground_and_status_roles() {
        for t in [Theme::index(Mode::Dark), Theme::classic(Mode::Light)] {
            for cx in [Chrome::Shell, Chrome::Window] {
                let g = t.ground(cx);
                let p = to_iced_theme(&t, cx).palette();
                assert_eq!(p.background, g.surface.base.into_iced());
                assert_eq!(p.text, g.text.primary.into_iced());
                assert_eq!(p.primary, g.interaction.active.into_iced());
                assert_eq!(p.success, g.status.success.into_iced());
                assert_eq!(p.warning, g.status.warning.into_iced());
                assert_eq!(p.danger, g.status.danger.into_iced());
            }
        }
    }

    #[test]
    fn font_uses_role_family_and_weight() {
        let t = Theme::classic(Mode::Light);
        let style = t.typography.role(TypeRole::Code);
        let f = font(&t, TypeRole::Code);
        assert_eq!(f.weight, iced_weight(style.weight));
        match f.family {
            iced::font::Family::Name(n) => {
                assert_eq!(n, t.typography.family_name(style.family))
            }
            other => panic!("expected a named family, got {other:?}"),
        }
    }

    #[test]
    fn the_crate_has_exactly_one_leak_site() {
        let sources = [
            include_str!("convert.rs"),
            include_str!("lib.rs"),
            include_str!("avatar.rs"),
            include_str!("canvas.rs"),
            include_str!("chrome.rs"),
            include_str!("icon.rs"),
            include_str!("indeterminate.rs"),
            include_str!("marquee.rs"),
            include_str!("motion.rs"),
            include_str!("overflow.rs"),
            include_str!("style/mod.rs"),
            include_str!("style/button.rs"),
            include_str!("style/combo_box.rs"),
            include_str!("style/container.rs"),
            include_str!("style/dialog.rs"),
            include_str!("style/notification.rs"),
            include_str!("style/pick_list.rs"),
            include_str!("style/progress.rs"),
            include_str!("style/radio.rs"),
            include_str!("style/rule.rs"),
            include_str!("style/scrollable.rs"),
            include_str!("style/segmented.rs"),
            include_str!("style/slider.rs"),
            include_str!("style/table.rs"),
            include_str!("style/text_editor.rs"),
            include_str!("style/text_input.rs"),
            include_str!("style/toggles.rs"),
            include_str!("widget/mod.rs"),
            include_str!("widget/text.rs"),
        ];
        let needle = ["Box", "::", "leak"].concat();
        let count: usize = sources.iter().map(|s| s.matches(&needle).count()).sum();
        // The needle is assembled at runtime so this test is not a match itself.
        assert_eq!(count, 1);
    }

    /// Every slot of the palette against the theme's token of the same name.
    fn assert_palette_matches(t: &Theme) {
        let p = terminal_palette(t);
        let term = t.terminal;
        let (n, b) = (term.normal, term.bright);
        let expected = [
            n.black, n.red, n.green, n.yellow, n.blue, n.magenta, n.cyan, n.white, b.black, b.red,
            b.green, b.yellow, b.blue, b.magenta, b.cyan, b.white,
        ];
        let label = format!("{} {:?}", t.name, t.mode);
        for (i, (got, want)) in p.ansi.iter().zip(expected).enumerate() {
            assert_eq!(*got, want.into_iced(), "{label}: ansi[{i}]");
        }
        assert_eq!(p.foreground, term.foreground.into_iced(), "{label}");
        assert_eq!(p.background, term.background.into_iced(), "{label}");
        assert_eq!(p.cursor, term.cursor.into_iced(), "{label}");
        assert_eq!(p.cursor_text, term.cursor_text.into_iced(), "{label}");
        assert_eq!(p.selection, term.selection.into_iced(), "{label}");
    }

    #[test]
    fn terminal_palette_matches_every_built_in_theme_and_mode() {
        for mode in [Mode::Light, Mode::Dark] {
            assert_palette_matches(&Theme::index(mode));
            assert_palette_matches(&Theme::classic(mode));
        }
    }

    /// The built-in palettes repeat some colors (Index light has one gray for
    /// both `bright.black` and `bright.white`), so a swap of two such slots
    /// would pass above. Here all 21 slots differ.
    #[test]
    fn terminal_palette_keeps_every_slot_apart() {
        let mut t = Theme::index(Mode::Light);
        // Each with an alpha of its own, so a dropped alpha shows in any slot.
        let c = |i: u8| Color::rgba(i, 0x40, 0x80, 0x30 + i);
        let row = |first: u8| AnsiColors {
            black: c(first),
            red: c(first + 1),
            green: c(first + 2),
            yellow: c(first + 3),
            blue: c(first + 4),
            magenta: c(first + 5),
            cyan: c(first + 6),
            white: c(first + 7),
        };
        t.terminal = Terminal {
            normal: row(0),
            bright: row(8),
            foreground: c(16),
            background: c(17),
            cursor: c(18),
            cursor_text: c(19),
            selection: c(20),
        };
        assert_palette_matches(&t);
        assert_eq!(terminal_palette(&t).selection.a, f32::from(0x44_u8) / 255.0);
    }

    /// The largest size a theme may ask for draws, at each built-in theme's
    /// line height.
    #[test]
    fn text_at_the_largest_theme_size_draws() {
        use iced::advanced::renderer::Headless;
        use iced::advanced::{layout, renderer, widget::Tree, Layout};
        use iced::{mouse, Pixels, Rectangle, Size};
        use midgard_theme::MAX_TEXT_SIZE;

        const SIDE: u32 = 600;
        for t in [Theme::index(Mode::Light), Theme::classic(Mode::Dark)] {
            let mut element: iced::Element<'_, ()> = iced::widget::text("8")
                .size(MAX_TEXT_SIZE)
                .line_height(t.typography.line_height)
                .into();
            let mut renderer =
                iced::futures::executor::block_on(<iced::Renderer as Headless>::new(
                    iced::Font::DEFAULT,
                    Pixels(16.0),
                    Some("tiny-skia"),
                ))
                .expect("the software renderer needs no display");
            let room = Size::new(SIDE as f32, SIDE as f32);
            let mut tree = Tree::new(&element);
            let node = element.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &layout::Limits::new(Size::ZERO, room),
            );
            iced::advanced::Renderer::reset(&mut renderer, Rectangle::with_size(room));
            element.as_widget().draw(
                &tree,
                &mut renderer,
                &iced::Theme::Dark,
                &renderer::Style {
                    text_color: iced::Color::WHITE,
                },
                Layout::new(&node),
                mouse::Cursor::Unavailable,
                &Rectangle::with_size(room),
            );
            let rgba = renderer.screenshot(Size::new(SIDE, SIDE), 1.0, iced::Color::BLACK);
            let lit = rgba.chunks(4).filter(|p| p[0] > 128).count();
            assert!(lit > 1000, "{}: {lit} px lit", t.id);
        }
    }

    /// Every radius and every stroke at the ends of what theme resolution
    /// lets through (issue #238), with a shadow at its ends, draws with the
    /// software renderer, which panics on a length it cannot use. `travel`
    /// and `scale` are not here: the library draws neither.
    #[test]
    fn the_extreme_accepted_geometry_draws() {
        use iced::widget::{canvas, checkbox, column, container, text, toggler};
        use iced::{mouse, Rectangle};

        use crate::canvas::SelectionChrome;
        use crate::style::container::ScrimKind;
        use crate::{style, widget, Chrome};

        /// The capture selection, which draws `radius.selection` and
        /// `stroke.window_border` as a canvas path.
        struct Capture(SelectionChrome);
        impl canvas::Program<()> for Capture {
            type State = ();
            fn draw(
                &self,
                _: &(),
                renderer: &iced::Renderer,
                _: &iced::Theme,
                bounds: Rectangle,
                _: mouse::Cursor,
            ) -> Vec<canvas::Geometry> {
                let mut frame = canvas::Frame::new(renderer, bounds.size());
                let rect = Rectangle::new([10.0, 10.0].into(), [60.0, 30.0].into());
                self.0.stroke_dashed_edge(&mut frame, rect);
                vec![frame.into_geometry()]
            }
        }

        for (radius, stroke, y, blur) in [
            (f32::MAX, 1000.0, 1000.0, 200.0),
            (0.0, -1000.0, -1000.0, -200.0),
        ] {
            let mut t = Theme::classic(Mode::Dark);
            let r = &mut t.geometry.radius;
            for value in [
                &mut r.control,
                &mut r.row,
                &mut r.checkbox,
                &mut r.knob,
                &mut r.tile,
                &mut r.inset,
                &mut r.card,
                &mut r.popover,
                &mut r.popover_wide,
                &mut r.window,
                &mut r.selection,
                &mut r.indicator,
                &mut r.avatar,
            ] {
                *value = radius;
            }
            let s = &mut t.geometry.stroke;
            for value in [
                &mut s.hairline,
                &mut s.rule_strong,
                &mut s.ring,
                &mut s.ring_offset,
                &mut s.window_border,
                &mut s.control_border,
                &mut s.checkbox_border,
            ] {
                *value = stroke;
            }
            let mut shadow = t.shell.elevation.popover.shadow.expect("Classic casts one");
            (shadow.y, shadow.blur) = (y, blur);
            t.shell.elevation.popover.shadow = Some(shadow);

            let cx = Chrome::Shell;
            let element: iced::Element<'_, ()> = column![
                container(text("card")).style(style::container::card(&t, cx)),
                container(text("popover")).style(style::container::popover(&t, cx)),
                container(text("disc")).style(style::container::disc(&t, cx)),
                container(text("tile")).style(style::container::tile(&t, cx)),
                iced::widget::button("b").style(style::button::list_row(&t, cx, true, true)),
                checkbox(true).style(style::toggles::checkbox(&t, cx)),
                toggler(true).style(style::toggles::toggler(&t, cx)),
                widget::hairline(&t, cx),
                widget::life_rule(&t, cx, 0.5, 1.0),
                widget::focus_frame(&t, cx, true, text("focus")),
                canvas(Capture(SelectionChrome::new(&t, cx, ScrimKind::Capture)))
                    .width(80)
                    .height(50),
            ]
            .into();
            draw_in_software(element);
        }
    }

    /// The smallest and largest text size and line height that theme
    /// resolution lets through (issue #238) draw in the widgets that lay
    /// text out, in a scrollable too, which gives them no height limit.
    /// A text editor also moves by a page, which divides by the line height.
    #[test]
    fn the_extreme_accepted_text_metrics_draw() {
        use iced::widget::{column, scrollable, text, text_editor, text_input};
        use text_editor::{Action, Motion};

        let mut content = text_editor::Content::<iced::Renderer>::with_text("one\ntwo\n\nfour");
        // Lines of 1 px from the smallest size and from the largest one, a
        // line of 1 px at iced's own line height, and the highest line.
        for (size, line_height) in [(1.0, 1.0), (200.0, 0.005), (1.0, 1.3), (200.0, 1000.0)] {
            draw_in_software(
                scrollable(column![
                    text("one\ntwo").size(size).line_height(line_height),
                    text_input("", "value")
                        .size(size)
                        .line_height(line_height)
                        .on_input(|_| ()),
                    text_editor(&content)
                        .size(size)
                        .line_height(line_height)
                        .on_action(|_| ()),
                ])
                .into(),
            );
            // By itself, the editor has the height of the room. In the
            // scrollable it has none, and a page is then billions of lines.
            draw_in_software(
                text_editor(&content)
                    .size(size)
                    .line_height(line_height)
                    .on_action(|_| ())
                    .into(),
            );
            // The editor keeps the metrics and the height it was drawn with.
            content.perform(Action::Move(Motion::PageDown));
            content.perform(Action::Move(Motion::PageUp));
        }
    }

    /// Lays `element` out and draws it with the software renderer, once at
    /// each of two window scales.
    fn draw_in_software(mut element: iced::Element<'_, ()>) {
        use iced::advanced::renderer::Headless;
        use iced::advanced::{layout, renderer, widget::Tree, Layout};
        use iced::{mouse, Pixels, Rectangle, Size};

        const SIDE: f32 = 200.0;
        for scale in [1.0, 2.0] {
            let mut renderer =
                iced::futures::executor::block_on(<iced::Renderer as Headless>::new(
                    iced::Font::DEFAULT,
                    Pixels(16.0),
                    Some("tiny-skia"),
                ))
                .expect("the software renderer needs no display");
            let room = Size::new(SIDE, SIDE);
            let mut tree = Tree::new(&element);
            let node = element.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &layout::Limits::new(Size::ZERO, room),
            );
            iced::advanced::Renderer::reset(&mut renderer, Rectangle::with_size(room));
            element.as_widget().draw(
                &tree,
                &mut renderer,
                &iced::Theme::Dark,
                &renderer::Style {
                    text_color: iced::Color::WHITE,
                },
                Layout::new(&node),
                mouse::Cursor::Unavailable,
                &Rectangle::with_size(room),
            );
            let side = (SIDE * scale) as u32;
            let rgba = renderer.screenshot(Size::new(side, side), scale, iced::Color::BLACK);
            assert_eq!(rgba.len(), (side * side * 4) as usize);
        }
    }
}
