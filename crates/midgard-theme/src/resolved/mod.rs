//! A v2 theme resolved for one mode (spec sections 3 and 5.4): every
//! derived role filled, every required value checked, reduced motion
//! applied, plus the Midgard-fixed [`SIZES`] and [`BEHAVIOUR`].
//!
//! The items are re-exported at the crate root (`midgard_theme::Theme`, spec
//! section 5.4); this module itself is private.

mod behaviour;
mod ground;
mod sizes;

pub use behaviour::{
    Behaviour, Breathe, Indeterminate, Marquee, Motion, Timing, Transition, BEHAVIOUR,
};
pub use ground::{
    Category, Controls, Elevation, ElevationLevel, Fills, Ground, Interaction, Rules, Scrim,
    Shadow, Status, Surfaces, TextRoles,
};
pub use sizes::{Sizes, ZoomStep, PADDINGS, SIZES};

use std::sync::OnceLock;

use crate::schema::{self, Case, Easing, Families, FamilyRole};
use crate::{AnsiColors, Chrome, Color, Mode, Terminal, ThemeError, ThemeFile};

/// The source of the built-in Index theme, embedded from `themes/index.toml`.
pub const INDEX_TOML: &str = include_str!("../../themes/index.toml");

/// The source of the built-in Classic theme, embedded from `themes/classic.toml`.
pub const CLASSIC_TOML: &str = include_str!("../../themes/classic.toml");

/// What to resolve a theme file for: the effective mode and whether the
/// effective reduced-motion preference is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolveOptions {
    pub mode: Mode,
    pub reduce_motion: bool,
}

/// Index in light mode, as spec section 5.4 says.
impl Default for Theme {
    fn default() -> Self {
        Theme::index(Mode::Light)
    }
}

/// One theme in one mode, every derived role filled.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub mode: Mode,
    pub reduce_motion: bool,
    /// The ground the shell context uses in this mode.
    pub shell: Ground,
    /// The ground the window context uses in this mode.
    pub window: Ground,
    pub typography: Typography,
    pub geometry: Geometry,
    /// Already zeroed under reduced motion.
    pub motion: Motion,
    pub motifs: Motifs,
    pub terminal: Terminal,
    /// A copy of [`SIZES`], for `t.sizes.x` access.
    pub sizes: Sizes,
}

impl Theme {
    /// Resolve a loaded theme file for one mode.
    ///
    /// Refuses the theme with [`ThemeError::MissingKey`] when a required
    /// value is absent and with [`ThemeError::InvalidValue`] when a number
    /// would crash an app or make it use all its memory:
    ///
    /// - a scrim alpha outside 0 to 1;
    /// - a text size outside [`MIN_TEXT_SIZE`] to [`MAX_TEXT_SIZE`], a line
    ///   height that is not above 0 and at most 1000, or a line (size times
    ///   line height) under 1 px high;
    /// - a radius that is not a finite number of 0 or more;
    /// - a stroke (`icon` apart), a shadow `y` or a `travel` longer than
    ///   [`MAX_LENGTH`] in either direction;
    /// - a shadow `blur` past [`MAX_SHADOW_BLUR`] in either direction;
    /// - a `scale` past [`MAX_SCALE`] in either direction.
    ///
    /// Contrast is not checked here: the advisory rules run separately and
    /// never refuse a theme.
    pub fn resolve(file: &ThemeFile, opts: ResolveOptions) -> Result<Theme, ThemeError> {
        let map = file.modes.get(opts.mode);
        // `ThemeFile` loading already checked that every mode names an
        // existing ground and terminal.
        let ground = |name: &str| -> Result<Ground, ThemeError> {
            let written = file
                .grounds
                .get(name)
                .ok_or_else(|| ThemeError::UnknownGround {
                    path: format!("modes.{}", mode_key(opts.mode)),
                    ground: name.to_string(),
                })?;
            Ground::resolve(name, written)
        };
        let shell = ground(&map.shell)?;
        let window = ground(&map.window)?;
        let terminal =
            file.terminals
                .get(&map.terminal)
                .ok_or_else(|| ThemeError::UnknownTerminal {
                    path: format!("modes.{}.terminal", mode_key(opts.mode)),
                    terminal: map.terminal.clone(),
                })?;

        Ok(Theme {
            id: file.id.clone(),
            name: file.name.clone(),
            mode: opts.mode,
            reduce_motion: opts.reduce_motion,
            shell,
            window,
            typography: resolve_typography(file)?,
            geometry: resolve_geometry(&file.geometry)?,
            motion: resolve_motion(&file.motion, opts.reduce_motion)?,
            motifs: Motifs {
                section_mark: file.motifs.section_mark.clone().unwrap_or_default(),
                label_case: file.motifs.label_case.unwrap_or(Case::None),
            },
            terminal: resolve_terminal(&map.terminal, terminal)?,
            sizes: SIZES,
        })
    }

