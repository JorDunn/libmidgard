//! The accessibility rules A1 to A14 as code (spec section 4.4).
//!
//! Every rule is advisory: [`check`] returns [`Warning`]s and never an
//! error, and nothing here is called while a theme loads, so a failing rule
//! cannot refuse a theme (spec section 2.6). Callers decide how to report
//! the warnings.

use crate::resolved::{Ground, Theme};
use crate::warning::Unit;
use crate::{Color, Warning, MIN_BAR_TEXT_SIZE, MIN_RING_WIDTH};

const TEXT_MIN: f64 = 4.5;
const MARK_MIN: f64 = 3.0;
const CLOCK_MIN: f64 = 3.0;
const STATUS_DELTA_E: f64 = 25.0;
const CATEGORY_DELTA_E: f64 = 20.0;
const ACTIVE_DELTA_E: f64 = 20.0;
const TEXT_MIN_PX: f64 = 11.0;
/// Lab chroma below which `interaction.active` counts as neutral, so A11's
/// "not neutral" clause skips it. Not in the spec; see the PR assumptions.
const NEUTRAL_CHROMA: f64 = 8.0;

/// Run rules A1 to A14 over a resolved theme: both contexts (shell and
/// window), or one pass when they share a ground.
///
/// Returns one [`Warning::Rule`] per failed measurement, in rule order.
pub fn check(theme: &Theme) -> Vec<Warning> {
    let mut run = Run {
        theme,
        context: "",
        out: Vec::new(),
    };
    if theme.shell == theme.window {
        run.context = "shell and window";
        run.ground(&theme.shell);
    } else {
        run.context = "shell";
        run.ground(&theme.shell);
        run.context = "window";
        run.ground(&theme.window);
    }
    run.context = "shell";
    run.scrims(&theme.shell);
    run.context = "theme";
    run.geometry_and_type();
    run.terminal();
    run.out
}

struct Run<'a> {
    theme: &'a Theme,
    context: &'static str,
    out: Vec<Warning>,
}

