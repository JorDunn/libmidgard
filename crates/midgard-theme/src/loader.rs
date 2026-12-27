//! The one-call loader: selection and system appearance in, a theme out
//! (spec sections 2.6, 5.2 and 5.4).

use crate::resolved::Theme;
use crate::rules;
use crate::{
    Catalog, Mode, Preference, ResolveOptions, Selection, SystemAppearance, ThemeError, ThemeFile,
    Warning,
};

/// The result of [`load`]: always a usable theme.
#[derive(Debug)]
pub struct Loaded {
    pub theme: Theme,
    /// Why the selected theme was refused, when `theme` is the Index
    /// fallback instead.
    pub error: Option<ThemeError>,
    /// Everything that did not refuse a theme: unknown keys, ignored
    /// reserved-id files and the accessibility rules.
    pub warnings: Vec<Warning>,
}

/// Load the selected theme with the catalog found in the process
/// environment. See [`load_with`].
pub fn load(sel: &Selection, sys: &SystemAppearance) -> Loaded {
    load_with(&Catalog::discover(), sel, sys)
}

/// Load the theme `sel` names from `catalog`, in the mode and motion
/// setting section 5.2 picks.
///
/// This never fails. A schema or parse error, a missing theme or a theme
/// whose mode names a missing ground refuses the selected theme, and the
/// result is Index in the effective mode with the error in
/// [`Loaded::error`]. Contrast problems never refuse a theme.
///
/// Both modes are resolved, so a broken ground in the mode that is not in
/// use refuses the file too (section 2.6 checks the file, not one mode).
/// The accessibility rules run on the effective mode only.
pub fn load_with(catalog: &Catalog, sel: &Selection, sys: &SystemAppearance) -> Loaded {
    let reduce_motion = match sel.reduce_motion {
        Preference::Fixed(on) => on,
        Preference::Auto => sys.reduced_motion.unwrap_or(false),
    };
    let mut warnings = catalog.warnings().to_vec();

    let attempt = catalog.load(&sel.theme).and_then(|file| {
        let mode = effective_mode(sel, sys, &file);
        let opts = |mode| ResolveOptions {
            mode,
            reduce_motion,
        };
        let other = match mode {
            Mode::Light => Mode::Dark,
            Mode::Dark => Mode::Light,
        };
        Theme::resolve(&file, opts(other))?;
        let theme = Theme::resolve(&file, opts(mode))?;
        Ok((file, theme))
    });

    match attempt {
        Ok((file, theme)) => {
            warnings.extend_from_slice(file.warnings());
            warnings.extend(rules::check(&theme));
            Loaded {
                theme,
                error: None,
                warnings,
            }
        }
        Err(error) => {
            let index = ThemeFile::from_toml_str(crate::resolved::INDEX_TOML)
                .expect("the embedded Index theme loads (tested)");
            let mode = effective_mode(sel, sys, &index);
            let theme = Theme::resolve(
                &index,
                ResolveOptions {
                    mode,
                    reduce_motion,
                },
            )
            .expect("the embedded Index theme resolves in both modes (tested)");
            warnings.extend(rules::check(&theme));
            Loaded {
                theme,
                error: Some(error),
                warnings,
            }
        }
    }
}

