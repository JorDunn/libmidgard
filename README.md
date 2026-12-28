# libmidgard

The design system for **Midgard**, a Linux desktop environment written in Rust.

This is the one place the Midgard look is defined. The panel, greeter, launcher, and
notifications all pull their colors, typography, shapes, and widget styles from here —
so the whole desktop stays a single coherent thing instead of a collection of apps that
happen to ship together.

<!-- screenshot: gallery, Widgets page, shell chrome -->

## The look

Midgard's look is a theme. A theme is one TOML file. It sets the colors, the type, the
shapes and the motion.

- **Modes.** Every theme has a light mode and a dark mode.
- **Contexts.** A widget sits in shell chrome (panel, launcher, lock screen) or inside an
  app window. A theme may draw the two differently.
- **Roles.** Widgets ask for a role, such as `control.rest`, `interaction.active` or
  `text.secondary`. They never ask for a color.

Two themes are built in:

- **Index** (the default): monochrome, square, hairlines, IBM Plex Sans and Mono.
- **Classic**: the Saola v1 look. Ink, ivory and one terracotta accent, pills and large
  radii.

Some things are the same in every theme: the role names, the layout sizes, what may
animate, and a visible focus ring.

You pick the theme and mode in `~/.config/midgard/theme.toml`:

```toml
schema = 2
theme = "index"   # "index", "classic" or the id of your own theme
mode = "auto"     # "auto", "light" or "dark"
```

The [style guide](design/MIDGARD-STYLE-GUIDE.md) holds the design rules. The
[v2 spec](docs/midgard-v2/SPEC.md) holds the technical design. The built-in themes are
[`themes/index.toml`](crates/midgard-theme/themes/index.toml) and
[`themes/classic.toml`](crates/midgard-theme/themes/classic.toml).

## See it

```bash
cargo run --example gallery
```

The gallery needs a Wayland or X11 session. It has five pages: Widgets, Colors,
Typography, Spacing and Matrix. Matrix shows Index and Classic, light and dark, with
shell and window side by side.

The sidebar picks the theme and the mode, and toggles between shell and window. Picking
a theme or mode is real: it saves your `theme.toml`, and a light or dark pick also sets
the system color scheme. The gallery restyles when the file or the system setting changes.

## What's inside

