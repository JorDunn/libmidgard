//! The known-key list of the schema, and the two walks over a raw TOML
//! table that use it: unknown-key warnings, and color resolution.
//!
//! The walk is hand-written against these lists because `midgard-theme`
//! keeps to serde, toml and thiserror (no `serde_ignored`; spec 2.5). The
//! typed structs in `types.rs` must list the same keys: the round-trip
//! tests catch a key added to one and not the other.

use std::collections::BTreeMap;

use toml::{Table, Value};

use crate::warning::Warning;
use crate::{Color, ThemeError};

use super::value::{ColorValue, ValueError};

const TOP: &[&str] = &[
    "schema",
    "id",
    "name",
    "description",
    "extends",
    "default_mode",
    "families",
    "palette",
    "grounds",
    "modes",
    "type",
    "geometry",
    "motion",
    "motifs",
    "terminals",
];
const FAMILIES: &[&str] = &["ui", "display", "mono"];

/// Ground groups in which every known key is a color role.
const COLOR_GROUPS: &[(&str, &[&str])] = &[
    ("surface", &["base", "raised", "sunken"]),
    (
        "text",
        &[
            "primary",
            "secondary",
            "tertiary",
            "placeholder",
            "disabled",
        ],
    ),
    ("rule", &["hairline", "strong"]),
    ("fill", &["subtle", "default", "strong", "track"]),
    (
        "control",
        &["rest", "rest_text", "rest_hover", "rest_pressed", "border"],
    ),
    (
        "interaction",
        &[
            "focus",
            "active",
            "on_active",
            "active_hover",
            "active_pressed",
            "selection",
            "on_selection",
            "text_highlight",
            "on_text_highlight",
            "accent_text",
        ],
    ),
    (
        "status",
        &[
            "info",
            "success",
            "warning",
            "danger",
            "on_info",
            "on_success",
            "on_warning",
            "on_danger",
        ],
    ),
    ("category", &["c1", "c2", "c3"]),
];
/// `tint` is the only color; the rest are alphas.
const SCRIM: &[&str] = &[
    "tint",
    "boot",
    "shutdown",
    "lock_awake",
    "launcher",
    "overview",
    "capture",
    "modal",
    "canvas",
    "translucent_panel",
    "lock_rest",
];
const ELEVATION_LEVELS: &[&str] = &["popover", "overlay", "window"];
const ELEVATION_LEVEL: &[&str] = &["shadow", "outline"];
const SHADOW: &[&str] = &["color", "y", "blur"];

const MODES: &[&str] = &["light", "dark"];
const MODE_MAP: &[&str] = &["shell", "window", "terminal"];

const TYPE_ROLES: &[&str] = &[
    "clock",
    "title",
    "heading",
    "dialog_title",
    "section",
    "input_large",
    "body",
    "body_strong",
    "bar",
    "secondary",
    "meta",
    "label",
    "keycap",
    "code",
    "date",
];
const TYPE_ROLE: &[&str] = &["family", "size", "weight", "tracking", "case"];
const TYPE_METRICS: &[&str] = &["line_height"];

const RADIUS: &[&str] = &[
    "control",
    "row",
    "checkbox",
    "knob",
    "tile",
    "inset",
    "card",
    "popover",
    "popover_wide",
    "window",
    "selection",
    "indicator",
    "avatar",
];
const STROKE: &[&str] = &[
    "hairline",
    "rule_strong",
    "ring",
    "ring_offset",
    "window_border",
    "control_border",
    "checkbox_border",
    "icon",
];

const TRANSITION: &[&str] = &["duration", "easing"];
const MOTION: &[(&str, &[&str])] = &[
    ("hover", TRANSITION),
    ("popover", &["duration", "easing", "travel", "scale"]),
    ("wake", &["duration", "easing", "scale"]),
    ("toast_in", TRANSITION),
    ("toast_out", TRANSITION),
    ("flash", TRANSITION),
];
const MOTIFS: &[&str] = &["section_mark", "label_case"];

const TERMINAL_COLORS: &[&str] = &[
    "background",
    "foreground",
    "cursor",
    "cursor_text",
    "selection",
];
const ANSI_SETS: &[&str] = &["normal", "bright"];
const ANSI: &[&str] = &[
    "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
];

fn join(prefix: &str, key: &str) -> String {
    if prefix.is_empty() {
        key.to_string()
    } else {
        format!("{prefix}.{key}")
    }
}

