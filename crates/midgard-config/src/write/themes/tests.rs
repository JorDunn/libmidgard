use std::os::unix::fs::{symlink, MetadataExt as _};

use midgard_theme::{Color, Loaded, Selection, SystemAppearance};

use super::*;
use crate::testing::{in_time, Tmp};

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

/// Every way for the user's file and a theme in a data folder to be one file.
#[test]
fn a_save_never_changes_what_a_data_folder_shows() {
    const THEMES: &str = "home/.config/midgard/themes";
    const DATA_THEMES: &str = "home/.local/share/midgard/themes";
    let real = "dots/real.toml";
    for (name, links) in [
        ("through a data theme", &[(MINE, DATA), (DATA, real)][..]),
        (
            "through a data theme, by relative links",
            &[
                (MINE, "../../../.local/share/midgard/themes/mine.toml"),
                (DATA, "../../../../../dots/real.toml"),
            ],
        ),
        (
            "through a folder that leads into the data folder",
            &[("way", DATA_THEMES), (MINE, "way/mine.toml"), (DATA, real)],
        ),
        (
            "through a folder link inside the data folder",
            &[
                ("home/.local/share/midgard/themes/way", "dots"),
                (MINE, "home/.local/share/midgard/themes/way/real.toml"),
            ],
        ),
        ("the whole folder", &[(THEMES, DATA_THEMES), (DATA, real)]),
        (
            "the data folder leads here",
            &[(DATA_THEMES, "dots"), (MINE, real)],
        ),
        (
            "the data theme leads to the same file",
            &[(MINE, real), (DATA, real)],
        ),
        ("the data theme leads here", &[(DATA, MINE), (MINE, real)]),
    ] {
        let tmp = Tmp::new();
        tmp.write(real, child("mine", "index"));
        for (link, target) in links {
            let link = tmp.path(link);
            fs::create_dir_all(link.parent().unwrap()).unwrap();
            let target = match target.strip_prefix("../") {
                Some(_) => target.into(),
                None => tmp.path(target),
            };
            symlink(target, link).unwrap();
        }
        let error = config(&tmp).edit_theme("mine").set("name", "B").save();
        assert!(
            matches!(&error, Err(ConfigError::Write { path, .. }) if *path == tmp.path(MINE)),
            "{name}: {error:?}"
        );
        assert_eq!(read(&tmp, real), child("mine", "index"), "{name}");
    }
}

#[test]
fn a_new_theme_does_not_appear_in_a_data_folder() {
    let tmp = Tmp::new();
    let link = tmp.path(&DATA.replace("mine", "other"));
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    symlink(tmp.path(MINE), link).unwrap();
    let error = config(&tmp).create_theme("mine", "Mine", "index").save();
    assert!(matches!(error, Err(ConfigError::Write { .. })), "{error:?}");
    assert!(!tmp.path("home/.config").exists());
}

#[test]
fn a_link_to_a_folder_of_dotfiles_is_followed() {
    let tmp = Tmp::new();
    tmp.write("dots/themes/mine.toml", child("mine", "index"));
    // Other data themes, one of them a link, are not in the way.
    tmp.write(&DATA.replace("mine", "a"), child("a", "index"));
    symlink("a.toml", tmp.path(&DATA.replace("mine", "b"))).unwrap();
    symlink("loop.toml", tmp.path(&DATA.replace("mine", "loop"))).unwrap();
    fs::create_dir_all(tmp.path("home/.config/midgard")).unwrap();
    symlink(
        "../../../dots/themes",
        tmp.path("home/.config/midgard/themes"),
    )
    .unwrap();
    let config = config(&tmp);
    config.edit_theme("mine").set("name", "B").save().unwrap();
    config.create_theme("new", "New", "index").save().unwrap();
    assert!(tmp.path("home/.config/midgard/themes").is_symlink());
    assert_eq!(theme(&tmp, "mine").name, "B");
    assert_eq!(theme(&tmp, "new").name, "New");
    assert!(tmp.path("dots/themes/new.toml").is_file());
}

