//! The public constructors against the real process environment. One test, so
//! nothing else in this process reads the variables while it sets them.

use midgard_config::Config;
use serde::Deserialize;

#[derive(Debug, Default, PartialEq, Deserialize)]
struct Panel {
    position: String,
}

#[test]
fn the_process_environment_decides_the_folders() {
    let root = std::env::temp_dir().join(format!("midgard-config-env-{}", std::process::id()));
    for (dir, position) in [
        ("user", "bottom"),
        ("other", "right"),
        ("etc/midgard", "left"),
    ] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
        let text = format!("[panel]\nposition = \"{position}\"\n");
        std::fs::write(root.join(dir).join("config.toml"), text).unwrap();
    }
    std::env::set_var("MIDGARD_CONFIG_DIR", root.join("user"));
    std::env::set_var("XDG_CONFIG_DIRS", root.join("etc"));

    let position = |config: Config| config.load::<Panel>("panel").settings.position;
    let user = position(Config::new());
    let other = position(Config::in_dir(root.join("other")));
    let system = position(Config::system());

    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(
        (user.as_str(), other.as_str(), system.as_str()),
        ("bottom", "right", "left")
    );
}