impl Run<'_> {
    fn fail(
        &mut self,
        rule: &'static str,
        subject: String,
        measured: f64,
        minimum: f64,
        unit: Unit,
    ) {
        self.out.push(Warning::Rule {
            theme: self.theme.id.clone(),
            mode: self.theme.mode,
            rule,
            context: self.context,
            subject,
            measured,
            minimum,
            unit,
        });
    }

    /// Warn when `fg` on `bg` is under `minimum`.
    fn contrast(
        &mut self,
        rule: &'static str,
        fg: (&str, Color),
        bg: (&str, Color),
        base: Color,
        minimum: f64,
    ) {
        let ratio = contrast_ratio(fg.1, bg.1, base);
        if ratio < minimum {
            self.fail(
                rule,
                format!("{} on {}", fg.0, bg.0),
                ratio,
                minimum,
                Unit::Contrast,
            );
        }
    }

    fn ground(&mut self, g: &Ground) {
        let base = g.surface.base;
        let surfaces = [
            ("surface.base", g.surface.base),
            ("surface.raised", g.surface.raised),
            ("surface.sunken", g.surface.sunken),
        ];

        // A1
        let texts = [
            ("text.primary", g.text.primary),
            ("text.secondary", g.text.secondary),
            ("text.tertiary", g.text.tertiary),
            ("text.placeholder", g.text.placeholder),
        ];
        for text in texts {
            for surface in surfaces {
                self.contrast("A1", text, surface, base, TEXT_MIN);
            }
        }

        // A2: the rest fill may be see-through, so it is composited on base.
        self.contrast(
            "A2",
            ("control.rest_text", g.control.rest_text),
            ("control.rest", g.control.rest),
            base,
            TEXT_MIN,
        );

        // A3
        let i = &g.interaction;
        let s = &g.status;
        let pairs = [
            (
                "interaction.on_active",
                i.on_active,
                "interaction.active",
                i.active,
            ),
            (
                "interaction.on_selection",
                i.on_selection,
                "interaction.selection",
                i.selection,
            ),
            ("status.on_info", s.on_info, "status.info", s.info),
            (
                "status.on_success",
                s.on_success,
                "status.success",
                s.success,
            ),
            (
                "status.on_warning",
                s.on_warning,
                "status.warning",
                s.warning,
            ),
            ("status.on_danger", s.on_danger, "status.danger", s.danger),
        ];
        for (fg_name, fg, bg_name, bg) in pairs {
            self.contrast("A3", (fg_name, fg), (bg_name, bg), base, TEXT_MIN);
        }

        // A4
        let raised = ("surface.raised", g.surface.raised);
        let accents = [
            ("interaction.accent_text", i.accent_text),
            ("status.info", s.info),
            ("status.success", s.success),
            ("status.warning", s.warning),
            ("status.danger", s.danger),
        ];
        for accent in accents {
            self.contrast("A4", accent, ("surface.base", base), base, TEXT_MIN);
            self.contrast("A4", accent, raised, base, TEXT_MIN);
        }

        // A5
        self.contrast(
            "A5",
            ("interaction.focus", i.focus),
            ("surface.base", base),
            base,
            MARK_MIN,
        );
        if self.theme.geometry.stroke.ring_offset <= 0.0 {
            self.contrast(
                "A5",
                ("interaction.focus", i.focus),
                ("interaction.selection", i.selection),
                base,
                MARK_MIN,
            );
        }

        // A6, A7
        self.contrast(
            "A6",
            ("control.border", g.control.border),
            ("surface.base", base),
            base,
            MARK_MIN,
        );
        self.contrast(
            "A7",
            ("interaction.active", i.active),
            ("surface.base", base),
            base,
            MARK_MIN,
        );

        // A8
        let categories = [
            ("category.c1", g.category.c1),
            ("category.c2", g.category.c2),
            ("category.c3", g.category.c3),
        ];
        for category in categories {
            self.contrast("A8", category, ("surface.base", base), base, MARK_MIN);
        }

        // A11: status hues apart, and apart from a non-neutral active.
        let statuses = [
            ("status.info", s.info),
            ("status.success", s.success),
            ("status.warning", s.warning),
            ("status.danger", s.danger),
        ];
        self.pairwise("A11", &statuses, base, STATUS_DELTA_E);
        let active = i.active.over(base);
        if lab_chroma(active) >= NEUTRAL_CHROMA {
            for (name, color) in statuses {
                let de = delta_e(color.over(base), active);
                if de < ACTIVE_DELTA_E {
                    self.fail(
                        "A11",
                        format!("{name} and interaction.active"),
                        de,
                        ACTIVE_DELTA_E,
                        Unit::DeltaE,
                    );
                }
            }
        }

        // A13
        self.pairwise("A13", &categories, base, CATEGORY_DELTA_E);
    }

    fn pairwise(
        &mut self,
        rule: &'static str,
        colors: &[(&str, Color)],
        base: Color,
        minimum: f64,
    ) {
        for (n, (a_name, a)) in colors.iter().enumerate() {
            for (b_name, b) in &colors[n + 1..] {
                let de = delta_e(a.over(base), b.over(base));
                if de < minimum {
                    self.fail(
                        rule,
                        format!("{a_name} and {b_name}"),
                        de,
                        minimum,
                        Unit::DeltaE,
                    );
                }
            }
        }
    }

    /// A12: the shell ground draws the lock screen. `text.primary` goes over
    /// each scrim laid on the worst-case wallpaper: white for a dark tint,
    /// black for a light one.
    fn scrims(&mut self, g: &Ground) {
        let scrim = &g.scrim;
        let text = ("text.primary", g.text.primary);
        let solid = [
            ("scrim.boot", scrim.boot),
            ("scrim.shutdown", scrim.shutdown),
            ("scrim.lock_awake", scrim.lock_awake),
        ];
        for (name, color) in solid {
            self.scrim(text, name.to_string(), color, TEXT_MIN);
        }
        // The clock is large text, so its minimum is 3:1.
        for (n, stop) in scrim.lock_rest.stops.iter().enumerate() {
            let name = format!("scrim.lock_rest[{n}]");
            self.scrim(text, name, stop.color, CLOCK_MIN);
        }
    }

    fn scrim(&mut self, text: (&str, Color), name: String, scrim: Color, minimum: f64) {
        // Worst case over both extreme wallpapers, which for a dark tint is
        // white and for a light one is black (the spec's pair), and stays
        // right for a mid-tone tint.
        let worst = [Color::WHITE, Color::BLACK]
            .into_iter()
            .map(|wallpaper| {
                let bg = scrim.over(wallpaper);
                contrast_ratio(text.1, bg, bg)
            })
            .fold(f64::INFINITY, f64::min);
        if worst < minimum {
            self.fail(
                "A12",
                format!("{} over {name} on the worst-case wallpaper", text.0),
                worst,
                minimum,
                Unit::Contrast,
            );
        }
    }

    fn geometry_and_type(&mut self) {
        let stroke = &self.theme.geometry.stroke;
        let strokes = [
            ("stroke.ring", stroke.ring),
            ("stroke.window_border", stroke.window_border),
        ];
        for (name, px) in strokes {
            if px < MIN_RING_WIDTH {
                let minimum = f64::from(MIN_RING_WIDTH);
                self.fail("A9", name.to_string(), f64::from(px), minimum, Unit::Px);
            }
        }

        let roles = &self.theme.typography.roles;
        let bar = f64::from(roles.bar.size);
        let bar_minimum = f64::from(MIN_BAR_TEXT_SIZE);
        if bar < bar_minimum {
            self.fail(
                "A10",
                "type.bar.size".to_string(),
                bar,
                bar_minimum,
                Unit::Px,
            );
        }
        for role in crate::resolved::TypeRole::ALL {
            // The bar already warned against its own 13 px minimum.
            if role.key() == "bar" && bar < bar_minimum {
                continue;
            }
            let size = f64::from(self.theme.typography.role(role).size);
            if size < TEXT_MIN_PX {
                self.fail(
                    "A10",
                    format!("type.{}.size", role.key()),
                    size,
                    TEXT_MIN_PX,
                    Unit::Px,
                );
            }
        }
    }

    fn terminal(&mut self) {
        let t = self.theme.terminal;
        let bg = ("terminal.background", t.background);
        self.contrast(
            "A14",
            ("terminal.foreground", t.foreground),
            bg,
            t.background,
            TEXT_MIN,
        );
        for (row, minimum, set) in [
            ("normal", TEXT_MIN, &t.normal),
            ("bright", MARK_MIN, &t.bright),
        ] {
            let slots = [
                ("red", set.red),
                ("green", set.green),
                ("yellow", set.yellow),
                ("blue", set.blue),
                ("magenta", set.magenta),
                ("cyan", set.cyan),
            ];
            for (slot, color) in slots {
                let name = format!("terminal.{row}.{slot}");
                self.contrast("A14", (&name, color), bg, t.background, minimum);
            }
        }
    }
}

