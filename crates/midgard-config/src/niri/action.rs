use serde::{Serialize, Serializer};

use super::raw::{text, whole, Raw, Table};
use super::{Invalid, Warning};

/// What a key binding does: a niri action by its name, and its arguments.
///
/// ```
/// use midgard_config::niri::Action;
///
/// let action = Action::new("spawn", vec!["alacritty".into(), "--hold".into()])?;
/// assert_eq!(action.name(), "spawn");
/// assert!(Action::new("close-windw", vec![]).is_err());
/// # Ok::<(), midgard_config::niri::Invalid>(())
/// ```
///
/// The options that niri has for some actions, such as `show-pointer`, are not
/// part of this. They keep niri's defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    name: &'static str,
    args: Vec<Arg>,
}

/// One argument of an [`Action`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Arg {
    /// A text. niri reads a workspace given as a text as its name.
    Text(String),
    /// A whole number, not negative. niri reads a workspace given as a number
    /// as its place.
    Number(i64),
}

impl From<&str> for Arg {
    fn from(text: &str) -> Arg {
        Arg::Text(text.into())
    }
}

impl From<String> for Arg {
    fn from(text: String) -> Arg {
        Arg::Text(text)
    }
}

impl From<i64> for Arg {
    fn from(number: i64) -> Arg {
        Arg::Number(number)
    }
}

/// What arguments an action takes.
#[derive(Debug, Clone, Copy)]
enum Takes {
    Nothing,
    /// A program and its arguments.
    Command,
    Text,
    OptionalText,
    /// A number up to 255.
    Byte,
    Index,
    /// A number up to 255, or a name.
    Workspace,
    ColumnDisplay,
    /// Such as `50%`, `+10%`, `800` or `-50`.
    Size,
    /// `next`, `prev` or a number up to 255, all as a text.
    KeyboardLayout,
}

impl Action {
    /// An action that niri accepts, or what is wrong with it.
    pub fn new(name: &str, args: Vec<Arg>) -> Result<Action, Invalid> {
        let (name, takes) = find(name).map_err(Invalid)?;
        takes.check(&args).map_err(Invalid)?;
        Ok(Action { name, args })
    }

    /// niri's name for it, such as `close-window`.
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// The arguments, in order.
    pub fn args(&self) -> &[Arg] {
        &self.args
    }

    /// The names of all actions that a key can be bound to.
    pub fn names() -> impl Iterator<Item = &'static str> {
        ACTIONS.iter().map(|(name, _)| *name)
    }
}

/// As the value of a key in `[key-bindings]`.
impl Serialize for Action {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Entry<'a> {
            action: &'a str,
            #[serde(skip_serializing_if = "<[Arg]>::is_empty")]
            args: &'a [Arg],
        }
        let Action { name, args } = self;
        Entry { action: name, args }.serialize(serializer)
    }
}

/// The action in `entry`, the table of one binding.
pub(super) fn read(entry: &mut Table, warnings: &mut Vec<Warning>) -> Option<Action> {
    if !entry.has("action") {
        warnings.push(entry.warning("action", "is missing"));
        return None;
    }
    let (name, takes) = entry.take("action", warnings, |raw| find(&text(raw)?))?;
    let args = if entry.has("args") {
        entry.take("args", warnings, |raw| {
            let args = args(raw)?;
            takes.check(&args).map(|()| args)
        })?
    } else {
        if let Err(message) = takes.check(&[]) {
            warnings.push(entry.warning("args", message));
            return None;
        }
        Vec::new()
    };
    Some(Action { name, args })
}

fn args(raw: Raw) -> Result<Vec<Arg>, String> {
    let Raw::List(list) = raw else {
        return Err("must be a list".into());
    };
    let args = list.into_iter().map(|raw| match raw {
        Raw::Whole(_) => whole(0..=i64::MAX)(raw).map(Arg::Number),
        Raw::Text(_) => text(raw).map(Arg::Text),
        _ => Err("must hold only texts and whole numbers".into()),
    });
    args.collect()
}

fn find(name: &str) -> Result<(&'static str, Takes), String> {
    let action = ACTIONS.iter().find(|(known, _)| *known == name);
    action
        .copied()
        .ok_or_else(|| format!("{name:?} is not a niri action"))
}

