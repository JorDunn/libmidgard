use std::os::fd::AsRawFd;
use std::os::unix::fs::symlink;
use std::sync::atomic::{AtomicU32, Ordering};

use super::*;

/// A temp folder, removed on drop.
struct Tmp(PathBuf);

impl Tmp {
    fn new() -> Tmp {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("libmidgard-folders-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Tmp(dir)
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.0.join(rel)
    }

    /// Write `rel`, and make its folder first.
    fn write(&self, rel: &str, text: &str) {
        let path = self.path(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn armed(files: &[PathBuf]) -> (Inotify, Folders) {
    let inotify = Inotify::init().unwrap();
    let mut folders = Folders::new(&inotify);
    arm(&mut folders, files);
    (inotify, folders)
}

#[track_caller]
fn arm(folders: &mut Folders, files: &[PathBuf]) {
    let refused = folders.arm(files);
    assert!(refused.is_none(), "{refused:?}");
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

/// How many watches the kernel holds for `inotify`.
fn kernel_watches(inotify: &Inotify) -> usize {
    std::fs::read_to_string(format!("/proc/self/fdinfo/{}", inotify.as_raw_fd()))
        .unwrap()
        .lines()
        .filter(|line| line.starts_with("inotify "))
        .count()
}

/// Folders that are made and filled while the watches are being placed must
/// not slip through: either the last folder is watched already, or an event
/// is waiting that makes the watcher look again. Many rounds, because the
/// moment is short.
#[test]
fn a_folder_made_while_arming_is_not_lost() {
    for _ in 0..1000 {
        let tmp = Tmp::new();
        let file = tmp.path("a/b/c/theme.toml");
        let files = [file.clone()];
        let mut inotify = Inotify::init().unwrap();
        let mut folders = Folders::new(&inotify);
        std::thread::scope(|s| {
            s.spawn(|| tmp.write("a/b/c/theme.toml", "mode = \"dark\"\n"));
            arm(&mut folders, &files);
        });
        let waiting = queued(&mut inotify, &folders);
        // Prove that the folder itself is watched, if nothing was waiting.
        std::fs::write(&file, "").unwrap();
        assert!(waiting || queued(&mut inotify, &folders));
    }
}

#[test]
fn only_the_followed_name_counts() {
    let tmp = Tmp::new();
    tmp.write("midgard/theme.toml", "");
    let (mut inotify, folders) = armed(&[tmp.path("midgard/theme.toml")]);
    tmp.write("midgard/config.toml", "");
    tmp.write("other.toml", "");
    assert!(!queued(&mut inotify, &folders));
    tmp.write("midgard/theme.toml", "");
    assert!(queued(&mut inotify, &folders));
}

#[test]
fn folders_that_come_and_go_leave_no_watch_behind() {
    let tmp = Tmp::new();
    let files = [tmp.path("a/b/theme.toml"), tmp.path("a/b/themes/mine.toml")];
    let (inotify, mut folders) = armed(&files);
    let missing = kernel_watches(&inotify);
    for round in 0..50 {
        tmp.write("a/b/themes/mine.toml", "");
        arm(&mut folders, &files);
        assert_eq!(kernel_watches(&inotify), folders.names.len());
        // Moved away or deleted: a moved folder keeps its watch until it is
        // removed, a deleted one does not.
        if round % 2 == 0 {
            std::fs::rename(tmp.path("a"), tmp.path("old")).unwrap();
            arm(&mut folders, &files);
            assert_eq!(kernel_watches(&inotify), missing);
            std::fs::remove_dir_all(tmp.path("old")).unwrap();
        } else {
            std::fs::remove_dir_all(tmp.path("a")).unwrap();
            arm(&mut folders, &files);
        }
        assert_eq!(kernel_watches(&inotify), missing);
    }
}

#[test]
fn the_target_of_a_linked_file_and_folder_is_followed() {
    let tmp = Tmp::new();
    tmp.write("dotfiles/midgard/real.toml", "");
    std::fs::create_dir(tmp.path("config")).unwrap();
    symlink("../dotfiles/midgard", tmp.path("config/midgard")).unwrap();
    symlink("real.toml", tmp.path("dotfiles/midgard/theme.toml")).unwrap();
    let (mut inotify, folders) = armed(&[tmp.path("config/midgard/theme.toml")]);
    tmp.write("dotfiles/midgard/real.toml", "");
    assert!(queued(&mut inotify, &folders));
    std::fs::remove_file(tmp.path("config/midgard")).unwrap();
    assert!(queued(&mut inotify, &folders));
}

#[test]
fn a_loop_of_links_ends() {
    let tmp = Tmp::new();
    symlink("x/../theme.toml", tmp.path("theme.toml")).unwrap();
    std::fs::create_dir(tmp.path("x")).unwrap();
    armed(&[tmp.path("theme.toml")]);
}

/// A folder that cannot be watched does not cost the others their watch.
#[test]
fn a_refused_folder_is_reported_and_the_rest_followed() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = Tmp::new();
    tmp.write("good/theme.toml", "");
    tmp.write("bad/mine.toml", "");
    let mode = |m| std::fs::set_permissions(tmp.path("bad"), PermissionsExt::from_mode(m)).unwrap();
    // May be entered, but not listed.
    mode(0o311);
    if std::fs::read_dir(tmp.path("bad")).is_ok() {
        return; // root may list everything
    }
    let mut inotify = Inotify::init().unwrap();
    let mut folders = Folders::new(&inotify);
    let refused = folders.arm(&[tmp.path("bad/mine.toml"), tmp.path("good/theme.toml")]);
    assert_eq!(refused.map(|(folder, _)| folder), Some(tmp.path("bad")));
    tmp.write("good/theme.toml", "");
    assert!(queued(&mut inotify, &folders));
    // Made listable: worth another look.
    mode(0o755);
    assert!(queued(&mut inotify, &folders));
}