/// The links lead to `dots/mine.toml` only when what the system refuses is
/// ignored. The system opens none of them, so no app shows such a theme.
#[test]
fn a_save_through_a_link_that_the_system_cannot_open_changes_nothing() {
    const THEMES: &str = "home/.config/midgard/themes";
    for (link, target) in [
        (MINE, "dots/mine.toml/"),
        (MINE, "dots/mine.toml/."),
        (MINE, "dots/mine.toml/../mine.toml"),
        (MINE, "nope/../dots/mine.toml"),
        (MINE, "dots/to-file/../mine.toml"),
        (MINE, "nope/../dots/new.toml"),
        (THEMES, "nope/../dots"),
        (THEMES, "dots/mine.toml/.."),
        (THEMES, "dots/to-file/.."),
        (THEMES, "dots/mine.toml"),
    ] {
        let tmp = Tmp::new();
        tmp.write("dots/mine.toml", child("mine", "index"));
        symlink("mine.toml", tmp.path("dots/to-file")).unwrap();
        let link = tmp.path(link);
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        symlink(tmp.path(target), link).unwrap();
        assert!(fs::metadata(tmp.path(MINE)).is_err(), "{target}");
        for edit in [
            config(&tmp).edit_theme("mine").set("name", "B"),
            config(&tmp).create_theme("mine", "B", "index"),
        ] {
            let error = edit.save();
            assert!(
                matches!(&error, Err(ConfigError::Write { path, .. }) if *path == tmp.path(MINE)),
                "{target}: {error:?}"
            );
            assert_eq!(read(&tmp, "dots/mine.toml"), child("mine", "index"));
            let count = fs::read_dir(tmp.path("dots")).unwrap().count();
            assert_eq!(count, 2, "{target}");
            assert!(!tmp.path("nope").exists(), "{target}");
        }
    }
}

#[test]
fn a_link_to_a_themes_folder_that_is_not_there_yet_is_followed() {
    for target in ["dots/new", "dots/new/", "dots/sub/../new"] {
        let tmp = Tmp::new();
        fs::create_dir_all(tmp.path("dots/sub")).unwrap();
        fs::create_dir_all(tmp.path("home/.config/midgard")).unwrap();
        symlink(tmp.path(target), tmp.path("home/.config/midgard/themes")).unwrap();
        let config = config(&tmp);
        config.create_theme("mine", "A", "index").save().unwrap();
        config.edit_theme("mine").set("name", "B").save().unwrap();
        assert!(tmp.path("dots/new/mine.toml").is_file(), "{target}");
        assert_eq!(theme(&tmp, "mine").name, "B", "{target}");
    }
}

/// With `XDG_CONFIG_HOME` and `XDG_DATA_HOME` set to the same folder.
#[test]
fn a_data_folder_that_is_the_users_own_folder_is_not_in_the_way() {
    let tmp = Tmp::new();
    let env = midgard_theme::paths::Env {
        xdg_config_home: Some(tmp.path("same").into()),
        xdg_data_home: Some(tmp.path("same").into()),
        ..env(&tmp)
    };
    let config = Config::from_env(&env);
    config.create_theme("mine", "A", "index").save().unwrap();
    config.edit_theme("mine").set("name", "B").save().unwrap();
    let text = read(&tmp, "same/midgard/themes/mine.toml");
    assert!(text.contains("name = \"B\""), "{text}");

    // The other data folders still count, and the error names the one.
    let share = tmp.path("share/midgard/themes");
    fs::create_dir_all(&share).unwrap();
    symlink(
        tmp.path("same/midgard/themes/mine.toml"),
        share.join("b.toml"),
    )
    .unwrap();
    let error = config.edit_theme("mine").set("name", "C").save();
    let message = error.unwrap_err().to_string();
    assert!(message.contains(share.to_str().unwrap()), "{message}");
}

#[test]
fn links_in_a_circle_are_an_error() {
    let tmp = Tmp::new();
    tmp.write(&MINE.replace("mine", "a"), "");
    symlink("b.toml", tmp.path(MINE)).unwrap();
    symlink("mine.toml", tmp.path(&MINE.replace("mine", "b"))).unwrap();
    let error = config(&tmp).edit_theme("mine").set("name", "B").save();
    assert!(error.is_err());
    assert!(tmp.path(MINE).is_symlink());

    let tmp = Tmp::new();
    fs::create_dir_all(tmp.path("home/.config/midgard")).unwrap();
    symlink("themes", tmp.path("home/.config/midgard/themes")).unwrap();
    let error = config(&tmp).create_theme("mine", "Mine", "index").save();
    assert!(matches!(error, Err(ConfigError::Write { .. })), "{error:?}");
}

/// The file was already wrong, so the changes are not the cause.
#[test]
fn an_old_mistake_is_named_and_not_the_change() {
    for (old, key) in [
        ("[type.body]\nsize = \"big\"\n", "type.body.size"),
        ("[type.body]\nsize = 0\n", "type.body.size"),
        ("[motion]\nhover = 3\n", "motion.hover"),
        (
            "[grounds.light.elevation.overlay]\nshadow = 3\n",
            "grounds.light.elevation.overlay.shadow",
        ),
        ("[families]\nui = 3\n", "families.ui"),
    ] {
        let tmp = Tmp::new();
        tmp.write(MINE, child("mine", "index") + old);
        let config = config(&tmp);
        let edit = || config.edit_theme("mine");
        let radius = "geometry.radius.control";
        check_refused(&tmp, edit(), key);
        check_refused(&tmp, edit().set("name", "B"), key);
        check_refused(&tmp, edit().set("name", "B").set(radius, 2), key);
    }
}

