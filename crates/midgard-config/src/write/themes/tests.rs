use std::os::unix::fs::{symlink, MetadataExt as _};

use midgard_theme::{Color, Loaded, Selection, SystemAppearance};

use super::*;
use crate::testing::Tmp;

const MINE: &str = "home/.config/midgard/themes/mine.toml";
const DATA: &str = "home/.local/share/midgard/themes/mine.toml";

/// With all theme folders in `tmp`, so that no test sees the real ones.
fn env(tmp: &Tmp) -> midgard_theme::paths::Env {
    midgard_theme::paths::Env {
        xdg_data_dirs: Some(tmp.path("share").into()),
        ..tmp.env()
    }
}

fn config(tmp: &Tmp) -> Config {
    Config::from_env(&env(tmp))
}

fn read(tmp: &Tmp, rel: &str) -> String {
    fs::read_to_string(tmp.path(rel)).unwrap()
}

/// Load a theme as an app does.
fn loaded(tmp: &Tmp, id: &str) -> Loaded {
    let selection = Selection {
        theme: id.into(),
        mode: midgard_theme::Preference::Fixed(Mode::Light),
        ..Selection::default()
    };
    let catalog = Catalog::discover_in(&env(tmp));
    midgard_theme::load_with(&catalog, &selection, &SystemAppearance::default())
}

fn theme(tmp: &Tmp, id: &str) -> Theme {
    let loaded = loaded(tmp, id);
    assert!(loaded.error.is_none(), "{:?}", loaded.error);
    loaded.theme
}

fn child(id: &str, extends: &str) -> String {
    format!("schema = 2\nid = \"{id}\"\nname = \"A\"\nextends = \"{extends}\"\n")
}

/// The save is refused with an error for `key`, and the file stays.
#[track_caller]
fn check_refused(tmp: &Tmp, edit: ThemeEdit, key: &str) {
    let before = read(tmp, MINE);
    let error = edit.save().unwrap_err();
    assert!(
        matches!(&error, ConfigError::Change { path, key: k, .. }
            if *path == tmp.path(MINE) && k == key),
        "{key}: {error:?}"
    );
    assert_eq!(read(tmp, MINE), before);
}

#[test]
fn a_new_theme_loads_and_is_in_the_catalog() {
    let tmp = Tmp::new();
    let focus = Color::rgba(0x3D, 0x6A, 0x8F, 0x80);
    config(&tmp)
        .create_theme("mine", "My \"own\"", "index")
        .set("grounds.light.interaction.focus", focus)
        .set("geometry.radius.control", 6)
        .save()
        .unwrap();
    assert_eq!(
        read(&tmp, MINE),
        "schema = 2\nid = \"mine\"\nname = 'My \"own\"'\nextends = \"index\"\n\n[grounds.light.interaction]\nfocus = \"#3d6a8f80\"\n\n[geometry.radius]\ncontrol = 6\n"
    );
    let catalog = Catalog::discover_in(&env(&tmp));
    assert!(catalog.ids().any(|id| id == "mine"));
    assert_eq!(catalog.extends("mine").as_deref(), Some("index"));
    let mine = theme(&tmp, "mine");
    let index = Theme::index(Mode::Light);
    assert_eq!(mine.name, "My \"own\"");
    assert_eq!(mine.window.interaction.focus, focus);
    assert_eq!(mine.geometry.radius.control, 6.0);
    assert_eq!(mine.window.text, index.window.text);
}

#[test]
fn a_change_touches_only_the_given_keys() {
    let tmp = Tmp::new();
    let text = "# my look\r\nschema=2\r\nextends = 'classic' # warm\r\nid = \"mine\"\r\n\r\n[type.body]\r\nsize   = 15 # big\r\nweight = 500\r\n\r\n# later\r\n[geometry]\r\nradius = { row = 3, tile = 4 }\r\n";
    tmp.write(MINE, text);
    config(&tmp)
        .edit_theme("mine")
        .set("type.body.size", 14.5)
        .remove("type.body.weight")
        .remove("geometry.radius.row")
        .set("name", "Mine")
        .save()
        .unwrap();
    let want = text
        .replace("size   = 15", "size   = 14.5")
        .replace("weight = 500\r\n", "")
        .replace("row = 3, ", "")
        .replace("\"mine\"\r\n", "\"mine\"\r\nname = \"Mine\"\r\n");
    assert_eq!(read(&tmp, MINE), want);
}

