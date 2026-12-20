//! `live::stream` turns an edit of `theme.toml` into a theme event, with no
//! session bus and no display. Run with `--features live`.
#![cfg(feature = "live")]

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use iced::futures::{FutureExt, StreamExt};
use saola_theme::live::{self, AppearanceEvent, WatchOptions};
use saola_tokens::Mode;

// `watch` and `current` read the process environment; keep tests serial.
static ENV: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    ENV.lock().unwrap_or_else(|e| e.into_inner())
}

struct Tmp(PathBuf);

impl Tmp {
    fn new(name: &str) -> Tmp {
        let dir =
            std::env::temp_dir().join(format!("saola-theme-live-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("themes")).unwrap();
        Tmp(dir)
    }

    fn options(&self) -> WatchOptions {
        WatchOptions {
            config_dir: Some(self.0.clone()),
            portal: false,
        }
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Poll the stream until it yields, or give up after `wait`.
fn next_within<S: iced::futures::Stream + Unpin>(s: &mut S, wait: Duration) -> Option<S::Item> {
    let end = Instant::now() + wait;
    while Instant::now() < end {
        if let Some(item) = s.next().now_or_never() {
            return item;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    None
}

#[test]
fn editing_theme_toml_yields_a_restyled_theme() {
    let _g = lock();
    let tmp = Tmp::new("edit");
    std::fs::write(
        tmp.0.join("theme.toml"),
        "schema = 2\ntheme = \"index\"\nmode = \"light\"\n",
    )
    .unwrap();

    let start = live::initial_with(&tmp.options());
    assert_eq!(start.mode, Mode::Light);

    let mut events = live::stream(tmp.options());
    std::fs::write(
        tmp.0.join("theme.toml"),
        "schema = 2\ntheme = \"index\"\nmode = \"dark\"\n",
    )
    .unwrap();

    match next_within(&mut events, Duration::from_secs(3)) {
        Some(AppearanceEvent::Changed(t)) => {
            assert_eq!(t.mode, Mode::Dark);
        }
        other => panic!("expected Changed, got {other:?}"),
    }
}
