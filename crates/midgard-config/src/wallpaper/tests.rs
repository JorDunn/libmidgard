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
        assert_eq!(loaded.settings.login_screen_path, None);
        assert_eq!(loaded.settings.login_screen_image(), None);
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

/// The image the login screen gets for a `[wallpaper]` table with these lines.
fn login_screen_image(lines: &str) -> Option<PathBuf> {
    let loaded = load(&format!("[wallpaper]\n{lines}"));
    assert!(loaded.error.is_none(), "{lines:?}: {:?}", loaded.error);
    loaded.settings.login_screen_image().map(PathBuf::from)
}

#[test]
fn without_a_login_screen_path_the_switch_decides() {
    let desktop = "path = \"/desk.png\"\n";
    for off in ["", "use_on_login_screen = false\n"] {
        assert_eq!(login_screen_image(&format!("{desktop}{off}")), None);
    }
    assert_eq!(
        login_screen_image(&format!("{desktop}use_on_login_screen = true\n")),
        Some(PathBuf::from("/desk.png"))
    );
    // Nothing to share: the login screen draws its plain background.
    assert_eq!(login_screen_image("use_on_login_screen = true\n"), None);
}

#[test]
fn a_login_screen_path_wins_whatever_the_switch_says() {
    for desktop in ["", "path = \"/desk.png\"\n"] {
        for switch in [
            "",
            "use_on_login_screen = false\n",
            "use_on_login_screen = true\n",
        ] {
            let lines = format!("{desktop}{switch}login_screen_path = \"/login.png\"\n");
            assert_eq!(
                login_screen_image(&lines),
                Some(PathBuf::from("/login.png")),
                "{lines:?}"
            );
        }
    }
}

#[test]
fn a_relative_login_screen_path_is_refused_and_names_the_key() {
    for value in ["a.png", "./a.png", "../a.png", "~ada/a.png", ""] {
        let text = format!("[wallpaper]\npath = \"/desk.png\"\nlogin_screen_path = \"{value}\"\n");
        let (line, table, message) = refused(&text);
        assert_eq!((line, table.as_str()), (3, "wallpaper"), "{value:?}");
        assert!(
            message.starts_with("login_screen_path "),
            "{value:?}: {message}"
        );
    }
}

#[test]
fn the_login_screen_path_is_saved_like_any_other_key() {
    for desktop in [None, Some("/desk.png")] {
        let tmp = Tmp::new();
        let config = Config::from_env(&tmp.env());
        let mut edit = config
            .edit("wallpaper")
            .set("login_screen_path", "/login.png");
        if let Some(path) = desktop {
            // The switch too, so that one save covers all three keys.
            edit = edit.set("path", path).set("use_on_login_screen", true);
        }
        edit.save().unwrap();
        let loaded = config.load::<Wallpaper>("wallpaper");
        assert!(loaded.error.is_none(), "{:?}", loaded.error);
        assert_eq!(loaded.settings.path.as_deref(), desktop.map(Path::new));
        assert_eq!(loaded.settings.use_on_login_screen, desktop.is_some());
        assert_eq!(
            loaded.settings.login_screen_image(),
            Some(Path::new("/login.png"))
        );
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
        absolute("path", path, &env(Some("/h"))),
        Ok(PathBuf::from("/h/a.png"))
    );
    for home in [None, Some(""), Some("h")] {
        for key in ["path", "login_screen_path"] {
            let message = absolute(key, path, &env(home)).unwrap_err();
            assert!(
                message.starts_with(&format!("{key} ")),
                "{home:?}: {message}"
            );
            assert!(message.contains("HOME"), "{home:?}: {message}");
        }
    }
}
