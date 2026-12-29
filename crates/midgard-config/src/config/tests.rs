use std::path::PathBuf;

use midgard_theme::paths::Env;
use serde::Deserialize;

use super::*;
use crate::testing::{in_time, panel, Panel, Tmp};

const USER: &str = "home/.config/midgard/config.toml";
const SYSTEM: &str = "etc/midgard/config.toml";

fn load(tmp: &Tmp) -> Loaded<Panel> {
    Config::from_env(&tmp.env()).load("panel")
}

#[test]
fn an_app_reads_its_own_table() {
    let tmp = Tmp::new();
    tmp.write(
        USER,
        "[launcher]\ncolumns = 5\n\n[panel]\nposition = \"bottom\"\n",
    );
    let loaded = load(&tmp);
    assert!(loaded.error.is_none(), "{:?}", loaded.error);
    assert_eq!(loaded.settings, panel("bottom"));
}

#[test]
fn the_files_are_the_neighbours_of_theme_toml() {
    let env = Env {
        midgard_config_dir: Some("/c".into()),
        xdg_config_dirs: Some("/e1:/e2".into()),
        ..Env::default()
    };
    let want = [
        "/c/config.toml",
        "/e1/midgard/config.toml",
        "/e2/midgard/config.toml",
    ]
    .map(PathBuf::from);
    assert_eq!(Config::from_env(&env).files, want);
    assert_eq!(Config::system_from_env(&env).files, want[1..]);
}

#[test]
fn without_a_home_only_the_default_system_file_is_left() {
    let want = [PathBuf::from("/etc/xdg/midgard/config.toml")];
    assert_eq!(Config::from_env(&Env::default()).files, want);
    assert_eq!(Config::system_from_env(&Env::default()).files, want);
}

#[test]
fn the_system_file_is_read_only_without_a_user_file() {
    let tmp = Tmp::new();
    tmp.write(SYSTEM, "[panel]\nposition = \"left\"\n");
    assert_eq!(load(&tmp).settings, panel("left"));

    // The first file wins as a whole, as for `theme.toml`: no merging.
    tmp.write(USER, "[launcher]\ncolumns = 5\n");
    let loaded = load(&tmp);
    assert!(loaded.error.is_none());
    assert_eq!(loaded.settings, Panel::default());
}

#[test]
fn an_app_can_skip_the_user_file() {
    let tmp = Tmp::new();
    tmp.write(USER, "[panel]\nposition = \"bottom\"\n");
    tmp.write(SYSTEM, "[panel]\nposition = \"left\"\n");
    let loaded = Config::system_from_env(&tmp.env()).load::<Panel>("panel");
    assert_eq!(loaded.settings, panel("left"));
}

#[test]
fn a_missing_file_gives_the_defaults_and_no_error() {
    let tmp = Tmp::new();
    let loaded = load(&tmp);
    assert!(loaded.error.is_none(), "{:?}", loaded.error);
    assert_eq!(loaded.settings, Panel::default());
}

#[test]
fn a_missing_table_gives_the_defaults_and_no_error() {
    let tmp = Tmp::new();
    tmp.write(USER, "[launcher]\ncolumns = 5\n");
    let loaded = load(&tmp);
    assert!(loaded.error.is_none(), "{:?}", loaded.error);
    assert_eq!(loaded.settings, Panel::default());
}

#[test]
fn a_file_that_does_not_parse_gives_the_defaults_and_the_line() {
    let tmp = Tmp::new();
    tmp.write(USER, "[panel]\nposition = \"bottom\"\nheight = = 3\n");
    let loaded = load(&tmp);
    assert_eq!(loaded.settings, Panel::default());
    let error = loaded.error.expect("an error");
    let ConfigError::Syntax { path, line, .. } = &error else {
        panic!("{error:?}");
    };
    assert_eq!((path, *line), (&tmp.path(USER), 3));
    let text = error.to_string();
    let start = format!("{}:3: ", tmp.path(USER).display());
    assert!(text.starts_with(&start), "{text}");
}

