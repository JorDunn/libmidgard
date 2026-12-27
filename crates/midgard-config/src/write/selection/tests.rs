use std::fs;
use std::os::unix::fs::MetadataExt as _;

use midgard_theme::{Mode, Preference, Selection};

use crate::testing::Tmp;
use crate::{Config, ConfigError};

const USER: &str = "home/.config/midgard/theme.toml";
const SYSTEM: &str = "etc/midgard/theme.toml";

fn config(tmp: &Tmp) -> Config {
    Config::from_env(&tmp.env())
}

fn read(tmp: &Tmp, rel: &str) -> String {
    fs::read_to_string(tmp.path(rel)).unwrap()
}

fn classic_dark() -> Selection {
    Selection {
        theme: "classic".into(),
        mode: Preference::Fixed(Mode::Dark),
        ..Selection::default()
    }
}

#[test]
fn every_selection_reads_back() {
    let tmp = Tmp::new();
    let modes = [
        Preference::Auto,
        Preference::Fixed(Mode::Light),
        Preference::Fixed(Mode::Dark),
    ];
    let motions = [
        Preference::Auto,
        Preference::Fixed(true),
        Preference::Fixed(false),
    ];
    for theme in ["index", "classic", "my-theme"] {
        for mode in modes {
            for reduce_motion in motions {
                let selection = Selection {
                    theme: theme.into(),
                    mode,
                    reduce_motion,
                };
                config(&tmp).save_selection(&selection).unwrap();
                assert_eq!(Selection::read(&tmp.env()).unwrap(), selection);
            }
        }
    }
}

#[test]
fn a_new_file_states_the_schema_and_every_choice() {
    let tmp = Tmp::new();
    let saved = config(&tmp).save_selection(&Selection::default());
    assert_eq!(saved.unwrap().copied_from, None);
    assert_eq!(
        read(&tmp, USER),
        "schema = 2\ntheme = \"index\"\nmode = \"auto\"\nreduce_motion = \"auto\"\n"
    );
}

#[test]
fn comments_and_unknown_keys_stay() {
    let tmp = Tmp::new();
    tmp.write(
        USER,
        "# my look\nschema = 2\ntheme = \"index\" # the plain one\naccent = \"#ff0000\"\n\n# for later\n[extra]\nmode = \"odd\"\n",
    );
    config(&tmp).save_selection(&classic_dark()).unwrap();
    assert_eq!(
        read(&tmp, USER),
        "# my look\nschema = 2\ntheme = \"classic\" # the plain one\naccent = \"#ff0000\"\nmode = \"dark\"\nreduce_motion = \"auto\"\n\n# for later\n[extra]\nmode = \"odd\"\n"
    );
}

#[test]
fn a_return_to_auto_is_written_out_in_the_place_of_the_old_value() {
    let tmp = Tmp::new();
    tmp.write(
        USER,
        "theme = \"classic\"\nmode = \"dark\" # at night\nreduce_motion = \"on\"\n",
    );
    config(&tmp).save_selection(&Selection::default()).unwrap();
    assert_eq!(
        read(&tmp, USER),
        "theme = \"index\"\nmode = \"auto\" # at night\nreduce_motion = \"auto\"\n"
    );
}

#[test]
fn the_first_save_starts_from_the_system_file_and_leaves_it() {
    let tmp = Tmp::new();
    let system = "# site\ntheme = \"classic\"\nsite = true\n";
    tmp.write(SYSTEM, system);
    let saved = config(&tmp).save_selection(&classic_dark()).unwrap();
    assert_eq!(saved.copied_from, Some(tmp.path(SYSTEM)));
    assert_eq!(
        read(&tmp, USER),
        "# site\ntheme = \"classic\"\nsite = true\nmode = \"dark\"\nreduce_motion = \"auto\"\n"
    );
    assert_eq!(read(&tmp, SYSTEM), system);
    assert_eq!(Selection::read(&tmp.env()).unwrap(), classic_dark());
}

#[test]
fn a_save_that_says_what_the_file_says_does_not_write() {
    let tmp = Tmp::new();
    let text = "theme = 'classic'\nmode = \"dark\"\nreduce_motion = \"auto\"\n";
    tmp.write(SYSTEM, text);
    let saved = config(&tmp).save_selection(&classic_dark()).unwrap();
    assert_eq!(saved.copied_from, None);
    assert!(!tmp.path("home").exists());

    tmp.write(USER, text);
    let inode = || fs::metadata(tmp.path(USER)).unwrap().ino();
    let before = inode();
    config(&tmp).save_selection(&classic_dark()).unwrap();
    assert_eq!(inode(), before);
}

#[test]
fn a_file_that_cannot_be_saved_well_is_left_alone() {
    let odd_id = Selection {
        theme: "Bad Id".into(),
        ..Selection::default()
    };
    let fine = classic_dark();
    for (text, selection, key) in [
        ("", &odd_id, "theme"),
        ("schema = 3\n", &fine, "schema"),
        ("[mode]\nnight = true\n", &fine, "mode"),
    ] {
        let tmp = Tmp::new();
        tmp.write(USER, text);
        let error = config(&tmp).save_selection(selection).unwrap_err();
        assert!(
            matches!(&error, ConfigError::Change { path, key: k, .. }
                if *path == tmp.path(USER) && k == key),
            "{error:?}"
        );
        let want = format!("{}: cannot change {key}: ", tmp.path(USER).display());
        assert!(error.to_string().starts_with(&want), "{error}");
        assert_eq!(read(&tmp, USER), text);
    }

    let tmp = Tmp::new();
    tmp.write(USER, "theme = [\n");
    let error = config(&tmp).save_selection(&fine);
    assert!(
        matches!(error, Err(ConfigError::Syntax { .. })),
        "{error:?}"
    );
    assert_eq!(read(&tmp, USER), "theme = [\n");
}

#[test]
fn a_system_file_is_never_written() {
    let tmp = Tmp::new();
    tmp.write(SYSTEM, "theme = \"classic\"\n");
    let config = Config::system_from_env(&tmp.env());
    let error = config.save_selection(&Selection::default());
    assert!(matches!(error, Err(ConfigError::NoUserFile)), "{error:?}");
    assert_eq!(read(&tmp, SYSTEM), "theme = \"classic\"\n");
    assert!(!tmp.path("home").exists());
}

#[test]
fn a_system_file_with_only_some_keys_is_copied_and_completed() {
    let tmp = Tmp::new();
    let system = "theme = \"classic\"\n";
    tmp.write(SYSTEM, system);
    let same = Selection {
        theme: "classic".into(),
        ..Selection::default()
    };
    let saved = config(&tmp).save_selection(&same).unwrap();
    assert_eq!(saved.copied_from, Some(tmp.path(SYSTEM)));
    assert_eq!(
        read(&tmp, USER),
        "theme = \"classic\"\nmode = \"auto\"\nreduce_motion = \"auto\"\n"
    );
    assert_eq!(read(&tmp, SYSTEM), system);
}
