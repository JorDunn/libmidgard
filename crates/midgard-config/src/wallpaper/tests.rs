use std::path::{Path, PathBuf};

use midgard_theme::paths::Env;

use super::{absolute, Wallpaper};
use crate::testing::Tmp;
use crate::{Config, ConfigError, Loaded};

fn load(text: &str) -> Loaded<Wallpaper> {
    let tmp = Tmp::new();
    tmp.write("home/.config/midgard/config.toml", text);
    Config::from_env(&tmp.env()).load("wallpaper")
}

/// The line, table and message of the error for a refused value.
fn refused(text: &str) -> (usize, String, String) {
    let loaded = load(text);
    assert_eq!(loaded.settings, Wallpaper::default());
    match loaded.error {
        Some(ConfigError::Value {
            line,
            table,
            message,
            ..
        }) => (line, table, message),
        other => panic!("expected a value error, got {other:?}"),
    }
}

#[test]
fn everything_is_unset_by_default() {
    for text in ["", "[panel]\n", "[wallpaper]\n"] {
        let loaded = load(text);
        assert!(loaded.error.is_none(), "{text:?}: {:?}", loaded.error);
        assert_eq!(loaded.settings.path, None);
        assert!(!loaded.settings.use_on_login_screen);
    }
}

#[test]
fn an_absolute_path_is_kept() {
    let loaded = load("[wallpaper]\npath = \"/srv/pictures/a b.png\"\n");
    assert!(loaded.error.is_none(), "{:?}", loaded.error);
    assert_eq!(
        loaded.settings.path,
        Some(PathBuf::from("/srv/pictures/a b.png"))
    );
}

#[test]
fn the_login_screen_can_be_turned_on() {
    let loaded = load("[wallpaper]\nuse_on_login_screen = true\n");
    assert!(loaded.error.is_none(), "{:?}", loaded.error);
    assert!(loaded.settings.use_on_login_screen);
}

#[test]
fn a_relative_path_is_refused_and_names_the_key() {
    for value in ["a.png", "./a.png", "../a.png", "~ada/a.png", ""] {
        let text = format!("[wallpaper]\nuse_on_login_screen = true\npath = \"{value}\"\n");
        let (line, table, message) = refused(&text);
        assert_eq!((line, table.as_str()), (3, "wallpaper"), "{value:?}");
        assert!(message.starts_with("path "), "{value:?}: {message}");
    }
}

#[test]
fn a_value_of_the_wrong_type_is_an_error_like_any_other() {
    let (line, table, _) = refused("[wallpaper]\npath = 3\n");
    assert_eq!((line, table.as_str()), (2, "wallpaper"));
}

#[test]
fn a_tilde_needs_a_home_folder_that_is_absolute() {
    let env = |home: Option<&str>| Env {
        home: home.map(Into::into),
        ..Env::default()
    };
    let path = Path::new("~/a.png");
    assert_eq!(
        absolute(path, &env(Some("/h"))),
        Ok(PathBuf::from("/h/a.png"))
    );
    for home in [None, Some(""), Some("h")] {
        let message = absolute(path, &env(home)).unwrap_err();
        assert!(message.starts_with("path "), "{home:?}: {message}");
        assert!(message.contains("HOME"), "{home:?}: {message}");
    }
}
