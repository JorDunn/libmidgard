//! The gallery's theme and mode selection: how the pickers save to
//! `theme.toml`, how a pick is previewed before the watcher reports back,
//! and which watcher events change the theme. Plain functions, so the unit
//! tests below need neither a window nor the real config directory.

use std::sync::Arc;

use midgard::live::{self, AppearanceEvent};
use midgard::Theme;
use midgard_config::Config;
use midgard_theme::{Loaded, Mode, Preference, Selection, SystemAppearance};

/// What the mode picker offers. `FollowSystem` is `mode = "auto"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeChoice {
    Light,
    Dark,
    FollowSystem,
}

impl ModeChoice {
    pub const ALL: [(ModeChoice, &'static str); 3] = [
        (ModeChoice::Light, "Light"),
        (ModeChoice::Dark, "Dark"),
        (ModeChoice::FollowSystem, "Follow system"),
    ];

    pub fn preference(self) -> Preference<Mode> {
        match self {
            ModeChoice::Light => Preference::Fixed(Mode::Light),
            ModeChoice::Dark => Preference::Fixed(Mode::Dark),
            ModeChoice::FollowSystem => Preference::Auto,
        }
    }
}

impl From<Preference<Mode>> for ModeChoice {
    fn from(p: Preference<Mode>) -> Self {
        match p {
            Preference::Fixed(Mode::Light) => ModeChoice::Light,
            Preference::Fixed(Mode::Dark) => ModeChoice::Dark,
            Preference::Auto => ModeChoice::FollowSystem,
        }
    }
}

/// `sel` with another theme; the mode and motion settings stay.
pub fn with_theme(sel: &Selection, id: &str) -> Selection {
    Selection {
        theme: id.to_owned(),
        ..sel.clone()
    }
}

/// `sel` with another mode; the theme and motion settings stay.
pub fn with_mode(sel: &Selection, choice: ModeChoice) -> Selection {
    Selection {
        mode: choice.preference(),
        ..sel.clone()
    }
}

/// Save `sel` to the user's `theme.toml` with [`Config::save_selection`],
/// which keeps the comments and other keys in the file. Returns the text for
/// the status line: `Ok` after a save, `Err` when the file stays as it was.
///
/// The save waits for the disk. The gallery calls it on the UI thread, so
/// that quick picks are saved in order; an app that must not stall should run
/// it off that thread.
pub fn save_selection(config: &Config, sel: &Selection) -> Result<String, String> {
    match config.save_selection(sel) {
        Ok(saved) => Ok(match saved.copied_from {
            // The user followed this system file until now.
            Some(system) => format!("Saved theme.toml, as a copy of {}", system.display()),
            None => "Saved theme.toml".into(),
        }),
        Err(e) => Err(format!("Could not save theme.toml: {e}")),
    }
}

/// Preview a pick at once, without waiting for the watcher. For `auto`,
/// `shown` (the mode on screen) stands in for the portal's answer until the
/// watcher reports the real one.
pub fn preview(sel: &Selection, shown: Mode) -> Loaded {
    midgard_theme::load(
        sel,
        &SystemAppearance {
            color_scheme: Some(shown),
            ..SystemAppearance::default()
        },
    )
}

/// What a watcher event does to the gallery.
#[derive(Debug)]
pub enum EventOutcome {
    /// Show this theme (a repeat of the current one is harmless).
    Show(Arc<Theme>),
    /// The selection or theme file was refused; keep the theme on screen and
    /// show this message (spec section 8.1).
    Refused(String),
}

pub fn handle_event(event: AppearanceEvent) -> EventOutcome {
    match event {
        AppearanceEvent::Changed(theme) => EventOutcome::Show(theme),
        AppearanceEvent::Rejected { error, .. } => EventOutcome::Refused(error.to_string()),
    }
}

/// The theme to start from: the portal and `theme.toml`, as an app would.
pub fn initial_theme() -> Arc<Theme> {
    live::initial()
}

/// Watcher events, so "follow system" and file edits restyle the gallery.
pub fn subscription() -> iced::Subscription<AppearanceEvent> {
    live::subscription()
}

#[cfg(test)]
mod tests {
    use super::*;
    use midgard_theme::paths::Env;
    use midgard_theme::ThemeError;
    use std::path::PathBuf;

