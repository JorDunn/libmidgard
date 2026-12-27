//! A resolved ground: every color role filled, derived roles computed
//! (spec sections 3.1 and 3.4).

use super::{within_limit, MAX_LENGTH, MAX_SHADOW_BLUR};
use crate::schema;
use crate::{Color, GradientStop, ScrimGradient, ThemeError};

/// Every color role for one background tone, with every derived role
/// filled. Style helpers read this, never a theme's named colors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ground {
    pub surface: Surfaces,
    pub text: TextRoles,
    pub rule: Rules,
    pub fill: Fills,
    pub control: Controls,
    pub interaction: Interaction,
    pub status: Status,
    pub category: Category,
    pub scrim: Scrim,
    pub elevation: Elevation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Surfaces {
    /// The ground itself: window background, panel bar, island pills.
    pub base: Color,
    /// Popovers, menus, cards, dialogs, tooltips.
    pub raised: Color,
    /// Wells, inset panels, sidebars, code blocks.
    pub sunken: Color,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextRoles {
    pub primary: Color,
    pub secondary: Color,
    pub tertiary: Color,
    pub placeholder: Color,
    pub disabled: Color,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rules {
    pub hairline: Color,
    pub strong: Color,
}

/// The neutral state ladder: hover and press move through these steps,
/// never through new hues.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fills {
    pub subtle: Color,
    pub default: Color,
    pub strong: Color,
    pub track: Color,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Controls {
    /// Fill of a control at rest; may be fully transparent.
    pub rest: Color,
    pub rest_text: Color,
    pub rest_hover: Color,
    pub rest_pressed: Color,
    /// Boundary of fields, checkboxes, radios and toggle tracks.
    pub border: Color,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Interaction {
    pub focus: Color,
    pub active: Color,
    pub on_active: Color,
    pub active_hover: Color,
    pub active_pressed: Color,
    pub selection: Color,
    pub on_selection: Color,
    pub text_highlight: Color,
    pub on_text_highlight: Color,
    pub accent_text: Color,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Status {
    pub info: Color,
    pub success: Color,
    pub warning: Color,
    pub danger: Color,
    pub on_info: Color,
    pub on_success: Color,
    pub on_warning: Color,
    pub on_danger: Color,
}

/// Free slots an app gives meaning to. Marks only; label text stays in a
/// `text` role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Category {
    pub c1: Color,
    pub c2: Color,
    pub c3: Color,
}

/// Every scrim as a ready color: `tint` at the scrim's alpha.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scrim {
    pub tint: Color,
    pub boot: Color,
    pub shutdown: Color,
    pub lock_awake: Color,
    pub launcher: Color,
    pub overview: Color,
    pub capture: Color,
    pub modal: Color,
    pub canvas: Color,
    pub translucent_panel: Color,
    /// The rest gradient behind the lock and greeter clock: angle 180,
    /// stops at 0, 0.34 and 1 (fixed), alphas from the theme.
    pub lock_rest: ScrimGradient,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Elevation {
    pub popover: ElevationLevel,
    pub overlay: ElevationLevel,
    pub window: ElevationLevel,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElevationLevel {
    /// `None` when the theme says `shadow = "none"`.
    pub shadow: Option<Shadow>,
    /// Drawn at `stroke.hairline`. Fully transparent when the theme says
    /// `outline = "none"`.
    pub outline: Color,
}

/// A drop shadow with no horizontal offset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shadow {
    pub color: Color,
    pub y: f32,
    pub blur: f32,
}

/// The v1 scrim alpha ladder: the default when a ground sets no override.
pub(super) const SCRIM_DEFAULTS: ScrimAlphas = ScrimAlphas {
    boot: 0.78,
    shutdown: 0.88,
    lock_awake: 0.62,
    launcher: 0.52,
    overview: 0.55,
    capture: 0.62,
    modal: 0.62,
    canvas: 0.55,
    translucent_panel: 0.60,
    lock_rest: [0.55, 0.55, 0.55],
};

/// Fixed stop positions of `scrim.lock_rest`.
pub(super) const LOCK_REST_POSITIONS: [f32; 3] = [0.0, 0.34, 1.0];

pub(super) struct ScrimAlphas {
    pub boot: f32,
    pub shutdown: f32,
    pub lock_awake: f32,
    pub launcher: f32,
    pub overview: f32,
    pub capture: f32,
    pub modal: f32,
    pub canvas: f32,
    pub translucent_panel: f32,
    pub lock_rest: [f32; 3],
}

/// An alpha in `0..=1` as a channel byte, by v1's `round(a × 255)` rule.
///
/// The theme file's decimal is what gets rounded, as for `@name/alpha`
/// (which parses as `f64`). Widening the stored `f32` directly would not
/// do: `0.9_f32` is 0.899999976, which gives 229 where the written 0.9
/// gives 229.5, rounding to 230. An `f32` prints as its shortest
/// round-tripping decimal, so going through the string recovers it.
pub(super) fn alpha_byte(alpha: f32) -> u8 {
    let written: f64 = alpha.to_string().parse().unwrap_or(f64::from(alpha));
    (written * 255.0).round() as u8
}

/// `color` at opacity `alpha` (replacing its own alpha).
fn at(color: Color, alpha: f32) -> Color {
    color.with_alpha(alpha_byte(alpha))
}

/// Takes required roles out of a written ground, naming the missing one by
/// its dotted path.
struct Reader<'a> {
    prefix: &'a str,
}

impl Reader<'_> {
    fn req<T: Copy>(&self, value: Option<T>, key: &str) -> Result<T, ThemeError> {
        value.ok_or_else(|| ThemeError::MissingKey {
            path: format!("{}.{key}", self.prefix),
        })
    }

    fn alpha(&self, value: Option<f32>, default: f32, key: &str) -> Result<f32, ThemeError> {
        let alpha = value.unwrap_or(default);
        if (0.0..=1.0).contains(&alpha) {
            Ok(alpha)
        } else {
            Err(ThemeError::InvalidValue {
                path: format!("{}.{key}", self.prefix),
                reason: format!("expected an alpha between 0 and 1, got {alpha}"),
            })
        }
    }

    fn level(
        &self,
        level: Option<&schema::ElevationLevel>,
        key: &str,
    ) -> Result<ElevationLevel, ThemeError> {
        let path = format!("elevation.{key}");
        let level = level.ok_or_else(|| ThemeError::MissingKey {
            path: format!("{}.{path}", self.prefix),
        })?;
        let shadow = match self.req(level.shadow, &format!("{path}.shadow"))? {
            schema::Shadow::None => None,
            schema::Shadow::Drop { color, y, blur } => {
                let limited = |value, limit, part: &str| {
                    within_limit(value, limit, || {
                        format!("{}.{path}.shadow.{part}", self.prefix)
                    })
                };
                Some(Shadow {
                    color,
                    y: limited(y, MAX_LENGTH, "y")?,
                    blur: limited(blur, MAX_SHADOW_BLUR, "blur")?,
                })
            }
        };
        Ok(ElevationLevel {
            shadow,
            outline: self.req(level.outline, &format!("{path}.outline"))?,
        })
    }
}

/// The control hover and pressed rule: `step` laid over `rest` with
/// `Color::over`. Over an opaque rest the result is opaque (composited);
/// over a fully transparent rest (`none`) it is `step` itself; over a
/// translucent rest it is a deeper translucent layer, so hover and press
/// always read stronger than rest.
pub(super) fn layer(step: Color, rest: Color) -> Color {
    step.over(rest)
}

impl Ground {
    /// Resolve one written ground, `name` being its key under `[grounds]`.
    /// Required roles that are absent are refused with
    /// [`ThemeError::MissingKey`]; derived roles that are absent are
    /// computed by the rules in spec section 3.1.
    pub(super) fn resolve(name: &str, g: &schema::Ground) -> Result<Ground, ThemeError> {
        let r = |group: &str| format!("grounds.{name}.{group}");

        let p = r("fill");
        let rd = Reader { prefix: &p };
        let fill = Fills {
            subtle: rd.req(g.fill.subtle, "subtle")?,
            default: rd.req(g.fill.default, "default")?,
            strong: rd.req(g.fill.strong, "strong")?,
            track: rd.req(g.fill.track, "track")?,
        };

        let p = r("surface");
        let rd = Reader { prefix: &p };
        let base = rd.req(g.surface.base, "base")?;
        let surface = Surfaces {
            base,
            raised: g.surface.raised.unwrap_or(base),
            sunken: g.surface.sunken.unwrap_or_else(|| fill.subtle.over(base)),
        };

        let p = r("text");
        let rd = Reader { prefix: &p };
        let tertiary = rd.req(g.text.tertiary, "tertiary")?;
        let text = TextRoles {
            primary: rd.req(g.text.primary, "primary")?,
            secondary: rd.req(g.text.secondary, "secondary")?,
            tertiary,
            placeholder: g.text.placeholder.unwrap_or(tertiary),
            disabled: rd.req(g.text.disabled, "disabled")?,
        };

        let p = r("rule");
        let rd = Reader { prefix: &p };
        let rule = Rules {
            hairline: rd.req(g.rule.hairline, "hairline")?,
            strong: rd.req(g.rule.strong, "strong")?,
        };

        let p = r("control");
        let rd = Reader { prefix: &p };
        let rest = rd.req(g.control.rest, "rest")?;
        let control = Controls {
            rest,
            rest_text: rd.req(g.control.rest_text, "rest_text")?,
            rest_hover: g
                .control
                .rest_hover
                .unwrap_or_else(|| layer(fill.subtle, rest)),
            rest_pressed: g
                .control
                .rest_pressed
                .unwrap_or_else(|| layer(fill.default, rest)),
            border: rd.req(g.control.border, "border")?,
        };

        let p = r("interaction");
        let rd = Reader { prefix: &p };
        let i = &g.interaction;
        let active = rd.req(i.active, "active")?;
        let on_active = rd.req(i.on_active, "on_active")?;
        let selection = i.selection.unwrap_or(active);
        let interaction = Interaction {
            focus: rd.req(i.focus, "focus")?,
            active,
            on_active,
            active_hover: i
                .active_hover
                .unwrap_or_else(|| at(on_active, 0.07).over(active)),
            active_pressed: i
                .active_pressed
                .unwrap_or_else(|| at(on_active, 0.12).over(active)),
            selection,
            on_selection: i.on_selection.unwrap_or(on_active),
            text_highlight: i.text_highlight.unwrap_or_else(|| at(selection, 0.30)),
            on_text_highlight: i.on_text_highlight.unwrap_or(text.primary),
            accent_text: rd.req(i.accent_text, "accent_text")?,
        };

        let p = r("status");
        let rd = Reader { prefix: &p };
        let s = &g.status;
        let status = Status {
            info: rd.req(s.info, "info")?,
            success: rd.req(s.success, "success")?,
            warning: rd.req(s.warning, "warning")?,
            danger: rd.req(s.danger, "danger")?,
            on_info: s.on_info.unwrap_or(base),
            on_success: s.on_success.unwrap_or(base),
            on_warning: s.on_warning.unwrap_or(base),
            on_danger: s.on_danger.unwrap_or(base),
        };

        let p = r("category");
        let rd = Reader { prefix: &p };
        let category = Category {
            c1: rd.req(g.category.c1, "c1")?,
            c2: rd.req(g.category.c2, "c2")?,
            c3: rd.req(g.category.c3, "c3")?,
        };

        let p = r("scrim");
        let rd = Reader { prefix: &p };
        let sc = &g.scrim;
        let d = &SCRIM_DEFAULTS;
        let tint = rd.req(sc.tint, "tint")?;
        let mut lock_rest = [0.0; 3];
        for (i, slot) in lock_rest.iter_mut().enumerate() {
            let written = sc.lock_rest.map(|stops| stops[i]);
            *slot = rd.alpha(written, d.lock_rest[i], &format!("lock_rest[{i}]"))?;
        }
        let scrim = Scrim {
            tint,
            boot: at(tint, rd.alpha(sc.boot, d.boot, "boot")?),
            shutdown: at(tint, rd.alpha(sc.shutdown, d.shutdown, "shutdown")?),
            lock_awake: at(tint, rd.alpha(sc.lock_awake, d.lock_awake, "lock_awake")?),
            launcher: at(tint, rd.alpha(sc.launcher, d.launcher, "launcher")?),
            overview: at(tint, rd.alpha(sc.overview, d.overview, "overview")?),
            capture: at(tint, rd.alpha(sc.capture, d.capture, "capture")?),
            modal: at(tint, rd.alpha(sc.modal, d.modal, "modal")?),
            canvas: at(tint, rd.alpha(sc.canvas, d.canvas, "canvas")?),
            translucent_panel: at(
                tint,
                rd.alpha(
                    sc.translucent_panel,
                    d.translucent_panel,
                    "translucent_panel",
                )?,
            ),
            lock_rest: ScrimGradient {
                angle_deg: 180.0,
                stops: [0, 1, 2].map(|i| GradientStop {
                    color: at(tint, lock_rest[i]),
                    position: LOCK_REST_POSITIONS[i],
                }),
            },
        };

        let p = format!("grounds.{name}");
        let rd = Reader { prefix: &p };
        let e = &g.elevation;
        let elevation = Elevation {
            popover: rd.level(e.popover.as_ref(), "popover")?,
            overlay: rd.level(e.overlay.as_ref(), "overlay")?,
            window: rd.level(e.window.as_ref(), "window")?,
        };

        Ok(Ground {
            surface,
            text,
            rule,
            fill,
            control,
            interaction,
            status,
            category,
            scrim,
            elevation,
        })
    }
}