fn names<'a>(pairs: &'a [(&'a str, &'a [&'a str])]) -> impl Iterator<Item = &'a str> {
    pairs.iter().map(|(name, _)| *name)
}

// ------------------------------------------------------ unknown keys --

/// Warn about every key of `root` the schema does not know.
///
/// A known key holding the wrong type is not reported here: the typed
/// parse refuses it later.
pub(super) fn unknown_keys(theme: &str, root: &Table) -> Vec<Warning> {
    let mut walk = Walk {
        theme,
        out: Vec::new(),
    };
    walk.check(root, "", TOP);

    walk.sub(root, "families", FAMILIES);
    // [palette] entries are names the author picks: none is unknown.

    if let Some(grounds) = table(root, "grounds") {
        for (name, ground) in grounds {
            let Some(ground) = ground.as_table() else {
                continue;
            };
            let prefix = join("grounds", name);
            let known: Vec<&str> = ["extends", "scrim", "elevation"]
                .into_iter()
                .chain(names(COLOR_GROUPS))
                .collect();
            walk.check(ground, &prefix, &known);
            for (group, keys) in COLOR_GROUPS {
                walk.sub_at(ground, &prefix, group, keys);
            }
            walk.sub_at(ground, &prefix, "scrim", SCRIM);
            let elevation_prefix = join(&prefix, "elevation");
            if let Some(elevation) = walk.sub_at(ground, &prefix, "elevation", ELEVATION_LEVELS) {
                for level in ELEVATION_LEVELS {
                    if let Some(lv) =
                        walk.sub_at(elevation, &elevation_prefix, level, ELEVATION_LEVEL)
                    {
                        walk.sub_at(lv, &join(&elevation_prefix, level), "shadow", SHADOW);
                    }
                }
            }
        }
    }

    if let Some(modes) = walk.sub(root, "modes", MODES) {
        for mode in MODES {
            walk.sub_at(modes, "modes", mode, MODE_MAP);
        }
    }

    let type_known: Vec<&str> = TYPE_ROLES.iter().copied().chain(["metrics"]).collect();
    if let Some(types) = walk.sub(root, "type", &type_known) {
        for role in TYPE_ROLES {
            walk.sub_at(types, "type", role, TYPE_ROLE);
        }
        walk.sub_at(types, "type", "metrics", TYPE_METRICS);
    }

    if let Some(geometry) = walk.sub(root, "geometry", &["radius", "stroke"]) {
        walk.sub_at(geometry, "geometry", "radius", RADIUS);
        walk.sub_at(geometry, "geometry", "stroke", STROKE);
    }

    let motion_known: Vec<&str> = names(MOTION).collect();
    if let Some(motion) = walk.sub(root, "motion", &motion_known) {
        for (transition, keys) in MOTION {
            walk.sub_at(motion, "motion", transition, keys);
        }
    }

    walk.sub(root, "motifs", MOTIFS);

    if let Some(terminals) = table(root, "terminals") {
        let known: Vec<&str> = TERMINAL_COLORS.iter().chain(ANSI_SETS).copied().collect();
        for (name, terminal) in terminals {
            let Some(terminal) = terminal.as_table() else {
                continue;
            };
            let prefix = join("terminals", name);
            walk.check(terminal, &prefix, &known);
            for set in ANSI_SETS {
                walk.sub_at(terminal, &prefix, set, ANSI);
            }
        }
    }

    walk.out
}

fn table<'t>(parent: &'t Table, key: &str) -> Option<&'t Table> {
    parent.get(key).and_then(Value::as_table)
}

struct Walk<'a> {
    theme: &'a str,
    out: Vec<Warning>,
}

impl Walk<'_> {
    /// Warn for each key of `t` (at `prefix`) not in `known`.
    fn check(&mut self, t: &Table, prefix: &str, known: &[&str]) {
        for key in t.keys() {
            if !known.contains(&key.as_str()) {
                self.out.push(Warning::UnknownKey {
                    theme: self.theme.to_string(),
                    path: join(prefix, key),
                });
            }
        }
    }

    /// Check the top-level table `key` of `root`, if it is a table.
    fn sub<'t>(&mut self, root: &'t Table, key: &str, known: &[&str]) -> Option<&'t Table> {
        self.sub_at(root, "", key, known)
    }

    /// Check the table `key` of `parent` (which sits at `prefix`).
    fn sub_at<'t>(
        &mut self,
        parent: &'t Table,
        prefix: &str,
        key: &str,
        known: &[&str],
    ) -> Option<&'t Table> {
        let t = table(parent, key)?;
        self.check(t, &join(prefix, key), known);
        Some(t)
    }
}

// --------------------------------------------------- color resolution --

