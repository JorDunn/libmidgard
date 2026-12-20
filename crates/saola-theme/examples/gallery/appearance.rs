//! The gallery's theme and mode selection: what the pickers write to
//! `theme.toml`, how a pick is previewed before the watcher reports back,
//! and which watcher events change the theme. Plain functions, so the unit
//! tests below need neither a window nor the real config directory.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use saola_appearance::AppearanceEvent;
use saola_theme::Theme;
use saola_tokens::paths::Env;
use saola_tokens::{Loaded, Mode, Preference, Selection, SystemAppearance};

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

/// The `theme.toml` text for `sel` (spec section 2.4 keys).
pub fn selection_to_toml(sel: &Selection) -> String {
    let mode = match sel.mode {
        Preference::Auto => "auto",
        Preference::Fixed(Mode::Light) => "light",
        Preference::Fixed(Mode::Dark) => "dark",
    };
    let motion = match sel.reduce_motion {
        Preference::Auto => "auto",
        Preference::Fixed(true) => "on",
        Preference::Fixed(false) => "off",
    };
    format!(
        "schema = 2\ntheme = \"{}\"\nmode = \"{mode}\"\nreduce_motion = \"{motion}\"\n",
        sel.theme
    )
}

/// Write `sel` as the user's `theme.toml` under `env`'s config directory,
/// creating the directory if needed. Returns the file written.
pub fn save_selection(env: &Env, sel: &Selection) -> io::Result<PathBuf> {
    let dir = env
        .config_dir()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no config directory (no HOME)"))?;
    std::fs::create_dir_all(&dir)?;
    let path = dir.join("theme.toml");
    std::fs::write(&path, selection_to_toml(sel))?;
    Ok(path)
}

/// Preview a pick at once, without waiting for the watcher. For `auto`,
/// `shown` (the mode on screen) stands in for the portal's answer until the
/// watcher reports the real one.
pub fn preview(sel: &Selection, shown: Mode) -> Loaded {
    saola_tokens::load(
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
#[cfg(feature = "live")]
pub fn initial_theme() -> Arc<Theme> {
    saola_theme::live::initial()
}

#[cfg(not(feature = "live"))]
pub fn initial_theme() -> Arc<Theme> {
    Arc::new(saola_appearance::current(&saola_appearance::WatchOptions::default()).theme)
}

/// Watcher events. With feature `live` this goes through
/// `saola_theme::live`; without it the gallery uses `saola-appearance`
/// directly, so "follow system" works either way.
#[cfg(feature = "live")]
pub fn subscription() -> iced::Subscription<AppearanceEvent> {
    saola_theme::live::subscription()
}

#[cfg(not(feature = "live"))]
pub fn subscription() -> iced::Subscription<AppearanceEvent> {
    iced::Subscription::run(|| saola_appearance::watch(saola_appearance::WatchOptions::default()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use saola_tokens::ThemeError;

    fn temp_env(name: &str) -> (Env, PathBuf) {
        let dir = std::env::temp_dir().join(format!("saola-gallery-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let env = Env {
            saola_config_dir: Some(dir.clone().into_os_string()),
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
    fn selection_text_round_trips_through_the_parser() {
        for theme in ["index", "classic", "my-theme"] {
            for (choice, _) in ModeChoice::ALL {
                for motion in [
                    Preference::Auto,
                    Preference::Fixed(true),
                    Preference::Fixed(false),
                ] {
                    let sel = Selection {
                        theme: theme.into(),
                        mode: choice.preference(),
                        reduce_motion: motion,
                    };
                    let parsed = Selection::from_toml_str(&selection_to_toml(&sel)).unwrap();
                    assert_eq!(parsed, sel);
                }
            }
        }
    }

    #[test]
    fn save_writes_theme_toml_under_the_config_dir_only() {
        let (env, dir) = temp_env("save");
        let sel = with_mode(&Selection::default(), ModeChoice::Light);
        let path = save_selection(&env, &sel).unwrap();
        assert_eq!(path, dir.join("theme.toml"));
        assert_eq!(Selection::read(&env).unwrap(), sel);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn save_without_a_config_dir_is_an_error() {
        let err = save_selection(&Env::default(), &Selection::default()).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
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
