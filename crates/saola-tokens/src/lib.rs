//! `saola-tokens`: pure-data design tokens for the Saola desktop environment.
//!
//! This crate has no GUI dependencies (no `iced`) — it's just serde-able
//! structs describing colors, typography, spacing, etc., so that future
//! non-iced consumers (GRUB/Plymouth/terminal theme exporters) can depend
//! on it too.
//!
//! # The one rule
//!
//! Saola's identity is three colors, never a fourth: ink (every shell
//! surface), paper/ivory (a control at rest), and a terracotta accent (on,
//! selected, focused, live). Ivory fill takes ink text; terracotta fill
//! takes ivory text. Everything else in this crate — the alpha-stepped
//! [`palette::OnSurface`] roles, scrims, terminal colors — is derived from
//! those three, stepped with alpha for use on one of two surface contexts
//! ([`palette::Surface::Ink`] or [`palette::Surface::Paper`]). There is no
//! dark/light theme variant: the surface context is the axis that varies.
//!
//! # Loading a theme
//!
//! ```
//! use saola_tokens::Theme;
//!
//! let theme = Theme::saola();
//! let toml = theme.to_toml_string().unwrap();
//! let parsed = Theme::from_toml_str(&toml).unwrap();
//! assert_eq!(theme, parsed);
//!
//! // A partial (or empty) TOML document is valid too — every field not
//! // present falls back to the built-in Saola theme's value.
//! assert_eq!(Theme::from_toml_str("").unwrap(), Theme::saola());
//! ```

mod catalog;
mod color;
mod loader;
mod palette;
pub mod paths;
pub mod resolved;
pub mod rules;
pub mod schema;
mod selection;
mod tokens;
mod warning;

use std::path::Path;

use serde::{Deserialize, Serialize};

pub use catalog::Catalog;
pub use color::{Color, ColorParseError};
pub use loader::{load, load_with, Loaded};
pub use palette::{Chrome, GradientStop, OnSurface, Palette, Scrim, ScrimGradient, Surface};
pub use resolved::{ResolveOptions, BEHAVIOUR, PADDINGS, SIZES};
pub use schema::{Mode, ThemeFile, ThemeSource};
pub use selection::{Preference, Selection, SystemAppearance};
pub use tokens::{
    AnsiColors, FontSizes, FontWeights, Motion, Paddings, Radii, Shadow, Shadows, Sizes, Terminal,
    Typography,
};
pub use warning::{Unit, Warning};

/// A complete Saola theme: the color identity, both on-surface role sets,
/// scrims, and every other structured token group.
///
/// There is exactly one built-in constructor, [`Theme::saola`], and
/// `Theme::default()` is defined to equal it — alternate themes are meant
/// to arrive as TOML files (via [`Theme::from_path`] / [`Theme::from_toml_str`]),
/// not as additional Rust constructors.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub name: String,
    pub palette: Palette,
    /// Alpha-stepped roles for use on an ink surface.
    pub on_ink: OnSurface,
    /// Alpha-stepped roles for use on a paper surface.
    pub on_paper: OnSurface,
    pub scrim: Scrim,
    pub typography: Typography,
    pub radii: Radii,
    pub sizes: Sizes,
    pub paddings: Paddings,
    pub shadows: Shadows,
    pub motion: Motion,
    pub terminal: Terminal,
}

impl Theme {
    /// The one built-in theme, hand-translated from `design/saola-tokens.json`.
    pub fn saola() -> Self {
        Theme {
            name: "Saola".to_string(),
            palette: Palette::default(),
            on_ink: OnSurface::on_ink(),
            on_paper: OnSurface::on_paper(),
            scrim: Scrim::default(),
            typography: Typography::default(),
            radii: Radii::default(),
            sizes: Sizes::default(),
            paddings: Paddings::default(),
            shadows: Shadows::default(),
            motion: Motion::default(),
            terminal: Terminal::default(),
        }
    }

