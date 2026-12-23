use std::os::unix::fs::symlink;
use std::time::Duration;

use super::*;
use crate::testing::{panel, Panel, Tmp};

const USER: &str = "home/.config/midgard/config.toml";
const SYSTEM: &str = "etc/midgard/config.toml";
const BOTTOM: &str = "[panel]\nposition = \"bottom\"\n";
const LEFT: &str = "[panel]\nposition = \"left\"\n";

/// How long a test waits for an event it expects.
const EXPECT: Duration = Duration::from_secs(5);
/// How long a test listens to prove that no event comes: past the debounce.
const QUIET: Duration = Duration::from_millis(300);

/// A running app: its watcher, and a runtime to wait on it.
struct App {
    watcher: Watcher<Panel>,
    rt: tokio::runtime::Runtime,
}

impl App {
    fn start(tmp: &Tmp) -> App {
        let config = Config::from_env(&tmp.env());
        App::start_from(&config, &config.load("panel"))
    }

    fn start_from(config: &Config, loaded: &Loaded<Panel>) -> App {
        App {
            watcher: config.watch("panel", loaded),
            rt: tokio::runtime::Builder::new_current_thread()
                .enable_time()
                .build()
                .unwrap(),
        }
    }

    fn wait(&mut self, time: Duration) -> Option<Event<Panel>> {
        self.rt.block_on(async {
            tokio::time::timeout(time, self.watcher.next())
                .await
                .ok()
                .map(|event| event.expect("the watcher ended"))
        })
    }

    #[track_caller]
    fn expect_change(&mut self, want: &Panel) {
        match self.wait(EXPECT) {
            Some(Event::Changed(got)) => assert_eq!(&got, want),
            other => panic!("expected {want:?}, got {other:?}"),
        }
    }

    #[track_caller]
    fn expect_quiet(&mut self) {
        let event = self.wait(QUIET);
        assert!(event.is_none(), "{event:?}");
    }
}

// What counts as a change. No watcher here, so nothing to wait for.

fn follower(tmp: &Tmp) -> Follower<Panel> {
    let config = Config::from_env(&tmp.env());
    Follower::new(&config, "panel", &config.load("panel"))
}

#[track_caller]
fn changed(event: Option<Event<Panel>>) -> Panel {
    match event {
        Some(Event::Changed(settings)) => settings,
        other => panic!("expected a change, got {other:?}"),
    }
}

#[test]
fn only_a_change_to_the_apps_own_table_counts() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let mut f = follower(&tmp);
    assert!(f.reload().is_none());
    tmp.write(USER, format!("# hello\n[launcher]\ncolumns = 5\n{BOTTOM}"));
    assert!(f.reload().is_none());
    tmp.write(USER, format!("[launcher]\ncolumns = 6\n{LEFT}"));
    assert_eq!(changed(f.reload()), panel("left"));
    assert!(f.reload().is_none());
}

#[test]
fn a_broken_file_keeps_the_last_good_settings_and_is_reported_once() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let mut f = follower(&tmp);
    tmp.write(USER, "[panel]\nposition = \n");
    let event = f.reload();
    assert!(
        matches!(
            event,
            Some(Event::Error(ConfigError::Syntax { line: 2, .. }))
        ),
        "{event:?}"
    );
    assert!(f.reload().is_none());
    // The app still has "bottom", so putting it back changes nothing.
    tmp.write(USER, BOTTOM);
    assert!(f.reload().is_none());
    // The same mistake again is a new one.
    tmp.write(USER, "[panel]\nposition = \n");
    assert!(matches!(f.reload(), Some(Event::Error(_))));
}

#[test]
fn a_bad_value_counts_only_in_the_apps_own_table() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let mut f = follower(&tmp);
    tmp.write(USER, format!("[launcher]\nheight = \"tall\"\n{BOTTOM}"));
    assert!(f.reload().is_none());
    tmp.write(USER, "[panel]\nheight = \"tall\"\n");
    let event = f.reload();
    assert!(
        matches!(
            event,
            Some(Event::Error(ConfigError::Value { line: 2, .. }))
        ),
        "{event:?}"
    );
}

