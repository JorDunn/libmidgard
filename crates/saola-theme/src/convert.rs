//! Bridges from `saola_tokens`' pure-data types to iced's types.
//!
//! Everything iced-specific about the token crate lives here:
//!
//! - [`ColorExt`] — `saola_tokens::Color` (u8 channels) → `iced::Color`
//!   (f32 channels). This is an extension trait rather than a `From` impl
//!   because of Rust's *orphan rule*: both `saola_tokens::Color` and
//!   `iced::Color` are foreign to this crate, and you may only implement a
//!   foreign trait (like `From`) when at least one of the types involved is
//!   your own. An extension trait *is* our own, so we may implement it for
//!   the foreign color type.
//! - [`ShadowExt`] — `saola_tokens::Shadow` → `iced::Shadow` (same orphan-rule
//!   story).
//! - [`to_iced_theme`] — builds an `iced::Theme` via `iced::Theme::custom`,
//!   so consumers keep full interop with third-party widgets and every
//!   `iced_layershell` example (a custom theme *type* would require ~20
//!   per-widget `Catalog` impls; Saola's identity comes from the style
//!   helpers in [`crate::style`], not from the theme type).
//! - [`leak_font_name`] + the [`ui_font`]/[`display_font`]/[`mono_font`]
//!   helpers — `iced::Font::with_name` demands a `&'static str`, but our
//!   font family names are `String`s loaded from theme data. The only safe
//!   way to make a runtime string live forever is to leak it. Names go
//!   through a private interner: each distinct family name is leaked once
//!   per process and reused, so calling a font helper in `view()` is cheap.
//!   The leak is isolated to this module.
//! - [`resolved`] — the same bridges for the v2 `saola_tokens::resolved::Theme`
//!   (`to_iced_theme(t, Chrome)`, `font(t, TypeRole)` and the family helpers).

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

use saola_tokens::Theme;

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

/// Conversion from `saola_tokens::Color` into `iced::Color`.
///
/// `saola_tokens::Color` stores channels as `u8` (0–255);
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