    /// A full theme built from [`Theme::saola`] but with the given palette,
    /// with the derived color families re-stepped from it: `on_ink` from
    /// `palette.paper` ([`OnSurface::on_ink_from`]), `on_paper` from
    /// `palette.ink` ([`OnSurface::on_paper_from`]), and every scrim from
    /// `palette.ink` ([`Scrim::from_ink`]).
    ///
    /// This is the constructor for consumers that let users override the
    /// identity colors (e.g. saola-panel's `colors { }` config block) —
    /// without it, an overridden `palette` leaves every text/divider/fill
    /// role stepped from the *built-in* ink and paper.
    ///
    /// `accent_light` and `accent_dark` are the caller's responsibility:
    /// they are independent palette entries (accent-tinted text colors for
    /// one surface each), not derivable from `accent`, so this constructor
    /// uses them exactly as passed in.
    pub fn with_palette(palette: Palette) -> Self {
        Theme {
            on_ink: OnSurface::on_ink_from(palette.paper),
            on_paper: OnSurface::on_paper_from(palette.ink),
            scrim: Scrim::from_ink(palette.ink),
            palette,
            ..Theme::saola()
        }
    }

    /// The role set for a given surface context — the selector every style
    /// helper in `saola-theme` calls to find out which alpha-stepped colors
    /// to use.
    pub fn on(&self, surface: Surface) -> &OnSurface {
        match surface {
            Surface::Ink => &self.on_ink,
            Surface::Paper => &self.on_paper,
        }
    }

    /// Parse a theme from a TOML document. Any field (at any level) absent
    /// from the document falls back to [`Theme::saola`]'s value for that
    /// field — an empty string is a completely valid (if pointless) theme
    /// file, and a real partial file only needs to list the fields it
    /// overrides.
    pub fn from_toml_str(s: &str) -> Result<Self, ThemeError> {
        Ok(toml::from_str(s)?)
    }

    /// Read and parse a theme TOML file from disk.
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, ThemeError> {
        let contents = std::fs::read_to_string(path)?;
        Self::from_toml_str(&contents)
    }

    /// Serialize this theme to a TOML document (e.g. to write out a
    /// v1 theme file, or to let a user dump their current theme to
    /// start a custom one).
    pub fn to_toml_string(&self) -> Result<String, ThemeError> {
        Ok(toml::to_string_pretty(self)?)
    }
}

/// `Theme::default()` is defined to be the built-in Saola theme, not an
/// all-zeros/all-transparent struct — this is what makes `#[serde(default)]`
/// above do the right thing when a TOML document (or a table within it) is
/// missing fields.
impl Default for Theme {
    fn default() -> Self {
        Theme::saola()
    }
}

