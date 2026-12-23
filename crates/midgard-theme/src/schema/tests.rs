//! Tests for loading v2 theme files: refusals, round-trips, `extends`
//! and unknown-key warnings.

use super::*;
use crate::{Color, ThemeError, Warning};

/// A small but complete schema-2 file: two grounds (one extending the
/// other), both shadow forms, a terminal, and every required table.
const BASE: &str = r##"
schema = 2
id = "base"
name = "Base"
default_mode = "light"

[families]
ui = "Sans"
display = "Serif"
mono = "Mono"

[palette]
ink = "#0C0A00"
ivory = "#FFFFF0"

[grounds.ink-shell.surface]
base = "@ink"
sunken = "@ivory/0.07"

[grounds.ink-shell.text]
primary = "@ivory"

[grounds.ink-shell.control]
rest = "@ivory"
rest_text = "@ink"

[grounds.ink-shell.scrim]
tint = "@ink"
lock_rest = [0.4, 0.5, 0.6]

[grounds.ink-shell.elevation.popover]
shadow = "none"
outline = "none"

[grounds.ink-shell.elevation.overlay]
shadow = { color = "@ink/0.5", y = 12, blur = 32 }

[grounds.ink-window]
extends = "ink-shell"

[grounds.ink-window.control]
rest = "@ivory/0.12"

[modes.light]
shell = "ink-shell"
window = "ink-shell"
terminal = "dark"

[modes.dark]
shell = "ink-shell"
window = "ink-window"
terminal = "dark"

[type.body]
family = "ui"
size = 13.5
weight = 400

[type.label]
family = "mono"
size = 11
case = "upper"

[geometry.radius]
control = 999

[geometry.stroke]
ring = 2

[motion]
hover = { duration = 120, easing = "ease-out" }
popover = { duration = 120, easing = "ease-out", travel = 4, scale = 1.0 }

[motifs]
section_mark = ""
label_case = "upper"

[terminals.dark]
background = "@ink"
foreground = "#FFFFF0"
normal = { black = "#000000", red = "#D0544A" }
"##;

fn base() -> ThemeFile {
    ThemeFile::from_toml_str(BASE).expect("BASE loads")
}

fn source(s: &str) -> ThemeSource {
    ThemeSource::from_toml_str(s).expect("source parses")
}

/// BASE with one line replaced, for refusal tests.
fn base_with(find: &str, replace: &str) -> String {
    assert!(BASE.contains(find), "fixture has no `{find}`");
    BASE.replacen(find, replace, 1)
}

const IVORY: Color = Color::rgb(0xFF, 0xFF, 0xF0);
const INK: Color = Color::rgb(0x0C, 0x0A, 0x00);

// ------------------------------------------------------------- schema --

#[test]
fn a_v1_theme_file_is_refused_as_v1() {
    // A v1 theme file: no `schema` key, a flat `[palette]` table.
    let v1 = "name = \"Saola\"\n[palette]\nink = \"#0C0A00FF\"\n";
    assert!(matches!(
        ThemeSource::from_toml_str(v1),
        Err(ThemeError::V1File)
    ));
    assert!(matches!(
        ThemeFile::from_toml_str(v1),
        Err(ThemeError::V1File)
    ));
    // The refusal points at the migration guide.
    assert!(ThemeError::V1File.to_string().contains("section 8"));
}

#[test]
fn a_schema_below_two_is_refused_as_v1() {
    let old = base_with("schema = 2", "schema = 1");
    assert!(matches!(
        ThemeSource::from_toml_str(&old),
        Err(ThemeError::V1File)
    ));
}

#[test]
fn schema_three_is_refused_as_too_new() {
    let newer = base_with("schema = 2", "schema = 3");
    match ThemeSource::from_toml_str(&newer) {
        Err(ThemeError::SchemaTooNew { found, supported }) => {
            assert_eq!(found, 3);
            assert_eq!(supported, SCHEMA);
        }
        other => panic!("expected SchemaTooNew, got {other:?}"),
    }
}

#[test]
fn a_non_integer_schema_is_an_invalid_value() {
    let bad = base_with("schema = 2", "schema = \"2\"");
    assert!(matches!(
        ThemeSource::from_toml_str(&bad),
        Err(ThemeError::InvalidValue { path, .. }) if path == "schema"
    ));
}