/// WCAG contrast of `fg` on `bg`. A see-through `bg` is laid over `base`
/// first, then a see-through `fg` over that.
fn contrast_ratio(fg: Color, bg: Color, base: Color) -> f64 {
    let bg = bg.over(base);
    let fg = fg.over(bg);
    let (a, b) = (fg.relative_luminance(), bg.relative_luminance());
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn lab(c: Color) -> (f64, f64, f64) {
    fn linear(channel: u8) -> f64 {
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
    let (r, g, b) = (linear(c.r), linear(c.g), linear(c.b));
    let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883;
    let (fx, fy, fz) = (f(x), f(y), f(z));
    (116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz))
}

/// CIE76 colour difference, the measure the spec's ΔE figures use.
fn delta_e(a: Color, b: Color) -> f64 {
    let (l1, a1, b1) = lab(a);
    let (l2, a2, b2) = lab(b);
    ((l1 - l2).powi(2) + (a1 - a2).powi(2) + (b1 - b2).powi(2)).sqrt()
}

fn lab_chroma(c: Color) -> f64 {
    let (_, a, b) = lab(c);
    a.hypot(b)
}

#[cfg(test)]
mod tests;

/// Every combination the built-ins ship: Index and Classic, light and dark.
#[cfg(test)]
fn built_ins() -> Vec<Theme> {
    use crate::Mode;
    [Mode::Light, Mode::Dark]
        .into_iter()
        .flat_map(|m| [Theme::index(m), Theme::classic(m)])
        .collect()
}