#[test]
fn an_error_from_the_start_is_not_repeated() {
    let tmp = Tmp::new();
    tmp.write(USER, "[panel\n");
    let mut f = follower(&tmp);
    assert!(f.reload().is_none());
    tmp.write(USER, BOTTOM);
    assert_eq!(changed(f.reload()), panel("bottom"));
}

#[test]
fn removing_the_user_file_goes_back_to_the_system_file() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    tmp.write(SYSTEM, LEFT);
    let mut f = follower(&tmp);
    std::fs::remove_file(tmp.path(USER)).unwrap();
    assert_eq!(changed(f.reload()), panel("left"));
}

// Seeing the change on disk.

#[test]
fn a_file_renamed_into_place_is_seen_every_time() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let mut app = App::start(&tmp);
    tmp.save_atomic(USER, LEFT);
    app.expect_change(&panel("left"));
    tmp.save_atomic(USER, BOTTOM);
    app.expect_change(&panel("bottom"));
}

#[test]
fn a_file_written_in_place_is_seen() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let mut app = App::start(&tmp);
    tmp.write(USER, LEFT);
    app.expect_change(&panel("left"));
}

#[test]
fn another_apps_change_is_not_reported() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let mut app = App::start(&tmp);
    tmp.save_atomic(USER, &format!("[launcher]\ncolumns = 5\n{BOTTOM}"));
    app.expect_quiet();
    tmp.save_atomic(USER, LEFT);
    app.expect_change(&panel("left"));
}

#[test]
fn a_mistake_and_then_a_fix_are_seen() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let mut app = App::start(&tmp);
    tmp.save_atomic(USER, "[panel\n");
    let event = app.wait(EXPECT);
    assert!(
        matches!(event, Some(Event::Error(ConfigError::Syntax { .. }))),
        "{event:?}"
    );
    tmp.save_atomic(USER, LEFT);
    app.expect_change(&panel("left"));
}

#[test]
fn a_file_made_in_an_existing_folder_is_seen() {
    let tmp = Tmp::new();
    std::fs::create_dir_all(tmp.path("home/.config/midgard")).unwrap();
    let mut app = App::start(&tmp);
    tmp.write(USER, BOTTOM);
    app.expect_change(&panel("bottom"));
}

#[test]
fn several_missing_folders_made_at_once_are_seen() {
    let tmp = Tmp::new();
    // Not even `home` exists.
    let mut app = App::start(&tmp);
    tmp.write(USER, BOTTOM);
    app.expect_change(&panel("bottom"));
    // The watch moved to the folder itself.
    tmp.save_atomic(USER, LEFT);
    app.expect_change(&panel("left"));
}

#[test]
fn missing_folders_made_one_at_a_time_are_seen() {
    let tmp = Tmp::new();
    let mut app = App::start(&tmp);
    for dir in ["home", "home/.config", "home/.config/midgard"] {
        std::fs::create_dir(tmp.path(dir)).unwrap();
        app.expect_quiet(); // long enough for the watch to move down
    }
    tmp.write(USER, BOTTOM);
    app.expect_change(&panel("bottom"));
}

#[test]
fn a_full_folder_moved_into_place_is_seen() {
    let tmp = Tmp::new();
    tmp.write("ready/.config/midgard/config.toml", BOTTOM);
    let mut app = App::start(&tmp);
    std::fs::rename(tmp.path("ready"), tmp.path("home")).unwrap();
    app.expect_change(&panel("bottom"));
}

#[test]
fn a_folder_deleted_and_made_again_is_followed() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let mut app = App::start(&tmp);
    std::fs::remove_dir_all(tmp.path("home")).unwrap();
    app.expect_change(&Panel::default());
    tmp.write(USER, LEFT);
    app.expect_change(&panel("left"));
    // At once, so that the watcher sees only the new folder.
    std::fs::remove_dir_all(tmp.path("home/.config/midgard")).unwrap();
    tmp.write(USER, BOTTOM);
    app.expect_change(&panel("bottom"));
    tmp.save_atomic(USER, LEFT);
    app.expect_change(&panel("left"));
}