/// Resolve every color value in a merged file against its `[palette]`,
/// rewriting each one in place as the hex color it names, so the typed
/// parse only ever sees hex. Unknown keys are left alone.
pub(super) fn resolve_colors(root: &mut Table) -> Result<(), ThemeError> {
    let palette = resolve_palette(root)?;

    if let Some(Value::Table(grounds)) = root.get_mut("grounds") {
        for (name, ground) in grounds.iter_mut() {
            let Value::Table(ground) = ground else {
                continue;
            };
            let prefix = join("grounds", name);
            for (group, keys) in COLOR_GROUPS {
                resolve_keys(ground, &prefix, group, keys, &palette)?;
            }
            resolve_keys(ground, &prefix, "scrim", &["tint"], &palette)?;

            let Some(Value::Table(elevation)) = ground.get_mut("elevation") else {
                continue;
            };
            let prefix = join(&prefix, "elevation");
            for level in ELEVATION_LEVELS {
                resolve_keys(elevation, &prefix, level, &["outline"], &palette)?;
                let Some(Value::Table(lv)) = elevation.get_mut(*level) else {
                    continue;
                };
                let path = join(&join(&prefix, level), "shadow");
                match lv.get_mut("shadow") {
                    Some(Value::Table(shadow)) => {
                        if let Some(color) = shadow.get_mut("color") {
                            resolve_value(color, &join(&path, "color"), &palette)?;
                        }
                    }
                    Some(Value::String(s)) if s != "none" => {
                        return Err(ThemeError::InvalidValue {
                            path,
                            reason: format!(
                                "expected \"none\" or {{ color, y, blur }}, got \"{s}\""
                            ),
                        });
                    }
                    _ => {}
                }
            }
        }
    }

    if let Some(Value::Table(terminals)) = root.get_mut("terminals") {
        for (name, terminal) in terminals.iter_mut() {
            let Value::Table(terminal) = terminal else {
                continue;
            };
            let prefix = join("terminals", name);
            for key in TERMINAL_COLORS {
                if let Some(v) = terminal.get_mut(*key) {
                    resolve_value(v, &join(&prefix, key), &palette)?;
                }
            }
            for set in ANSI_SETS {
                resolve_keys(terminal, &prefix, set, ANSI, &palette)?;
            }
        }
    }

    Ok(())
}

/// Parse `[palette]` (raw colors only: no references) and rewrite it as hex.
fn resolve_palette(root: &mut Table) -> Result<BTreeMap<String, Color>, ThemeError> {
    let mut palette = BTreeMap::new();
    let Some(entries) = root.get_mut("palette") else {
        return Ok(palette);
    };
    let Value::Table(entries) = entries else {
        return Err(ThemeError::InvalidValue {
            path: "palette".into(),
            reason: "expected a table of named colors".into(),
        });
    };
    for (name, v) in entries.iter_mut() {
        let path = join("palette", name);
        let parsed = match v {
            Value::String(s) => s.parse::<ColorValue>().map_err(|e| invalid(&path, e))?,
            _ => return Err(invalid(&path, ValueError::NotAColor)),
        };
        if matches!(parsed, ColorValue::Ref { .. }) {
            return Err(ThemeError::InvalidValue {
                path,
                reason: "palette entries are raw colors; a reference is not allowed here".into(),
            });
        }
        let color = parsed.resolve(&palette).map_err(|e| invalid(&path, e))?;
        *v = Value::String(color.to_string());
        palette.insert(name.clone(), color);
    }
    Ok(palette)
}

/// Resolve each of `keys` in the table `parent[group]`, if present.
fn resolve_keys(
    parent: &mut Table,
    prefix: &str,
    group: &str,
    keys: &[&str],
    palette: &BTreeMap<String, Color>,
) -> Result<(), ThemeError> {
    let Some(Value::Table(t)) = parent.get_mut(group) else {
        return Ok(());
    };
    let prefix = join(prefix, group);
    for key in keys {
        if let Some(v) = t.get_mut(*key) {
            resolve_value(v, &join(&prefix, key), palette)?;
        }
    }
    Ok(())
}

fn resolve_value(
    v: &mut Value,
    path: &str,
    palette: &BTreeMap<String, Color>,
) -> Result<(), ThemeError> {
    let Value::String(s) = v else {
        return Err(invalid(path, ValueError::NotAColor));
    };
    let color = s
        .parse::<ColorValue>()
        .and_then(|value| value.resolve(palette))
        .map_err(|e| invalid(path, e))?;
    *v = Value::String(color.to_string());
    Ok(())
}

fn invalid(path: &str, e: ValueError) -> ThemeError {
    match e {
        ValueError::UnknownName(name) => ThemeError::UnresolvedReference {
            path: path.to_string(),
            name,
        },
        other => ThemeError::InvalidValue {
            path: path.to_string(),
            reason: other.to_string(),
        },
    }
}
