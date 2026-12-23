//! The v2 theme file format (spec section 2): parsing, the value grammar,
//! `extends` (file and ground), palette references and unknown-key
//! warnings.
//!
//! Loading runs in two steps so a catalog can find a parent by id:
//!
//! 1. [`ThemeSource`] parses one file: TOML syntax, the `schema` check
//!    (refusing v1 files and newer schemas), the `id`, and the walk that
//!    turns unknown keys into [`Warning`](crate::Warning)s.
//! 2. [`ThemeFile::from_sources`] merges the parent named by `extends`,
//!    merges ground-level `extends`, resolves every color value against
//!    the merged `[palette]`, checks the required tables and the mode
//!    mapping, and yields the typed [`ThemeFile`].
//!
//! Required roles and derived roles are the resolver's business, not this
//! module's.

mod keys;
mod load;
mod types;
mod value;

pub(crate) use load::is_theme_id;
pub use load::ThemeSource;
pub use types::*;
pub use value::{ColorValue, ValueError};

/// The schema major this library reads (spec section 2.5).
pub const SCHEMA: u32 = 2;

#[cfg(test)]
mod tests;
