//! Write the system `color-scheme`, so GTK and Qt apps follow a Midgard
//! light/dark switch (spec section 5.5).
//!
//! The settings portal is read-only. Its GTK and GNOME backends serve
//! `org.freedesktop.appearance color-scheme` from the GSettings key
//! `org.gnome.desktop.interface color-scheme`, so this module writes that
//! key: one `Change` call to dconf's writer (`ca.desrt.dconf`, object
//! `/ca/desrt/dconf/Writer/user`) on the session bus.
//!
//! Rules:
//!
//! - Only an explicit mode switch writes. The code that changes `mode` in
//!   `theme.toml` saves the file first, then calls
//!   [`sync_color_scheme_change`], or [`sync_color_scheme`] if it already
//!   knows that the mode changed. A refused save writes nothing. The watcher
//!   and running apps never write.
//! - A switch to `mode = "auto"` writes `default` (no preference). The key
//!   still holds the light or dark that Midgard wrote before, and `auto`
//!   would follow that. The theme's `default_mode` then applies until
//!   another program sets a preference. A preference that another program
//!   had set before the switch is cleared too.
//! - A save that leaves the mode as it was writes nothing. Under `auto` it
//!   would clear another program's preference.
//! - Only `color-scheme` is written. No theme ships a high-contrast mode, so
//!   the portal's `contrast` key is only read and exposed, never written.
//! - The write needs the GTK or GNOME portal backend to reach GTK 4 and Qt
//!   apps. With another backend it still reports [`WriteOutcome::Written`].
//!
//! The functions run the D-Bus work on a thread of their own with its own
//! runtime, so they can be called from any executor, or from none.

use std::fmt;
use std::time::Duration;

use midgard_theme::{Mode, Preference, Selection};
use zbus::Connection;

const DCONF: &str = "ca.desrt.dconf";
const WRITER_PATH: &str = "/ca/desrt/dconf/Writer/user";
const WRITER_INTERFACE: &str = "ca.desrt.dconf.Writer";

/// The GSettings key `org.gnome.desktop.interface color-scheme`, as a dconf
/// path.
pub(crate) const COLOR_SCHEME_KEY: &str = "/org/gnome/desktop/interface/color-scheme";

/// How long to wait for the session bus before reporting
/// [`Unavailable::NoSessionBus`] (spec section 5.5: 250 ms).
const CONNECT_TIMEOUT: Duration = Duration::from_millis(250);
/// How long to wait for the writer's answer once connected. Longer than the
/// connect bound because the bus may first have to start `dconf-service`.
const CALL_TIMEOUT: Duration = Duration::from_secs(2);

/// The values of `org.gnome.desktop.interface color-scheme`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemScheme {
    /// `default`: no preference.
    Default,
    /// `prefer-dark`.
    PreferDark,
    /// `prefer-light`.
    PreferLight,
}

impl SystemScheme {
    /// The enum nick GSettings stores.
    fn nick(self) -> &'static str {
        match self {
            SystemScheme::Default => "default",
            SystemScheme::PreferDark => "prefer-dark",
            SystemScheme::PreferLight => "prefer-light",
        }
    }

    /// The scheme that a switch to this selection's mode writes.
    fn for_selection(sel: &Selection) -> SystemScheme {
        match sel.mode {
            Preference::Auto => SystemScheme::Default,
            Preference::Fixed(mode) => mode.into(),
        }
    }
}

impl From<Mode> for SystemScheme {
    fn from(mode: Mode) -> Self {
        match mode {
            Mode::Light => SystemScheme::PreferLight,
            Mode::Dark => SystemScheme::PreferDark,
        }
    }
}

/// What a write did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteOutcome {
    /// dconf accepted the change.
    Written,
    /// Nothing could take the change. Midgard apps still follow `theme.toml`;
    /// only GTK and Qt apps miss it.
    Unavailable(Unavailable),
}

/// Why nothing could take the change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unavailable {
    /// No session bus answered within 250 ms (the greeter has none).
    NoSessionBus,
    /// `ca.desrt.dconf` is neither owned nor activatable.
    NoDconf,
}