#[test]
fn a_folder_moved_away_is_followed_no_longer() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let mut app = App::start(&tmp);
    std::fs::rename(
        tmp.path("home/.config/midgard"),
        tmp.path("home/.config/old"),
    )
    .unwrap();
    app.expect_change(&Panel::default());
    tmp.write("home/.config/old/config.toml", LEFT);
    app.expect_quiet();
    tmp.write(USER, BOTTOM);
    app.expect_change(&panel("bottom"));
}

#[test]
fn the_target_of_a_linked_file_is_followed() {
    let tmp = Tmp::new();
    tmp.write("dotfiles/midgard.toml", BOTTOM);
    tmp.write("dotfiles/new.toml", BOTTOM.replace("bottom", "right"));
    std::fs::create_dir_all(tmp.path("home/.config/midgard")).unwrap();
    // Two links in a row, the first one relative, as stow makes them.
    symlink("../../link.toml", tmp.path(USER)).unwrap();
    symlink(
        tmp.path("dotfiles/midgard.toml"),
        tmp.path("home/link.toml"),
    )
    .unwrap();
    let mut app = App::start(&tmp);
    tmp.save_atomic("dotfiles/midgard.toml", LEFT);
    app.expect_change(&panel("left"));
    // Point the link at another file, as home-manager does.
    symlink(tmp.path("dotfiles/new.toml"), tmp.path("home/link.part")).unwrap();
    std::fs::rename(tmp.path("home/link.part"), tmp.path("home/link.toml")).unwrap();
    app.expect_change(&panel("right"));
    tmp.save_atomic("dotfiles/new.toml", BOTTOM);
    app.expect_change(&panel("bottom"));
}

#[test]
fn a_link_to_a_file_that_does_not_exist_yet_is_followed() {
    let tmp = Tmp::new();
    std::fs::create_dir_all(tmp.path("home/.config/midgard")).unwrap();
    symlink(tmp.path("dotfiles/midgard/config.toml"), tmp.path(USER)).unwrap();
    let mut app = App::start(&tmp);
    tmp.write("dotfiles/midgard/config.toml", BOTTOM);
    app.expect_change(&panel("bottom"));
}

#[test]
fn a_linked_folder_is_followed() {
    let tmp = Tmp::new();
    tmp.write("one/config.toml", BOTTOM);
    tmp.write("two/config.toml", LEFT);
    std::fs::create_dir_all(tmp.path("home/.config")).unwrap();
    let folder = tmp.path("home/.config/midgard");
    symlink(tmp.path("one"), &folder).unwrap();
    let mut app = App::start(&tmp);
    tmp.save_atomic("one/config.toml", &BOTTOM.replace("bottom", "right"));
    app.expect_change(&panel("right"));
    std::fs::remove_file(&folder).unwrap();
    symlink(tmp.path("two"), &folder).unwrap();
    app.expect_change(&panel("left"));
}

#[test]
fn the_system_file_is_followed() {
    let tmp = Tmp::new();
    let config = Config::system_from_env(&tmp.env());
    let mut app = App::start_from(&config, &config.load("panel"));
    tmp.write(SYSTEM, LEFT);
    app.expect_change(&panel("left"));
}

#[test]
fn a_change_between_load_and_watch_is_seen() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let config = Config::from_env(&tmp.env());
    let loaded = config.load("panel");
    tmp.write(USER, LEFT);
    let mut app = App::start_from(&config, &loaded);
    app.expect_change(&panel("left"));
}

#[test]
fn a_watcher_that_cannot_start_says_so_and_ends() {
    // No file to look for, so no folder to watch.
    let config = Config { files: Vec::new() };
    let mut app = App::start_from(&config, &config.load("panel"));
    let event = app.wait(EXPECT);
    assert!(
        matches!(event, Some(Event::Error(ConfigError::Watch { .. }))),
        "{event:?}"
    );
    assert!(app.rt.block_on(app.watcher.next()).is_none());
}