#[test]
fn a_removed_value_is_the_one_of_the_base_again() {
    let tmp = Tmp::new();
    let config = config(&tmp);
    let base = Theme::index(Mode::Light).window.text.primary;
    let key = "grounds.light.text.primary";
    let edit = config.create_theme("mine", "Mine", "index");
    edit.set(key, "#102030").save().unwrap();
    assert_ne!(theme(&tmp, "mine").window.text.primary, base);
    config.edit_theme("mine").remove(key).save().unwrap();
    assert_eq!(theme(&tmp, "mine").window.text.primary, base);
}

#[test]
fn a_save_that_makes_no_difference_does_not_write() {
    let tmp = Tmp::new();
    tmp.write(MINE, child("mine", "index"));
    let inode = || fs::metadata(tmp.path(MINE)).unwrap().ino();
    let before = inode();
    let config = config(&tmp);
    let edit = config.edit_theme("mine").set("name", "A");
    edit.remove("type.body.size").save().unwrap();
    assert_eq!(inode(), before);
}

#[test]
fn an_id_that_is_none_is_refused() {
    let tmp = Tmp::new();
    let config = config(&tmp);
    for id in [
        "", ".", "..", "../x", "a/b", "/tmp/x", ".x", "a.b", "a\0", "Mine", "é", "a b",
    ] {
        for edit in [config.create_theme(id, "x", "index"), config.edit_theme(id)] {
            let error = edit.set("name", "y").save();
            assert!(
                matches!(&error, Err(ConfigError::InvalidThemeId { id: i }) if i == id),
                "{id:?}: {error:?}"
            );
        }
    }
    assert!(!tmp.path("home").exists());
}

#[test]
fn a_new_theme_does_not_take_the_id_of_another() {
    let tmp = Tmp::new();
    tmp.write(MINE, child("mine", "index"));
    tmp.write(&DATA.replace("mine", "data"), child("data", "index"));
    tmp.write("share/midgard/themes/system.toml", child("system", "index"));
    // Not in the catalog, but in the way.
    symlink("nowhere", tmp.path(&MINE.replace("mine", "link"))).unwrap();
    fs::create_dir(tmp.path(&MINE.replace("mine", "folder"))).unwrap();
    for id in [
        "mine", "data", "system", "index", "classic", "link", "folder",
    ] {
        let error = config(&tmp).create_theme(id, "x", "index").save();
        assert!(
            matches!(&error, Err(ConfigError::ThemeExists { id: i }) if i == id),
            "{id}: {error:?}"
        );
    }
    assert_eq!(read(&tmp, MINE), child("mine", "index"));
    assert!(!tmp.path(&MINE.replace("mine", "data")).exists());
}

#[test]
fn only_a_theme_of_the_user_is_changed() {
    let tmp = Tmp::new();
    tmp.write(DATA, child("mine", "index"));
    // Files that the catalog ignores.
    tmp.write(&MINE.replace("mine", "index"), child("index", "classic"));
    for id in ["mine", "index", "classic", "missing"] {
        let error = config(&tmp).edit_theme(id).set("name", "B").save();
        assert!(
            matches!(&error, Err(ConfigError::NoUserTheme { id: i }) if i == id),
            "{id}: {error:?}"
        );
    }
    assert_eq!(read(&tmp, DATA), child("mine", "index"));
    assert!(!tmp.path(MINE).exists());

    let system = Config::system_from_env(&env(&tmp));
    for edit in [
        system.edit_theme("mine").set("name", "B"),
        system.create_theme("other", "B", "index"),
    ] {
        let error = edit.save();
        assert!(matches!(error, Err(ConfigError::NoUserFile)), "{error:?}");
    }
}

#[test]
fn a_link_stays_and_its_target_is_updated() {
    let tmp = Tmp::new();
    tmp.write("dots/real.toml", child("mine", "index"));
    tmp.write(&MINE.replace("mine", "other"), "");
    symlink("../../../../dots/real.toml", tmp.path(MINE)).unwrap();
    let config = config(&tmp);
    let edit = config.edit_theme("mine").set("name", "B");
    edit.save().unwrap();
    assert!(tmp.path(MINE).is_symlink());
    let want = child("mine", "index").replace("\"A\"", "\"B\"");
    assert_eq!(read(&tmp, "dots/real.toml"), want);
    assert_eq!(theme(&tmp, "mine").name, "B");
}