    /// A temporary config folder, with the `Env` that reads from it.
    fn temp_env(name: &str) -> (Env, PathBuf) {
        let dir =
            std::env::temp_dir().join(format!("midgard-gallery-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let env = Env {
            midgard_config_dir: Some(dir.clone().into_os_string()),
            ..Env::default()
        };
        (env, dir)
    }

    #[test]
    fn mode_choice_maps_to_the_preference_and_back() {
        for (choice, _) in ModeChoice::ALL {
            assert_eq!(ModeChoice::from(choice.preference()), choice);
        }
        assert_eq!(ModeChoice::FollowSystem.preference(), Preference::Auto);
    }

    #[test]
    fn picks_change_one_field() {
        let base = Selection {
            theme: "index".into(),
            mode: Preference::Auto,
            reduce_motion: Preference::Fixed(true),
        };
        let themed = with_theme(&base, "classic");
        assert_eq!(themed.theme, "classic");
        assert_eq!(themed.mode, Preference::Auto);
        assert_eq!(themed.reduce_motion, Preference::Fixed(true));
        let moded = with_mode(&base, ModeChoice::Dark);
        assert_eq!(moded.mode, Preference::Fixed(Mode::Dark));
        assert_eq!(moded.theme, "index");
    }

    #[test]
    fn save_writes_theme_toml_under_the_config_dir_only() {
        let (env, dir) = temp_env("save");
        let sel = with_mode(&Selection::default(), ModeChoice::Light);
        let status = save_selection(&Config::in_dir(&dir), &sel).unwrap();
        assert!(status.starts_with("Saved theme.toml"), "{status}");
        assert_eq!(Selection::read(&env).unwrap(), sel);
        let written: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(written, ["theme.toml"]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn save_keeps_the_comments_and_other_keys_of_theme_toml() {
        let (env, dir) = temp_env("comments");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("theme.toml");
        std::fs::write(
            &path,
            "# mine\nschema = 2\ntheme = \"index\" # keep\nextra = 1\n",
        )
        .unwrap();
        let sel = with_theme(&Selection::default(), "classic");
        save_selection(&Config::in_dir(&dir), &sel).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        for kept in ["# mine", "# keep", "extra = 1"] {
            assert!(text.contains(kept), "lost {kept:?} in {text:?}");
        }
        assert_eq!(Selection::read(&env).unwrap(), sel);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_refused_save_leaves_the_file_and_says_why() {
        let (_, dir) = temp_env("refused");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("theme.toml");
        let newer = "# from a newer release\nschema = 99\n";
        std::fs::write(&path, newer).unwrap();
        let status = save_selection(&Config::in_dir(&dir), &Selection::default()).unwrap_err();
        assert!(
            status.starts_with("Could not save theme.toml: "),
            "{status}"
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), newer);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn preview_honours_a_fixed_mode_and_borrows_the_shown_one_for_auto() {
        let fixed = Selection {
            mode: Preference::Fixed(Mode::Light),
            ..Selection::default()
        };
        assert_eq!(preview(&fixed, Mode::Dark).theme.mode, Mode::Light);
        let auto = Selection::default();
        assert_eq!(preview(&auto, Mode::Dark).theme.mode, Mode::Dark);
        assert_eq!(preview(&auto, Mode::Light).theme.mode, Mode::Light);
    }

    #[test]
    fn events_show_a_change_and_refuse_a_rejection() {
        let index = Arc::new(Theme::index(Mode::Dark));
        assert!(matches!(
            handle_event(AppearanceEvent::Changed(index.clone())),
            EventOutcome::Show(t) if t.mode == Mode::Dark
        ));
        let refused = handle_event(AppearanceEvent::Rejected {
            error: Arc::new(ThemeError::SchemaTooNew {
                found: 9,
                supported: 2,
            }),
            kept: index,
        });
        assert!(matches!(refused, EventOutcome::Refused(m) if !m.is_empty()));
    }
}