impl Takes {
    /// Whether niri accepts `args`, or what it wants.
    fn check(self, args: &[Arg]) -> Result<(), String> {
        let nul = |arg: &Arg| matches!(arg, Arg::Text(text) if text.contains('\0'));
        if args.iter().any(nul) {
            return Err("must not hold a NUL character".into());
        }
        let (fits, wants) = match self {
            Takes::Nothing => (args.is_empty(), "nothing"),
            Takes::Command => (
                !args.is_empty() && args.iter().all(|arg| matches!(arg, Arg::Text(_))),
                "a program and its arguments, all as texts",
            ),
            Takes::Text => (matches!(args, [Arg::Text(_)]), "one text"),
            Takes::OptionalText => (matches!(args, [] | [Arg::Text(_)]), "one text or nothing"),
            Takes::Byte => (
                matches!(args, [Arg::Number(0..=255)]),
                "one number from 0 to 255",
            ),
            Takes::Index => (matches!(args, [Arg::Number(0..)]), "one number from 0"),
            Takes::Workspace => (
                matches!(args, [Arg::Number(0..=255) | Arg::Text(_)]),
                "one number from 0 to 255, or a name",
            ),
            Takes::ColumnDisplay => (
                matches!(args, [Arg::Text(text)] if text == "normal" || text == "tabbed"),
                "\"normal\" or \"tabbed\"",
            ),
            Takes::Size => (
                matches!(args, [Arg::Text(text)] if is_size(text)),
                "a size as a text, such as \"50%\", \"+10%\", \"800\" or \"-50\"",
            ),
            Takes::KeyboardLayout => (
                matches!(args, [Arg::Text(text)]
                    if text == "next" || text == "prev" || text.parse::<u8>().is_ok()),
                "\"next\", \"prev\" or the number of a layout, as a text",
            ),
        };
        if fits {
            Ok(())
        } else {
            Err(format!("this action takes {wants}"))
        }
    }
}

fn is_size(text: &str) -> bool {
    match text.strip_suffix('%') {
        Some(percent) => percent.parse().is_ok_and(f64::is_finite),
        None => text.parse::<i32>().is_ok(),
    }
}

use Takes::*;