#[test]
fn a_link_into_a_data_folder_is_not_followed() {
    let tmp = Tmp::new();
    tmp.write(DATA, child("mine", "index"));
    tmp.write(&MINE.replace("mine", "other"), "");
    symlink(tmp.path(DATA), tmp.path(MINE)).unwrap();
    let error = config(&tmp).edit_theme("mine").set("name", "B").save();
    assert!(
        matches!(&error, Err(ConfigError::Write { path, .. }) if *path == tmp.path(MINE)),
        "{error:?}"
    );
    assert_eq!(read(&tmp, DATA), child("mine", "index"));

    // The whole folder is a link.
    fs::remove_dir_all(tmp.path("home/.config/midgard/themes")).unwrap();
    let themes = tmp.path("home/.config/midgard/themes");
    symlink(tmp.path(DATA).parent().unwrap(), themes).unwrap();
    for edit in [
        config(&tmp).edit_theme("mine").set("name", "B"),
        config(&tmp).create_theme("new", "B", "index"),
    ] {
        let error = edit.save();
        assert!(matches!(error, Err(ConfigError::Write { .. })), "{error:?}");
    }
    assert_eq!(read(&tmp, DATA), child("mine", "index"));
}

#[test]
fn a_change_that_the_theme_would_not_load_with_is_refused() {
    let tmp = Tmp::new();
    let own = "[palette]\nown = \"#112233\"\n\n[grounds.light.text]\nprimary = \"@own\"\n";
    tmp.write(MINE, child("mine", "index") + "\n" + own);
    tmp.write(&MINE.replace("mine", "child"), child("child", "index"));
    let config = config(&tmp);
    let edit = || config.edit_theme("mine").set("name", "B");
    for (key, edit) in [
        (
            "grounds.dark.text.primary",
            edit().set("grounds.dark.text.primary", "red"),
        ),
        (
            "grounds.dark.text.primary",
            edit().set("grounds.dark.text.primary", "@gone"),
        ),
        ("type.body.size", edit().set("type.body.size", 0)),
        ("type.body.size", edit().set("type.body.size", "big")),
        ("modes.dark.shell", edit().set("modes.dark.shell", "gone")),
        ("palette.own", edit().remove("palette.own")),
        ("id", edit().set("id", "other")),
        ("id", edit().remove("id")),
        ("schema", edit().set("schema", 3)),
        ("schema", edit().remove("schema")),
        ("extends", edit().remove("extends")),
        ("extends", edit().set("extends", "missing")),
        ("extends", edit().set("extends", "mine")),
        // One level only.
        ("extends", edit().set("extends", "child")),
        ("not a key", edit().set("not a key", 1)),
        ("name.short", edit().set("name.short", "x")),
        // Two mistakes: the loader names one.
        (
            "type.body.size",
            edit().set("type.body.size", 0).set("type.bar.size", 0),
        ),
    ] {
        check_refused(&tmp, edit, key);
    }
}

#[test]
fn a_mistake_in_a_key_is_an_error_that_names_it() {
    let tmp = Tmp::new();
    tmp.write(MINE, child("mine", "index"));
    let config = config(&tmp);
    for key in [
        "nmae",
        "grounds.light.text.primry",
        "grounds.light.txt.primary",
        "grounds.lihgt.text.primary",
        "terminals.lihgt.cursor",
        "geometry.radius.contrl",
        "motion.hover.travel",
    ] {
        check_refused(&tmp, config.edit_theme("mine").set(key, "#112233"), key);
        check_refused(&tmp, config.edit_theme("mine").remove(key), key);
    }
    let value = toml::toml! { primry = "#112233" };
    let edit = config.edit_theme("mine").set("grounds.light.text", value);
    check_refused(&tmp, edit, "grounds.light.text");
}

#[test]
fn a_key_of_a_newer_version_can_be_removed() {
    let tmp = Tmp::new();
    tmp.write(MINE, child("mine", "index") + "glow = 1\n");
    let saved = config(&tmp).edit_theme("mine").remove("glow").save();
    assert_eq!(read(&tmp, MINE), child("mine", "index"));
    assert!(saved.is_ok(), "{saved:?}");
}

#[test]
fn a_new_ground_that_a_mode_uses_is_no_mistake() {
    let tmp = Tmp::new();
    config(&tmp)
        .create_theme("mine", "Mine", "index")
        .set("grounds.dusk.extends", "dim")
        .set("grounds.dim.surface.base", "#223344")
        .set("modes.light.shell", "light")
        .save()
        .unwrap_err();
    let base = Color::rgb(0x22, 0x33, 0x44);
    config(&tmp)
        .create_theme("mine", "Mine", "index")
        .set("grounds.dusk.extends", "light")
        .set("grounds.dusk.surface.base", base)
        .set("modes.light.shell", "dusk")
        .save()
        .unwrap();
    assert_eq!(theme(&tmp, "mine").shell.surface.base, base);
}

