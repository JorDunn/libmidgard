//! The settings portal: `org.freedesktop.portal.Settings` on the session
//! bus (spec section 5.2).

use std::time::Duration;

use midgard_theme::{Mode, SystemAppearance};
use zbus::proxy::CacheProperties;
use zbus::zvariant::{OwnedValue, Value};
use zbus::{Connection, Proxy};

const DESTINATION: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const INTERFACE: &str = "org.freedesktop.portal.Settings";
pub(crate) const NAMESPACE: &str = "org.freedesktop.appearance";

pub(crate) async fn settings(conn: &Connection) -> zbus::Result<Proxy<'static>> {
    zbus::proxy::Builder::new(conn)
        .destination(DESTINATION)?
        .path(PATH)?
        .interface(INTERFACE)?
        // Settings has one property (`version`); nothing to cache.
        .cache_properties(CacheProperties::No)
        .build()
        .await
}

/// Read the three appearance keys. A key the portal does not have is `None`.
pub(crate) async fn read(proxy: &Proxy<'_>) -> SystemAppearance {
    let mut system = SystemAppearance::default();
    for key in ["color-scheme", "reduced-motion", "contrast"] {
        if let Some(value) = read_key(proxy, key).await {
            apply(&mut system, key, value);
        }
    }
    system
}

/// `ReadOne` is interface version 2; `Read` (version 1, deprecated)
/// answers with the value wrapped in one more variant.
async fn read_key(proxy: &Proxy<'_>, key: &str) -> Option<u32> {
    match proxy
        .call::<_, _, OwnedValue>("ReadOne", &(NAMESPACE, key))
        .await
    {
        Ok(v) => as_u32(&v),
        Err(_) => {
            let v: OwnedValue = proxy.call("Read", &(NAMESPACE, key)).await.ok()?;
            as_u32(&v)
        }
    }
}

pub(crate) fn as_u32(v: &Value<'_>) -> Option<u32> {
    match v {
        Value::U32(n) => Some(*n),
        Value::Value(inner) => as_u32(inner),
        _ => None,
    }
}

/// Record one key's value. 0 means "no preference" for every key, which is
/// `None` here, so the loader's own fallbacks apply.
pub(crate) fn apply(system: &mut SystemAppearance, key: &str, value: u32) {
    match key {
        "color-scheme" => {
            system.color_scheme = match value {
                1 => Some(Mode::Dark),
                2 => Some(Mode::Light),
                _ => None,
            }
        }
        "reduced-motion" => system.reduced_motion = (value == 1).then_some(true),
        "contrast" => system.high_contrast = (value == 1).then_some(true),
        _ => {}
    }
}

async fn connect_and_read() -> Option<SystemAppearance> {
    let conn = Connection::session().await.ok()?;
    let proxy = settings(&conn).await.ok()?;
    Some(read(&proxy).await)
}

/// The blocking read behind `current()`: at most `timeout`, then no
/// preference. It runs on a scoped thread with its own runtime, so it works
/// whether or not the caller is already inside a tokio runtime.
pub(crate) fn read_blocking(timeout: Duration) -> SystemAppearance {
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_io()
                    .enable_time()
                    .build()
                    .ok()?;
                let read = rt.block_on(async {
                    tokio::time::timeout(timeout, connect_and_read())
                        .await
                        .ok()
                        .flatten()
                });
                // Don't wait for zbus's background tasks to wind down.
                rt.shutdown_background();
                read
            })
            .join()
            .ok()
            .flatten()
    })
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_scheme_maps_to_mode() {
        let mut s = SystemAppearance::default();
        apply(&mut s, "color-scheme", 1);
        assert_eq!(s.color_scheme, Some(Mode::Dark));
        apply(&mut s, "color-scheme", 2);
        assert_eq!(s.color_scheme, Some(Mode::Light));
        apply(&mut s, "color-scheme", 0);
        assert_eq!(s.color_scheme, None);
    }

    #[test]
    fn motion_and_contrast_are_set_only_when_asked_for() {
        let mut s = SystemAppearance::default();
        apply(&mut s, "reduced-motion", 1);
        apply(&mut s, "contrast", 1);
        assert_eq!(s.reduced_motion, Some(true));
        assert_eq!(s.high_contrast, Some(true));
        apply(&mut s, "reduced-motion", 0);
        apply(&mut s, "contrast", 0);
        apply(&mut s, "accent-color", 1);
        assert_eq!(s, SystemAppearance::default());
    }

    #[test]
    fn values_unwrap_through_nested_variants() {
        assert_eq!(as_u32(&Value::U32(2)), Some(2));
        let nested = Value::Value(Box::new(Value::Value(Box::new(Value::U32(1)))));
        assert_eq!(as_u32(&nested), Some(1));
        assert_eq!(as_u32(&Value::Str("dark".into())), None);
    }
}
