use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{symlink, MetadataExt as _, PermissionsExt as _};
use std::sync::atomic::{AtomicBool, Ordering};

use super::*;
use crate::testing::{panel, Panel, Tmp};

const USER: &str = "home/.config/midgard/config.toml";
const SYSTEM: &str = "etc/midgard/config.toml";

fn config(tmp: &Tmp) -> Config {
    Config::from_env(&tmp.env())
}

fn read(tmp: &Tmp, rel: &str) -> String {
    fs::read_to_string(tmp.path(rel)).unwrap()
}

/// The names in the folder of `rel`, sorted.
fn names(tmp: &Tmp, rel: &str) -> Vec<String> {
    let folder = tmp.path(rel).parent().unwrap().to_path_buf();
    let mut names: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn a_save_changes_only_the_given_keys() {
    let tmp = Tmp::new();
    tmp.write(
        USER,
        "# mine\n[launcher]\ncolumns=5 # wide\n\n[panel]\nheight   = 40\nclock = true\nposition = \"top\" # or left\n",
    );
    let saved = config(&tmp)
        .edit("panel")
        .set("position", "bottom")
        .set("window-title.max-chars", 40)
        .remove("clock")
        .save()
        .unwrap();
    assert_eq!(saved.copied_from, None);
    assert_eq!(
        read(&tmp, USER),
        "# mine\n[launcher]\ncolumns=5 # wide\n\n[panel]\nheight   = 40\nposition = \"bottom\" # or left\n\n[panel.window-title]\nmax-chars = 40\n"
    );
    assert_eq!(names(&tmp, USER), ["config.toml"]);
}

#[test]
fn every_kind_of_value_reads_back() {
    #[derive(Serialize)]
    enum Edge {
        Left,
    }
    let tmp = Tmp::new();
    config(&tmp)
        .edit("t")
        .set("text", "a \"b\" \\ é\n'''c\"\"\"")
        .set("whole", -3)
        .set("decimal", 0.1_f32)
        .set("round", 2.0)
        .set("yes", true)
        .set("list", ["clock", "tray"])
        .set("empty", Vec::<String>::new())
        .set("choice", Edge::Left)
        .set("map", BTreeMap::from([("a", 1)]))
        .save()
        .unwrap();
    let want: toml::Table = toml::from_str(
        r#"
        text = "a \"b\" \\ é\n'''c\"\"\""
        whole = -3
        decimal = 0.1
        round = 2.0
        yes = true
        list = ["clock", "tray"]
        empty = []
        choice = "Left"
        map = { a = 1 }
        "#,
    )
    .unwrap();
    assert_eq!(config(&tmp).load::<toml::Table>("t").settings, want);
}

#[test]
fn a_missing_file_and_folder_are_made() {
    let tmp = Tmp::new();
    let saved = config(&tmp).edit("panel").set("position", "left").save();
    assert_eq!(saved.unwrap().copied_from, None);
    assert_eq!(read(&tmp, USER), "[panel]\nposition = \"left\"\n");
}

#[test]
fn a_removal_that_changes_nothing_makes_no_file() {
    let tmp = Tmp::new();
    tmp.write(SYSTEM, "[panel]\nheight = 40\n");
    let saved = config(&tmp).edit("panel").remove("position").save();
    assert_eq!(saved.unwrap().copied_from, None);
    assert!(!tmp.path("home").exists());
}

#[test]
fn the_first_save_keeps_the_settings_of_the_system_file() {
    let tmp = Tmp::new();
    let system = "# site\n[panel]\nheight = 40\n\n[launcher]\ncolumns = 5\n";
    tmp.write(SYSTEM, system);
    let config = config(&tmp);
    let saved = config.edit("panel").set("position", "left").save().unwrap();
    assert_eq!(saved.copied_from, Some(tmp.path(SYSTEM)));
    assert_eq!(
        read(&tmp, USER),
        "# site\n[panel]\nheight = 40\nposition = \"left\"\n\n[launcher]\ncolumns = 5\n"
    );
    assert_eq!(read(&tmp, SYSTEM), system);
    // From then on it is the user's own file.
    let saved = config.edit("panel").remove("height").save().unwrap();
    assert_eq!(saved.copied_from, None);
    assert_eq!(config.load::<Panel>("panel").settings, panel("left"));
}

#[test]
fn a_file_that_does_not_parse_is_left_alone() {
    let tmp = Tmp::new();
    let broken = "[panel]\nposition = \"top\"\nheight = = 3\n";
    tmp.write(USER, broken);
    let error = config(&tmp).edit("panel").set("position", "left").save();
    assert!(
        matches!(error, Err(ConfigError::Syntax { line: 3, .. })),
        "{error:?}"
    );
    assert_eq!(read(&tmp, USER), broken);
}

#[test]
fn a_system_file_that_does_not_parse_is_not_copied() {
    let tmp = Tmp::new();
    tmp.write(SYSTEM, "[panel\n");
    let error = config(&tmp).edit("panel").set("position", "left").save();
    assert!(
        matches!(&error, Err(ConfigError::Syntax { path, .. }) if *path == tmp.path(SYSTEM)),
        "{error:?}"
    );
    assert!(!tmp.path("home").exists());
}

#[test]
fn one_bad_change_stops_all_of_them() {
    let tmp = Tmp::new();
    let text = "[panel]\nheight = 40\ntitle.max = 3\n";
    tmp.write(USER, text);
    let config = config(&tmp);
    let edit = || config.edit("panel").set("position", "left");
    for (edit, bad) in [
        (edit().set("", 1), ""),
        (edit().set("a b", 1), "a b"),
        (edit().set("a.", 1), "a."),
        (edit().set("nothing", None::<u8>), "nothing"),
        (edit().set("title", 1), "title"),
        (edit().set("height.max", 1), "height.max"),
        (edit().remove("title"), "title"),
    ] {
        let error = edit.save().unwrap_err();
        let ConfigError::Change {
            path, table, key, ..
        } = &error
        else {
            panic!("{bad:?}: {error:?}");
        };
        assert_eq!(
            (path, table.as_str(), key.as_str()),
            (&tmp.path(USER), "panel", bad)
        );
        assert_eq!(read(&tmp, USER), text);
    }
}

/// The next save reads the file with toml_edit, which stops at `i64::MAX`.
#[test]
fn a_number_that_the_next_save_could_not_read_is_refused() {
    let tmp = Tmp::new();
    let error = config(&tmp).edit("panel").set("height", u64::MAX).save();
    assert!(
        matches!(&error, Err(ConfigError::Change { key, .. }) if key == "height"),
        "{error:?}"
    );
    assert!(!tmp.path(USER).exists());
    let saved = config(&tmp).edit("panel").set("height", i64::MAX).save();
    assert!(saved.is_ok(), "{saved:?}");
    let saved = config(&tmp).edit("panel").set("position", "left").save();
    assert!(saved.is_ok(), "{saved:?}");
}

#[test]
fn a_change_that_a_system_file_stands_in_the_way_of_names_that_file() {
    let tmp = Tmp::new();
    tmp.write(SYSTEM, "[panel]\nheight = 40\n");
    let error = config(&tmp).edit("panel").set("height.max", 1).save();
    assert!(
        matches!(&error, Err(ConfigError::Change { path, .. }) if *path == tmp.path(SYSTEM)),
        "{error:?}"
    );
    assert!(!tmp.path("home").exists());
}

#[test]
fn a_system_file_is_never_written() {
    let tmp = Tmp::new();
    tmp.write(SYSTEM, "[panel]\nheight = 40\n");
    let env = tmp.env();
    let homeless = midgard_theme::paths::Env {
        home: None,
        ..env.clone()
    };
    for config in [Config::system_from_env(&env), Config::from_env(&homeless)] {
        let error = config.edit("panel").set("height", 1).save();
        assert!(matches!(error, Err(ConfigError::NoUserFile)), "{error:?}");
    }
    assert_eq!(read(&tmp, SYSTEM), "[panel]\nheight = 40\n");
}

#[test]
fn a_link_stays_and_its_target_is_updated() {
    let tmp = Tmp::new();
    tmp.write("dots/real.toml", "[panel]\nheight = 40\n");
    tmp.write("home/.config/midgard/theme.toml", "");
    // A relative link to a second link.
    symlink("real.toml", tmp.path("dots/config.toml")).unwrap();
    symlink("../../../dots/config.toml", tmp.path(USER)).unwrap();
    config(&tmp).edit("panel").set("height", 41).save().unwrap();
    assert!(tmp.path(USER).is_symlink());
    assert!(tmp.path("dots/config.toml").is_symlink());
    assert_eq!(read(&tmp, "dots/real.toml"), "[panel]\nheight = 41\n");
    assert_eq!(names(&tmp, USER), ["config.toml", "theme.toml"]);
    assert_eq!(names(&tmp, "dots/real.toml"), ["config.toml", "real.toml"]);
}

#[test]
fn the_missing_target_of_a_link_is_made() {
    let tmp = Tmp::new();
    tmp.write("home/.config/midgard/theme.toml", "");
    symlink(tmp.path("dots/real.toml"), tmp.path(USER)).unwrap();
    config(&tmp).edit("panel").set("height", 41).save().unwrap();
    assert!(tmp.path(USER).is_symlink());
    assert_eq!(read(&tmp, "dots/real.toml"), "[panel]\nheight = 41\n");
}

#[test]
fn a_failed_save_leaves_the_file_and_nothing_else() {
    let tmp = Tmp::new();
    // A file where the config folder should be.
    tmp.write("home/.config", "");
    let error = config(&tmp).edit("panel").set("height", 41).save();
    assert!(
        matches!(&error, Err(ConfigError::Write { path, .. }) if *path == tmp.path(USER)),
        "{error:?}"
    );

    let tmp = Tmp::new();
    tmp.write(USER, "[panel]\nheight = 40\n");
    fs::set_permissions(tmp.path(USER), fs::Permissions::from_mode(0o444)).unwrap();
    let error = config(&tmp).edit("panel").set("height", 41).save();
    assert!(matches!(error, Err(ConfigError::Write { .. })), "{error:?}");
    assert_eq!(read(&tmp, USER), "[panel]\nheight = 40\n");
    assert_eq!(names(&tmp, USER), ["config.toml"]);
}

#[test]
fn a_save_keeps_the_permissions() {
    let tmp = Tmp::new();
    tmp.write(USER, "[panel]\nheight = 40\n");
    for mode in [0o600, 0o664] {
        fs::set_permissions(tmp.path(USER), fs::Permissions::from_mode(mode)).unwrap();
        config(&tmp)
            .edit("panel")
            .set("height", mode)
            .save()
            .unwrap();
        let now = fs::metadata(tmp.path(USER)).unwrap().permissions().mode();
        assert_eq!(now & 0o777, mode);
    }
}

#[test]
fn a_save_that_makes_no_difference_does_not_write() {
    let tmp = Tmp::new();
    tmp.write(USER, "[panel]\nheight = 0x28\n");
    let inode = || fs::metadata(tmp.path(USER)).unwrap().ino();
    let before = inode();
    config(&tmp).edit("panel").set("height", 40).save().unwrap();
    assert_eq!(inode(), before);
    config(&tmp).edit("panel").set("height", 41).save().unwrap();
    // A new file took its place; nothing was written into the old one.
    assert_ne!(inode(), before);
}

#[test]
fn a_reader_never_sees_half_a_file() {
    let tmp = Tmp::new();
    let filler = format!("[z]\ntext = \"{}\"\n", "x".repeat(100_000));
    tmp.write(USER, format!("[panel]\nheight = 0\n{filler}"));
    let config = config(&tmp);
    let done = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let reader = scope.spawn(|| {
            let mut reads = 0;
            while !done.load(Ordering::Relaxed) || reads == 0 {
                assert!(read(&tmp, USER).ends_with(&filler));
                reads += 1;
            }
        });
        for height in 1..50 {
            config.edit("panel").set("height", height).save().unwrap();
        }
        done.store(true, Ordering::Relaxed);
        reader.join().unwrap();
    });
}

