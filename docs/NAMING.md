# Names of Midgard apps

How an app names itself on D-Bus, to the compositor and in the shared settings. Every
Midgard app follows this page. The names of this repository's crates, folders and
environment variables are in the [README](../README.md#coming-from-0x).

## The prefix

The prefix is **`io.nodetwo.Midgard`**. It replaces `io.saola`. Write it exactly like
this, with a capital M: D-Bus names are case-sensitive.

## Name the function, not the codename

What follows the prefix is what the app does: `Panel`, `Notifications`, `Files`. An app's
own name (`hlidskjalf`, `modgud`) never appears in a name that other programs match on.
An app can then get a new name without breaking the programs that talk to it. Settings
tables follow the same rule: `[panel]`, `[greeter]`.

## Forms

| What | Form | Example |
|---|---|---|
| D-Bus bus name | `<prefix>.<Function><version>` | `io.nodetwo.Midgard.Notifications1` |
| D-Bus interface | The same as the bus name | `io.nodetwo.Midgard.Notifications1` |
| D-Bus object path | The same, with slashes | `/io/nodetwo/Midgard/Notifications1` |
| App-id | `<prefix>.<Function>`, no version | `io.nodetwo.Midgard.Files` |
| Desktop file and icon | The app-id | `io.nodetwo.Midgard.Files.desktop` |

- **Version.** It starts at 1 and goes up only when a change breaks callers.
- **More than one interface.** An app may serve interfaces beside its main one, each with
  its own function name. The panel serves `ClaudeCode1`, for example.
- **Standard names.** An app that takes the place of a standard service uses that
  service's name, such as `org.freedesktop.Notifications`.

## App names

An app's repository, program and package have the app's own name. The alias says what the app
does: it is a symlink to the program, installed by the same package. Neither is used on
D-Bus or as an app-id; see "Forms" above.

| App | Repository, program and package | Alias |
|---|---|---|
| Panel | `hlidskjalf` | `midgard-panel` |
| Greeter | `modgud` | `midgard-greeter` |
| Session (idle, sleep and locking) | `vordr` | `midgard-session` |
| Lock screen | `gleipnir` | `midgard-lockscreen` |
| Notifications | `ratatoskr` | `midgard-notifications` |
| Files | `skidbladnir` | `midgard-files` |
| Capture | `skuggsja` | `midgard-capture` |
| Launcher | `gungnir` | `midgard-launcher` |
| Keyboard | `rista` | `midgard-keyboard` |
| Settings | `ivaldi` | `midgard-settings` |
| Portal | `bifrost` | `midgard-portal` |

Until an app is renamed, its repository, program and package are still called
`saola-<function>`.

An app that starts another app uses the alias, so that a new name for that app cannot
break it. The session app starts `midgard-lockscreen`, for example.

### The portal's names

bifrost is Midgard's portal backend: it answers the requests that apps make through
xdg-desktop-portal. Its other names are:

| What | Name |
|---|---|
| Function | `Portal` |
| D-Bus bus name | `io.nodetwo.Midgard.Portal1` |
| App-id | `io.nodetwo.Midgard.Portal` |
| systemd user unit | `midgard-portal.service` |
| Settings table | `[portal]` |
| Environment variables | `MIDGARD_PORTAL_<NAME>` |

A portal backend keeps the Midgard prefix in its bus name, as vordr's
`io.nodetwo.Midgard.Appearance1` did, because the `DBusName` key of its `.portal` file
can name any bus name.

## Variables, folders and services

An environment variable, a system folder or a service that belongs to one app is named by
function:

| What | Form | Example |
|---|---|---|
| Environment variable | `MIDGARD_<FUNCTION>_<NAME>` | `MIDGARD_CAPTURE_FFMPEG_LOGLEVEL` |
| System folder | `midgard-<function>` | `/var/lib/midgard-greeter` |
| systemd user unit | `midgard-<function>.service` | `midgard-session.service` |
| PAM service | `midgard-<function>` | `/etc/pam.d/midgard-lockscreen` |

Settings and saved state that belong to a user are in the shared Midgard folders; see the
[README](../README.md#shared-settings).

## Shared settings tables

These tables of `config.toml` belong to no single app. Their keys are in the
[README](../README.md#shared-settings).

| Table | What it holds |
|---|---|
| `[wallpaper]` | The wallpaper |
| `[input]` | Keyboard, touchpad and mouse |
| `[displays]` | Monitors: mode, scale, position, rotation, on or off |
| `[layout]` | Space around windows, and column widths |
| `[key-bindings]` | Key bindings |

The last four are settings of the niri compositor. The session app writes them to two
files in the folder of the user's niri config:

| File | What it holds | Where the user includes it |
|---|---|---|
| `midgard-outputs.kdl` | `[displays]` | At the top of the niri config |
| `midgard.kdl` | The other three, and the look of the theme | At the end of the niri config |

niri uses the first block for a monitor, but the later value of every other setting. Apps
take both names from `midgard_config::niri` (`OUTPUTS_FILE` and `MAIN_FILE`).

## Folders for pages and plugins

The settings app (`io.nodetwo.Midgard.Settings`) shows pages that other packages add. It
looks for them in shared data folders:

| What | Folder | Example |
|---|---|---|
| Page files | `midgard/pages` | `/usr/share/midgard/pages/files.toml` |
| Python plugins | `midgard/plugins` | `/usr/share/midgard/plugins` |

Each one is searched first in the user data folder (`$XDG_DATA_HOME`, by default
`~/.local/share`) and then in the system data folders (`$XDG_DATA_DIRS`, by default
`/usr/local/share` and `/usr/share`). A page file is named by function, like a settings
table: `files.toml`, not `skidbladnir.toml`.

Apps get these folders from `midgard_theme::paths::data_search_dirs`, not from their own
path rules.

## Old names

An app does not read old names and does not move old files. The user moves them by hand,
and the app's release notes say which.

**The session app and the lock screen are renamed together.** With only one of them
renamed, the machine may not lock.

## Release tags

| Repository | Form | Example |
|---|---|---|
| An app | `v<version>` | `v1.2.0` |
| This one, which holds several crates | `<crate>-v<version>` | `libmidgard-v2.2.0` |

## Old and new names

| Old | New | Served by | Used by |
|---|---|---|---|
| `io.saola.Capture1` | `io.nodetwo.Midgard.Capture1` | capture | notifications |
| `io.saola.Notifications1` | `io.nodetwo.Midgard.Notifications1` | notifications | panel |
| `io.saola.ClaudeCode1` | `io.nodetwo.Midgard.ClaudeCode1` | panel | its Claude Code scripts |
| `io.saola.Antigravity1` | `io.nodetwo.Midgard.Antigravity1` | panel | its Antigravity scripts |
| `io.saola.Files1` | `io.nodetwo.Midgard.Files1` | files | files |
| `io.saola.Files` (app-id) | `io.nodetwo.Midgard.Files` | files | its desktop file |
| `saola-greeter` (app-id) | `io.nodetwo.Midgard.Greeter` | greeter | its niri config |
| `io.saola.Keyboard1` (planned) | `io.nodetwo.Midgard.Keyboard1` | keyboard | launcher |
| `io.saola.Launcher1` (planned) | `io.nodetwo.Midgard.Launcher1` | launcher | |

The panel's object paths `/io/saola/ClaudeCode` and `/io/saola/Antigravity` have no
version today. The new ones do.

**Panel, notifications and capture change together.** They call each other, so a mix of
old and new names stops notifications from working with the panel or with captures. If
you copied the panel's scripts to another place, update the copies at the same time.

## Not decided yet

- The namespaces of layer-shell surfaces (`saola-capture-overlay` and others today).
