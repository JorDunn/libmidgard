//! Live theme switching (feature `live`, spec section 5.4).
//!
//! An app holds an `Arc<Theme>`, starts from [`initial`], and replaces it
//! whenever [`subscription`] reports [`AppearanceEvent::Changed`]. Every
//! style helper reads `&Theme` during `view()`, so the first `view()` after
//! the swap is fully restyled; `theme()` should return
//! `to_iced_theme(&self.theme, chrome)` so iced's own palette follows.
//!
//! ```ignore
//! fn subscription(&self) -> Subscription<Message> {
//!     saola_theme::live::subscription().map(Message::Appearance)
//! }
//! ```
//!
//! The `live` feature turns on iced's `tokio` feature, so iced's default
//! executor is the Tokio one. An app that sets its own executor has to use a
//! Tokio one. This is needed because `saola-appearance` puts zbus on Tokio for
//! the whole build, and the `linux-theme-detection` feature of iced and of
//! `iced_layershell` (on by default in both) uses zbus at start: without a
//! Tokio runtime the app panics with "there is no reactor running". The
//! watcher itself owns its thread and runtime.
//!
//! After start-up it may send one `Changed` that repeats the theme
//! the app already has (the portal read differs from the no-preference
//! baseline), so treat a swap as idempotent.

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use iced::futures::Stream;
use iced::Subscription;
pub use saola_appearance::{AppearanceEvent, WatchOptions};

use crate::Theme;

/// The theme to start with: `saola_appearance::current` with default
/// options (the settings portal gets at most 250 ms). A refused selection
/// has already fallen back to Index; the error is not reported here, and the
/// first `Rejected` event is not repeated for it.
pub fn initial() -> Arc<Theme> {
    initial_with(&WatchOptions::default())
}

/// [`initial`] with explicit options (a `--config-dir`, or `portal: false`
/// for a session without a user bus, as the greeter runs).
pub fn initial_with(options: &WatchOptions) -> Arc<Theme> {
    Arc::new(saola_appearance::current(options).theme)
}

/// Follow the theme selection with default options.
pub fn subscription() -> Subscription<AppearanceEvent> {
    subscription_with(WatchOptions::default())
}

/// [`subscription`] with explicit options. Two subscriptions with equal
/// options are the same subscription to iced.
pub fn subscription_with(options: WatchOptions) -> Subscription<AppearanceEvent> {
    Subscription::run_with(Key(options), |key| stream(key.0.clone()))
}

/// The raw event stream behind [`subscription_with`]; public so tests and
/// non-iced code can drive it directly.
pub fn stream(
    options: WatchOptions,
) -> impl Stream<Item = AppearanceEvent> + Send + Unpin + 'static {
    saola_appearance::watch(options)
}

/// Identity of a subscription: `WatchOptions` does not implement `Hash`.
struct Key(WatchOptions);

impl Hash for Key {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.config_dir.hash(state);
        self.0.portal.hash(state);
    }
}