    /// The built-in Index theme (`themes/index.toml`) in `mode`, with
    /// reduced motion off. For reduced motion, resolve [`INDEX_TOML`]
    /// yourself with [`Theme::resolve`].
    pub fn index(mode: Mode) -> Theme {
        static FILE: OnceLock<ThemeFile> = OnceLock::new();
        let file = FILE.get_or_init(|| {
            ThemeFile::from_toml_str(INDEX_TOML).expect("the embedded Index theme loads (tested)")
        });
        Theme::resolve(
            file,
            ResolveOptions {
                mode,
                reduce_motion: false,
            },
        )
        .expect("the embedded Index theme resolves in both modes (tested)")
    }

    /// The built-in Classic theme (`themes/classic.toml`: v1's look, with
    /// the spec section 4.3 changes) in `mode`, with reduced motion off.
    /// For reduced motion, resolve [`CLASSIC_TOML`] yourself with
    /// [`Theme::resolve`].
    pub fn classic(mode: Mode) -> Theme {
        static FILE: OnceLock<ThemeFile> = OnceLock::new();
        let file = FILE.get_or_init(|| {
            ThemeFile::from_toml_str(CLASSIC_TOML)
                .expect("the embedded Classic theme loads (tested)")
        });
        Theme::resolve(
            file,
            ResolveOptions {
                mode,
                reduce_motion: false,
            },
        )
        .expect("the embedded Classic theme resolves in both modes (tested)")
    }

    /// The ground a widget in context `c` sits on.
    pub fn ground(&self, c: Chrome) -> &Ground {
        match c {
            Chrome::Shell => &self.shell,
            Chrome::Window => &self.window,
        }
    }
}

fn mode_key(mode: Mode) -> &'static str {
    match mode {
        Mode::Light => "light",
        Mode::Dark => "dark",
    }
}

fn required<T>(value: Option<T>, path: impl FnOnce() -> String) -> Result<T, ThemeError> {
    value.ok_or_else(|| ThemeError::MissingKey { path: path() })
}

// ---- Limits -------------------------------------------------------------
//
// The public ones are for an app that edits a theme, to hold its controls to
// them. [`Theme::resolve`] refuses a value outside some; the loader
// ([`crate::load`]) then gives Index, and `midgard-config` does not save it.
// The advisory rules only warn about others.

/// The smallest size, in logical px, that a theme may give a type role: the
/// `size` of every table under `[type]`, the clock included. The limit itself
/// is allowed. A smaller size, zero, a negative one or `nan` is refused:
/// [`Theme::resolve`] returns [`ThemeError::InvalidValue`].
///
/// The `bar` size has a larger advisory minimum, [`MIN_BAR_TEXT_SIZE`], and
/// rule A10 warns about any other role under 11 px. A size must also give,
/// with `type.metrics.line_height`, a line of 1 px or more.
// So a text editor that an app leaves at iced's own line height has lines of
// 1 px or more.
pub const MIN_TEXT_SIZE: f32 = 1.0;

