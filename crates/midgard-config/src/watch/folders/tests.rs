use std::fs::{set_permissions, File, Permissions};
use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;

use super::*;
use crate::testing::Tmp;

/// How many watches the kernel holds for `inotify`.
fn kernel_watches(inotify: &Inotify) -> usize {
    std::fs::read_to_string(format!("/proc/self/fdinfo/{}", inotify.as_raw_fd()))
        .unwrap()
        .lines()
        .filter(|line| line.starts_with("inotify "))
        .count()
}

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

/// A folder in use keeps its inode, and so its watch, after it is deleted.
/// The watch has to be removed by hand.
#[test]
fn folders_that_come_and_go_leave_no_watch_behind() {
    let tmp = Tmp::new();
    let folder = tmp.path("a/midgard");
    std::fs::create_dir(tmp.path("a")).unwrap();
    let inotify = Inotify::init().unwrap();
    let mut folders = Folders::new(&inotify, vec![folder.join("config.toml")]);
    folders.arm().unwrap();
    let missing = kernel_watches(&inotify);
    let mut in_use = Vec::new();
    for _ in 0..50 {
        std::fs::create_dir(&folder).unwrap();
        folders.arm().unwrap();
        // The folder and the one that holds it.
        assert_eq!(kernel_watches(&inotify), 2);
        in_use.push(File::open(&folder).unwrap());
        std::fs::remove_dir(&folder).unwrap();
        folders.arm().unwrap();
        assert_eq!(kernel_watches(&inotify), missing);
    }
}

/// Set the mode of `path`. `false` if the user can list it all the same, as
/// root can.
fn refuse(path: &Path) -> bool {
    // May be entered and written, but not listed.
    set_permissions(path, Permissions::from_mode(0o311)).unwrap();
    std::fs::read_dir(path).is_err()
}

fn allow(path: &Path) {
    set_permissions(path, Permissions::from_mode(0o755)).unwrap();
}

/// The watch on the folder above must not hide that nothing can be seen in
/// the config folder.
#[test]
fn a_refused_folder_is_reported_though_the_one_above_is_watched() {
    let tmp = Tmp::new();
    tmp.write("midgard/config.toml", "");
    if !refuse(&tmp.path("midgard")) {
        return;
    }
    let inotify = Inotify::init().unwrap();
    let mut folders = Folders::new(&inotify, vec![tmp.path("midgard/config.toml")]);
    let armed = folders.arm();
    allow(&tmp.path("midgard"));
    assert_eq!(armed.unwrap_err().kind(), ErrorKind::PermissionDenied);
}

#[test]
fn a_refused_folder_above_does_not_end_the_following() {
    let tmp = Tmp::new();
    tmp.write("a/midgard/config.toml", "");
    if !refuse(&tmp.path("a")) {
        return;
    }
    let mut inotify = Inotify::init().unwrap();
    let mut folders = Folders::new(&inotify, vec![tmp.path("a/midgard/config.toml")]);
    let armed = folders.arm();
    allow(&tmp.path("a"));
    armed.unwrap();
    tmp.write("a/midgard/config.toml", "");
    assert!(queued(&mut inotify, &folders));
}