/// A write that reached dconf and failed.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum WriteError {
    /// The writer answered with a D-Bus error.
    Refused {
        /// The D-Bus error name.
        name: String,
        /// The error message, if any.
        message: Option<String>,
    },
    /// The writer did not answer within 2 s.
    TimedOut,
    /// Any other failure on the way (the bus dropped the connection, the
    /// reply had the wrong type, no runtime could start).
    Bus(String),
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WriteError::Refused {
                name,
                message: Some(m),
            } => write!(f, "dconf refused the color-scheme write: {name}: {m}"),
            WriteError::Refused {
                name,
                message: None,
            } => write!(f, "dconf refused the color-scheme write: {name}"),
            WriteError::TimedOut => f.write_str("dconf did not answer the color-scheme write"),
            WriteError::Bus(m) => write!(f, "the color-scheme write failed: {m}"),
        }
    }
}

impl std::error::Error for WriteError {}

/// Set `org.gnome.desktop.interface color-scheme`. Works from any executor.
pub async fn set_color_scheme(s: SystemScheme) -> Result<WriteOutcome, WriteError> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::Builder::new()
        .name("midgard-color-scheme".into())
        .spawn(move || {
            let _ = tx.send(write_on_own_runtime(s, CALL_TIMEOUT));
        })
        .map_err(|e| WriteError::Bus(format!("could not start a thread: {e}")))?;
    rx.await
        .unwrap_or_else(|_| Err(WriteError::Bus("the writer thread panicked".into())))
}

/// [`set_color_scheme`], blocking the calling thread.
pub fn set_color_scheme_blocking(s: SystemScheme) -> Result<WriteOutcome, WriteError> {
    set_color_scheme_blocking_within(s, CALL_TIMEOUT)
}