/// Errors from reading, parsing, or serializing a [`Theme`].
///
/// `#[from]` (via `thiserror`) generates the `From` impls that let `?`
/// convert a `std::io::Error` / `toml::de::Error` / `toml::ser::Error`
/// straight into a `ThemeError` at each `?` call site above — that's what
/// makes `from_path`'s single `?` after `read_to_string` and the `?`
/// implied by `Ok(toml::from_str(s)?)` type-check.
///
/// Later tasks add variants, so match it with a wildcard arm.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ThemeError {
    #[error("failed to read theme file: {0}")]
    Io(#[from] std::io::Error),
    #[error("failed to parse theme TOML: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("failed to serialize theme to TOML: {0}")]
    Serialize(#[from] toml::ser::Error),
    /// The file has no `schema` key (or one below 2): a Saola v1 theme.
    #[error(
        "this is a Saola v1 theme file (no `schema = 2` key); Saola v2 cannot read it \
         and does not convert it: see section 8 of docs/saola-v2/SPEC.md"
    )]
    V1File,
    /// The file's schema major is newer than this library reads.
    #[error("theme schema {found} is newer than the supported schema {supported}")]
    SchemaTooNew { found: i64, supported: u32 },
    /// A required key or table is absent (after `extends` merging).
    #[error("missing required key `{path}`")]
    MissingKey { path: String },
    /// A value has the wrong type or breaks the value grammar.
    #[error("invalid value at `{path}`: {reason}")]
    InvalidValue { path: String, reason: String },
    /// An `@name` reference names no `[palette]` entry.
    #[error("`{path}` references `@{name}`, which is not in [palette]")]
    UnresolvedReference { path: String, name: String },
    /// A theme file's `id` differs from its file stem.
    #[error("theme id `{id}` does not match the file name `{stem}.toml`")]
    IdMismatch { id: String, stem: String },
    /// The theme named by `extends` was not supplied or not found.
    #[error("theme `{id}` extends `{extends}`, which was not found")]
    ExtendsNotFound { id: String, extends: String },
    /// A theme names itself in `extends`.
    #[error("theme `{id}` extends itself")]
    ExtendsSelf { id: String },
    /// `extends` is one level only: the parent may not extend anything.
    #[error(
        "theme `{id}` extends `{parent}`, which extends `{grandparent}`; \
         extends is one level only"
    )]
    ExtendsChain {
        id: String,
        parent: String,
        grandparent: String,
    },
    /// A ground's `extends` names no ground of the same file.
    #[error("ground `{ground}` extends `{extends}`, which is not a ground of this theme")]
    GroundExtendsNotFound { ground: String, extends: String },
    /// A ground names itself in `extends`.
    #[error("ground `{ground}` extends itself")]
    GroundExtendsSelf { ground: String },
    /// Ground `extends` is one level only.
    #[error(
        "ground `{ground}` extends `{parent}`, which extends `{grandparent}`; \
         extends is one level only"
    )]
    GroundExtendsChain {
        ground: String,
        parent: String,
        grandparent: String,
    },
    /// A mode maps a context to a ground that does not exist.
    #[error("`{path}` names ground `{ground}`, which does not exist")]
    UnknownGround { path: String, ground: String },
    /// A mode names a terminal palette that does not exist.
    #[error("`{path}` names terminal `{terminal}`, which does not exist")]
    UnknownTerminal { path: String, terminal: String },
    /// No theme with this id is in the catalog.
    #[error("no theme with id `{id}` was found")]
    ThemeNotFound { id: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saola_round_trips_through_toml() {
        let theme = Theme::saola();
        let toml_str = theme.to_toml_string().unwrap();
        let parsed = Theme::from_toml_str(&toml_str).unwrap();
        assert_eq!(theme, parsed);
    }

    #[test]
    fn empty_toml_string_parses_to_saola_theme() {
        // Proves partial-file support: with every field's `#[serde(default)]`
        // wired to the real theme, an empty document is a valid (fully
        // populated) theme, not an error and not a zeroed-out struct.
        let parsed = Theme::from_toml_str("").unwrap();
        assert_eq!(parsed, Theme::saola());
    }

    #[test]
    fn default_equals_saola() {
        assert_eq!(Theme::default(), Theme::saola());
    }

    #[test]
    fn with_palette_rederives_roles_from_the_custom_colors() {
        let custom_ink = Color::rgb(0x1A, 0x14, 0x22);
        let custom_paper = Color::rgb(0xF2, 0xEE, 0xFF);
        let palette = Palette {
            ink: custom_ink,
            paper: custom_paper,
            ..Palette::default()
        };
        let theme = Theme::with_palette(palette);

        // Every on-paper role must carry the custom ink's RGB (the alpha
        // ladder is what varies per role, never the base color)...
        for role in [
            theme.on_paper.primary,
            theme.on_paper.secondary,
            theme.on_paper.tertiary,
            theme.on_paper.quaternary,
            theme.on_paper.disabled,
            theme.on_paper.divider,
            theme.on_paper.fill_subtle,
            theme.on_paper.fill,
            theme.on_paper.fill_strong,
            theme.on_paper.track,
        ] {
            assert_eq!((role.r, role.g, role.b), (0x1A, 0x14, 0x22));
        }
        // ...and likewise on-ink roles carry the custom paper, and scrims
        // the custom ink.
        assert_eq!(
            (
                theme.on_ink.primary.r,
                theme.on_ink.primary.g,
                theme.on_ink.primary.b
            ),
            (0xF2, 0xEE, 0xFF)
        );
        assert_eq!(
            (
                theme.scrim.lock_awake.r,
                theme.scrim.lock_awake.g,
                theme.scrim.lock_awake.b
            ),
            (0x1A, 0x14, 0x22)
        );
        // Alpha bytes are unchanged from the built-in ladder.
        assert_eq!(
            theme.on_paper.secondary.a,
            Theme::saola().on_paper.secondary.a
        );
        assert_eq!(theme.scrim.lock_awake.a, Theme::saola().scrim.lock_awake.a);
    }

    #[test]
    fn with_palette_of_the_default_palette_is_saola() {
        assert_eq!(Theme::with_palette(Palette::default()), Theme::saola());
    }

    #[test]
    fn scrim_gradient_round_trips_through_toml() {
        let theme = Theme::saola();
        let parsed = Theme::from_toml_str(&theme.to_toml_string().unwrap()).unwrap();
        assert_eq!(parsed.scrim.lock_rest, theme.scrim.lock_rest);
        assert_eq!(parsed.scrim.canvas, theme.scrim.canvas);
    }

    #[test]
    fn scrim_gradient_matches_the_style_guide_values() {
        // linear-gradient(180deg, rgba(12,10,0,.18), rgba(12,10,0,.02) 34%,
        // rgba(12,10,0,.34)) — and canvas is ink at 0.55.
        let g = Theme::saola().scrim.lock_rest;
        assert_eq!(g.angle_deg, 180.0);
        let expected = [(46u8, 0.0f32), (5, 0.34), (87, 1.0)];
        for (stop, (alpha, position)) in g.stops.iter().zip(expected) {
            assert_eq!(
                (stop.color.r, stop.color.g, stop.color.b),
                (0x0C, 0x0A, 0x00)
            );
            assert_eq!(stop.color.a, alpha);
            assert_eq!(stop.position, position);
        }
        assert_eq!(
            Theme::saola().scrim.canvas,
            Color::rgba(0x0C, 0x0A, 0x00, 140)
        );
    }

    #[test]
    fn partial_scrim_table_without_gradient_fields_still_parses() {
        // A theme file written before `lock_rest`/`canvas` existed — one
        // that overrides only a flat scrim — must still parse, with the
        // new fields at their built-in defaults.
        let parsed = Theme::from_toml_str(
            r##"
            [scrim]
            lock_awake = "#0C0A009E"
            "##,
        )
        .unwrap();
        assert_eq!(parsed.scrim.lock_rest, Theme::saola().scrim.lock_rest);
        assert_eq!(parsed.scrim.canvas, Theme::saola().scrim.canvas);
    }

    #[test]
    fn from_path_reads_and_parses() {
        let dir = std::env::temp_dir();
        let path = dir.join(format!("saola-theme-test-{}.toml", std::process::id()));
        std::fs::write(&path, Theme::saola().to_toml_string().unwrap()).unwrap();

        let parsed = Theme::from_path(&path).unwrap();
        assert_eq!(parsed, Theme::saola());

        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn from_path_missing_file_is_an_io_error() {
        let result = Theme::from_path("/nonexistent/path/does-not-exist.toml");
        assert!(matches!(result, Err(ThemeError::Io(_))));
    }

    #[test]
    fn from_toml_str_rejects_garbage() {
        let result = Theme::from_toml_str("not = [valid = toml");
        assert!(matches!(result, Err(ThemeError::Parse(_))));
    }

    // ---- Contrast invariants -------------------------------------------
    //
    // WCAG-style contrast ratio: (lighter luminance + 0.05) / (darker
    // luminance + 0.05). Translucent on-surface roles are composited
    // (`Color::over`) onto their surface first, since contrast is only
    // meaningful for solid colors.

    fn contrast_ratio(a: Color, b: Color) -> f64 {
        let (la, lb) = (a.relative_luminance(), b.relative_luminance());
        let (lighter, darker) = if la > lb { (la, lb) } else { (lb, la) };
        (lighter + 0.05) / (darker + 0.05)
    }

    #[test]
    fn ink_and_paper_contrast_both_ways() {
        let theme = Theme::saola();
        let ratio_a = contrast_ratio(theme.palette.ink, theme.palette.paper);
        let ratio_b = contrast_ratio(theme.palette.paper, theme.palette.ink);
        assert_eq!(ratio_a, ratio_b); // the formula is symmetric by construction
        assert!(ratio_a >= 4.5, "ink/paper contrast was {ratio_a}");
    }

    #[test]
    fn on_ink_primary_over_ink_meets_body_text_contrast() {
        let theme = Theme::saola();
        let composited = theme.on_ink.primary.over(theme.palette.ink);
        let ratio = contrast_ratio(composited, theme.palette.ink);
        assert!(ratio >= 4.5, "on_ink.primary/ink contrast was {ratio}");
    }

    #[test]
    fn on_paper_primary_over_paper_meets_body_text_contrast() {
        let theme = Theme::saola();
        let composited = theme.on_paper.primary.over(theme.palette.paper);
        let ratio = contrast_ratio(composited, theme.palette.paper);
        assert!(ratio >= 4.5, "on_paper.primary/paper contrast was {ratio}");
    }

    #[test]
    fn on_ink_secondary_over_ink_meets_body_text_contrast() {
        let theme = Theme::saola();
        let composited = theme.on_ink.secondary.over(theme.palette.ink);
        let ratio = contrast_ratio(composited, theme.palette.ink);
        assert!(ratio >= 4.5, "on_ink.secondary/ink contrast was {ratio}");
    }

    #[test]
    fn paper_on_accent_meets_large_text_contrast() {
        let theme = Theme::saola();
        let ratio = contrast_ratio(theme.palette.paper, theme.palette.accent);
        assert!(ratio >= 3.0, "paper/accent contrast was {ratio}");
    }

    #[test]
    fn accent_light_on_ink_meets_large_text_contrast() {
        let theme = Theme::saola();
        let ratio = contrast_ratio(theme.palette.accent_light, theme.palette.ink);
        assert!(ratio >= 3.0, "accent_light/ink contrast was {ratio}");
    }

    #[test]
    fn accent_dark_on_paper_meets_large_text_contrast() {
        let theme = Theme::saola();
        let ratio = contrast_ratio(theme.palette.accent_dark, theme.palette.paper);
        assert!(ratio >= 3.0, "accent_dark/paper contrast was {ratio}");
    }

    // ---- Touch geometry -------------------------------------------------
    //
    // The touch sizes only make sense relative to each other and to the 44 px
    // touch minimum (`hit_target_touch`), so the invariants are checked as
    // relations, not as the literal values.

    #[test]
    fn touch_list_row_meets_the_touch_minimum() {
        let s = Theme::saola().sizes;
        assert!(
            s.list_row_touch >= s.hit_target_touch,
            "list_row_touch {} is under hit_target_touch {}",
            s.list_row_touch,
            s.hit_target_touch
        );
    }

    #[test]
    fn launcher_tile_meets_the_touch_minimum() {
        let s = Theme::saola().sizes;
        assert!(
            s.launcher_tile >= s.hit_target_touch,
            "launcher_tile {} is under hit_target_touch {}",
            s.launcher_tile,
            s.hit_target_touch
        );
    }

    #[test]
    fn launcher_tile_icon_and_label_fit_inside_the_tile() {
        let s = Theme::saola().sizes;
        assert!(
            s.launcher_tile_icon + s.launcher_tile_label <= s.launcher_tile,
            "icon {} + label {} overflow the {} tile",
            s.launcher_tile_icon,
            s.launcher_tile_label,
            s.launcher_tile
        );
    }

    #[test]
    fn tap_tolerance_is_below_swipe_threshold() {
        // An overlap would make one gesture both a tap and a swipe.
        let s = Theme::saola().sizes;
        assert!(
            s.tap_tolerance < s.swipe_threshold,
            "tap_tolerance {} is not below swipe_threshold {}",
            s.tap_tolerance,
            s.swipe_threshold
        );
    }

    // ---- The session-status semaphore family ---------------------------
    //
    // The documented exception to "three colors, never a fourth" (see
    // `Palette`'s docs). These five are drawn as ~16px dots on ink, so they
    // are *non-text* marks: WCAG's 3:1 non-text contrast bar applies, not
    // 4.5:1. They also have to stay apart from each other — a semaphore
    // nobody can decode is worse than no semaphore — which is what the
    // CIELAB ΔE test below pins down.

    fn status_colors(theme: &Theme) -> [(&'static str, Color); 5] {
        [
            ("status_working", theme.palette.status_working),
            ("status_subagents", theme.palette.status_subagents),
            ("status_attention", theme.palette.status_attention),
            ("status_done", theme.palette.status_done),
            ("status_idle", theme.palette.status_idle),
        ]
    }

    /// CIE L*a*b* coordinates (D65 white point) for a *fully opaque* color.
    /// Contrast ratio answers "can I see it?"; ΔE answers "can I tell these
    /// two apart?", which is the question a five-state semaphore actually
    /// asks. Written out here rather than pulled in as a dependency —
    /// `saola-tokens` deliberately depends on nothing but serde/toml/
    /// thiserror, and dev-dependencies would still show up in that tree.
    fn lab(c: Color) -> (f64, f64, f64) {
        fn to_linear(channel: u8) -> f64 {
            let c = f64::from(channel) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        fn f(t: f64) -> f64 {
            if t > 0.008_856 {
                t.cbrt()
            } else {
                7.787 * t + 16.0 / 116.0
            }
        }
        let (r, g, b) = (to_linear(c.r), to_linear(c.g), to_linear(c.b));
        // sRGB -> XYZ, then normalized by the D65 white point.
        let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047;
        let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883;
        let (fx, fy, fz) = (f(x), f(y), f(z));
        (116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz))
    }

    fn delta_e(a: Color, b: Color) -> f64 {
        let (l1, a1, b1) = lab(a);
        let (l2, a2, b2) = lab(b);
        ((l1 - l2).powi(2) + (a1 - a2).powi(2) + (b1 - b2).powi(2)).sqrt()
    }

    #[test]
    fn every_status_color_reads_as_a_mark_on_ink() {
        let theme = Theme::saola();
        for (name, color) in status_colors(&theme) {
            let ratio = contrast_ratio(color, theme.palette.ink);
            assert!(ratio >= 3.0, "{name}/ink contrast was {ratio}");
        }
    }

    #[test]
    fn status_colors_are_mutually_distinguishable() {
        let theme = Theme::saola();
        let colors = status_colors(&theme);
        for (i, (name_a, a)) in colors.iter().enumerate() {
            for (name_b, b) in &colors[i + 1..] {
                let distance = delta_e(*a, *b);
                assert!(
                    distance >= 25.0,
                    "{name_a} and {name_b} are only ΔE {distance} apart"
                );
            }
        }
    }

    #[test]
    fn status_working_is_distinct_from_the_accent_ramp() {
        // The one status color that could plausibly be mistaken for the
        // accent: both are warm oranges, and `accent_light` is already used
        // as text on the same ink bar the dots sit on.
        let theme = Theme::saola();
        for (name, accent) in [
            ("accent", theme.palette.accent),
            ("accent_light", theme.palette.accent_light),
        ] {
            let distance = delta_e(theme.palette.status_working, accent);
            assert!(
                distance >= 20.0,
                "status_working and {name} are only ΔE {distance} apart"
            );
        }
    }

    #[test]
    fn a_dimmed_breath_still_scales_the_status_alpha() {
        // The panel breathes a dot by scaling its fill alpha between
        // `motion.breathe_min_opacity` and 1.0; at the dim end the dot must
        // still be visible against ink, which is why the floor isn't 0.
        let theme = Theme::saola();
        let floor = theme.motion.breathe_min_opacity;
        assert!((0.2..1.0).contains(&floor), "breathe floor was {floor}");

        let alpha = (255.0 * floor).round() as u8;
        for (name, color) in status_colors(&theme) {
            let dimmed = Color::rgba(color.r, color.g, color.b, alpha).over(theme.palette.ink);
            let ratio = contrast_ratio(dimmed, theme.palette.ink);
            assert!(ratio > 1.4, "{name} at the breath floor was {ratio} on ink");
        }
    }

    #[test]
    fn partial_toml_keeps_the_status_family_and_breathe_defaults() {
        // The serde-default guarantee for the new fields specifically: a
        // theme file written before they existed (here, one that overrides
        // only `palette.accent` and one motion duration) still parses, and
        // still comes out with the real semaphore colors.
        // `r##"…"##` rather than `r#"…"#`: the TOML below contains `"#`
        // (the closing quote of a hex color), which would end an `r#` raw
        // string early. Two hashes, and the delimiter is unambiguous again.
        let parsed = Theme::from_toml_str(
            r##"
            [palette]
            accent = "#C67139"

            [motion]
            hover = 200
            "##,
        )
        .unwrap();

        assert_eq!(parsed.palette, Theme::saola().palette);
        assert_eq!(parsed.motion.hover, 200);
        assert_eq!(parsed.motion.breathe, Theme::saola().motion.breathe);
        assert_eq!(
            parsed.motion.breathe_min_opacity,
            Theme::saola().motion.breathe_min_opacity
        );
    }

    #[test]
    fn status_family_survives_a_toml_round_trip() {
        let theme = Theme::saola();
        let parsed = Theme::from_toml_str(&theme.to_toml_string().unwrap()).unwrap();
        assert_eq!(parsed.palette.status_working, theme.palette.status_working);
        assert_eq!(
            parsed.palette.status_subagents,
            theme.palette.status_subagents
        );
        assert_eq!(
            parsed.palette.status_attention,
            theme.palette.status_attention
        );
        assert_eq!(parsed.palette.status_done, theme.palette.status_done);
        assert_eq!(parsed.palette.status_idle, theme.palette.status_idle);
        assert_eq!(parsed.motion.breathe, theme.motion.breathe);
        assert_eq!(
            parsed.motion.breathe_min_opacity,
            theme.motion.breathe_min_opacity
        );
    }
}