/// The largest line height, as a ratio of the text size. Lines millions of
/// pixels high panic a renderer.
const MAX_LINE_HEIGHT: f32 = 1000.0;

/// The smallest height of a line of text, in logical px. A text editor moves
/// by a page with a division by the line height cut to a whole number, so a
/// line under 1 px makes Page Up and Page Down divide by zero.
const MIN_LINE_PX: f32 = 1.0;

/// The largest length, in logical px and in either direction, of these keys:
///
/// - `geometry.stroke.hairline`, `rule_strong`, `ring`, `ring_offset`,
///   `window_border`, `control_border` and `checkbox_border` (not `icon`);
/// - the `y` of a shadow under `grounds.<name>.elevation`;
/// - the `travel` of every transition under `[motion]`.
///
/// Each must be from `-MAX_LENGTH` to `MAX_LENGTH`, both allowed. Any other
/// number, `nan` and the infinities included, is refused:
/// [`Theme::resolve`] returns [`ThemeError::InvalidValue`], for a `travel`
/// with reduced motion on too.
// A renderer panics on a length that is not finite, and sums of huge lengths
// are not finite.
pub const MAX_LENGTH: f32 = 1000.0;

/// The largest blur, in logical px and in either direction, of a shadow: the
/// `blur` under `grounds.<name>.elevation`. It must be from `-MAX_SHADOW_BLUR`
/// to `MAX_SHADOW_BLUR`, both allowed. Any other number, `nan` and the
/// infinities included, is refused: [`Theme::resolve`] returns
/// [`ThemeError::InvalidValue`]. A negative blur is accepted, but an editor
/// has no reason to offer one.
// The software renderer makes a picture of the shadow as large as the widget
// plus twice the blur, so a large one can use all the memory of an app.
pub const MAX_SHADOW_BLUR: f32 = 200.0;

/// The largest start scale, in either direction: the `scale` of every
/// transition under `[motion]`. It is a factor, not a length. It must be from
/// `-MAX_SCALE` to `MAX_SCALE`, both allowed, zero too. Any other number,
/// `nan` and the infinities included, is refused: [`Theme::resolve`] returns
/// [`ThemeError::InvalidValue`], with reduced motion on too.
// Text drawn at a huge scale panics the text engine.
pub const MAX_SCALE: f32 = 10.0;

/// The smallest advised width, in logical px, of `geometry.stroke.ring` and
/// `geometry.stroke.window_border`. The limit itself is allowed. A smaller
/// width, zero and negative ones included, still loads and is not changed:
/// rule A9 in [`crate::rules`] gives a [`crate::Warning`]. A width
/// outside [`MAX_LENGTH`] is refused.
pub const MIN_RING_WIDTH: f32 = 2.0;

/// The smallest advised size, in logical px, of `type.bar.size`. The limit
/// itself is allowed. A smaller size still loads and is not changed: rule A10
/// in [`crate::rules`] gives a [`crate::Warning`]. Under [`MIN_TEXT_SIZE`]
/// the theme is refused.
pub const MIN_BAR_TEXT_SIZE: f32 = 13.0;

/// The radius that the built-in themes write under `[geometry.radius]` for a
/// pill or a circle. It is not a limit: a radius has no largest value, and
/// must only be finite and 0 or more. A renderer cuts a radius to half of the
/// widget, so any value that large draws a pill; an editor offers "pill" by
/// writing this one.
pub const PILL_RADIUS: f32 = 999.0;

/// A number from `-limit` to `limit`; `nan` and the infinities are outside.
fn within_limit(value: f32, limit: f32, path: impl FnOnce() -> String) -> Result<f32, ThemeError> {
    if value.abs() <= limit {
        Ok(value)
    } else {
        Err(ThemeError::InvalidValue {
            path: path(),
            reason: format!("{value} is not a number from -{limit} to {limit}"),
        })
    }
}

// ---- Typography ---------------------------------------------------------