#[test]
fn saves_at_the_same_time_all_stay() {
    let tmp = Tmp::new();
    let config = config(&tmp);
    std::thread::scope(|scope| {
        for app in 0..8 {
            let config = &config;
            scope.spawn(move || {
                for key in 0..10 {
                    let (table, key) = (format!("app{app}"), format!("key{key}"));
                    config.edit(&table).set(&key, app).save().unwrap();
                }
            });
        }
    });
    for app in 0..8 {
        let table = config.load::<BTreeMap<String, i32>>(&format!("app{app}"));
        assert_eq!(table.settings.len(), 10, "app{app}");
    }
    assert_eq!(names(&tmp, USER), ["config.toml"]);
}

/// The dev-dependency turns on every feature for `cargo test`.
#[cfg(feature = "watch")]
#[test]
fn a_running_app_sees_a_save_as_one_change() {
    use crate::Event;
    use std::time::Duration;

    let tmp = Tmp::new();
    tmp.write(USER, "[panel]\nposition = \"top\"\n");
    let config = config(&tmp);
    let mut watcher = config.watch("panel", &config.load::<Panel>("panel"));
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    let mut next = |millis| {
        rt.block_on(async {
            tokio::time::timeout(Duration::from_millis(millis), watcher.next())
                .await
                .ok()
        })
    };
    let save = config
        .edit("panel")
        .set("position", "left")
        .set("height", 40);
    save.save().unwrap();
    let want = Panel {
        height: 40,
        ..panel("left")
    };
    match next(5000) {
        Some(Some(Event::Changed(got))) => assert_eq!(got, want),
        other => panic!("{other:?}"),
    }
    let more = next(400);
    assert!(more.is_none(), "{more:?}");
}