#[test]
fn toml_syntax_errors_are_parse_errors() {
    assert!(matches!(
        ThemeSource::from_toml_str("schema = = 2"),
        Err(ThemeError::Parse(_))
    ));
}

// ------------------------------------------------------- loading BASE --

#[test]
fn a_complete_file_loads_with_references_resolved() {
    let f = base();
    assert_eq!(f.schema, 2);
    assert_eq!(f.id, "base");
    assert_eq!(f.default_mode, Mode::Light);
    assert!(f.warnings().is_empty(), "{:?}", f.warnings());

    let shell = &f.grounds["ink-shell"];
    assert_eq!(shell.surface.base, Some(INK));
    // 0.07 × 255 = 17.85, rounds to 18.
    assert_eq!(shell.surface.sunken, Some(IVORY.with_alpha(18)));
    assert_eq!(shell.surface.raised, None, "derived roles stay absent");
    assert_eq!(shell.scrim.lock_rest, Some([0.4, 0.5, 0.6]));

    let popover = shell.elevation.popover.as_ref().unwrap();
    assert_eq!(popover.shadow, Some(Shadow::None));
    assert_eq!(popover.outline, Some(Color::rgba(0, 0, 0, 0)));
    let overlay = shell.elevation.overlay.as_ref().unwrap();
    assert_eq!(
        overlay.shadow,
        Some(Shadow::Drop {
            color: INK.with_alpha(128),
            y: 12.0,
            blur: 32.0
        })
    );

    assert_eq!(f.modes.get(Mode::Dark).window, "ink-window");
    let label = f.typography.label.as_ref().unwrap();
    assert_eq!(label.family, Some(FamilyRole::Mono));
    assert_eq!(label.size, Some(11.0));
    assert_eq!(label.case, Some(Case::Upper));
    assert_eq!(
        f.motion.hover.as_ref().unwrap().easing,
        Some(Easing::EaseOut)
    );
    assert_eq!(f.terminals["dark"].background, Some(INK));
}

#[test]
fn a_resolved_file_round_trips_through_toml() {
    let f = base();
    let written = f.to_toml_string().unwrap();
    let reread = ThemeFile::from_toml_str(&written).unwrap();
    assert_eq!(reread, f);
    assert!(
        reread.warnings().is_empty(),
        "the writer emits only known keys: {:?}",
        reread.warnings()
    );
}

/// The annotated Index file in spec section 2.3 is the format's reference:
/// every key in it must be known, and it must round-trip.
#[test]
fn the_spec_index_example_loads_without_warnings_and_round_trips() {
    let spec_path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/midgard-v2/SPEC.md");
    let spec = std::fs::read_to_string(spec_path).expect("spec on this branch");
    let section = &spec[spec.find("### 2.3").expect("section 2.3")..];
    let start = section.find("```toml\n").expect("toml block") + "```toml\n".len();
    let block = &section[start..start + section[start..].find("```").unwrap()];

    let f = ThemeFile::from_toml_str(block).expect("the spec's Index file loads");
    assert!(f.warnings().is_empty(), "{:?}", f.warnings());
    assert_eq!(f.id, "index");
    let light = &f.grounds["light"];
    // @black/0.04: 0.04 × 255 = 10.2, rounds to 10.
    assert_eq!(light.fill.subtle, Some(Color::rgba(0, 0, 0, 10)));
    assert_eq!(light.control.rest, Some(Color::rgba(0, 0, 0, 0)));
    assert_eq!(f.grounds["dark"].scrim.lock_awake, Some(0.64));
    assert_eq!(
        f.typography.metrics.as_ref().unwrap().line_height,
        Some(1.25)
    );

    let reread = ThemeFile::from_toml_str(&f.to_toml_string().unwrap()).unwrap();
    assert_eq!(reread, f);
}

// --------------------------------------------------------- unknown keys --

