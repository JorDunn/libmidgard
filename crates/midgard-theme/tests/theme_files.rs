//! release-plz picks a crate's commits by folder and does not follow symlinks,
//! so the built-in theme files must be real files inside this crate. As
//! symlinks to files elsewhere, a commit that only changed a theme released
//! nothing.

use std::path::Path;

#[test]
fn built_in_theme_files_are_real_files_in_this_crate() {
    let themes = Path::new(env!("CARGO_MANIFEST_DIR")).join("themes");
    for path in [
        themes.clone(),
        themes.join("index.toml"),
        themes.join("classic.toml"),
    ] {
        let metadata = std::fs::symlink_metadata(&path).expect("theme path exists");
        assert!(
            !metadata.file_type().is_symlink(),
            "{} is a symlink: a change to its target releases nothing",
            path.display()
        );
    }
}