/// Every action that niri 26.04 accepts in `binds`
/// (`niri-config/src/binds.rs`, `Action`).
const ACTIONS: &[(&str, Takes)] = &[
    ("quit", Nothing),
    ("suspend", Nothing),
    ("power-off-monitors", Nothing),
    ("power-on-monitors", Nothing),
    ("toggle-debug-tint", Nothing),
    ("debug-toggle-opaque-regions", Nothing),
    ("debug-toggle-damage", Nothing),
    ("spawn", Command),
    ("spawn-sh", Text),
    ("do-screen-transition", Nothing),
    ("screenshot", Nothing),
    ("screenshot-screen", Nothing),
    ("screenshot-window", Nothing),
    ("toggle-keyboard-shortcuts-inhibit", Nothing),
    ("close-window", Nothing),
    ("fullscreen-window", Nothing),
    ("toggle-windowed-fullscreen", Nothing),
    ("focus-window-in-column", Byte),
    ("focus-window-previous", Nothing),
    ("focus-column-left", Nothing),
    ("focus-column-right", Nothing),
    ("focus-column-first", Nothing),
    ("focus-column-last", Nothing),
    ("focus-column-right-or-first", Nothing),
    ("focus-column-left-or-last", Nothing),
    ("focus-column", Index),
    ("focus-window-or-monitor-up", Nothing),
    ("focus-window-or-monitor-down", Nothing),
    ("focus-column-or-monitor-left", Nothing),
    ("focus-column-or-monitor-right", Nothing),
    ("focus-window-down", Nothing),
    ("focus-window-up", Nothing),
    ("focus-window-down-or-column-left", Nothing),
    ("focus-window-down-or-column-right", Nothing),
    ("focus-window-up-or-column-left", Nothing),
    ("focus-window-up-or-column-right", Nothing),
    ("focus-window-or-workspace-down", Nothing),
    ("focus-window-or-workspace-up", Nothing),
    ("focus-window-top", Nothing),
    ("focus-window-bottom", Nothing),
    ("focus-window-down-or-top", Nothing),
    ("focus-window-up-or-bottom", Nothing),
    ("move-column-left", Nothing),
    ("move-column-right", Nothing),
    ("move-column-to-first", Nothing),
    ("move-column-to-last", Nothing),
    ("move-column-left-or-to-monitor-left", Nothing),
    ("move-column-right-or-to-monitor-right", Nothing),
    ("move-column-to-index", Index),
    ("move-window-down", Nothing),
    ("move-window-up", Nothing),
    ("move-window-down-or-to-workspace-down", Nothing),
    ("move-window-up-or-to-workspace-up", Nothing),
    ("consume-or-expel-window-left", Nothing),
    ("consume-or-expel-window-right", Nothing),
    ("consume-window-into-column", Nothing),
    ("expel-window-from-column", Nothing),
    ("swap-window-left", Nothing),
    ("swap-window-right", Nothing),
    ("toggle-column-tabbed-display", Nothing),
    ("set-column-display", ColumnDisplay),
    ("center-column", Nothing),
    ("center-window", Nothing),
    ("center-visible-columns", Nothing),
    ("focus-workspace-down", Nothing),
    ("focus-workspace-up", Nothing),
    ("focus-workspace", Workspace),
    ("focus-workspace-previous", Nothing),
    ("move-window-to-workspace-down", Nothing),
    ("move-window-to-workspace-up", Nothing),
    ("move-window-to-workspace", Workspace),
    ("move-column-to-workspace-down", Nothing),
    ("move-column-to-workspace-up", Nothing),
    ("move-column-to-workspace", Workspace),
    ("move-workspace-down", Nothing),
    ("move-workspace-up", Nothing),
    ("move-workspace-to-index", Index),
    ("move-workspace-to-monitor", Text),
    ("set-workspace-name", Text),
    ("unset-workspace-name", Nothing),
    ("focus-monitor-left", Nothing),
    ("focus-monitor-right", Nothing),
    ("focus-monitor-down", Nothing),
    ("focus-monitor-up", Nothing),
    ("focus-monitor-previous", Nothing),
    ("focus-monitor-next", Nothing),
    ("focus-monitor", Text),
    ("move-window-to-monitor-left", Nothing),
    ("move-window-to-monitor-right", Nothing),
    ("move-window-to-monitor-down", Nothing),
    ("move-window-to-monitor-up", Nothing),
    ("move-window-to-monitor-previous", Nothing),
    ("move-window-to-monitor-next", Nothing),
    ("move-window-to-monitor", Text),
    ("move-column-to-monitor-left", Nothing),
    ("move-column-to-monitor-right", Nothing),
    ("move-column-to-monitor-down", Nothing),
    ("move-column-to-monitor-up", Nothing),
    ("move-column-to-monitor-previous", Nothing),
    ("move-column-to-monitor-next", Nothing),
    ("move-column-to-monitor", Text),
    ("set-window-width", Size),
    ("set-window-height", Size),
    ("reset-window-height", Nothing),
    ("switch-preset-column-width", Nothing),
    ("switch-preset-column-width-back", Nothing),
    ("switch-preset-window-width", Nothing),
    ("switch-preset-window-width-back", Nothing),
    ("switch-preset-window-height", Nothing),
    ("switch-preset-window-height-back", Nothing),
    ("maximize-column", Nothing),
    ("maximize-window-to-edges", Nothing),
    ("set-column-width", Size),
    ("expand-column-to-available-width", Nothing),
    ("switch-layout", KeyboardLayout),
    ("show-hotkey-overlay", Nothing),
    ("move-workspace-to-monitor-left", Nothing),
    ("move-workspace-to-monitor-right", Nothing),
    ("move-workspace-to-monitor-down", Nothing),
    ("move-workspace-to-monitor-up", Nothing),
    ("move-workspace-to-monitor-previous", Nothing),
    ("move-workspace-to-monitor-next", Nothing),
    ("toggle-window-floating", Nothing),
    ("move-window-to-floating", Nothing),
    ("move-window-to-tiling", Nothing),
    ("focus-floating", Nothing),
    ("focus-tiling", Nothing),
    ("switch-focus-between-floating-and-tiling", Nothing),
    ("toggle-window-rule-opacity", Nothing),
    ("set-dynamic-cast-window", Nothing),
    ("set-dynamic-cast-monitor", OptionalText),
    ("clear-dynamic-cast-target", Nothing),
    ("toggle-overview", Nothing),
    ("open-overview", Nothing),
    ("close-overview", Nothing),
];