#[test]
fn a_file_that_is_not_utf_8_gives_the_line() {
    let tmp = Tmp::new();
    tmp.write(USER, b"[panel]\nposition = \"\xff\"\n");
    let loaded = load(&tmp);
    assert_eq!(loaded.settings, Panel::default());
    assert!(
        matches!(loaded.error, Some(ConfigError::Syntax { line: 2, .. })),
        "{:?}",
        loaded.error
    );
}

#[test]
fn a_bad_value_gives_the_defaults_and_the_line() {
    let tmp = Tmp::new();
    tmp.write(
        USER,
        "[panel]\nposition = \"bottom\"\n# how high\nheight = \"tall\"\n",
    );
    let loaded = load(&tmp);
    assert_eq!(loaded.settings, Panel::default());
    let error = loaded.error.expect("an error");
    let ConfigError::Value { line, table, .. } = &error else {
        panic!("{error:?}");
    };
    assert_eq!((*line, table.as_str()), (4, "panel"));
    assert!(error.to_string().contains("tall"), "{error}");
}

#[test]
fn a_bad_value_in_another_table_is_not_seen() {
    let tmp = Tmp::new();
    tmp.write(
        USER,
        "[launcher]\nheight = \"tall\"\n\n[panel]\nposition = \"bottom\"\n",
    );
    let config = Config::from_env(&tmp.env());
    assert!(config.load::<Panel>("launcher").error.is_some());
    let loaded = config.load::<Panel>("panel");
    assert!(loaded.error.is_none(), "{:?}", loaded.error);
    assert_eq!(loaded.settings, panel("bottom"));
}

#[test]
fn a_key_where_the_table_should_be_is_a_bad_value() {
    let tmp = Tmp::new();
    tmp.write(USER, "# mine\npanel = 3\n");
    let loaded = load(&tmp);
    assert_eq!(loaded.settings, Panel::default());
    assert!(
        matches!(loaded.error, Some(ConfigError::Value { line: 2, .. })),
        "{:?}",
        loaded.error
    );
}

#[test]
fn a_missing_required_key_points_at_the_table() {
    #[derive(Debug, Default, PartialEq, Deserialize)]
    struct Strict {
        name: String,
    }
    let tmp = Tmp::new();
    tmp.write(USER, "\n\n[strict]\nother = 1\n");
    let loaded = Config::from_env(&tmp.env()).load::<Strict>("strict");
    assert_eq!(loaded.settings, Strict::default());
    assert!(
        matches!(loaded.error, Some(ConfigError::Value { line: 3, .. })),
        "{:?}",
        loaded.error
    );
}

#[test]
fn a_file_that_cannot_be_read_is_an_error_not_a_missing_file() {
    let tmp = Tmp::new();
    tmp.write(SYSTEM, "[panel]\nposition = \"left\"\n");
    // A folder in the file's place fails for every user, root included.
    std::fs::create_dir_all(tmp.path(USER)).unwrap();
    let loaded = load(&tmp);
    assert_eq!(loaded.settings, Panel::default());
    assert!(
        matches!(&loaded.error, Some(ConfigError::Read { path, .. }) if *path == tmp.path(USER)),
        "{:?}",
        loaded.error
    );
}

#[test]
fn a_named_pipe_is_an_error_not_a_wait() {
    let tmp = Tmp::new();
    tmp.write(SYSTEM, "[panel]\nposition = \"left\"\n");
    let pipe = tmp.pipe(USER);
    let config = Config::from_env(&tmp.env());
    let loaded = in_time(&pipe, move || config.load::<Panel>("panel"));
    // Like any file that cannot be read: the system file does not stand in.
    assert_eq!(loaded.settings, Panel::default());
    assert!(
        matches!(&loaded.error, Some(ConfigError::Read { path, .. }) if *path == pipe),
        "{:?}",
        loaded.error
    );
}

#[test]
fn a_link_to_a_regular_file_is_read() {
    let tmp = Tmp::new();
    tmp.write("dots/config.toml", "[panel]\nposition = \"left\"\n");
    let link = tmp.path(USER);
    std::fs::create_dir_all(link.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(tmp.path("dots/config.toml"), link).unwrap();
    let loaded = load(&tmp);
    assert_eq!(loaded.settings, panel("left"));
    assert!(loaded.error.is_none(), "{:?}", loaded.error);
}
