//! Warnings: problems that never refuse a theme (spec section 2.6).

use std::fmt;

use crate::Mode;

/// A problem reported while loading a theme that does not stop it loading.
///
/// Later tasks add variants (the contrast rules A1 to A14), so match it
/// with a wildcard arm.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Warning {
    /// A key the schema does not know. It is ignored, so a file written
    /// for a newer 2.x schema still loads.
    UnknownKey {
        /// Id of the theme file the key is in.
        theme: String,
        /// Dotted path, e.g. `grounds.light.surface.glow`.
        path: String,
    },
    /// A theme file on a search path uses a reserved id (`index` or
    /// `classic`). The built-in wins and the file is ignored.
    ReservedId {
        /// The ignored file.
        path: String,
    },
    /// An accessibility rule (A1 to A14, spec section 4.4) failed. The theme
    /// still loads: the rules are advisory.
    Rule {
        /// Id of the theme.
        theme: String,
        /// The mode the theme was resolved for.
        mode: Mode,
        /// Rule number, `"A1"` to `"A14"`.
        rule: &'static str,
        /// Where it applies: `"shell"`, `"window"`, `"shell and window"`
        /// (both use one ground) or `"theme"` (not tied to a ground).
        context: &'static str,
        /// What was measured, e.g. `control.rest_text on control.rest`.
        subject: String,
        /// The measured value, in `unit`.
        measured: f64,
        /// The advisory minimum, in `unit`.
        minimum: f64,
        /// What `measured` and `minimum` count.
        unit: Unit,
    },
}

/// What a [`Warning::Rule`] measurement counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    /// A WCAG contrast ratio, shown as `4.5:1`.
    Contrast,
    /// Logical pixels.
    Px,
    /// A CIE76 colour difference (ΔE).
    DeltaE,
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Warning::UnknownKey { theme, path } => {
                write!(f, "theme `{theme}`: unknown key `{path}` ignored")
            }
            Warning::ReservedId { path } => write!(
                f,
                "`{path}` uses a reserved theme id and is ignored; \
                 use `extends` and a new id instead"
            ),
            Warning::Rule {
                theme,
                mode,
                rule,
                context,
                subject,
                measured,
                minimum,
                unit,
            } => {
                let mode = match mode {
                    Mode::Light => "light",
                    Mode::Dark => "dark",
                };
                write!(
                    f,
                    "theme `{theme}` ({mode}, {context}): {rule}: {subject} is "
                )?;
                match unit {
                    Unit::Contrast => write!(f, "{measured:.2}:1, minimum {minimum}:1"),
                    Unit::Px => write!(f, "{measured} px, minimum {minimum} px"),
                    Unit::DeltaE => write!(f, "ΔE {measured:.1}, minimum ΔE {minimum}"),
                }
            }
        }
    }
}