/// Section 5.2: a fixed mode wins, then the system color scheme, then the
/// theme's `default_mode`.
fn effective_mode(sel: &Selection, sys: &SystemAppearance, file: &ThemeFile) -> Mode {
    match sel.mode {
        Preference::Fixed(mode) => mode,
        Preference::Auto => sys.color_scheme.unwrap_or(file.default_mode),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::Env;
    use crate::ThemeSource;
    use std::path::{Path, PathBuf};

    /// A unique temp directory, removed on drop.
    struct Tmp(PathBuf);
    impl Tmp {
        fn new(name: &str) -> Tmp {
            let dir =
                std::env::temp_dir().join(format!("midgard-theme-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Tmp(dir)
        }
        fn path(&self) -> &Path {
            &self.0
        }
        fn write(&self, rel: &str, text: &str) -> PathBuf {
            let p = self.0.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, text).unwrap();
            p
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A theme that extends Index and renames it.
    fn child(id: &str, name: &str) -> String {
        format!("schema = 2\nid = \"{id}\"\nextends = \"index\"\nname = \"{name}\"\n")
    }

    fn env(tmp: &Tmp) -> Env {
        Env {
            midgard_config_dir: Some(tmp.path().join("config").into()),
            xdg_data_home: Some(tmp.path().join("data").into()),
            xdg_data_dirs: Some(
                std::env::join_paths([tmp.path().join("sys1"), tmp.path().join("sys2")]).unwrap(),
            ),
            xdg_config_dirs: Some(tmp.path().join("etc").into()),
            ..Env::default()
        }
    }

    fn sel(theme: &str) -> Selection {
        Selection {
            theme: theme.into(),
            ..Selection::default()
        }
    }

    #[test]
    fn finds_user_data_dir_system_and_builtin_in_order() {
        let tmp = Tmp::new("order");
        tmp.write("config/themes/both.toml", &child("both", "User"));
        tmp.write("data/midgard/themes/both.toml", &child("both", "Data"));
        tmp.write(
            "data/midgard/themes/data-only.toml",
            &child("data-only", "Data only"),
        );
        tmp.write(
            "sys1/midgard/themes/data-only.toml",
            &child("data-only", "Sys1"),
        );
        tmp.write(
            "sys2/midgard/themes/sys-only.toml",
            &child("sys-only", "Sys2"),
        );
        let catalog = Catalog::discover_in(&env(&tmp));

        let ids: Vec<_> = catalog.ids().collect();
        assert_eq!(ids, ["both", "classic", "data-only", "index", "sys-only"]);
        assert_eq!(catalog.load("both").unwrap().name, "User");
        assert_eq!(catalog.load("data-only").unwrap().name, "Data only");
        assert_eq!(catalog.load("sys-only").unwrap().name, "Sys2");
        assert_eq!(catalog.load("index").unwrap().id, "index");
        assert_eq!(catalog.load("classic").unwrap().id, "classic");
        assert!(catalog.path("index").is_none());
        assert!(catalog
            .path("both")
            .unwrap()
            .starts_with(tmp.path().join("config")));
        assert!(matches!(
            catalog.load("nope"),
            Err(ThemeError::ThemeNotFound { .. })
        ));
    }

    /// A theme laid over another with `extends` is checked like any other,
    /// and the app gets Index instead of a theme that would crash it.
    #[test]
    fn an_unusable_size_in_a_child_theme_falls_back_to_index() {
        let tmp = Tmp::new("size");
        tmp.write(
            "config/themes/broken.toml",
            &(child("broken", "Broken") + "[type.body]\nsize = 0\n"),
        );
        let loaded = load_with(
            &Catalog::discover_in(&env(&tmp)),
            &sel("broken"),
            &SystemAppearance::default(),
        );
        assert_eq!(loaded.theme.id, "index");
        assert!(matches!(
            loaded.error,
            Some(ThemeError::InvalidValue { path, .. }) if path == "type.body.size"
        ));
    }

    #[test]
    fn an_unusable_radius_in_a_theme_file_falls_back_to_index() {
        for value in ["-1", "nan", "inf", "-inf"] {
            let tmp = Tmp::new("radius");
            tmp.write(
                "config/themes/broken.toml",
                &(child("broken", "Broken") + &format!("[geometry.radius]\navatar = {value}\n")),
            );
            let loaded = load_with(
                &Catalog::discover_in(&env(&tmp)),
                &sel("broken"),
                &SystemAppearance::default(),
            );
            assert_eq!(loaded.theme.id, "index", "{value}");
            assert!(
                matches!(
                    loaded.error,
                    Some(ThemeError::InvalidValue { ref path, .. })
                        if path == "geometry.radius.avatar"
                ),
                "{value}: {:?}",
                loaded.error
            );
        }
    }

    #[test]
    fn reserved_ids_on_disk_are_ignored_with_a_warning() {
        let tmp = Tmp::new("reserved");
        tmp.write("config/themes/index.toml", &child("index", "Fake"));
        tmp.write(
            "data/midgard/themes/classic.toml",
            &child("classic", "Fake"),
        );
        let catalog = Catalog::discover_in(&env(&tmp));
        assert_eq!(catalog.warnings().len(), 2);
        assert!(catalog
            .warnings()
            .iter()
            .all(|w| matches!(w, Warning::ReservedId { .. })));
        assert_ne!(catalog.load("index").unwrap().name, "Fake");
        assert_ne!(catalog.load("classic").unwrap().name, "Fake");
        assert!(catalog.path("index").is_none());

        let loaded = load_with(&catalog, &sel("index"), &SystemAppearance::default());
        assert!(loaded.error.is_none());
        assert_eq!(
            loaded
                .warnings
                .iter()
                .filter(|w| matches!(w, Warning::ReservedId { .. }))
                .count(),
            2
        );
    }

    #[test]
    fn extends_a_theme_from_another_directory() {
        let tmp = Tmp::new("extends");
        tmp.write("config/themes/mine.toml", &child("mine", "Mine"));
        let catalog = Catalog::discover_in(&env(&tmp));
        let file = catalog.load("mine").unwrap();
        assert_eq!(file.name, "Mine");
        assert_eq!(
            file.families,
            ThemeFile::from_toml_str(crate::resolved::INDEX_TOML)
                .unwrap()
                .families
        );
    }

    #[test]
    fn a_theme_without_a_file_finds_its_parent_in_the_catalog() {
        let tmp = Tmp::new("source");
        let catalog = Catalog::discover_in(&env(&tmp));
        let load = |text: &str| catalog.load_source(&ThemeSource::from_toml_str(text).unwrap());
        assert_eq!(load(&child("new", "New")).unwrap().name, "New");
        assert!(!catalog.contains("new"));
        assert!(matches!(
            load("schema = 2\nid = \"new\"\nextends = \"missing\"\n"),
            Err(ThemeError::ExtendsNotFound { .. })
        ));
    }

    #[test]
    fn extends_errors_come_through() {
        let tmp = Tmp::new("extends-bad");
        tmp.write(
            "config/themes/orphan.toml",
            "schema = 2\nid = \"orphan\"\nextends = \"missing\"\nname = \"x\"\n",
        );
        tmp.write(
            "config/themes/selfish.toml",
            "schema = 2\nid = \"selfish\"\nextends = \"selfish\"\nname = \"x\"\n",
        );
        let catalog = Catalog::discover_in(&env(&tmp));
        assert!(matches!(
            catalog.load("orphan"),
            Err(ThemeError::ExtendsNotFound { .. })
        ));
        assert!(matches!(
            catalog.load("selfish"),
            Err(ThemeError::ExtendsSelf { .. })
        ));
    }

    #[test]
    fn the_catalog_says_which_theme_a_theme_extends() {
        let tmp = Tmp::new("parent-id");
        tmp.write("config/themes/mine.toml", &child("mine", "Mine"));
        // A parent that is not there is still named.
        tmp.write(
            "config/themes/orphan.toml",
            "schema = 2\nid = \"orphan\"\nextends = \"missing\"\n",
        );
        tmp.write(
            "config/themes/path.toml",
            "schema = 2\nid = \"path\"\nextends = \"../elsewhere\"\n",
        );
        tmp.write("config/themes/broken.toml", "schema = [");
        let catalog = Catalog::discover_in(&env(&tmp));
        assert_eq!(catalog.extends("mine").as_deref(), Some("index"));
        assert_eq!(catalog.extends("orphan").as_deref(), Some("missing"));
        for id in ["path", "broken", "index", "unknown"] {
            assert_eq!(catalog.extends(id), None, "{id}");
        }
    }

    #[test]
    fn selection_file_user_then_system_then_default() {
        let tmp = Tmp::new("selection");
        let e = env(&tmp);
        assert_eq!(Selection::read(&e).unwrap(), Selection::default());

        tmp.write("etc/midgard/theme.toml", "theme = \"classic\"\n");
        assert_eq!(Selection::read(&e).unwrap().theme, "classic");

        tmp.write("config/theme.toml", "theme = \"index\"\nmode = \"dark\"\n");
        let s = Selection::read(&e).unwrap();
        assert_eq!(s.theme, "index");
        assert_eq!(s.mode, Preference::Fixed(Mode::Dark));
    }

    #[test]
    fn load_follows_the_effective_mode_rules() {
        let catalog = Catalog::builtin();
        let dark = SystemAppearance {
            color_scheme: Some(Mode::Dark),
            reduced_motion: Some(true),
            high_contrast: None,
        };
        let auto = load_with(&catalog, &sel("index"), &dark);
        assert_eq!(auto.theme.mode, Mode::Dark);
        assert!(auto.theme.reduce_motion);

        let mut fixed = sel("index");
        fixed.mode = Preference::Fixed(Mode::Light);
        fixed.reduce_motion = Preference::Fixed(false);
        let l = load_with(&catalog, &fixed, &dark);
        assert_eq!(l.theme.mode, Mode::Light);
        assert!(!l.theme.reduce_motion);

        // No system preference: the theme's default_mode.
        let none = load_with(&catalog, &sel("index"), &SystemAppearance::default());
        let default_mode = ThemeFile::from_toml_str(crate::resolved::INDEX_TOML)
            .unwrap()
            .default_mode;
        assert_eq!(none.theme.mode, default_mode);
    }

    #[test]
    fn contrast_warnings_do_not_refuse() {
        let loaded = load_with(
            &Catalog::builtin(),
            &sel("classic"),
            &SystemAppearance::default(),
        );
        assert!(loaded.error.is_none());
        assert_eq!(loaded.theme.id, "classic");
        assert!(loaded
            .warnings
            .iter()
            .any(|w| matches!(w, Warning::Rule { .. })));
    }

    #[test]
    fn broken_theme_falls_back_to_index_with_the_error() {
        let tmp = Tmp::new("fallback");
        tmp.write(
            "config/themes/broken.toml",
            "schema = 2\nid = \"broken\"\nname = ",
        );
        tmp.write("config/themes/v1.toml", "name = \"old\"\n");
        let catalog = Catalog::discover_in(&env(&tmp));
        let mut s = sel("broken");
        s.mode = Preference::Fixed(Mode::Dark);

        let loaded = load_with(&catalog, &s, &SystemAppearance::default());
        assert!(matches!(loaded.error, Some(ThemeError::Parse(_))));
        assert_eq!(loaded.theme.id, "index");
        assert_eq!(loaded.theme.mode, Mode::Dark);

        let v1 = load_with(&catalog, &sel("v1"), &SystemAppearance::default());
        assert!(matches!(v1.error, Some(ThemeError::V1File)));
        let missing = load_with(&catalog, &sel("gone"), &SystemAppearance::default());
        assert!(matches!(
            missing.error,
            Some(ThemeError::ThemeNotFound { .. })
        ));
        assert_eq!(missing.theme.id, "index");
    }

    #[test]
    fn a_broken_ground_in_the_unused_mode_refuses_the_file() {
        let tmp = Tmp::new("other-mode");
        // Map dark's shell to a ground that does not exist.
        let mut text = child("half", "Half");
        text.push_str(
            "[modes.dark]\nshell = \"nowhere\"\nwindow = \"nowhere\"\nterminal = \"nowhere\"\n",
        );
        tmp.write("config/themes/half.toml", &text);
        let catalog = Catalog::discover_in(&env(&tmp));
        let mut s = sel("half");
        s.mode = Preference::Fixed(Mode::Light);
        let loaded = load_with(&catalog, &s, &SystemAppearance::default());
        assert!(loaded.error.is_some());
        assert_eq!(loaded.theme.id, "index");
    }
}