/// The largest size, in logical px, that a theme may give a type role, the
/// clock included: the `size` of every table under `[type]`. The limit itself
/// is allowed. A larger size, `nan` or infinity is refused:
/// [`Theme::resolve`] returns [`ThemeError::InvalidValue`].
// Drawing very large text can use all the memory of an app.
pub const MAX_TEXT_SIZE: f32 = 200.0;

/// A required text size from [`MIN_TEXT_SIZE`] to [`MAX_TEXT_SIZE`].
fn text_size(value: Option<f32>, path: impl Fn() -> String) -> Result<f32, ThemeError> {
    let size = required(value, &path)?;
    // `nan` is in no range.
    if (MIN_TEXT_SIZE..=MAX_TEXT_SIZE).contains(&size) {
        Ok(size)
    } else {
        Err(ThemeError::InvalidValue {
            path: path(),
            reason: format!("{size} is not a number from {MIN_TEXT_SIZE} to {MAX_TEXT_SIZE} px"),
        })
    }
}

/// The line height shared by every role: above 0, at most
/// [`MAX_LINE_HEIGHT`], and enough for a line of [`MIN_LINE_PX`] in every
/// role.
fn line_height(value: Option<f32>, roles: &TypeRoles) -> Result<f32, ThemeError> {
    let path = || "type.metrics.line_height".to_string();
    let value = required(value, path)?;
    let refuse = |reason| {
        Err(ThemeError::InvalidValue {
            path: path(),
            reason,
        })
    };
    if !(value > 0.0 && value <= MAX_LINE_HEIGHT) {
        return refuse(format!(
            "{value} is not a number above 0 and at most {MAX_LINE_HEIGHT}"
        ));
    }
    // The smallest role has the lowest lines. The product is taken in `f32`,
    // as the renderer takes it.
    let (role, size) = TypeRole::ALL
        .into_iter()
        .map(|role| (role, roles.get(role).size))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .expect("there are type roles");
    let line = size * value;
    if line < MIN_LINE_PX {
        return refuse(format!(
            "{value} makes a line of type.{} (size {size}) {line} px high, under {MIN_LINE_PX} px",
            role.key()
        ));
    }
    Ok(value)
}

/// The fixed type role names (spec section 3.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TypeRole {
    Clock,
    Title,
    Heading,
    DialogTitle,
    Section,
    InputLarge,
    Body,
    BodyStrong,
    Bar,
    Secondary,
    Meta,
    Label,
    Keycap,
    Code,
    Date,
}

impl TypeRole {
    /// Every role, in spec order.
    pub const ALL: [TypeRole; 15] = [
        TypeRole::Clock,
        TypeRole::Title,
        TypeRole::Heading,
        TypeRole::DialogTitle,
        TypeRole::Section,
        TypeRole::InputLarge,
        TypeRole::Body,
        TypeRole::BodyStrong,
        TypeRole::Bar,
        TypeRole::Secondary,
        TypeRole::Meta,
        TypeRole::Label,
        TypeRole::Keycap,
        TypeRole::Code,
        TypeRole::Date,
    ];

    /// The role's key under `[type]`.
    pub fn key(self) -> &'static str {
        match self {
            TypeRole::Clock => "clock",
            TypeRole::Title => "title",
            TypeRole::Heading => "heading",
            TypeRole::DialogTitle => "dialog_title",
            TypeRole::Section => "section",
            TypeRole::InputLarge => "input_large",
            TypeRole::Body => "body",
            TypeRole::BodyStrong => "body_strong",
            TypeRole::Bar => "bar",
            TypeRole::Secondary => "secondary",
            TypeRole::Meta => "meta",
            TypeRole::Label => "label",
            TypeRole::Keycap => "keycap",
            TypeRole::Code => "code",
            TypeRole::Date => "date",
        }
    }

    fn written(self, t: &schema::TypeRoles) -> Option<&schema::TypeRole> {
        match self {
            TypeRole::Clock => t.clock.as_ref(),
            TypeRole::Title => t.title.as_ref(),
            TypeRole::Heading => t.heading.as_ref(),
            TypeRole::DialogTitle => t.dialog_title.as_ref(),
            TypeRole::Section => t.section.as_ref(),
            TypeRole::InputLarge => t.input_large.as_ref(),
            TypeRole::Body => t.body.as_ref(),
            TypeRole::BodyStrong => t.body_strong.as_ref(),
            TypeRole::Bar => t.bar.as_ref(),
            TypeRole::Secondary => t.secondary.as_ref(),
            TypeRole::Meta => t.meta.as_ref(),
            TypeRole::Label => t.label.as_ref(),
            TypeRole::Keycap => t.keycap.as_ref(),
            TypeRole::Code => t.code.as_ref(),
            TypeRole::Date => t.date.as_ref(),
        }
    }
}

