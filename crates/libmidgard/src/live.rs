//! Live theme switching (feature `live`, spec sections 5 and 5.4): follow the
//! Midgard theme selection and the system appearance, and hand out resolved
//! themes.
//!
//! # In an iced app
//!
//! An app holds an `Arc<Theme>`, starts from [`initial`], and replaces it
//! whenever [`subscription`] reports [`AppearanceEvent::Changed`]. Every
//! style helper reads `&Theme` during `view()`, so the first `view()` after
//! the swap is fully restyled; `theme()` should return
//! `to_iced_theme(&self.theme, chrome)` so iced's own palette follows.
//!
//! ```ignore
//! fn subscription(&self) -> Subscription<Message> {
//!     midgard::live::subscription().map(Message::Appearance)
//! }
//! ```
//!
//! The `live` feature turns on iced's `tokio` feature, so iced's default
//! executor is the Tokio one. An app that sets its own executor has to use a
//! Tokio one. This is needed because `live` puts zbus on Tokio for the whole
//! build, and the `linux-theme-detection` feature of iced and of
//! `iced_layershell` (on by default in both) uses zbus at start: without a
//! Tokio runtime the app panics with "there is no reactor running". The
//! watcher itself owns its thread and runtime.
//!
//! The first event is a `Changed` with the theme at the moment the
//! subscription starts. It usually repeats the theme the app already has, so
//! treat a swap as idempotent. It is there because the theme or the system
//! mode may change after [`initial`] and before the subscription, and the
//! subscription cannot know which theme the app holds. An app that never
//! calls [`initial`] gets its theme from this event.
//!
//! The first event waits for the settings portal, for at most one second, so
//! that it does not show the wrong mode for a moment. If the selection or the
//! theme does not load at the start, the app keeps its theme, and the first
//! theme that loads is sent instead.
//!
//! # Without the iced `Subscription`
//!
//! - [`current`] reads everything once, synchronously, for an app's first
//!   frame. The settings portal gets at most 250 ms, and a save of
//!   `theme.toml` that is under way at most 100 ms.
//! - [`watch`] returns a stream of [`AppearanceEvent`]s: one each time the
//!   resolved theme actually changes after the call. It does not send the
//!   theme at the start.
//!
//! The watcher never polls. It sleeps on inotify (the config directory for
//! `theme.toml`, and the directories where the selected user theme, and each
//! theme it `extends`, is or may appear) and on the portal's `SettingChanged`
//! signal. The first event opens a 100 ms debounce window; then the selection
//! and theme are read once, resolved, and compared with the last theme, so a
//! save that changes nothing emits nothing.
//!
//! # Saves in place
//!
//! Some programs save a file by emptying it and then writing it. An app does
//! not follow such a half-saved `theme.toml`:
//!
//! - An empty file (which selects the default theme) or a broken one counts
//!   only when it has stayed as it is for half a second. Until then the app
//!   keeps its theme, and a change of the system mode still restyles it.
//! - A file that parses counts after a tenth of a second without a change.
//!   After an ordinary save the debounce has already waited that long.
//! - [`subscription`] waits in the same way before its first event.
//! - [`initial`] and [`current`] wait too, but only for an empty or broken
//!   file that has just changed, and for at most 100 ms, because the app
//!   draws nothing meanwhile. If that is too short, the app starts with the
//!   default theme and the subscription sends the right one after the save.
//!
//! What remains: a program that stops for longer than this in the middle of a
//! save cannot be told from one that is done. While a program saves again and
//! again without a pause, the file is taken as it is after 0.2 s if it parses,
//! and after 3 s if every read finds it empty or broken. A save that first
//! deletes the file gets no extra time, and neither does a half-saved theme
//! file, which can give a passing [`AppearanceEvent::Rejected`] or a passing
//! look without the part still to come. Saving by renaming a finished file into
//! place has none of these problems.
//!
//! # Files and folders that do not exist yet
//!
//! `theme.toml`, the config directory and the directories above it do not
//! have to exist when the app starts, and may be deleted and made again while
//! it runs. Until a directory exists, the watcher sleeps on the nearest one
//! above it that does. The same holds for the file of the selected theme and
//! of each theme it `extends`. Any of them may be a symbolic link.
//!
//! Three limits:
//!
//! - Moving or relinking a directory further up is not noticed while the
//!   config directory exists. Its parent, such as `~/.config`, may be moved
//!   or deleted, but if the parent is a symbolic link, pointing it elsewhere
//!   is not seen.
//! - A directory that this user may not list cannot be watched. One stderr
//!   line says so, and the others are still followed.
//! - inotify does not see changes that another machine makes on a network
//!   file system.
//!
//! The watcher only reads. Writing the system `color-scheme`, so GTK and Qt
//! apps follow a Midgard light/dark switch, is the [`system`] module's job,
//! and only the code that saves a new mode calls it.
//!
//! Path, selection and loading rules all come from `midgard-theme`.

mod appearance;
mod folders;
mod portal;
mod selection;
pub mod system;
mod watcher;

use std::hash::{Hash, Hasher};
use std::sync::Arc;

pub use appearance::{current, watch, AppearanceEvent, WatchOptions};
use iced::futures::Stream;
use iced::Subscription;

use crate::Theme;

/// The theme to start with: [`current`] with default
/// options (the settings portal gets at most 250 ms, and a save of
/// `theme.toml` that is under way at most 100 ms). A refused selection
/// has already fallen back to Index; the error is not reported here, and the
/// first `Rejected` event is not repeated for it.
pub fn initial() -> Arc<Theme> {
    initial_with(&WatchOptions::default())
}

/// [`initial`] with explicit options (a `--config-dir`, or `portal: false`
/// for a session without a user bus, as the greeter runs).
pub fn initial_with(options: &WatchOptions) -> Arc<Theme> {
    Arc::new(current(options).theme)
}

/// Follow the theme selection with default options. The first event is the
/// theme at the start, so a change since [`initial`] is not missed; see the
/// [module docs](self).
pub fn subscription() -> Subscription<AppearanceEvent> {
    subscription_with(WatchOptions::default())
}

/// [`subscription`] with explicit options. Two subscriptions with equal
/// options are the same subscription to iced.
pub fn subscription_with(options: WatchOptions) -> Subscription<AppearanceEvent> {
    Subscription::run_with(Key(options), |key| {
        watcher::spawn(key.0.clone(), watcher::Start::Report)
    })
}

/// [`watch`] under another name, for tests and non-iced code. Unlike
/// [`subscription_with`] it reports only changes made after the call, not the
/// theme at the start.
pub fn stream(
    options: WatchOptions,
) -> impl Stream<Item = AppearanceEvent> + Send + Unpin + 'static {
    watch(options)
}

/// Identity of a subscription: `WatchOptions` does not implement `Hash`.
struct Key(WatchOptions);

impl Hash for Key {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.config_dir.hash(state);
        self.0.portal.hash(state);
    }
}