/// [`set_color_scheme_blocking`] with a different bound on the writer's
/// answer, so a test of [`WriteError::TimedOut`] need not wait 2 s. Not part
/// of the supported API.
#[doc(hidden)]
pub fn set_color_scheme_blocking_within(
    s: SystemScheme,
    call_timeout: Duration,
) -> Result<WriteOutcome, WriteError> {
    // A scoped thread, so this works inside a tokio runtime too.
    std::thread::scope(|scope| {
        scope
            .spawn(|| write_on_own_runtime(s, call_timeout))
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}

/// Write the scheme for a mode that the user just switched to:
/// `Fixed(Light)` writes `prefer-light`, `Fixed(Dark)` writes `prefer-dark`,
/// and `Auto` writes `default` (no preference), so that Midgard stops
/// following its own earlier choice.
///
/// Call it after saving `theme.toml`, and only when the save changed the
/// mode. It cannot see the mode before the save: a call while the mode was
/// already `auto` clears a preference that another program set. If the save
/// may have left the mode as it was, call [`sync_color_scheme_change`].
///
/// It always writes, so it never returns `Ok(None)`. Up to 2.6.0 it wrote
/// nothing for `Auto` and returned `Ok(None)`.
pub async fn sync_color_scheme(sel: &Selection) -> Result<Option<WriteOutcome>, WriteError> {
    set_color_scheme(SystemScheme::for_selection(sel))
        .await
        .map(Some)
}

/// [`sync_color_scheme`] for `after`, if its mode is not the mode of
/// `before`. A save that changed only the theme or the motion setting writes
/// nothing and returns `Ok(None)`.
///
/// `before` is what `theme.toml` said just before the save, so read it then
/// (`Selection::discover`). A choice that was never saved is not a `before`.
pub async fn sync_color_scheme_change(
    before: &Selection,
    after: &Selection,
) -> Result<Option<WriteOutcome>, WriteError> {
    if before.mode == after.mode {
        return Ok(None);
    }
    sync_color_scheme(after).await
}

fn write_on_own_runtime(
    s: SystemScheme,
    call_timeout: Duration,
) -> Result<WriteOutcome, WriteError> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
        .map_err(|e| WriteError::Bus(format!("could not start a runtime: {e}")))?;
    let result = rt.block_on(write(s, call_timeout));
    // Don't wait for zbus's background tasks to wind down.
    rt.shutdown_background();
    if let Ok(WriteOutcome::Unavailable(why)) = &result {
        let why = match why {
            Unavailable::NoSessionBus => "no session bus",
            Unavailable::NoDconf => "no dconf service",
        };
        eprintln!("libmidgard: {why}; the system color-scheme was not written");
    }
    result
}

async fn write(s: SystemScheme, call_timeout: Duration) -> Result<WriteOutcome, WriteError> {
    let conn = match tokio::time::timeout(CONNECT_TIMEOUT, Connection::session()).await {
        Ok(Ok(conn)) => conn,
        Ok(Err(_)) | Err(_) => return Ok(WriteOutcome::Unavailable(Unavailable::NoSessionBus)),
    };
    let blob = changeset(COLOR_SCHEME_KEY, s.nick());
    let call = conn.call_method(
        Some(DCONF),
        WRITER_PATH,
        Some(WRITER_INTERFACE),
        "Change",
        &blob,
    );
    let reply = match tokio::time::timeout(call_timeout, call).await {
        Err(_) => return Err(WriteError::TimedOut),
        Ok(Err(e)) => return outcome_of_error(e),
        Ok(Ok(reply)) => reply,
    };
    // The reply is the change's tag (`s`); its value is of no use here.
    reply
        .body()
        .deserialize::<String>()
        .map_err(|e| WriteError::Bus(format!("unexpected reply from dconf: {e}")))?;
    Ok(WriteOutcome::Written)
}

/// The bus's own errors for a name nobody owns and nothing can start mean
/// there is no dconf; anything else is the writer's refusal.
fn outcome_of_error(e: zbus::Error) -> Result<WriteOutcome, WriteError> {
    match e {
        zbus::Error::MethodError(name, message, _) => {
            let name = name.as_str();
            let no_dconf = name == "org.freedesktop.DBus.Error.ServiceUnknown"
                || name == "org.freedesktop.DBus.Error.NameHasNoOwner"
                || name.starts_with("org.freedesktop.DBus.Error.Spawn.");
            if no_dconf {
                Ok(WriteOutcome::Unavailable(Unavailable::NoDconf))
            } else {
                Err(WriteError::Refused {
                    name: name.to_owned(),
                    message,
                })
            }
        }
        other => Err(WriteError::Bus(other.to_string())),
    }
}

/// A dconf changeset with one entry, `key` = `Just(<'value'>)`: the GVariant
/// `a{smv}` that dconf's `dconf_changeset_serialise` produces, in native
/// byte order (only the framing offsets have one, and dconf reads the blob
/// back the same way).
///
/// GVariant layout (GLib's gvariant-serialiser.c):
/// - `s`: the bytes, then NUL.
/// - `v`: the child value, a NUL, then the child's type string.
/// - `mv`: `Just(x)` of a variable-size type is `x` followed by one NUL.
/// - `{s mv}`: the key, padding to the value's 8-byte alignment, the value,
///   then the key's end as a framing offset (the last member gets none).
/// - `a{..}`: each entry at 8-byte alignment, then every entry's end as a
///   framing offset.
///
/// Every framing offset in a container has the width that container's size
/// needs (1, 2, 4 or 8 bytes). The width is decided per container, so the
/// entry and the array can differ: with a 232-byte key the entry already
/// needs 2-byte offsets and so does the array (259 bytes in all). This is
/// written by hand rather than with zvariant's `gvariant` serializer
/// because zvariant 5.15.1 gets that boundary wrong (it cuts the array's
/// offset to 1 byte and gives 258 bytes); the tests hold dconf's own bytes
/// for it.
pub(crate) fn changeset(key: &str, value: &str) -> Vec<u8> {
    // Just(<'value'>)
    let mut maybe = Vec::with_capacity(value.len() + 4);
    maybe.extend_from_slice(value.as_bytes());
    maybe.push(0); // end of the string
    maybe.push(0); // variant: separator before the type string
    maybe.push(b's'); // variant: the child's type
    maybe.push(0); // maybe: Just of a variable-size value

    // {key, Just(<'value'>)}
    let mut entry = Vec::with_capacity(key.len() + maybe.len() + 16);
    entry.extend_from_slice(key.as_bytes());
    entry.push(0);
    let key_end = entry.len();
    pad_to(&mut entry, 8);
    entry.extend_from_slice(&maybe);
    push_offsets(&mut entry, &[key_end]);

    // [entry]
    let mut array = entry;
    let entry_end = array.len();
    push_offsets(&mut array, &[entry_end]);
    array
}

fn pad_to(buf: &mut Vec<u8>, align: usize) {
    while !buf.len().is_multiple_of(align) {
        buf.push(0);
    }
}

/// Append framing offsets to a container whose body is `body`, at the width
/// GLib picks: the smallest one under which body plus offsets still fits.
fn push_offsets(body: &mut Vec<u8>, offsets: &[usize]) {
    let n = offsets.len();
    let size = body.len();
    let width = if size + n <= u8::MAX as usize {
        1
    } else if size + 2 * n <= u16::MAX as usize {
        2
    } else if size + 4 * n <= u32::MAX as usize {
        4
    } else {
        8
    };
    for &offset in offsets {
        let bytes = (offset as u64).to_ne_bytes();
        if cfg!(target_endian = "little") {
            body.extend_from_slice(&bytes[..width]);
        } else {
            body.extend_from_slice(&bytes[8 - width..]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Change` blobs recorded from `dconf write` (dconf 51.0, Arch Linux,
    /// x86_64, little-endian) on a throwaway bus, never the real session.
    /// `tests/fixtures/capture-dconf-change.sh` produced this file and
    /// produces it again byte for byte.
    const DCONF_CHANGES: &str = include_str!("../../tests/fixtures/dconf-change.txt");

    /// The bytes of `Change <n>` in the fixture.
    fn dconf_change(n: usize) -> Vec<u8> {
        let prefix = format!("Change {n}:");
        let line = DCONF_CHANGES
            .lines()
            .find_map(|l| l.strip_prefix(&prefix))
            .unwrap_or_else(|| panic!("no {prefix} in the fixture"));
        line.split_whitespace()
            .map(|h| u8::from_str_radix(h, 16).unwrap())
            .collect()
    }

    fn blob_for(s: SystemScheme) -> Vec<u8> {
        changeset(COLOR_SCHEME_KEY, s.nick())
    }

    #[cfg(target_endian = "little")]
    #[test]
    fn every_scheme_encodes_byte_for_byte_as_dconf_does() {
        assert_eq!(blob_for(SystemScheme::PreferDark), dconf_change(1));
        assert_eq!(blob_for(SystemScheme::PreferLight), dconf_change(2));
        assert_eq!(blob_for(SystemScheme::Default), dconf_change(3));
    }

    #[cfg(target_endian = "little")]
    #[test]
    fn the_two_byte_offset_boundary_matches_dconf() {
        // A 232-byte key: the entry needs 2-byte offsets (255 bytes of body
        // plus one 1-byte offset would not fit in 255), and then so does
        // the array. dconf gives 259 bytes ending `e9 00 01 01`.
        let key = format!("/{}", "k".repeat(231));
        let blob = changeset(&key, "prefer-dark");
        assert_eq!(blob, dconf_change(4));
        assert_eq!(blob.len(), 259);
        assert_eq!(blob[255..], [0xe9, 0x00, 0x01, 0x01]);
    }

    #[test]
    fn a_large_changeset_switches_to_two_byte_offsets() {
        // 300 bytes of key push the entry past 255 bytes.
        let key = format!("/{}", "k".repeat(299));
        let blob = changeset(&key, "v");
        // Entry: 301 (key + NUL), pad to 304, 5 bytes of Just(<'v'>), then a
        // 2-byte key-end offset (301) = 311 bytes; then the array's 2-byte
        // entry-end offset (311).
        assert_eq!(blob.len(), 313);
        let read = |at: usize| u16::from_ne_bytes([blob[at], blob[at + 1]]);
        assert_eq!(read(309), 301);
        assert_eq!(read(311), 311);
    }

    #[test]
    fn modes_map_to_schemes_and_auto_to_no_preference() {
        let with = |mode| Selection {
            mode,
            ..Selection::default()
        };
        assert_eq!(
            SystemScheme::for_selection(&with(Preference::Auto)),
            SystemScheme::Default
        );
        assert_eq!(
            SystemScheme::for_selection(&with(Preference::Fixed(Mode::Dark))),
            SystemScheme::PreferDark
        );
        assert_eq!(
            SystemScheme::for_selection(&with(Preference::Fixed(Mode::Light))),
            SystemScheme::PreferLight
        );
    }
}