/// One resolved type role.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypeStyle {
    pub family: FamilyRole,
    /// Logical pixels.
    pub size: f32,
    /// CSS weight scale (400 regular, 500 medium).
    pub weight: u16,
    /// In em; 0 when the theme leaves it out. Stored, not rendered by
    /// iced 0.14.
    pub tracking: f32,
    /// `none` when the theme leaves it out.
    pub case: Case,
}

/// Every type role, by name.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypeRoles {
    pub clock: TypeStyle,
    pub title: TypeStyle,
    pub heading: TypeStyle,
    pub dialog_title: TypeStyle,
    pub section: TypeStyle,
    pub input_large: TypeStyle,
    pub body: TypeStyle,
    pub body_strong: TypeStyle,
    pub bar: TypeStyle,
    pub secondary: TypeStyle,
    pub meta: TypeStyle,
    pub label: TypeStyle,
    pub keycap: TypeStyle,
    pub code: TypeStyle,
    pub date: TypeStyle,
}

impl TypeRoles {
    /// The style of one role.
    fn get(&self, role: TypeRole) -> &TypeStyle {
        match role {
            TypeRole::Clock => &self.clock,
            TypeRole::Title => &self.title,
            TypeRole::Heading => &self.heading,
            TypeRole::DialogTitle => &self.dialog_title,
            TypeRole::Section => &self.section,
            TypeRole::InputLarge => &self.input_large,
            TypeRole::Body => &self.body,
            TypeRole::BodyStrong => &self.body_strong,
            TypeRole::Bar => &self.bar,
            TypeRole::Secondary => &self.secondary,
            TypeRole::Meta => &self.meta,
            TypeRole::Label => &self.label,
            TypeRole::Keycap => &self.keycap,
            TypeRole::Code => &self.code,
            TypeRole::Date => &self.date,
        }
    }
}

/// The theme's families and type roles.
#[derive(Debug, Clone, PartialEq)]
pub struct Typography {
    pub families: Families,
    pub roles: TypeRoles,
    /// Line height as a ratio of the font size, shared by every role.
    pub line_height: f32,
}

impl Typography {
    /// The style of one role.
    pub fn role(&self, role: TypeRole) -> &TypeStyle {
        self.roles.get(role)
    }

    /// The font family name a role's `family` points at.
    pub fn family_name(&self, family: FamilyRole) -> &str {
        match family {
            FamilyRole::Ui => &self.families.ui,
            FamilyRole::Display => &self.families.display,
            FamilyRole::Mono => &self.families.mono,
        }
    }
}

