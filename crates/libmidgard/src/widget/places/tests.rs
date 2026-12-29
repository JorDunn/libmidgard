use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use midgard_theme::paths::Env;

use super::*;

const HOME: &str = "/home/kari";

fn listed(user_dirs: &[u8], bookmarks: &[u8]) -> Vec<Place> {
    places(Path::new(HOME), user_dirs, bookmarks)
}

/// The labels and paths after Home.
fn after_home(user_dirs: &str, bookmarks: &str) -> Vec<(String, PathBuf)> {
    listed(user_dirs.as_bytes(), bookmarks.as_bytes())
        .into_iter()
        .skip(1)
        .map(|p| (p.label, p.path))
        .collect()
}

fn at(label: &str, path: &str) -> (String, PathBuf) {
    (label.to_owned(), PathBuf::from(path))
}

#[test]
fn the_list_is_home_then_the_user_directories_then_the_bookmarks() {
    // The file's order does not matter.
    let dirs = "XDG_VIDEOS_DIR=\"$HOME/Videos\"\n\
                XDG_PICTURES_DIR=\"$HOME/Pictures\"\n\
                XDG_MUSIC_DIR=\"$HOME/Music\"\n\
                XDG_DOCUMENTS_DIR=\"$HOME/Documents\"\n\
                XDG_DOWNLOAD_DIR=\"$HOME/Downloads\"\n\
                XDG_DESKTOP_DIR=\"$HOME/Desktop\"\n";
    let got = listed(dirs.as_bytes(), b"file:///srv/b\nfile:///srv/a\n");
    let got: Vec<_> = got.iter().map(|p| (p.label.as_str(), p.kind)).collect();
    use PlaceKind::*;
    assert_eq!(
        got,
        [
            ("Home", Home),
            ("Desktop", Desktop),
            ("Downloads", Downloads),
            ("Documents", Documents),
            ("Music", Music),
            ("Pictures", Pictures),
            ("Videos", Videos),
            ("b", Bookmark),
            ("a", Bookmark),
        ]
    );
}

#[test]
fn empty_inputs_give_home_only() {
    let got = listed(b"", b"");
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].path, Path::new(HOME));
}

#[test]
fn user_dirs_skip_comments_unknown_keys_and_broken_lines() {
    let dirs = "# XDG_MUSIC_DIR=\"/commented\"\n\
                \n\
                SOME_KEY=\"$HOME/x\"\n\
                XDG_TEMPLATES_DIR=\"$HOME/Templates\"\n\
                no equals sign\n\
                XDG_DESKTOP_DIR=$HOME/unquoted\n\
                XDG_DOWNLOAD_DIR=\"/unclosed\n\
                XDG_PICTURES_DIR=\"\n\
                XDG_VIDEOS_DIR=\"\"\n\
                  XDG_MUSIC_DIR=\"/mnt/music\"  \r\n";
    assert_eq!(after_home(dirs, ""), [at("Music", "/mnt/music")]);
}

#[test]
fn user_dirs_expand_a_leading_home_only() {
    let dirs = "XDG_DESKTOP_DIR=\"$HOMEwork\"\n\
                XDG_DOWNLOAD_DIR=\"relative/dir\"\n\
                XDG_DOCUMENTS_DIR=\"$HOME/a/$HOME\"\n\
                XDG_MUSIC_DIR=\"/x/$HOME\"\n";
    assert_eq!(
        after_home(dirs, ""),
        [
            at("Documents", "/home/kari/a/$HOME"),
            at("Music", "/x/$HOME")
        ]
    );
}

#[test]
fn a_user_directory_set_to_home_is_off() {
    let dirs = "XDG_DESKTOP_DIR=\"$HOME\"\nXDG_MUSIC_DIR=\"$HOME/\"\n";
    assert_eq!(after_home(dirs, ""), []);
}

#[test]
fn user_dirs_read_backslash_escapes_and_the_last_value_wins() {
    let dirs = "XDG_MUSIC_DIR=\"/old\"\nXDG_MUSIC_DIR=\"/a \\\"b\\\" \\$c \\\\d\"\n";
    assert_eq!(after_home(dirs, ""), [at("Music", "/a \"b\" $c \\d")]);
}

#[test]
fn bookmarks_are_labelled_or_named_after_the_directory() {
    let marks = "file:///srv/work My work files\nfile:///srv/notes\nfile:///\n\
                 file:///srv/blank \nfile://localhost/srv/local\n";
    assert_eq!(
        after_home("", marks),
        [
            at("My work files", "/srv/work"),
            at("notes", "/srv/notes"),
            at("/", "/"),
            at("blank", "/srv/blank"),
            at("local", "/srv/local"),
        ]
    );
}

#[test]
fn bookmarks_decode_percent_escapes_and_keep_a_bad_one() {
    let marks = "file:///srv/My%20Files\nfile:///srv/100%\nfile:///srv/%zz%4\n\
                 file:///srv/%C3%A9\n";
    assert_eq!(
        after_home("", marks),
        [
            at("My Files", "/srv/My Files"),
            at("100%", "/srv/100%"),
            at("%zz%4", "/srv/%zz%4"),
            at("é", "/srv/é"),
        ]
    );
}

#[test]
fn bookmarks_that_are_not_local_directories_are_skipped() {
    let marks = "sftp://host/srv Remote\nfile://otherhost/srv\nfile://\n\
                 file://relative\nfile:///a%00b\nplain text\n\nfile:///ok\n";
    assert_eq!(after_home("", marks), [at("ok", "/ok")]);
}

