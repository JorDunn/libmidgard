use std::os::unix::fs::symlink;

use super::*;
use crate::testing::Tmp;

/// A folder with a file, a folder, and links to both, to nothing, and to each
/// other.
fn folder() -> Tmp {
    let tmp = Tmp::new();
    tmp.write("file", "a");
    tmp.write("folder/file", "b");
    for (link, target) in [
        ("to-file", "file"),
        ("to-folder", "folder"),
        ("to-folder-slash", "folder/"),
        ("to-file-slash", "file/"),
        ("to-link", "to-folder"),
        ("to-nothing", "nope"),
        ("folder/up", ".."),
        ("loop", "loop"),
    ] {
        symlink(target, tmp.path(link)).unwrap();
    }
    tmp
}

/// All paths of up to four of these names, with and without `/` at the end.
fn paths() -> Vec<String> {
    let names = [
        "file",
        "folder",
        "to-file",
        "to-folder",
        "to-folder-slash",
        "to-file-slash",
        "to-link",
        "to-nothing",
        "nope",
        "up",
        "loop",
        "..",
        ".",
        "",
    ];
    let mut all = vec![String::new()];
    let mut last = all.clone();
    for _ in 0..4 {
        last = last
            .iter()
            .flat_map(|start| names.map(|name| format!("{start}/{name}")))
            .collect();
        all.extend(last.iter().cloned());
    }
    all
}

#[test]
fn a_path_leads_where_the_system_says() {
    let tmp = folder();
    let mut opened = 0;
    for path in paths() {
        let path = PathBuf::from(format!("{}{path}", tmp.as_ref().display()));
        let resolved = resolve(&path).map(|resolved| resolved.file);
        match fs::canonicalize(&path) {
            Ok(real) => {
                assert_eq!(resolved.unwrap(), real, "{path:?}");
                opened += 1;
            }
            // Only what is not there yet may have an answer all the same.
            Err(_) => {
                if let Ok(file) = resolved {
                    let there = fs::symlink_metadata(&file);
                    assert!(there.is_err(), "{path:?} leads to {file:?}");
                }
            }
        }
    }
    assert!(opened > 1000, "{opened}");
}

/// After a save, the path must open the file that was written.
#[test]
fn a_path_with_an_answer_works_once_the_file_is_there() {
    for path in [
        "nope",
        "nope/new",
        "nope//new",
        "nope/./new",
        "to-nothing",
        "to-nothing/new",
        "folder/../nope",
        "to-folder/../new",
        "to-folder-slash/new",
    ] {
        let tmp = folder();
        let path = tmp.path(path);
        let place = Place::lock(&path).unwrap();
        place.replace(b"new", false).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new", "{path:?}");
    }
    for path in [
        "nope/",
        "nope/.",
        "nope/../new",
        "to-nothing/",
        "to-nothing/../new",
        "file/new",
        "file/../new",
        "to-file/../new",
        "to-file-slash",
    ] {
        let tmp = folder();
        let place = Place::lock(&tmp.path(path));
        assert!(place.is_err(), "{path:?}: {place:?}");
        assert!(!tmp.path("nope").exists(), "{path:?}");
    }
}

#[test]
fn a_file_that_was_not_read_is_not_replaced() {
    let tmp = Tmp::new();
    let place = Place::lock(&tmp.path("file")).unwrap();
    tmp.write("file", "from another program");
    assert!(place.replace(b"new", false).is_err());
    assert_eq!(fs::read(tmp.path("file")).unwrap(), b"from another program");
    place.replace(b"new", true).unwrap();
    assert_eq!(fs::read(tmp.path("file")).unwrap(), b"new");
}

#[test]
fn a_link_that_changes_after_the_lock_stops_the_save() {
    let tmp = Tmp::new();
    tmp.write("a", "a");
    tmp.write("b", "b");
    for (now, was_there) in [("b", true), ("nope", false), ("nope", true), ("a/", false)] {
        let link = tmp.path("link");
        let _ = fs::remove_file(&link);
        symlink("a", &link).unwrap();
        let place = Place::lock(&link).unwrap();
        fs::remove_file(&link).unwrap();
        symlink(now, &link).unwrap();
        assert!(place.replace(b"new", was_there).is_err(), "{now}");
        assert_eq!(fs::read(tmp.path("a")).unwrap(), b"a", "{now}");
        assert_eq!(fs::read(tmp.path("b")).unwrap(), b"b", "{now}");
        assert!(!tmp.path("nope").exists(), "{now}");
    }
}