#[test]
fn unknown_keys_warn_with_their_path_and_the_theme_still_loads() {
    let text = format!(
        "{BASE}\nfuture_key = 1\n" // lands in [terminals.dark]: still unknown
    )
    .replacen(
        "[grounds.ink-shell.text]",
        "[grounds.ink-shell.text]\nquaternary = \"@ivory/0.4\"",
        1,
    )
    .replacen("[modes.light]", "[modes.light]\nlock = \"ink-shell\"", 1)
    .replacen(
        "hover = { duration = 120, easing = \"ease-out\" }",
        "hover = { duration = 120, easing = \"ease-out\", travel = 3 }",
        1,
    )
    .replacen("[type.body]", "[type.caption]\nsize = 11\n\n[type.body]", 1)
    .replacen("id = \"base\"", "id = \"base\"\nauthor = \"someone\"", 1);

    let f = ThemeFile::from_toml_str(&text).expect("unknown keys never refuse");
    let paths: Vec<&str> = f
        .warnings()
        .iter()
        .map(|w| match w {
            Warning::UnknownKey { theme, path } => {
                assert_eq!(theme, "base");
                path.as_str()
            }
            #[allow(unreachable_patterns)]
            _ => panic!("unexpected warning {w:?}"),
        })
        .collect();
    let mut sorted = paths.clone();
    sorted.sort_unstable();
    assert_eq!(
        sorted,
        [
            "author",
            "grounds.ink-shell.text.quaternary",
            "modes.light.lock",
            "motion.hover.travel",
            "terminals.dark.future_key",
            "type.caption",
        ]
    );
    // The ignored keys do not leak into the typed file.
    assert_eq!(f.grounds["ink-shell"].text.primary, Some(IVORY));
}

#[test]
fn a_warning_names_the_theme_and_the_key() {
    let w = Warning::UnknownKey {
        theme: "base".into(),
        path: "grounds.x.glow".into(),
    };
    assert_eq!(
        w.to_string(),
        "theme `base`: unknown key `grounds.x.glow` ignored"
    );
}

// ------------------------------------------------------- value refusals --

#[test]
fn an_unresolved_reference_is_refused_with_its_path() {
    let bad = base_with("primary = \"@ivory\"", "primary = \"@paper\"");
    match ThemeFile::from_toml_str(&bad) {
        Err(ThemeError::UnresolvedReference { path, name }) => {
            assert_eq!(path, "grounds.ink-shell.text.primary");
            assert_eq!(name, "paper");
        }
        other => panic!("expected UnresolvedReference, got {other:?}"),
    }
}

#[test]
fn a_bad_color_value_is_refused_with_its_path() {
    for (find, replace, path) in [
        (
            "primary = \"@ivory\"",
            "primary = \"@ivory/2\"",
            "grounds.ink-shell.text.primary",
        ),
        (
            "primary = \"@ivory\"",
            "primary = 7",
            "grounds.ink-shell.text.primary",
        ),
        (
            "foreground = \"#FFFFF0\"",
            "foreground = \"#FFF\"",
            "terminals.dark.foreground",
        ),
        (
            "red = \"#D0544A\"",
            "red = \"red\"",
            "terminals.dark.normal.red",
        ),
        (
            "shadow = \"none\"",
            "shadow = \"big\"",
            "grounds.ink-shell.elevation.popover.shadow",
        ),
        ("ivory = \"#FFFFF0\"", "ivory = \"@ink\"", "palette.ivory"),
    ] {
        match ThemeFile::from_toml_str(&base_with(find, replace)) {
            Err(ThemeError::InvalidValue { path: p, .. }) => assert_eq!(p, path, "{replace}"),
            other => panic!("{replace}: expected InvalidValue at {path}, got {other:?}"),
        }
    }
}

#[test]
fn a_bad_non_color_value_is_refused() {
    for (find, replace) in [
        ("family = \"ui\"", "family = \"serif\""),
        (
            "easing = \"ease-out\" }\npopover",
            "easing = \"bounce\" }\npopover",
        ),
        ("default_mode = \"light\"", "default_mode = \"auto\""),
    ] {
        assert!(
            ThemeFile::from_toml_str(&base_with(find, replace)).is_err(),
            "{replace} should be refused"
        );
    }
}

#[test]
fn a_missing_required_table_is_refused() {
    for (find, path) in [
        (
            "[families]\nui = \"Sans\"\ndisplay = \"Serif\"\nmono = \"Mono\"\n",
            "families",
        ),
        ("name = \"Base\"\n", "name"),
        ("default_mode = \"light\"\n", "default_mode"),
    ] {
        match ThemeFile::from_toml_str(&base_with(find, "")) {
            Err(ThemeError::MissingKey { path: p }) => assert_eq!(p, path),
            other => panic!("expected MissingKey {path}, got {other:?}"),
        }
    }
}