#[test]
fn paths_that_are_not_utf_8_keep_their_bytes() {
    let got = listed(b"XDG_MUSIC_DIR=\"$HOME/m\xff\"\n", b"file:///srv/%FE\n");
    assert_eq!(got[1].path.as_os_str().as_bytes(), b"/home/kari/m\xff");
    assert_eq!(got[2].path.as_os_str().as_bytes(), b"/srv/\xfe");
    assert_eq!(got[2].label, "\u{FFFD}");

    let home = Path::new(OsStr::from_bytes(b"/home/\xff"));
    let got = places(home, b"XDG_MUSIC_DIR=\"$HOME/m\"\n", b"");
    assert_eq!(got[1].path.as_os_str().as_bytes(), b"/home/\xff/m");
}

#[test]
fn no_bytes_make_the_parsers_panic() {
    let pieces: [&[u8]; 12] = [
        b"XDG_MUSIC_DIR",
        b"=",
        b"\"",
        b"\\",
        b"$HOME",
        b"/",
        b"%",
        b"file://",
        b" ",
        b"\n",
        b"\0",
        b"\xff",
    ];
    // A fixed pseudo-random run of the pieces the parsers look for.
    let mut seed = 1u64;
    for _ in 0..5000 {
        let mut text = Vec::new();
        for _ in 0..12 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            text.extend_from_slice(pieces[(seed >> 33) as usize % pieces.len()]);
        }
        listed(&text, &text);
    }
}

#[test]
fn every_place_is_absolute_whatever_the_home_directory() {
    let dirs = b"XDG_MUSIC_DIR=\"$HOME/m\"\nXDG_VIDEOS_DIR=\"/srv/v\"\n";
    for home in ["", "kari", "./kari", "../kari"] {
        let got = places(Path::new(home), dirs, b"file:///srv Served");
        assert_eq!(labels(got), ["Videos", "Served"], "{home:?}");
    }
}

/// A temp folder, removed on drop.
struct Tmp(PathBuf);

impl Tmp {
    fn new(name: &str) -> Tmp {
        let dir = format!("libmidgard-places-{}-{name}", std::process::id());
        let dir = std::env::temp_dir().join(dir);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("gtk-3.0")).unwrap();
        Tmp(dir)
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn env(home: &Path, config: Option<&Path>) -> Env {
    Env {
        home: Some(home.into()),
        xdg_config_home: config.map(Into::into),
        ..Env::default()
    }
}

fn labels(places: Vec<Place>) -> Vec<String> {
    places.into_iter().map(|p| p.label).collect()
}

fn write(config: &Path) {
    fs::write(config.join("user-dirs.dirs"), "XDG_MUSIC_DIR=\"$HOME/m\"").unwrap();
    fs::write(config.join("gtk-3.0/bookmarks"), "file:///srv Served\n").unwrap();
}

#[test]
fn the_files_are_read_from_the_xdg_config_folder() {
    let tmp = Tmp::new("xdg");
    write(&tmp.0);
    let got = read_places(&env(Path::new(HOME), Some(&tmp.0)));
    assert_eq!(labels(got), ["Home", "Music", "Served"]);
}

#[test]
fn without_an_xdg_config_folder_the_files_are_read_from_dot_config() {
    let tmp = Tmp::new("home");
    let config = tmp.0.join(".config");
    fs::create_dir_all(config.join("gtk-3.0")).unwrap();
    write(&config);
    // An empty variable counts as unset.
    for xdg in [None, Some(Path::new(""))] {
        let got = read_places(&env(&tmp.0, xdg));
        assert_eq!(labels(got), ["Home", "Music", "Served"]);
    }
}

#[test]
fn missing_files_give_home_only_and_no_home_gives_nothing() {
    let tmp = Tmp::new("missing");
    let got = read_places(&env(&tmp.0, None));
    assert_eq!(labels(got), ["Home"]);
    assert_eq!(read_places(&Env::default()), []);
    // The files of a relative one would depend on where the app was started.
    assert_eq!(read_places(&env(Path::new("kari"), Some(&tmp.0))), []);
}

#[test]
fn a_file_over_the_size_limit_is_left_out() {
    let tmp = Tmp::new("large");
    let line = "file:///srv\n".repeat(100_000);
    fs::write(tmp.0.join("gtk-3.0/bookmarks"), line).unwrap();
    let got = read_places(&env(Path::new(HOME), Some(&tmp.0)));
    assert_eq!(labels(got), ["Home"]);
}

#[test]
fn a_named_pipe_in_place_of_a_file_does_not_hang() {
    let tmp = Tmp::new("pipe");
    let pipes = [
        tmp.0.join("user-dirs.dirs"),
        tmp.0.join("gtk-3.0/bookmarks"),
    ];
    for pipe in &pipes {
        let status = std::process::Command::new("mkfifo")
            .arg(pipe)
            .status()
            .expect("run mkfifo");
        assert!(status.success(), "mkfifo failed: {status}");
    }
    let env = env(Path::new(HOME), Some(&tmp.0));
    let (done, result) = std::sync::mpsc::channel();
    let thread = std::thread::spawn(move || {
        let _ = done.send(read_places(&env));
    });
    let found = result.recv_timeout(Duration::from_secs(10));
    if found.is_err() {
        // Writers let the thread end.
        while !thread.is_finished() {
            for pipe in &pipes {
                let _ = OpenOptions::new().read(true).write(true).open(pipe);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    thread.join().expect("the call panicked");
    assert_eq!(labels(found.expect("it waited on a pipe")), ["Home"]);
}
