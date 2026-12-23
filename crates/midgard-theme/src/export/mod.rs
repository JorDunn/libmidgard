//! Exporters: a resolved theme written out in another program's format.
//!
//! Each format is a module of its own; [`alacritty`] is the only one so far.
//! The `midgard-theme export <format>` command runs them.

pub mod alacritty;
