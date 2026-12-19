//! Warnings: problems that never refuse a theme (spec section 2.6).

use std::fmt;

/// A problem reported while loading a theme that does not stop it loading.
///
/// Later tasks add variants (the contrast rules A1 to A14), so match it
/// with a wildcard arm.
#[derive(Debug, Clone, PartialEq, Eq)]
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
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Warning::UnknownKey { theme, path } => {
                write!(f, "theme `{theme}`: unknown key `{path}` ignored")
            }
        }
    }
}
