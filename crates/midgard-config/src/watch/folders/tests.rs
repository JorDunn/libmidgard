use super::*;
use crate::testing::Tmp;

/// Whether anything queued on `inotify` is about a followed place.
fn queued(inotify: &mut Inotify, folders: &Folders) -> bool {
    let mut any = false;
    let mut buffer = [0; 4096];
    while let Ok(events) = inotify.read_events(&mut buffer) {
        for event in events {
            any |= folders.concerns(&event);
        }
    }
    any
}

/// A level that is made and filled while the watches are being placed must
/// not slip through: either its folder is watched already, or an event is
/// waiting that makes the watcher look again. Many rounds, because the moment
/// is short: without `MASK_ADD` in `mask()`, a few in 100,000 fail.
#[test]
fn a_folder_made_while_arming_is_not_lost() {
    for _ in 0..1000 {
        let tmp = Tmp::new();
        let file = tmp.path("a/b/c/config.toml");
        let mut inotify = Inotify::init().unwrap();
        let mut folders = Folders::new(&inotify, vec![file.clone()]);
        std::thread::scope(|s| {
            s.spawn(|| tmp.write("a/b/c/config.toml", "[panel]\n"));
            folders.arm().unwrap();
        });
        let seen_by_a_read_after_arming = queued(&mut inotify, &folders);
        // Prove the folder itself is watched, if nothing was waiting.
        std::fs::write(&file, "").unwrap();
        assert!(seen_by_a_read_after_arming || queued(&mut inotify, &folders));
    }
}

#[test]
fn only_the_followed_name_counts() {
    let tmp = Tmp::new();
    tmp.write("config.toml", "");
    let mut inotify = Inotify::init().unwrap();
    let mut folders = Folders::new(&inotify, vec![tmp.path("config.toml")]);
    folders.arm().unwrap();
    tmp.write("theme.toml", "");
    assert!(!queued(&mut inotify, &folders));
    tmp.write("config.toml", "");
    assert!(queued(&mut inotify, &folders));
}

#[test]
fn a_loop_of_links_ends() {
    let tmp = Tmp::new();
    std::os::unix::fs::symlink("x/../config.toml", tmp.path("config.toml")).unwrap();
    std::fs::create_dir(tmp.path("x")).unwrap();
    let inotify = Inotify::init().unwrap();
    let mut folders = Folders::new(&inotify, vec![tmp.path("config.toml")]);
    folders.arm().unwrap();
}