- **`midgard-theme`**: the design tokens and theme files as pure data (serde and TOML, no
  GUI dependencies). It also holds the exporters: `midgard-theme export alacritty` prints an
  Alacritty `colors.*` config for a theme and mode, `midgard-theme export ghostty`
  prints a [Ghostty theme file](#ghostty-colors), `midgard-theme export niri` prints
  the [window look for niri](#niri), and `midgard-theme export oh-my-posh` prints a
  [shell prompt and a Claude Code status line](#shell-prompt-and-claude-code-status-line).
- **`libmidgard`**: style helpers for [iced](https://iced.rs) 0.14. This is what Midgard
  apps import. Its `live` feature watches `theme.toml`, the active theme file and the
  system appearance, hands out resolved themes, and writes the system color scheme.
- **`midgard-config`**: reads the [shared settings file](#shared-settings) of the Midgard
  apps. No GUI dependencies. Its `watch` feature tells a running app when its settings
  change. Its `write` feature [saves settings](#saving-settings) and the
  [user's own themes](#saving-themes). Its `state` feature gives
  an app a [database of its own](#saved-state).

## Use it

Pin a release tag:

```toml
[dependencies]
iced = "0.14"
libmidgard = { git = "https://github.com/MidgardDesktop/libmidgard", tag = "libmidgard-v2.1.0", version = "2.1.0", features = ["live"] }
```

```rust
use iced::widget::button;
use midgard::theme::Mode;
use midgard::{style, Chrome, Theme};

let theme = Theme::index(Mode::Dark);
let wifi: iced::widget::Button<'_, ()> =
    button("Wi-Fi").style(style::button::rest(&theme, Chrome::Shell));
```

Every style helper takes the theme and the chrome context it renders in. The API docs
cover the rest.

The `live` feature adds `midgard::live`. Take the first theme from `live::initial()`
and follow `live::subscription()`. The app then restyles without a restart, also when
`~/.config/midgard` does not exist yet at start. The subscription's first event is the
theme at that moment, usually the one the app already has. `live` also turns on iced's `tokio`
feature, so iced's default executor is the Tokio one. An app that sets its own executor
has to use a Tokio one.

## Data folders

Files that other packages add, such as the settings app's page files and plugins, live in
shared data folders. `midgard::theme::paths::data_search_dirs("pages")` lists them in
search order: `~/.local/share/midgard/pages` (or under `$XDG_DATA_HOME`), then
`midgard/pages` in each folder of `$XDG_DATA_DIRS`, by default `/usr/local/share` and
`/usr/share`. It only builds paths, so a folder may not exist. The name is one folder
name; anything else gives an empty list. Tests call the same method on a
`paths::Env` of their own.

## Shared settings

All Midgard apps read one settings file, `~/.config/midgard/config.toml`. Each app has its
own table, named by what the app does. The keys here are examples; each app documents its
own:

```toml
[panel]
position = "bottom"
clock = true

[lockscreen]
blur = true
```

- `$MIDGARD_CONFIG_DIR` replaces the folder `~/.config/midgard`, as it does for
  `theme.toml`.
- Without a user file, apps read the system file, `/etc/xdg/midgard/config.toml` (or
  `midgard/config.toml` in the folders of `$XDG_CONFIG_DIRS`). The two are not merged.
- A mistake in the file never stops an app. At start the app uses its defaults, and while
  it runs it keeps its last good settings. The error names the line.
- A bad value in one table does not affect the other apps.

The theme stays in its own file, `theme.toml`.

### Wallpaper

The `[wallpaper]` table is shared: every app reads it in the same way, into
`midgard_config::Wallpaper`.

```toml
[wallpaper]
path = "~/Pictures/hills.png"
use_on_login_screen = false
login_screen_path = "~/Pictures/lake.png"
```

- `path` is the desktop image. It is unset by default. It must be absolute or start with
  `~/`; `~` is your home folder. A relative path is an error that names the key.
- On the desktop, an app draws its usual plain background when `path` is unset or the image
  cannot be read.
- `use_on_login_screen` says whether the login screen uses the same image as `path`. It
  is off by default, because turning it on lets a copy of the image leave your home
  folder.
- `login_screen_path` is a separate image for the login screen. It is unset by default,
  and follows the same path rules as `path`. Naming an image here is your consent to a
  copy of it leaving your home folder.
- The login screen gets `login_screen_path` when it is set, whatever
  `use_on_login_screen` says. When it is unset, the login screen gets `path` if
  `use_on_login_screen` is on. Otherwise it draws its plain background.
  A `login_screen_path` that cannot be read also gives the plain background of the login
  screen, not the image in `path`.
  `Wallpaper::login_screen_image` gives this answer, so that every app follows one rule.
- The greeter does not read `[wallpaper]`, none of its keys.

An app reads its table into a type of its own with `midgard-config`. Pin it to the same tag
as `libmidgard`; with two different tags, Cargo builds `midgard-theme` twice:

```toml
[dependencies]
libmidgard = { git = "https://github.com/MidgardDesktop/libmidgard", tag = "libmidgard-v2.1.0", version = "2.1.0", features = ["live"] }
midgard-config = { git = "https://github.com/MidgardDesktop/libmidgard", tag = "libmidgard-v2.1.0", version = "2.1.0", features = ["watch"] }
serde = { version = "1", features = ["derive"] }
```

```rust
use midgard_config::{Config, Event};
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
struct Panel {
    position: String,
    clock: bool,
}

impl Default for Panel {
    fn default() -> Self {
        Panel { position: "top".into(), clock: true }
    }
}

async fn follow_settings() {
    let config = Config::new();
    let loaded = config.load::<Panel>("panel");
    if let Some(error) = &loaded.error {
        eprintln!("{error}"); // for example: .../config.toml:2: in [panel]: invalid type ...
    }

    // Needs the `watch` feature. An event comes only when the panel's own settings change.
    let mut watcher = config.watch("panel", &loaded);
    while let Some(event) = watcher.next().await {
        match event {
            Event::Changed(panel) => println!("{panel:?}"),
            Event::Error(error) => eprintln!("{error}"),
            _ => {}
        }
    }
}
```

`Config::in_dir` serves an app's `--config-dir` option. `Config::system` skips the user's
file, for the greeter, which runs as another user. The API docs show how to connect the
watcher to iced.

### Saving settings

An app can also change values in the file, with the `write` feature of `midgard-config`:

```rust
use midgard_config::{Config, ConfigError};

fn save() -> Result<(), ConfigError> {
    let saved = Config::new()
        .edit("panel")
        .set("position", "bottom")
        .set("window-title.max-chars", 40) // in the nested table [panel.window-title]
        .remove("clock") // the app uses its default again
        .save()?;
    if let Some(system) = saved.copied_from {
        println!("Your settings started as a copy of {}", system.display());
    }
    Ok(())
}
```

- Only the given keys change. Comments, order, spacing and the other tables stay as they
  are. All the changes are saved, or none.
- A missing file, folder or table is made. A file with a mistake in it is not touched, and
  the error names the line.
- **The first save of a user who has only a system file** copies that file and then makes
  the change. Files are not merged, so without the copy all other system settings would be
  lost for that user. Later changes to the system file no longer reach the user;
  `copied_from` lets the app say so. A system file is never written.
- The new file replaces the old one in one step. If `config.toml` is a symbolic link, its
  target is updated and the link stays. The exception is a system file: a save that would
  change one through a link, such as a link into `/etc/xdg/midgard`, is refused.
- Saves of several apps wait for each other, so none is lost. A text editor does not wait:
  if it has the file open, it can still overwrite a save.
- A save waits for the disk, so keep it off the UI thread.

The same feature saves the theme, the mode and the motion setting to `theme.toml`, for an
app that changes the look of the whole desktop. A running app with the `live` feature of
`libmidgard` restyles:

```rust
use midgard::theme::{Mode, Preference, Selection};
use midgard_config::Config;

fn dark_mode() -> Result<(), Box<dyn std::error::Error>> {
    let mut selection = Selection::discover()?;
    selection.mode = Preference::Fixed(Mode::Dark);
    Config::new().save_selection(&selection)?;
    Ok(())
}
```

`theme`, `mode` and `reduce_motion` are all written, also when a value is `auto`. Comments
and other keys stay, and the rules above for a system file apply. After the save, also call
`midgard::live::system::sync_color_scheme_change` with the selections before and after it, so
GTK and Qt apps follow. It writes only when the mode changed. A change to `auto` clears the
system light or dark setting, so that Midgard does not follow its own earlier choice.

### Saving themes

The `write` feature also saves the user's own themes, for an app with a theme editor. Such a
theme is a file in `~/.config/midgard/themes` that extends another theme and states only what
differs:

```rust
use midgard::theme::Color;
use midgard_config::{Config, ConfigError};

fn my_theme() -> Result<(), ConfigError> {
    let config = Config::new();
    let saved = config
        .create_theme("my-index", "My Index", "index") // id, name, base
        .set("grounds.light.interaction.active", Color::rgb(0x3D, 0x6A, 0x8F))
        .set("geometry.radius.control", 6)
        .save()?;
    for warning in &saved.warnings {
        println!("{warning}"); // too little contrast, for example
    }

    config
        .edit_theme("my-index")
        .remove("geometry.radius.control") // the value of Index again
        .save()?;
    Ok(())
}
```

- A key is the whole path in the theme file. A key that no theme has is an error, so a
  typing mistake does not end up in the file. So is a new ground or terminal palette that
  nothing uses: set it and the mode that uses it in one save.
- A change with which the theme would not load is refused, and the error names the key.
  Contrast warnings do not stop a save.
- A new theme cannot take the id of another theme. Only files of the user are changed, never
  a built-in theme or one in a data folder. A save that would change one through a symbolic
  link, in either direction, is refused.
- The base must be a theme that does not extend another one.
- Only the saved theme is checked. A change to a theme that others extend can stop those from
  loading.
- Save when the user finished a change, not on each step of a slider or a color picker: every
  save loads and checks the theme, waits for the disk and makes the running apps restyle.
- The rest works as for settings: other keys and comments stay, and the file is replaced in
  one step.

### niri settings

Four shared tables hold the settings of the niri compositor that Midgard can change. The
settings app saves them, and the session app writes them to two files that your niri
config includes: the monitors to `midgard-outputs.kdl`, and the rest to `midgard.kdl`.
The types are in `midgard_config::niri`.

```toml
[input.keyboard]
repeat-delay = 300
repeat-rate = 40
numlock = true
xkb.layout = "us,de"

[input.touchpad]
tap = true
accel-speed = 0.2

[displays."Dell Inc. U2720Q 1234"]
mode = "3840x2160@59.997"
scale = 1.5
position = { x = 1707, y = 0 }

[layout]
gaps = 12
preset-column-widths = [{ proportion = 0.5 }, { fixed = 1280 }]

[key-bindings]
"Mod+Q" = { action = "close-window" }
"Mod+T" = { action = "spawn", args = ["alacritty", "--hold"] }
```

Keys and values have the names that niri 26.04 gives them, and
[niri's documentation](https://niri-wm.github.io/niri/) explains them.

| Table | Key | Value |
|---|---|---|
| `[input.keyboard]` | `repeat-delay` | Milliseconds, 0 to 65535 |
| | `repeat-rate` | Repeats per second, 0 to 255. 0 turns repeating off |
| | `numlock` | `true` or `false` |
| `[input.keyboard.xkb]` | `layout`, `variant`, `options` | A text, with commas between several |
| `[input.touchpad]` | `tap`, `dwt` (off while typing) | `true` or `false` |
| `[input.touchpad]` and `[input.mouse]` | `natural-scroll` | `true` or `false` |
| | `accel-speed` | -1 to 1 |
| | `accel-profile` | `"adaptive"` or `"flat"` |
| | `scroll-method` | `"no-scroll"`, `"two-finger"`, `"edge"` or `"on-button-down"` |
| `[displays."<monitor>"]` | `off` | `true` or `false` |
| | `mode` | `"<width>x<height>"` or `"<width>x<height>@<hertz>"`, as the monitor reports it |
| | `scale` | 0 to 10 |
| | `position` | `{ x = <number>, y = <number> }`, both whole and in logical pixels |
| | `transform` | `"normal"`, `"90"`, `"180"`, `"270"`, `"flipped"`, `"flipped-90"`, `"flipped-180"` or `"flipped-270"` |
| `[layout]` | `gaps` | Logical pixels, 0 to 65535 |
| | `center-focused-column` | `"never"`, `"always"` or `"on-overflow"` |
| | `preset-column-widths` | A list of `{ proportion = <number> }` (above 0, up to 10000) and `{ fixed = <pixels> }` (1 to 100000). An empty list gives niri's own widths |
| | `default-column-width` | One such width, or `"window"` to let the window decide |
| `[key-bindings]` | The keys, such as `"Mod+Shift+Slash"` | `{ action = "<niri action>", args = [...] }`. `args` can be left out for an action without arguments |

- **Unset.** No key is set by default, and Midgard writes nothing for an unset key, so your
  own niri config applies. niri takes some blocks whole, though. Once you set one key for a
  monitor, in `[input.keyboard.xkb]`, in `[input.touchpad]` or in `[input.mouse]`, your own
  block for it no longer counts, and the keys that you did not set get niri's defaults.
- **A wrong value** is left out, with a warning that names the key, such as
  `input.keyboard.repeat-rate`. All other values stay in force.
- **Monitors** are named as in niri: by connector (`eDP-1`), or by make, model and serial.
  Upper and lower case are the same. If two entries name one monitor, the one with make,
  model and serial wins.
- **Key bindings.** A binding replaces your own one for the same keys, but your
  `Super+Q` wins over `Mod+Q` here. Remove an entry to get your own binding back: niri has
  no way to turn one off from an included file. The options that niri has for a binding or
  an action, such as `repeat` or `show-pointer`, cannot be set here.
- Key names are not checked against the list of all keys, so `Mod+Foo` gives no warning.
  niri then refuses the whole file that holds it.

## Saved state

An app with history or searchable data can keep it in a small SQLite database,
`~/.local/state/midgard/<app>/state.db`. Each app has its own. Turn on the `state` feature
of `midgard-config`:

```toml
[dependencies]
midgard-config = { git = "https://github.com/MidgardDesktop/libmidgard", tag = "libmidgard-v2.1.0", version = "2.1.0", features = ["state"] }
```

The app lists the steps that make its tables. Each step runs once, and a new version of the
app adds its steps at the end:

```rust
use midgard_config::state::{self, rusqlite, Upgrade};

const UPGRADES: &[Upgrade] = &[
    |tx| tx.execute_batch("CREATE TABLE search (text TEXT NOT NULL)"),
    |tx| tx.execute_batch("ALTER TABLE search ADD COLUMN used_at INTEGER"),
];

fn remember(text: String) -> rusqlite::Result<()> {
    let opened = state::open("launcher", UPGRADES);
    if let Some(error) = &opened.error {
        eprintln!("{error}");
    }
    // Without a database, the app runs without saved state.
    if let Some(db) = &opened.database {
        db.execute("INSERT INTO search (text) VALUES (?1)", [text])?;
    }
    Ok(())
}

// Database calls can wait for the disk or for another process, so keep them off the UI
// thread.
std::thread::spawn(|| remember("terminal".into()));
```

- An app opens its database once and keeps it on a thread of its own. The API docs show
  how the UI sends work to it.
- The folder and its files are private to the user (modes 0700 and 0600).
- A failed step leaves the database as it was.
- A damaged database is moved to `state-damaged-1.db` in the same folder and the app starts
  with a new one. The error says so once, at that start. Nothing deletes the old file;
  delete it yourself when you do not need it.
- A database that cannot be read or written, for example on a failing or full disk, stays
  where it is, and the app runs without saved state. Before a damaged database is moved,
  all of its files are read to the end; if one cannot be read, nothing moves.
- A database from a newer version of the app is not changed, and the app runs without
  saved state.
- `$MIDGARD_STATE_DIR` replaces the folder `~/.local/state/midgard`, for tests.

SQLite is compiled into the app, so building it needs a C compiler (`cc`), and the first
build takes longer. Use the `rusqlite` that `midgard_config::state` exports: an app cannot
contain two versions of it.

## Ghostty colors

Save the light and the dark colors of your theme as two Ghostty themes:

```bash
mkdir -p ~/.config/ghostty/themes
midgard-theme export ghostty --mode light > ~/.config/ghostty/themes/midgard-light
midgard-theme export ghostty --mode dark > ~/.config/ghostty/themes/midgard-dark
```

Then select both in your Ghostty config:

```
theme = light:midgard-light,dark:midgard-dark
```

Ghostty now follows the system light and dark setting by itself. When you change the
desktop theme, run the two export commands again and reload Ghostty's config
(`ctrl+shift+,` on Linux). On Linux, `window-theme = ghostty` also colors Ghostty's own
title bar from the terminal colors.

## niri

niri 25.11 or later can take its window look from your theme: the border, the shadow,
the window corners, the tab and insert hint colors and the overview. Save it next to your
niri config:

```bash
midgard-theme export niri > ~/.config/niri/midgard.kdl
```

Then add this line at the end of `~/.config/niri/config.kdl`, at the top level, outside
every block:

```kdl
include "midgard.kdl"
```

Save the file first: niri reports an error for an include of a missing file.

Between top-level sections, the position of the line decides what wins. The theme
replaces what you set above the line, and what you set below it replaces the theme. A
gradient that you set above the line for a border or tab color gives way to the theme's
color.

Some settings beat the theme wherever they are:

- `border`, `focus-ring`, `shadow` or `tab-indicator` in a window rule, for the windows
  that the rule matches.
- A `layout` block inside `output` or `workspace`.
- `backdrop-color` inside `output`, for the overview of that output.

Between window rules, the position counts again. The export has a rule that sets the
corner radius of every window, so put a rule with a radius of its own below the line.

The export sets nothing else. Gaps, struts, keys, outputs, `prefer-no-csd` and the
wallpaper stay yours.

niri does not follow the system light and dark setting. After you change the theme or the
mode, run the export again. niri sees the new file and reloads by itself.

## Shell prompt and Claude Code status line

[oh-my-posh](https://ohmyposh.dev) can draw your shell prompt and the Claude Code status
line in your terminal's colors. Save both configs:

```bash
mkdir -p ~/.config/oh-my-posh
midgard-theme export oh-my-posh > ~/.config/oh-my-posh/midgard.toml
midgard-theme export oh-my-posh --layout claude > ~/.config/oh-my-posh/midgard-claude.toml
```

Then add one line to your shell's config:

```bash
# ~/.zshrc
eval "$(oh-my-posh init zsh --config ~/.config/oh-my-posh/midgard.toml)"

# ~/.bashrc
eval "$(oh-my-posh init bash --config ~/.config/oh-my-posh/midgard.toml)"

# ~/.config/fish/config.fish
oh-my-posh init fish --config ~/.config/oh-my-posh/midgard.toml | source
```

bash shows the right side of the prompt (exit code, tool versions, duration and time)
only with [ble.sh](https://github.com/akinomyoga/ble.sh).

For the status line, add this to `~/.claude/settings.json`:

```json
{
  "statusLine": {
    "type": "command",
    "command": "oh-my-posh claude --max-columns-less 4 --config ~/.config/oh-my-posh/midgard-claude.toml"
  }
}
```

Claude Code keeps 4 columns of the line for itself, so `--max-columns-less 4` stops it
from cutting off the end. When the line does not fit, the repository part on the right is
hidden.

The configs name only the terminal's colors, so there is no `--mode`: light and dark come
from the terminal, for example from the [Ghostty themes](#ghostty-colors) above. The
theme decides the shape of the prompt's blocks, rounded or square. After you change the
theme, run the export commands again. The status line uses the new file at its next
update. A shell that is already running keeps the old prompt, so open a new one.

Both use [Nerd Font](https://www.nerdfonts.com) glyphs, so set your terminal to such a
font. The bare Linux console has no such font. To keep its plain prompt, run the init
line only elsewhere:

```bash
[ "$TERM" != linux ] && eval "$(oh-my-posh init zsh --config ~/.config/oh-my-posh/midgard.toml)"
```

In fish:

```fish
test "$TERM" != linux; and oh-my-posh init fish --config ~/.config/oh-my-posh/midgard.toml | source
```

### Your own changes

The next export replaces both files, so keep your changes in a file of your own that
builds on one of them. Save this as `~/.config/oh-my-posh/mine.toml` and use it in the
init line in place of `midgard.toml`:

```toml
version = 4
extends = "midgard.toml"

[[blocks]]
type = "rprompt"

# Change a segment: give its type, and only the keys that differ.
[[blocks.segments]]
type = "time"
options = { time_format = "15:04:05" }

# Add a segment. It goes after the others in its block.
[[blocks.segments]]
type = "shell"
style = "plain"
foreground = "magenta"
template = " {{ .Name }}"
```

A block is found by its `type` and `alignment`, a segment by its `alias` or else its
`type`. If you add several segments to one block, their order is not fixed. The status
line's segments have the aliases `model`, `context`, `five-hour` and `seven-day`:

```toml
version = 4
extends = "midgard-claude.toml"

[[blocks]]
type = "prompt"
alignment = "left"

[[blocks.segments]]
type = "claude"
alias = "model"
template = "<cyan>{{ .Model.DisplayName }}</>"
```

## Coming from 0.x

The desktop was called Saola up to 0.x and is now called Midgard. Nothing reads the old
names, so change all of these:

| 0.x | 2.0 |
|---|---|
| package `saola-theme` | package `libmidgard` |
| `use saola_theme::...` | `use midgard::...` |
| `saola_theme::tokens` | `midgard::theme` |
| package `saola-tokens`, `saola_tokens` | package `midgard-theme`, `midgard_theme` |
| `~/.config/saola/` | `~/.config/midgard/` |
| `SAOLA_CONFIG_DIR` | `MIDGARD_CONFIG_DIR` |
| command `saola-export-alacritty` | `midgard-theme export alacritty` |

Move your settings folder yourself. The data and system folders follow the same pattern,
for example `/usr/share/midgard/themes`. D-Bus names and app-ids are in
[docs/NAMING.md](docs/NAMING.md). The API also changed in 2.0: the
[migration guide](docs/midgard-v2/SPEC.md#8-app-migration-guide) has the steps.

## Versions

Apps pin a release tag and move it when they choose. `libmidgard`, `midgard-theme` and
`midgard-config` share one version and follow semantic versioning: removing or renaming a
role, a helper or part of the settings API is a major release of all three. Each crate has
its own tag, but every tag covers the whole repository, so pin all of them to one.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in this work by you, as defined in the Apache-2.0 license, shall
be dual licensed as above, without any additional terms or conditions.

### Wallpaper credits

The photos in [`wallpapers/`](wallpapers/README.md) are by
[Norris Niman](https://unsplash.com/@norrisniman) and
[Carles Rabada](https://unsplash.com/@carlesrgm) on Unsplash. They are under the
[Unsplash License](https://unsplash.com/license), not the licenses above.
