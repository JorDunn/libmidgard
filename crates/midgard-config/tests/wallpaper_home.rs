//! `~` in `[wallpaper]` against the process environment. The test runs itself
//! again as a child with a made-up `HOME`, so it never reads or changes the
//! real one.

use std::path::PathBuf;
use std::process::Command;

use midgard_config::{Config, Wallpaper};

const CHILD: &str = "MIDGARD_TEST_WALLPAPER_DIR";

#[test]
fn a_tilde_is_the_home_folder() {
    if let Some(dir) = std::env::var_os(CHILD) {
        let dir = PathBuf::from(dir);
        let loaded = Config::in_dir(&dir).load::<Wallpaper>("wallpaper");
        assert!(loaded.error.is_none(), "{:?}", loaded.error);
        assert_eq!(loaded.settings.path, Some(dir.join("home/a.png")));
        assert_eq!(
            loaded.settings.login_screen_path,
            Some(dir.join("home/b.png"))
        );
        return;
    }

    let dir = std::env::temp_dir().join(format!("midgard-config-wall-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("config.toml"),
        "[wallpaper]\npath = \"~/a.png\"\nlogin_screen_path = \"~/b.png\"\n",
    )
    .unwrap();
    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "a_tilde_is_the_home_folder", "--nocapture"])
        .env(CHILD, &dir)
        .env("HOME", dir.join("home"))
        .status()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(status.success());
}