impl ColorExt for saola_tokens::Color {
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

/// Conversion from `saola_tokens::Shadow` into `iced::Shadow`.
///
/// Saola shadows never have a horizontal offset, so `offset_y` maps to
/// `Vector::new(0.0, offset_y)`.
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

impl ShadowExt for saola_tokens::Shadow {
    fn into_iced(self) -> iced::Shadow {
        iced::Shadow {
            color: self.color.into_iced(),
            offset: iced::Vector::new(0.0, self.offset_y),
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

/// Conversion from `saola_tokens::ScrimGradient` into an [`iced::Gradient`].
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

impl GradientExt for saola_tokens::ScrimGradient {
    fn into_iced(self) -> iced::Gradient {
        let mut linear = iced::gradient::Linear::new(iced::Degrees(self.angle_deg));
        for stop in self.stops {
            linear = linear.add_stop(stop.position, stop.color.into_iced());
        }
        iced::Gradient::Linear(linear)
    }
}

/// Build an [`iced::Theme`] from a Saola [`Theme`] via `iced::Theme::custom`.
///
/// iced 0.14's `theme::Palette` has exactly six fields —
/// `background`, `text`, `primary`, `success`, `warning`, `danger` — and
/// Saola has exactly three colors. The mapping:
///
/// | iced field   | Saola token          | why                                |
/// |--------------|----------------------|------------------------------------|
/// | `background` | `palette.ink`        | every shell surface is ink         |
/// | `text`       | `on_ink.primary`     | ivory text on ink                  |
/// | `primary`    | `palette.accent`     | terracotta = on/selected/live      |
/// | `success`    | `palette.accent`     | three colors, never a fourth —     |
/// | `warning`    | `palette.accent`     | any built-in widget style that     |
/// | `danger`     | `palette.accent`     | reads these stays inside the trio  |
///
/// Widgets styled with [`crate::style`] helpers never read this palette;
/// it exists so *unstyled* widgets and third-party code still land inside
/// the Saola identity instead of iced's stock blue/green/red.
pub fn to_iced_theme(theme: &Theme) -> iced::Theme {
    iced::Theme::custom(
        theme.name.clone(),
        iced::theme::Palette {
            background: theme.palette.ink.into_iced(),
            text: theme.on_ink.primary.into_iced(),
            primary: theme.palette.accent.into_iced(),
            success: theme.palette.accent.into_iced(),
            warning: theme.palette.accent.into_iced(),
            danger: theme.palette.accent.into_iced(),
        },
    )
}

/// Turn a runtime font-family name into the `&'static str` that
/// `iced::Font::with_name` requires. Interned: each distinct name is leaked
/// once per process, so repeated calls are cheap. Kept for v1 callers;
/// prefer [`resolved::font`].
pub fn leak_font_name(name: &str) -> &'static str {
    intern_font_name(name)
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

/// The UI face (`typography.family_ui`, IBM Plex Sans in the built-in theme)
/// at `weight.medium` — the default for everything you scan: panel/bar text,
/// body, row titles (the style guide's hard rule is Sans **500** for all of
/// these; use [`ui_font_regular`] only for the explicitly-400 roles). The
/// family name is interned — see [`leak_font_name`].
///
/// Numerals: use this face for clocks/percentages too — IBM Plex's default
/// figures are already tabular (equal-width digits, no reflow), so no
/// `tnum` OpenType feature is needed (iced 0.14 couldn't set one anyway).
/// See `docs/decisions/tabular-numerals.md` for the verification.
pub fn ui_font(theme: &Theme) -> iced::Font {
    iced::Font {
        weight: iced_weight(theme.typography.weight.medium),
        ..iced::Font::with_name(intern_font_name(&theme.typography.family_ui))
    }
}

/// The UI face at `weight.regular` — secondary row text, metadata, and the
/// launcher input, per the style guide's scale. The family name is interned — see
/// [`leak_font_name`].
pub fn ui_font_regular(theme: &Theme) -> iced::Font {
    iced::Font {
        weight: iced_weight(theme.typography.weight.regular),
        ..iced::Font::with_name(intern_font_name(&theme.typography.family_ui))
    }
}

/// The display face (`typography.family_display`, IBM Plex Serif) at
/// `weight.display` as an `iced::Font`. The family name is interned — see
/// [`leak_font_name`].
pub fn display_font(theme: &Theme) -> iced::Font {
    iced::Font {
        weight: iced_weight(theme.typography.weight.display),
        ..iced::Font::with_name(intern_font_name(&theme.typography.family_display))
    }
}

/// The mono face (`typography.family_mono`, IBM Plex Mono) at
/// `weight.regular` — file paths, hex values, terminal-style text. Keycaps
/// and uppercase section labels are Mono 500: use [`mono_font_medium`].
/// The family name is interned — see [`leak_font_name`].
pub fn mono_font(theme: &Theme) -> iced::Font {
    iced::Font {
        weight: iced_weight(theme.typography.weight.regular),
        ..iced::Font::with_name(intern_font_name(&theme.typography.family_mono))
    }
}

/// The mono face at `weight.medium` — keycaps and uppercase section labels,
/// per the style guide's scale. The family name is interned — see
/// [`leak_font_name`].
pub fn mono_font_medium(theme: &Theme) -> iced::Font {
    iced::Font {
        weight: iced_weight(theme.typography.weight.medium),
        ..iced::Font::with_name(intern_font_name(&theme.typography.family_mono))
    }
}

/// The v2 conversion path, for [`saola_tokens::resolved::Theme`].
///
/// Lives beside the v1 functions above because the v1 and v2 `Theme` types
/// share a name and the v1 style helpers still use v1 until T11 migrates
/// them. T11 hoists these to the `convert` root and drops the v1 versions.
pub mod resolved {
    use super::{iced_weight, intern_font_name, ColorExt};
    use saola_tokens::resolved::{Theme, TypeRole};
    use saola_tokens::schema::FamilyRole;
    use saola_tokens::Chrome;

    /// Build an [`iced::Theme`] from a v2 theme for one chrome context.
    ///
    /// `background` is the ground's base surface, `text` its primary text,
    /// `primary` the active color, and `success`, `warning` and `danger`
    /// the ground's status colors (v1 mapped all three to the accent).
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

    /// The font of one type role: its family at its weight.
    pub fn font(t: &Theme, role: TypeRole) -> iced::Font {
        let style = t.typography.role(role);
        face(t, style.family, style.weight)
    }

    /// The UI family at `body_strong` weight: the scan-everything default.
    pub fn ui_font(t: &Theme) -> iced::Font {
        font(t, TypeRole::BodyStrong)
    }

    /// The UI family at `body` weight.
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

    /// The mono family at `code` weight.
    pub fn mono_font(t: &Theme) -> iced::Font {
        face(
            t,
            FamilyRole::Mono,
            t.typography.role(TypeRole::Code).weight,
        )
    }

    /// The mono family at `keycap` weight.
    pub fn mono_font_medium(t: &Theme) -> iced::Font {
        face(
            t,
            FamilyRole::Mono,
            t.typography.role(TypeRole::Keycap).weight,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use saola_tokens::Color;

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
    fn to_iced_theme_maps_ink_paper_accent() {
        let t = Theme::saola();
        let iced_theme = to_iced_theme(&t);
        let p = iced_theme.palette();
        assert_eq!(p.background, t.palette.ink.into_iced());
        assert_eq!(p.text, t.on_ink.primary.into_iced());
        assert_eq!(p.primary, t.palette.accent.into_iced());
        // Three colors, never a fourth: the status colors are all accent.
        assert_eq!(p.success, t.palette.accent.into_iced());
        assert_eq!(p.warning, t.palette.accent.into_iced());
        assert_eq!(p.danger, t.palette.accent.into_iced());
    }

    #[test]
    fn leaked_font_name_is_static_and_equal() {
        let name: &'static str = leak_font_name("IBM Plex Sans");
        assert_eq!(name, "IBM Plex Sans");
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
        let t = Theme::saola();
        let faded = t.shadows.popover.with_opacity(0.25);
        let full = t.shadows.popover.into_iced();
        assert_eq!(faded.offset, full.offset);
        assert_eq!(faded.blur_radius, full.blur_radius);
        assert!((faded.color.a - full.color.a * 0.25).abs() < 1e-6);
    }

    #[test]
    fn scrim_gradient_maps_angle_and_stops() {
        let t = Theme::saola();
        let gradient = t.scrim.lock_rest.into_iced();
        let iced::Gradient::Linear(linear) = gradient;
        // CSS degrees → iced radians, same convention, no axis flip.
        assert!((linear.angle.0 - t.scrim.lock_rest.angle_deg.to_radians()).abs() < 1e-6);
        let stops: Vec<_> = linear.stops.iter().flatten().collect();
        assert_eq!(stops.len(), 3);
        for (stop, token_stop) in stops.iter().zip(t.scrim.lock_rest.stops.iter()) {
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
        use saola_tokens::resolved::Theme as V2;
        let mut t = V2::index(saola_tokens::Mode::Light);
        t.typography.families.ui = "Interner Probe Sans".into();
        let name = |f: iced::Font| match f.family {
            iced::font::Family::Name(n) => n,
            other => panic!("expected a named family, got {other:?}"),
        };
        let first = name(resolved::ui_font(&t));
        for _ in 0..1000 {
            assert!(std::ptr::eq(name(resolved::ui_font(&t)), first));
        }
        // The v1 path shares the interner.
        assert!(std::ptr::eq(leak_font_name("Interner Probe Sans"), first));
    }

    #[test]
    fn v2_theme_maps_ground_and_status_roles() {
        use saola_tokens::resolved::Theme as V2;
        use saola_tokens::{Chrome, Mode};
        let t = V2::index(Mode::Dark);
        for cx in [Chrome::Shell, Chrome::Window] {
            let g = t.ground(cx);
            let p = resolved::to_iced_theme(&t, cx).palette();
            assert_eq!(p.background, g.surface.base.into_iced());
            assert_eq!(p.text, g.text.primary.into_iced());
            assert_eq!(p.primary, g.interaction.active.into_iced());
            assert_eq!(p.success, g.status.success.into_iced());
            assert_eq!(p.warning, g.status.warning.into_iced());
            assert_eq!(p.danger, g.status.danger.into_iced());
        }
    }

    #[test]
    fn v2_font_uses_role_family_and_weight() {
        use saola_tokens::resolved::{Theme as V2, TypeRole};
        let t = V2::classic(saola_tokens::Mode::Light);
        let style = t.typography.role(TypeRole::Code);
        let f = resolved::font(&t, TypeRole::Code);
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
        ];
        let needle = ["Box", "::", "leak"].concat();
        let count: usize = sources.iter().map(|s| s.matches(&needle).count()).sum();
        // The needle is assembled at runtime so this test is not a match itself.
        assert_eq!(count, 1);
    }
}