#[test]
fn a_new_theme_with_a_base_that_does_not_load_is_not_made() {
    let tmp = Tmp::new();
    let config = config(&tmp);
    for extends in ["missing", "mine", "../x", ""] {
        let error = config.create_theme("mine", "Mine", extends).save();
        assert!(
            matches!(&error, Err(ConfigError::Change { key, .. }) if key == "extends"),
            "{extends}: {error:?}"
        );
    }
    assert!(!tmp.path("home").exists());
    for (id, text) in [
        ("child", child("child", "index")),
        ("v1", "name = \"x\"\n".into()),
        ("syntax", "= 1".into()),
        ("other-id", child("x", "index")),
    ] {
        tmp.write(&DATA.replace("mine", id), text);
        let error = config.create_theme("mine", "Mine", id).save();
        assert!(
            matches!(&error, Err(ConfigError::Change { key, .. }) if key == "extends"),
            "{id}: {error:?}"
        );
    }
    assert!(!tmp.path(MINE).exists());
}

#[test]
fn a_theme_that_does_not_load_can_be_repaired() {
    let tmp = Tmp::new();
    tmp.write(MINE, child("mine", "gone") + "\n[type.body]\nsize = 0\n");
    let config = config(&tmp);
    let edit = || config.edit_theme("mine").set("extends", "classic");
    check_refused(&tmp, edit(), "type.body.size");
    edit().remove("type.body.size").save().unwrap();
    theme(&tmp, "mine");
}

#[test]
fn contrast_warnings_come_back_and_do_not_refuse() {
    let tmp = Tmp::new();
    let config = config(&tmp);
    let edit = config.create_theme("mine", "Mine", "index");
    let saved = edit.set("grounds.dark.text.primary", "#222222").save();
    // Also for the mode that is not in use.
    let warnings = saved.unwrap().warnings;
    assert!(
        warnings.iter().any(
            |w| matches!(w, Warning::Rule { mode: Mode::Dark, subject, .. }
            if subject.contains("text.primary"))
        ),
        "{warnings:?}"
    );
    theme(&tmp, "mine");
}

#[test]
fn a_file_that_does_not_parse_is_left_alone() {
    let tmp = Tmp::new();
    let broken = "schema = 2\nid = \"mine\"\nname = = 3\n";
    tmp.write(MINE, broken);
    let error = config(&tmp).edit_theme("mine").set("name", "B").save();
    assert!(
        matches!(&error, Err(ConfigError::Syntax { path, line: 3, .. }) if *path == tmp.path(MINE)),
        "{error:?}"
    );
    assert_eq!(read(&tmp, MINE), broken);
}

#[test]
fn a_save_replaces_the_file_in_one_step() {
    let tmp = Tmp::new();
    tmp.write(MINE, child("mine", "index"));
    let mut old = fs::File::open(tmp.path(MINE)).unwrap();
    let config = config(&tmp);
    let edit = config.edit_theme("mine").set("name", "B");
    edit.save().unwrap();
    // Who has the old file open still reads all of it.
    assert_eq!(
        io::read_to_string(&mut old).unwrap(),
        child("mine", "index")
    );
    let folder = fs::read_dir(tmp.path(MINE).parent().unwrap()).unwrap();
    assert_eq!(folder.count(), 1);
}

#[test]
fn saves_at_the_same_time_all_stay() {
    let tmp = Tmp::new();
    let config = config(&tmp);
    let made = std::thread::scope(|scope| {
        let create = |_| scope.spawn(|| config.create_theme("mine", "A", "index").save());
        let threads: Vec<_> = (0..8).map(create).collect();
        let results = threads.into_iter().map(|t| t.join().unwrap());
        results.filter(Result::is_ok).count()
    });
    assert_eq!(made, 1);
    let keys = [
        "control", "row", "checkbox", "knob", "tile", "inset", "card",
    ];
    std::thread::scope(|scope| {
        for key in keys {
            let config = &config;
            scope.spawn(move || {
                let edit = config.edit_theme("mine");
                edit.set(&format!("geometry.radius.{key}"), 7)
                    .save()
                    .unwrap();
            });
        }
    });
    let text = table(&read(&tmp, MINE));
    assert_eq!(
        text["geometry"]["radius"].as_table().unwrap().len(),
        keys.len()
    );
}
