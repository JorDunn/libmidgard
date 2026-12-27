//! # libmidgard
//!
//! The iced integration layer of the Midgard design system: style helpers
//! that read a resolved [`Theme`] (`midgard_theme::Theme`, one
//! theme in one mode) and produce iced widget styles.
//!
//! Every helper takes `(&Theme, Chrome)`. The theme carries its mode;
//! [`Chrome`] says whether the widget sits in shell chrome or in an app
//! window, and picks the theme's ground for that context
//! ([`Theme::ground`]). Helpers read roles from the ground — a control at
//! rest is `control.rest`, on/selected/live is `interaction.active`, hover
//! and press move through the fill steps, keyboard focus is the
//! `interaction.focus` ring — never raw colors.
//!
//! ```no_run
//! use midgard::{style, Chrome, Theme};
//! use midgard::theme::Mode;
//! use iced::widget::button;
//!
//! let theme = Theme::classic(Mode::Light);
//! let _wifi: iced::widget::Button<'_, ()> =
//!     button("Wi-Fi").style(style::button::rest(&theme, Chrome::Shell));
//! ```
//!
//! Layering: [`midgard_theme`] is pure data (no GUI dependencies); this crate
//! is the only place tokens meet iced. The bridge lives in [`convert`], the
//! per-widget styles in [`style`], the few bundled widget constructors
//! (where a token is a *size argument*, not a style field) in [`widget`],
//! the pure animation math over the theme's motion (progress
//! fractions, the toast envelope, the breathing curve) in [`motion`], the
//! shared Lucide icon set (assets, [`icon::Icon`], the glyph ladders) in
//! [`mod@icon`], the token bridge for `canvas::Program` drawing (where
//! iced styles can't reach at all) in [`canvas`], the shared window
//! chrome for ordinary decorationless toplevels (header, frame, resize
//! grips, the transparent clear color) in [`chrome`], the avatar
//! composite (photo resolution, initials fallback, the disc view) in
//! [`avatar`], the ping-pong text marquee in [`marquee`], the
//! default text-overflow mode (the East-Asian-Width-aware cap with a single
//! `…`) in [`overflow`], the installed font families in [`fonts`], and the
//! indeterminate progress rule (a `canvas`-drawn ping-pong sweep, the
//! marquee's sibling for a boot/splash countdown) in [`indeterminate`].
//!
//! The design rules these follow are in `design/MIDGARD-STYLE-GUIDE.md`.
//! With the `live` feature, `midgard::live` follows the theme selection
//! (`theme.toml`) and the system color scheme, so an app restyles without a
//! restart, and `midgard::live::system` writes the system color scheme
//! after a mode switch.

pub mod avatar;
pub mod canvas;
pub mod chrome;
pub mod convert;
pub mod fonts;
pub mod icon;
pub mod indeterminate;
#[cfg(feature = "live")]
pub mod live;
pub mod marquee;
pub mod motion;
pub mod overflow;
pub mod style;
pub mod widget;

pub use convert::{
    terminal_palette, to_iced_theme, ColorExt, GradientExt, ShadowExt, TerminalPalette,
};
// Like `iced::widget::svg`, `icon` is both this module and its constructor
// function — modules and functions live in different namespaces, so the
// common call `midgard::icon(...)` and the qualified
// `midgard::icon::battery_icon(...)` both resolve.
pub use icon::{icon, Icon};
pub use midgard_theme::Chrome;
pub use midgard_theme::Theme;

/// The theme data crate (`midgard-theme`), re-exported so consumers only depend
/// on `libmidgard`: the tokens, theme files, contrast rules and discovery.
/// [`Theme`] at the root is the same type as `theme::Theme`.
pub use midgard_theme as theme;