/// The base does not load either, but the mistake to name is in this file.
#[test]
fn a_mistake_in_the_file_is_named_before_one_in_its_base() {
    let tmp = Tmp::new();
    tmp.write(&DATA.replace("mine", "v1"), "name = \"x\"\n");
    let config = config(&tmp);
    let good = child("mine", "v1");
    for (text, key) in [
        (good.replace("schema = 2\n", ""), "schema"),
        (good.replace("\"mine\"", "\"other\""), "id"),
        (good, "extends"),
    ] {
        tmp.write(MINE, text);
        check_refused(&tmp, config.edit_theme("mine").set("name", "B"), key);
    }
    // The base has the mistake in its `id`; this file has a good one.
    tmp.write(&DATA.replace("mine", "bad"), "schema = 2\nid = 3\n");
    tmp.write(MINE, child("mine", "bad"));
    check_refused(&tmp, config.edit_theme("mine").set("name", "B"), "extends");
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

/// A line under 1 px high comes from two values. The save names the one that
/// was changed, and the shared line height when neither was.
#[test]
fn a_change_to_a_line_under_1_px_names_its_key() {
    const LINE: &str = "type.metrics.line_height";
    let tmp = Tmp::new();
    let config = config(&tmp);
    let error = config
        .create_theme("mine", "A", "index")
        .set(LINE, 0.07)
        .save()
        .unwrap_err();
    assert!(
        matches!(&error, ConfigError::Change { key, .. } if key == LINE),
        "{error:?}"
    );

    tmp.write(MINE, child("mine", "index"));
    check_refused(&tmp, config.edit_theme("mine").set(LINE, 0.07), LINE);
    // Low lines that this size of the body still allows.
    config.edit_theme("mine").set(LINE, 0.5).save().unwrap();
    check_refused(
        &tmp,
        config.edit_theme("mine").set("type.body.size", 1),
        "type.body.size",
    );
    // Too low already, so no change is at fault.
    tmp.write(
        MINE,
        child("mine", "index") + "[type.metrics]\nline_height = 0.07\n",
    );
    check_refused(&tmp, config.edit_theme("mine").set("name", "B"), LINE);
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

/// What is checked under the lock is the path that is then written.
#[test]
fn a_link_that_changes_during_a_save_stops_it() {
    let tmp = Tmp::new();
    tmp.write("dots/a.toml", child("mine", "index"));
    tmp.write("dots/b.toml", child("mine", "index"));
    tmp.write(&MINE.replace("mine", "other"), "");
    symlink(tmp.path("dots/a.toml"), tmp.path(MINE)).unwrap();
    let place = Place::lock(&tmp.path(MINE)).unwrap();
    let config = config(&tmp);
    let edit = config.edit_theme("mine").set("name", "B");
    let result = || edit.result(&tmp.path(MINE), Some(place.file()));
    assert!(result().is_ok());
    fs::remove_file(tmp.path(MINE)).unwrap();
    symlink(tmp.path("dots/b.toml"), tmp.path(MINE)).unwrap();
    assert!(matches!(result(), Err(ConfigError::Write { .. })));
}

/// A shadow that the user wrote as a table of its own.
#[test]
fn a_table_of_a_theme_is_changed_and_removed() {
    let tmp = Tmp::new();
    let head = "schema = 2\nid = \"mine\"\nname = \"Mine\"\nextends = \"index\"\n";
    let table = "\n[grounds.light.elevation.overlay.shadow]\ncolor = \"#000000FF\" # ink\ny = 4\nblur = 8\n";
    tmp.write(
        "home/.config/midgard/themes/mine.toml",
        format!("{head}{table}"),
    );
    let config = config(&tmp);
    let shadow = toml::toml! {
        color = "#000000FF"
        y = 6
        blur = 8
    };
    config
        .edit_theme("mine")
        .set("grounds.light.elevation.overlay.shadow", shadow)
        .save()
        .unwrap();
    let file =
        || std::fs::read_to_string(tmp.path("home/.config/midgard/themes/mine.toml")).unwrap();
    assert_eq!(file(), format!("{head}{table}").replace("y = 4", "y = 6"));
    config
        .edit_theme("mine")
        .remove("grounds.light.elevation.overlay.shadow")
        .save()
        .unwrap();
    assert_eq!(file(), format!("{head}\n# ink\n"));
}

#[test]
fn a_named_pipe_in_the_place_of_a_theme_is_an_error_not_a_wait() {
    let tmp = Tmp::new();
    let pipe = tmp.pipe(MINE);
    let config = config(&tmp);
    let error = in_time(&pipe, move || {
        config.edit_theme("mine").set("name", "Mine").save()
    })
    .unwrap_err();
    assert!(
        matches!(&error, ConfigError::Read { path, .. } if *path == pipe),
        "{error:?}"
    );
}