fn resolve_typography(file: &ThemeFile) -> Result<Typography, ThemeError> {
    let t = &file.typography;
    let style = |role: TypeRole| -> Result<TypeStyle, ThemeError> {
        let key = role.key();
        let w = required(role.written(t), || format!("type.{key}"))?;
        Ok(TypeStyle {
            family: required(w.family, || format!("type.{key}.family"))?,
            size: text_size(w.size, || format!("type.{key}.size"))?,
            weight: required(w.weight, || format!("type.{key}.weight"))?,
            tracking: w.tracking.unwrap_or(0.0),
            case: w.case.unwrap_or(Case::None),
        })
    };
    let roles = TypeRoles {
        clock: style(TypeRole::Clock)?,
        title: style(TypeRole::Title)?,
        heading: style(TypeRole::Heading)?,
        dialog_title: style(TypeRole::DialogTitle)?,
        section: style(TypeRole::Section)?,
        input_large: style(TypeRole::InputLarge)?,
        body: style(TypeRole::Body)?,
        body_strong: style(TypeRole::BodyStrong)?,
        bar: style(TypeRole::Bar)?,
        secondary: style(TypeRole::Secondary)?,
        meta: style(TypeRole::Meta)?,
        label: style(TypeRole::Label)?,
        keycap: style(TypeRole::Keycap)?,
        code: style(TypeRole::Code)?,
        date: style(TypeRole::Date)?,
    };
    let line_height = line_height(t.metrics.as_ref().and_then(|m| m.line_height), &roles)?;
    Ok(Typography {
        families: file.families.clone(),
        roles,
        line_height,
    })
}

// ---- Geometry -----------------------------------------------------------

/// Resolved geometry (spec section 3.3). All values are logical pixels,
/// except [`Stroke::icon`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Geometry {
    pub radius: Radius,
    pub stroke: Stroke,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Radius {
    pub control: f32,
    pub row: f32,
    pub checkbox: f32,
    pub knob: f32,
    pub tile: f32,
    pub inset: f32,
    pub card: f32,
    pub popover: f32,
    pub popover_wide: f32,
    pub window: f32,
    pub selection: f32,
    pub indicator: f32,
    pub avatar: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stroke {
    pub hairline: f32,
    pub rule_strong: f32,
    pub ring: f32,
    /// Negative draws the ring inside the widget.
    pub ring_offset: f32,
    pub window_border: f32,
    pub control_border: f32,
    pub checkbox_border: f32,
    /// Lucide stroke width, in units of the icon's 24 by 24 view box, so it
    /// scales with the icon's size.
    pub icon: f32,
}

fn resolve_geometry(g: &schema::Geometry) -> Result<Geometry, ThemeError> {
    // No largest radius: a renderer cuts one to half of the widget.
    let radius = |v: Option<f32>, key: &str| {
        let path = || format!("geometry.radius.{key}");
        let value = required(v, path)?;
        if value.is_finite() && value >= 0.0 {
            Ok(value)
        } else {
            Err(ThemeError::InvalidValue {
                path: path(),
                reason: format!("{value} is not a finite number of 0 or more"),
            })
        }
    };
    let stroke = |v: Option<f32>, key: &str| {
        let path = || format!("geometry.stroke.{key}");
        within_limit(required(v, path)?, MAX_LENGTH, path)
    };
    let (r, s) = (&g.radius, &g.stroke);
    Ok(Geometry {
        radius: Radius {
            control: radius(r.control, "control")?,
            row: radius(r.row, "row")?,
            checkbox: radius(r.checkbox, "checkbox")?,
            knob: radius(r.knob, "knob")?,
            tile: radius(r.tile, "tile")?,
            inset: radius(r.inset, "inset")?,
            card: radius(r.card, "card")?,
            popover: radius(r.popover, "popover")?,
            popover_wide: radius(r.popover_wide, "popover_wide")?,
            window: radius(r.window, "window")?,
            selection: radius(r.selection, "selection")?,
            indicator: radius(r.indicator, "indicator")?,
            avatar: radius(r.avatar, "avatar")?,
        },
        stroke: Stroke {
            hairline: stroke(s.hairline, "hairline")?,
            rule_strong: stroke(s.rule_strong, "rule_strong")?,
            ring: stroke(s.ring, "ring")?,
            ring_offset: stroke(s.ring_offset, "ring_offset")?,
            window_border: stroke(s.window_border, "window_border")?,
            control_border: stroke(s.control_border, "control_border")?,
            checkbox_border: stroke(s.checkbox_border, "checkbox_border")?,
            // Not a length in px, and the library clamps it where it draws.
            icon: required(s.icon, || "geometry.stroke.icon".into())?,
        },
    })
}

// ---- Motion -------------------------------------------------------------

fn resolve_motion(m: &schema::Motion, reduce: bool) -> Result<Motion, ThemeError> {
    let transition =
        |t: Option<&schema::Transition>, key: &str| -> Result<Transition, ThemeError> {
            let t = required(t, || format!("motion.{key}"))?;
            let duration = required(t.duration, || format!("motion.{key}.duration"))?;
            let easing: Easing = required(t.easing, || format!("motion.{key}.easing"))?;
            // Checked before reduced motion drops them, so that the setting
            // does not decide whether a theme loads.
            let travel = within_limit(t.travel.unwrap_or(0.0), MAX_LENGTH, || {
                format!("motion.{key}.travel")
            })?;
            let scale = within_limit(t.scale.unwrap_or(1.0), MAX_SCALE, || {
                format!("motion.{key}.scale")
            })?;
            Ok(if reduce {
                Transition {
                    duration: 0,
                    easing,
                    travel: 0.0,
                    scale: 1.0,
                }
            } else {
                Transition {
                    duration,
                    easing,
                    travel,
                    scale,
                }
            })
        };
    Ok(Motion {
        hover: transition(m.hover.as_ref(), "hover")?,
        popover: transition(m.popover.as_ref(), "popover")?,
        wake: transition(m.wake.as_ref(), "wake")?,
        toast_in: transition(m.toast_in.as_ref(), "toast_in")?,
        toast_out: transition(m.toast_out.as_ref(), "toast_out")?,
        flash: transition(m.flash.as_ref(), "flash")?,
        breathe: if reduce {
            BEHAVIOUR.breathe_reduced
        } else {
            BEHAVIOUR.breathe
        },
        marquee: if reduce {
            Marquee::Truncate
        } else {
            Marquee::Scroll {
                speed: BEHAVIOUR.marquee_speed,
                dwell: BEHAVIOUR.marquee_dwell,
            }
        },
        indeterminate: if reduce {
            Indeterminate::Static
        } else {
            Indeterminate::Sweep(BEHAVIOUR.boot_rule)
        },
    })
}

// ---- Motifs and terminal ------------------------------------------------

/// The few non-token look features a theme carries (spec section 3.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Motifs {
    /// Prefixed to numbered section headings; empty for none.
    pub section_mark: String,
    /// Whether section labels are upper-cased.
    pub label_case: Case,
}