#[test]
fn an_id_must_be_present_and_lowercase_kebab() {
    assert!(matches!(
        ThemeSource::from_toml_str(&base_with("id = \"base\"\n", "")),
        Err(ThemeError::MissingKey { path }) if path == "id"
    ));
    for bad in ["Base", "my theme", "", "a_b"] {
        let text = base_with("id = \"base\"", &format!("id = \"{bad}\""));
        assert!(
            matches!(
                ThemeSource::from_toml_str(&text),
                Err(ThemeError::InvalidValue { path, .. }) if path == "id"
            ),
            "id {bad:?} should be refused"
        );
    }
}

#[test]
fn a_file_id_must_match_its_stem() {
    let dir = std::env::temp_dir().join(format!("midgard-theme-schema-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let wrong = dir.join("other.toml");
    std::fs::write(&wrong, BASE).unwrap();
    let right = dir.join("base.toml");
    std::fs::write(&right, BASE).unwrap();

    let result = ThemeFile::from_path(&wrong);
    let ok = ThemeFile::from_path(&right);
    std::fs::remove_dir_all(&dir).unwrap();

    assert!(matches!(
        result,
        Err(ThemeError::IdMismatch { id, stem }) if id == "base" && stem == "other"
    ));
    assert_eq!(ok.unwrap(), base());
}

// ---------------------------------------------------------- mode checks --

#[test]
fn a_mode_naming_a_missing_ground_is_refused() {
    let bad = base_with("window = \"ink-window\"", "window = \"paper\"");
    match ThemeFile::from_toml_str(&bad) {
        Err(ThemeError::UnknownGround { path, ground }) => {
            assert_eq!(path, "modes.dark.window");
            assert_eq!(ground, "paper");
        }
        other => panic!("expected UnknownGround, got {other:?}"),
    }
}

#[test]
fn a_mode_naming_a_missing_terminal_is_refused() {
    let bad = base_with(
        "window = \"ink-window\"\nterminal = \"dark\"",
        "window = \"ink-window\"\nterminal = \"night\"",
    );
    match ThemeFile::from_toml_str(&bad) {
        Err(ThemeError::UnknownTerminal { path, terminal }) => {
            assert_eq!(path, "modes.dark.terminal");
            assert_eq!(terminal, "night");
        }
        other => panic!("expected UnknownTerminal, got {other:?}"),
    }
}

// ------------------------------------------------------- ground extends --

#[test]
fn a_ground_extends_another_and_lists_only_what_differs() {
    let f = base();
    let shell = &f.grounds["ink-shell"];
    let window = &f.grounds["ink-window"];
    // 0.12 × 255 = 30.6, rounds to 31.
    assert_eq!(window.control.rest, Some(IVORY.with_alpha(31)));
    // Everything else, inside the overridden group too, comes from the base.
    assert_eq!(window.control.rest_text, shell.control.rest_text);
    assert_eq!(window.surface, shell.surface);
    assert_eq!(window.elevation, shell.elevation);
    assert_eq!(window.scrim, shell.scrim);
}

#[test]
fn ground_extends_refusals() {
    let missing = base_with("extends = \"ink-shell\"", "extends = \"paper\"");
    assert!(matches!(
        ThemeFile::from_toml_str(&missing),
        Err(ThemeError::GroundExtendsNotFound { ground, extends })
            if ground == "ink-window" && extends == "paper"
    ));

    let own = base_with("extends = \"ink-shell\"", "extends = \"ink-window\"");
    assert!(matches!(
        ThemeFile::from_toml_str(&own),
        Err(ThemeError::GroundExtendsSelf { ground }) if ground == "ink-window"
    ));

    // ink-shell extends ink-window, which extends ink-shell: a cycle, and
    // refused because extends is one level only.
    let cycle = base_with(
        "[grounds.ink-shell.surface]",
        "[grounds.ink-shell]\nextends = \"ink-window\"\n\n[grounds.ink-shell.surface]",
    );
    assert!(matches!(
        ThemeFile::from_toml_str(&cycle),
        Err(ThemeError::GroundExtendsChain { .. })
    ));
}

// --------------------------------------------------------- file extends --

const CHILD: &str = r##"
schema = 2
id = "base-warm"
name = "Base, warm"
extends = "base"

[palette]
cream = "#FBF8F2"

[grounds.ink-shell.surface]
base = "@cream"
raised = "@ivory/0.5"

[grounds.ink-shell.glow]
amount = 1
"##;

#[test]
fn a_file_extends_another_and_inherits_what_it_leaves_out() {
    let parent = source(BASE);
    let child = source(CHILD);
    assert_eq!(child.extends(), Some("base"));

    let f = ThemeFile::from_sources(&child, Some(&parent)).unwrap();
    assert_eq!(f.id, "base-warm");
    assert_eq!(f.name, "Base, warm");
    // Left out: taken from the parent.
    assert_eq!(f.default_mode, Mode::Light);
    assert_eq!(f.families, base().families);
    assert_eq!(f.terminals, base().terminals);

    let shell = &f.grounds["ink-shell"];
    assert_eq!(shell.surface.base, Some(Color::rgb(0xFB, 0xF8, 0xF2)));
    // The child references the parent's palette.
    assert_eq!(shell.surface.raised, Some(IVORY.with_alpha(128)));
    // Keys the child leaves out of an overridden table are kept.
    assert_eq!(shell.surface.sunken, Some(IVORY.with_alpha(18)));
    assert_eq!(f.palette.len(), 3);
    // The file merge happens before the ground merge, so the extending
    // ground sees the child's override too.
    assert_eq!(f.grounds["ink-window"].surface.base, shell.surface.base);

    assert_eq!(
        f.warnings(),
        [Warning::UnknownKey {
            theme: "base-warm".into(),
            path: "grounds.ink-shell.glow".into()
        }]
    );

    // The merged file stands alone: it round-trips with no `extends`.
    let written = f.to_toml_string().unwrap();
    assert!(!written.contains("extends = \"base\""));
    let reread = ThemeFile::from_toml_str(&written).unwrap();
    assert_eq!(reread.grounds, f.grounds);
    assert_eq!(reread.palette, f.palette);
}

#[test]
fn a_file_without_extends_ignores_a_supplied_parent() {
    let f = ThemeFile::from_sources(&source(BASE), Some(&source(CHILD))).unwrap();
    assert_eq!(f, base());
}

#[test]
fn extends_without_its_parent_is_refused() {
    assert!(matches!(
        ThemeFile::from_toml_str(CHILD),
        Err(ThemeError::ExtendsNotFound { id, extends }) if id == "base-warm" && extends == "base"
    ));
    // A parent with the wrong id is not the parent.
    let other = source(&base_with("id = \"base\"", "id = \"other\""));
    assert!(matches!(
        ThemeFile::from_sources(&source(CHILD), Some(&other)),
        Err(ThemeError::ExtendsNotFound { .. })
    ));
}

#[test]
fn a_theme_extending_itself_is_refused() {
    let own = CHILD.replacen("extends = \"base\"", "extends = \"base-warm\"", 1);
    let s = source(&own);
    assert!(matches!(
        ThemeFile::from_sources(&s, Some(&s)),
        Err(ThemeError::ExtendsSelf { id }) if id == "base-warm"
    ));
}

#[test]
fn extends_is_one_level_so_chains_and_cycles_are_refused() {
    // base extends base-warm, base-warm extends base: a cycle.
    let looping_parent = source(&base_with(
        "id = \"base\"",
        "id = \"base\"\nextends = \"base-warm\"",
    ));
    match ThemeFile::from_sources(&source(CHILD), Some(&looping_parent)) {
        Err(ThemeError::ExtendsChain {
            id,
            parent,
            grandparent,
        }) => {
            assert_eq!((id.as_str(), parent.as_str()), ("base-warm", "base"));
            assert_eq!(grandparent, "base-warm");
        }
        other => panic!("expected ExtendsChain, got {other:?}"),
    }

    // A plain chain (grandchild → base-warm → base) is refused the same way.
    let grandchild = source(
        &CHILD
            .replacen("id = \"base-warm\"", "id = \"base-warmer\"", 1)
            .replacen("extends = \"base\"", "extends = \"base-warm\"", 1),
    );
    assert!(matches!(
        ThemeFile::from_sources(&grandchild, Some(&source(CHILD))),
        Err(ThemeError::ExtendsChain { .. })
    ));
}
