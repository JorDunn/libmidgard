//! `midgard-theme`: pure-data design tokens for the Midgard desktop environment.
//!
//! This crate has no GUI dependencies (no `iced`): it is serde-able
//! structs and plain data describing colors, typography, geometry and
//! motion, so that non-iced consumers (GRUB/Plymouth/terminal theme
//! exporters) can depend on it too. The exporters themselves live in
//! [`export`], behind the `midgard-theme export <format>` command.
//!
//! # Themes
//!
//! A theme is a TOML file (`schema = 2`) with named grounds, two modes and
//! type, geometry and motion tables. [`ThemeFile`] is the parsed file;
//! [`Theme`] is that file resolved for one [`Mode`], with every derived
//! role filled. The built-in themes are Index and Classic.
//!
//! ```
//! use midgard_theme::{Mode, Theme};
//!
//! let theme = Theme::index(Mode::Dark);
//! assert_eq!(theme.id, "index");
//! assert_eq!(theme.mode, Mode::Dark);
//! // A theme's ground holds every color role for one background tone.
//! let _text = theme.shell.text.primary;
//! ```
//!
//! [`load`] is the one-call loader: it never fails, and on any error it
//! returns Index in the effective mode plus the error.

mod catalog;
mod chrome;
mod color;
pub mod export;
mod loader;
mod open;
pub mod paths;
mod resolved;
pub mod rules;
pub mod schema;
mod selection;
mod tokens;
mod warning;

pub use catalog::Catalog;
pub use chrome::{Chrome, GradientStop, ScrimGradient};
pub use color::{Color, ColorParseError};
pub use loader::{load, load_with, Loaded};
#[doc(hidden)]
pub use open::open_without_waiting;
// The resolved theme types live in `resolved` only to keep the source tree
// tidy; the spec (section 5.4) gives their paths at the crate root.
pub use resolved::*;
pub use schema::{Mode, ThemeFile, ThemeSource};
pub use selection::{Preference, Selection, SystemAppearance};
pub use tokens::{AnsiColors, Paddings, Terminal};
pub use warning::{Unit, Warning};

/// Errors from reading, parsing, validating, or resolving a theme file.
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
        "this is a Saola v1 theme file (no `schema = 2` key); Midgard v2 cannot read it \
         and does not convert it: see section 8 of docs/midgard-v2/SPEC.md"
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
    fn the_v2_types_are_reachable_at_the_crate_root() {
        // Spec section 5.4 names these at `midgard_theme::`, not under a
        // module. A path that moves breaks this test at compile time.
        let t: Theme = Theme::index(Mode::Light);
        let _: &Ground = t.ground(Chrome::Shell);
        let _: Sizes = SIZES;
        let _: Paddings = PADDINGS;
        let _: &Typography = &t.typography;
        let _: &Geometry = &t.geometry;
        let _: &Motion = &t.motion;
        let _: &Motifs = &t.motifs;
        let _: &Terminal = &t.terminal;
        let _: &Scrim = &t.shell.scrim;
        let _ = (INDEX_TOML, CLASSIC_TOML, BEHAVIOUR);
        let _ = ResolveOptions {
            mode: Mode::Dark,
            reduce_motion: false,
        };
        assert_eq!(Theme::default(), Theme::index(Mode::Light));
    }
}