fn resolve_terminal(name: &str, t: &schema::Terminal) -> Result<Terminal, ThemeError> {
    let path = |key: &str| format!("terminals.{name}.{key}");
    let color = |v: Option<Color>, key: &str| required(v, || path(key));
    let ansi = |set: Option<&schema::Ansi>, key: &str| -> Result<AnsiColors, ThemeError> {
        let a = required(set, || path(key))?;
        let c = |v: Option<Color>, slot: &str| required(v, || path(&format!("{key}.{slot}")));
        Ok(AnsiColors {
            black: c(a.black, "black")?,
            red: c(a.red, "red")?,
            green: c(a.green, "green")?,
            yellow: c(a.yellow, "yellow")?,
            blue: c(a.blue, "blue")?,
            magenta: c(a.magenta, "magenta")?,
            cyan: c(a.cyan, "cyan")?,
            white: c(a.white, "white")?,
        })
    };
    Ok(Terminal {
        background: color(t.background, "background")?,
        foreground: color(t.foreground, "foreground")?,
        cursor: color(t.cursor, "cursor")?,
        cursor_text: color(t.cursor_text, "cursor_text")?,
        selection: color(t.selection, "selection")?,
        normal: ansi(t.normal.as_ref(), "normal")?,
        bright: ansi(t.bright.as_ref(), "bright")?,
    })
}

#[cfg(test)]
mod classic_tests;
#[cfg(test)]
mod tests;
