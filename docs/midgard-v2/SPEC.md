# Midgard v2: the theme system

**Status:** draft, 2026-12-12. Q1 to Q11 all decided by the owner on 2026-12-19
(section 10); owner decisions complete, nothing awaits an owner answer.
2026-12-19: the integration branch is the permanent `dev`, not a `v2` branch (issue #69).
**Crates:** `midgard-theme` 2.0.0, `libmidgard` 2.0.0
**Decision record:** [`docs/decisions/saola-v2-theme-system.md`](../decisions/saola-v2-theme-system.md)
**Since:** `saola-appearance` is now `saola_theme::live`, behind the `live` feature (issue #140).
`saola-export-alacritty` is now `saola-tokens export alacritty`, in `saola_tokens::export` (issue #141).
**Since:** the desktop is called Midgard, not Saola (2026-12-22). `saola-theme` is now
`libmidgard`, imported as `midgard`; `saola-tokens` is now `midgard-theme` (issue #142).
Sections 10 and 11 and the lines above keep the old names.

This is a specification. It changes no code. Values marked **(proposed)** had no
design source; the owner approved them all on 2026-12-19 (Q11; section 10 lists every
one, and V39 changed from 0.56 to 0.57 in that review); every other value comes from v1
(`design/saola-tokens.json`, `themes/saola.toml`), from the Index mockup
(`nodetwo_io/docs/design/2026-12-restyle/05-index-v2/index.html`), or from the
restyled site's `nodetwo_io/src/styles/site.css` (section 4.6).

---

## Contents

1. [Goals and non-goals](#1-goals-and-non-goals)
2. [Theme files](#2-theme-files)
3. [Roles, type, geometry, elevation, motion](#3-roles-type-geometry-elevation-motion)
4. [The two themes: values and contrast](#4-the-two-themes-values-and-contrast)
5. [Live switching](#5-live-switching)
6. [The libmidgard helper API](#6-the-libmidgard-helper-api)
7. [Breaking changes and releasing 2.0.0](#7-breaking-changes-and-releasing-200)
8. [App migration guide](#8-app-migration-guide)
9. [Style guide rewrite](#9-style-guide-rewrite)
10. [Risks and open questions](#10-risks-and-open-questions)
11. [Epic and tasks](#11-epic-and-tasks)

---

## 1. Goals and non-goals

### What Midgard fixes, and what a theme may change

The split comes from the owner and governs every section below. Contrast, colours and
similar choices belong to the theme author (decided 2026-12-19): Midgard measures
contrast and reports it, and never refuses a theme for it.

| Midgard fixes (every theme, every mode) | A theme may change |
|---|---|
| Role names (section 3) and what each role means | Every color |
| Layout sizes: panel heights, widths, gaps, hit targets, row heights, paddings | Type: families, sizes, weights, tracking, case |
| Accessibility behaviour: focus visibility, touch targets (`design/TOUCH.md`), reduced motion. Contrast is not fixed: it is measured and reported (section 4.4) | Geometry: radii, borders, stroke widths, icon stroke (except the mark in the bar: `design/MIDGARD-STYLE-GUIDE.md`, "Icons") |
| Behaviour: what may animate, notification timing, the session semaphore's breathing split, popover rules, the marquee | Elevation: shadows and outlines |
| The two contexts (shell, window) and the two modes (light, dark) | Motion: durations, easing, travel distances |

### Goals

1. **Two themes, each with a light and a dark mode.** Index (the new default) and
   Classic (v1, ported). Modes replace v1's `Surface::Ink` / `Surface::Paper` axis.
2. **One role vocabulary.** Apps style against roles (`text.secondary`,
   `status.danger`, `interaction.focus`), never against a theme's named colors. A
   widget written once looks right in all four theme-and-mode combinations.
3. **Live switching.** Changing the theme, the mode, or the system color scheme
   restyles every running Midgard app within one frame of the change being read, with no
   restart. A light or dark choice made in Midgard is also written to the system color
   scheme, so GTK and Qt apps follow it (section 5.5).
4. **Theme files are the source of truth.** `themes/index.toml` and
   `themes/classic.toml` are the canonical values, embedded in `midgard-theme` with
   `include_str!`. The v1 chain (JSON → hand-written Rust → regenerated TOML) ends.
5. **Contrast is measured and reported, not enforced.** `midgard-theme` carries the
   contrast rules (A1 to A14) as code. A theme that fails one loads with a warning that
   names the rule and the measured contrast; it is never refused (sections 2.6 and
   4.4). This holds for every theme, the built-ins included. The built-ins' values were
   chosen to meet the rules, and nothing enforces that.
6. **One canonical style guide.** `design/MIDGARD-STYLE-GUIDE.md` in this repo, linked
   (not copied) from every app.

### Non-goals for 2.0

- **Migrating the six apps.** saola-panel, saola-capture, saola-files, saola-greeter,
  saola-lockscreen and saola-notifications stay on `saola-theme-v0.15.0` until each
  is migrated in its own repo, later. Section 8 is their guide.
- **A web exporter.** nodetwo.io keeps its own Index tokens; see section 4.6.
- **Following the system accent color** (`org.freedesktop.appearance accent-color`).
  A Midgard theme defines its own interaction colors.
- **High-contrast variants.** The portal's `contrast` key is read and exposed, but no
  theme ships a high-contrast mode in 2.0 (Q7, decided: read and expose only).
- **Per-app theme overrides.** One selection applies to the whole session.
- **GTK, Qt, GRUB, Plymouth exporters.** Alacritty, Ghostty, niri and oh-my-posh are the only exporters. Writing
  the system `color-scheme` (section 5.5) is not an exporter: it tells GTK and Qt
  apps light or dark, and generates no GTK or Qt theme.
- **Index's web motifs on the desktop.** The desktop takes only Plex Mono labels and
  `§` section markers from Index. The 12-column grid rules, the blinking typed cursor,
  and the worn-print texture are **web-only**: they belong to nodetwo.io and never
  appear in a Midgard app.
- **Letter-spacing on the desktop.** iced 0.14 has no tracking control (same gap as
  OpenType features in `docs/decisions/tabular-numerals.md`). The `tracking` field is
  stored for parity with the web and ignored by `libmidgard` until iced grows it.

---

## 2. Theme files

### 2.1 Layout of a theme file

A theme file is TOML. It defines a few **grounds** (complete sets of color roles for
one background tone), then says which ground each **context** uses in each **mode**.

- A **mode** is `light` or `dark`. Every theme defines both.
- A **context** is `shell` (panel, popovers, launcher, notifications, lock, greeter,
  overlays) or `window` (an application window and its content). This is v1's
  `Chrome::Shell` / `Chrome::Window` idea, kept as the second axis.
- A **ground** is a named table of every color role in section 3. Two contexts may
  share a ground (Index does), or point at different ones (Classic does: its shell is
  ink in both modes).

Top-level keys:

| Key | Type | Required | Meaning |
|---|---|---|---|
| `schema` | integer | yes | Theme schema major version. `2` for Midgard v2. |
| `id` | string `[a-z0-9-]+` | yes | Must equal the file stem (`index.toml` → `index`). |
| `name` | string | yes | Display name ("Index"). |
| `description` | string | no | One line for a theme picker. |
| `extends` | string | no | Id of another theme. Every table and key this file leaves out is taken from it. One level only. |
| `default_mode` | `"light"` \| `"dark"` | yes | Used when the selection says `auto` and the system states no preference. |
| `[families]` | table | yes | `ui`, `display`, `mono` font family names. |
| `[palette]` | table | no | Named raw colors that roles can reference. |
| `[grounds.<name>]` | tables | yes, at least one | Color roles (section 3.1). |
| `[modes.light]`, `[modes.dark]` | tables | yes | `shell`, `window` (ground names) and `terminal` (terminal palette name). |
| `[type.<role>]` | tables | yes | Type roles (section 3.2). |
| `[geometry]` | tables | yes | `radius.*` and `stroke.*` (section 3.3). |
| `[motion]` | table | yes | Themeable durations and easing (section 3.5). |
| `[motifs]` | table | no | `section_mark`, `label_case` (section 3.6). |
| `[terminals.<name>]` | tables | yes | Terminal palettes for the terminal exporters. |

A ground may also carry `extends = "<other ground>"` (same file, one level): it then
lists only the roles that differ. Classic uses this for its two ink grounds.

### 2.2 Value grammar

A color value is one of:

| Form | Example | Meaning |
|---|---|---|
| `#RRGGBB` | `"#111111"` | Opaque color. Case-insensitive. |
| `#RRGGBBAA` | `"#0000000A"` | Color with alpha (same wire format as v1). |
| `@name` | `"@ink"` | A `[palette]` entry. |
| `@name/alpha` | `"@ivory/0.72"` | A palette entry with its alpha set to `alpha` (0 to 1, stored as `round(alpha × 255)`, exactly v1's rule). |
| `none` | `"none"` | Fully transparent. |

That is the whole grammar: no arithmetic, no references between roles, no cycles.
Composited values (a hover fill laid over a rest fill) are computed by the
resolver with `Color::over`, as v1 helpers did by hand (section 3.1, "Derived roles").

Lengths are logical pixels (floats). Durations are milliseconds (integers). Easing is
one of `linear`, `ease`, `ease-in`, `ease-out`, `ease-in-out` (the v1 vocabulary; the
math stays in `midgard::motion`).

### 2.3 A full annotated theme file (Index)

This is the complete proposed `themes/index.toml`. Classic's file has the same shape;
its values are in section 4.3.

```toml
# Midgard theme file, schema 2. The schema number changes only for a breaking
# change to this format (section 2.5).
schema = 2
id = "index"                     # must match the file stem
name = "Index"
description = "Monochrome, square, hairlines. Plex Sans and Mono."
default_mode = "light"           # used when mode = "auto" and the system has no preference

[families]
ui = "IBM Plex Sans"
display = "IBM Plex Sans"        # Index has no serif: display roles use the sans
mono = "IBM Plex Mono"

# Named raw colors. Roles below reference these as "@name" or "@name/alpha".
# Values come from the nodetwo.io Index mockup's :root and .dark blocks, except
# light terracotta, which is the site's shipped --code value (src/styles/site.css;
# darker than the mockup's #B5583A so it clears 4.5:1 on the panel tone too).
[palette]
white = "#FFFFFF"
black = "#000000"
mute = "#4D4D4D"
faint = "#707070"
hair = "#DEDEDE"
panel = "#F7F7F6"
night = "#111111"
bone = "#ECE9E3"
night-mute = "#B3AFA8"
night-faint = "#8F8B85"
night-hair = "#2A2A28"
night-panel = "#151514"
terracotta = "#AD5438"
terracotta-night = "#D98A6C"
sage = "#56745A"
sage-night = "#9CB89E"
blue = "#3D6A8F"
blue-night = "#7FA6C6"

# ---------------------------------------------------------------- grounds --
# A ground is every color role for one background tone. Index has two.

[grounds.light.surface]
base = "@white"                  # the ground itself: window background, panel bar
raised = "@white"                # popovers, menus, cards, dialogs (flat: an outline separates them)
sunken = "@panel"                # wells, inset panels, sidebars, code blocks

[grounds.light.text]
primary = "@black"
secondary = "@mute"
tertiary = "@faint"              # metadata; still body-contrast (4.5:1)
placeholder = "@faint"
disabled = "#A8A8A8"             # (proposed) exempt from contrast, never the only cue

[grounds.light.rule]
hairline = "@hair"               # dividers, card and popover outlines
strong = "@black"                # the 1px rule above a section, as on the site

[grounds.light.fill]
subtle = "@black/0.04"           # hover on a bare element, zebra rows   (proposed)
default = "@black/0.08"          # pressed bare element, chips             (proposed)
strong = "@black/0.14"           # strongest neutral fill                  (proposed)
track = "@hair"                  # slider and progress tracks

[grounds.light.control]
rest = "none"                    # a control at rest: no fill...
rest_text = "@black"
border = "#8A8A8A"               # ...field, checkbox, radio and toggle boundary, 3:1 (proposed)
# rest_hover and rest_pressed are derived (section 3.1)

[grounds.light.interaction]
focus = "@black"                 # keyboard focus ring
active = "@black"                # on / live / primary action fill
on_active = "@white"
selection = "@black"             # selected row, tile, segment
on_selection = "@white"
text_highlight = "@black"        # selected text in an input, as the site's ::selection
on_text_highlight = "@white"
accent_text = "@black"           # hint text and links (underlined)

[grounds.light.status]
info = "@blue"
success = "@sage"
warning = "#8A6100"              # (proposed) amber
danger = "#B0173F"               # (proposed) crimson, held about 30 ΔE from terracotta
# on_info, on_success, on_warning, on_danger are derived from surface.base

[grounds.light.category]         # free slots an app gives meaning to
c1 = "@terracotta"
c2 = "@sage"
c3 = "@blue"

[grounds.light.scrim]
tint = "@white"                  # every scrim is this color at Midgard's alpha ladder
# per-scrim alpha overrides are allowed, e.g. lock_awake = 0.62
lock_rest = [0.40, 0.40, 0.40]   # (proposed) so the clock clears 3:1 on a black wallpaper (section 4.4)

[grounds.light.elevation.popover]
shadow = "none"
outline = "@hair"
[grounds.light.elevation.overlay]  # dialogs, launcher, notification cards
shadow = { color = "@black/0.16", y = 12, blur = 32 }   # (proposed)
outline = "@hair"
[grounds.light.elevation.window]
shadow = "none"
outline = "none"

# The dark ground: same keys, night values.
[grounds.dark.surface]
base = "@night"
raised = "@night"
sunken = "@night-panel"

[grounds.dark.text]
primary = "@bone"
secondary = "@night-mute"
tertiary = "@night-faint"
placeholder = "@night-faint"
disabled = "#5C5955"             # (proposed)

[grounds.dark.rule]
hairline = "@night-hair"
strong = "@bone"

[grounds.dark.fill]
subtle = "@bone/0.06"            # (proposed)
default = "@bone/0.10"           # (proposed)
strong = "@bone/0.16"            # (proposed)
track = "@night-hair"

[grounds.dark.control]
rest = "none"
rest_text = "@bone"
border = "#6E6A64"               # (proposed)

[grounds.dark.interaction]
focus = "@bone"
active = "@bone"
on_active = "@night"
selection = "@bone"
on_selection = "@night"
text_highlight = "@bone"
on_text_highlight = "@night"
accent_text = "@bone"

[grounds.dark.status]
info = "@blue-night"
success = "@sage-night"
warning = "#D9B25F"              # (proposed)
danger = "#EE6F85"               # (proposed)

[grounds.dark.category]
c1 = "@terracotta-night"
c2 = "@sage-night"
c3 = "@blue-night"

[grounds.dark.scrim]
tint = "@night"
lock_awake = 0.64                # raised from 0.62 so the prompt clears 4.5:1 on a white wallpaper
lock_rest = [0.55, 0.55, 0.55]   # (proposed) so the clock clears 3:1 on a white wallpaper (section 4.4)

[grounds.dark.elevation.popover]
shadow = "none"
outline = "@night-hair"
[grounds.dark.elevation.overlay]
shadow = { color = "@black/0.55", y = 12, blur = 32 }   # (proposed)
outline = "@night-hair"
[grounds.dark.elevation.window]
shadow = "none"
outline = "none"

# ------------------------------------------------------------------ modes --
[modes.light]
shell = "light"
window = "light"
terminal = "light"

[modes.dark]
shell = "dark"
window = "dark"
terminal = "dark"

# ------------------------------------------------------------------- type --
# family is a key of [families]; case is "none" or "upper"; tracking is in em
# (stored, not rendered by iced 0.14).
[type.clock]       # lock and greeter clock
family = "display"
size = 168
weight = 500
tracking = -0.035

[type.title]       # screen title ("Starting niri…")
family = "display"
size = 44
weight = 500
tracking = -0.03

[type.heading]     # panel heading
family = "display"
size = 22
weight = 500
tracking = -0.01

[type.dialog_title] # dialog title: one step above heading, as in v1 (proposed)
family = "display"
size = 24
weight = 500
tracking = -0.01

[type.section]     # section heading in a window; takes the § marker in Index
family = "display"
size = 20
weight = 500

[type.input_large] # launcher field
family = "ui"
size = 22
weight = 400

[type.body]
family = "ui"
size = 13.5
weight = 400

[type.body_strong] # row titles
family = "ui"
size = 13.5
weight = 500

[type.bar]         # panel and bar text; Midgard floor is 13 px
family = "ui"
size = 13
weight = 500

[type.secondary]
family = "ui"
size = 12.5
weight = 400

[type.meta]        # dates, sizes, counts: mono in Index
family = "mono"
size = 12
weight = 400

[type.label]       # section label
family = "mono"
size = 11
weight = 400
case = "none"
tracking = 0.02

[type.keycap]
family = "mono"
size = 11
weight = 500

[type.code]        # paths, hex, D-Bus names
family = "mono"
size = 12.5
weight = 400

[type.date]        # lock-screen date line, avatar initials
family = "ui"
size = 22
weight = 400

[type.metrics]
line_height = 1.25

# --------------------------------------------------------------- geometry --
[geometry.radius]
control = 2        # buttons, chips, fields, toggle tracks, segmented controls
row = 0            # list rows, menu rows
checkbox = 2
knob = 1           # toggle knob, slider handle
tile = 2           # grid tiles, icon tiles, keycaps
inset = 0          # inset panels
card = 0           # notification cards
popover = 0
popover_wide = 0
window = 0         # Midgard-drawn window corners and niri's corner radius
selection = 0      # capture selection rectangle
indicator = 999    # status dots and category dots stay round
avatar = 2

[geometry.stroke]
hairline = 1
rule_strong = 1
ring = 2           # focus ring width; Midgard floor is 2
ring_offset = 2    # positive = drawn outside the widget with a gap (site: outline-offset 3px)
window_border = 2  # niri focus border; Midgard floor is 2 (it is the focus indicator)
control_border = 1 # buttons at rest get a hairline outline in Index
checkbox_border = 1
icon = 1.5         # Lucide stroke width, as on the site

# ----------------------------------------------------------------- motion --
# Only the themeable part. Midgard fixes what may animate and the behaviour
# timings (section 3.5).
[motion]
hover = { duration = 120, easing = "ease-out" }                   # (proposed)
popover = { duration = 120, easing = "ease-out", travel = 4, scale = 1.0 }  # (proposed)
wake = { duration = 300, easing = "ease-out", scale = 1.0 }       # (proposed)
toast_in = { duration = 250, easing = "ease-out" }                # (proposed)
toast_out = { duration = 600, easing = "linear" }                 # (proposed)
flash = { duration = 150, easing = "linear" }

# ----------------------------------------------------------------- motifs --
[motifs]
section_mark = "§"   # prefixed to numbered section headings: "§2 Display"
label_case = "none"

# -------------------------------------------------------------- terminals --
[terminals.light]
background = "#FFFFFF"
foreground = "#000000"
cursor = "#000000"
cursor_text = "#FFFFFF"
selection = "#0000002E"
normal = { black = "#000000", red = "#B3261E", green = "#4F6B53", yellow = "#7A5600", blue = "#3D6A8F", magenta = "#8A4F6A", cyan = "#2F6E6A", white = "#4D4D4D" }
bright = { black = "#707070", red = "#A0331F", green = "#56745A", yellow = "#8A6100", blue = "#335E80", magenta = "#7A4560", cyan = "#2A625E", white = "#707070" }

[terminals.dark]
background = "#111111"
foreground = "#ECE9E3"
cursor = "#ECE9E3"
cursor_text = "#111111"
selection = "#ECE9E333"
normal = { black = "#111111", red = "#F08A7E", green = "#9CB89E", yellow = "#D9B25F", blue = "#7FA6C6", magenta = "#C99AB0", cyan = "#8CBDB6", white = "#B3AFA8" }
bright = { black = "#5C5955", red = "#F6A59B", green = "#B4CDB6", yellow = "#E6C67F", blue = "#9DBCD6", magenta = "#DBB3C5", cyan = "#A8D0CA", white = "#ECE9E3" }
```

All the Index terminal values are **(proposed)**: the site has no ANSI palette. Each
chromatic slot is derived from an Index accent or status hue and passes the terminal
rule in section 4.4.

A user theme that only adjusts Index is short:

```toml
schema = 2
id = "index-warm"
name = "Index, warm paper"
extends = "index"
default_mode = "light"

[grounds.light.surface]
base = "#FBF8F2"
raised = "#FBF8F2"
```

### 2.4 Finding themes

**Theme ids.** A theme's id is its file stem. `index` and `classic` are reserved for
the built-ins compiled into `midgard-theme`; a file named `index.toml` on disk is
ignored with a warning (use `extends = "index"` and a new id instead). This keeps
"Index" meaning one thing on every machine.

**Search path**, first match by id wins:

1. `<config>/themes/<id>.toml`, where `<config>` is the Midgard config directory,
   resolved exactly as saola-panel does today (`PanelConfig::resolve_path`):
   `--config-dir` where an app offers it, then `$MIDGARD_CONFIG_DIR`, then
   `$XDG_CONFIG_HOME/midgard`, then `~/.config/midgard`. An empty variable counts as
   unset, as in the panel.
2. `$XDG_DATA_HOME/midgard/themes/<id>.toml` (default `~/.local/share/midgard/themes`).
3. `<dir>/midgard/themes/<id>.toml` for each entry of `$XDG_DATA_DIRS`
   (default `/usr/local/share:/usr/share`). Packagers install extra themes here.
4. The built-ins: `index`, `classic`.

The config-dir chain moves from saola-panel into `midgard_theme::paths::config_dir()`
so every app and the watcher resolve the same directory (the panel then calls it
instead of its own copy; that is part of the panel's migration).

**The selection file** is `<config>/theme.toml`. When it is absent, the loader tries
each `$XDG_CONFIG_DIRS` entry (default `/etc/xdg`) as `<dir>/midgard/theme.toml`, so a
distribution or the greeter's packaging can set a system default. With no file at all,
the selection is the default below.

```toml
# ~/.config/midgard/theme.toml
schema = 2
theme = "index"          # a theme id
mode = "auto"            # "auto" | "light" | "dark"
reduce_motion = "auto"   # "auto" | "on" | "off"
```

Missing keys take these defaults. `auto` means "follow the system" (section 5.2).

### 2.5 Versioning the schema

- `schema` is a single integer, the **schema major**. Midgard v2 reads `schema = 2`.
- **Compatible changes keep `schema = 2`** and ship in a minor `midgard-theme`
  release: adding an *optional* role that has a derivation rule (so older files still
  resolve), adding a type role with a fallback, adding a key to `[motifs]`.
- **Breaking changes need `schema = 3`** and a major `midgard-theme` release:
  removing or renaming a role, adding a *required* role, changing the value grammar,
  changing what a role means.
- **No `schema` key** means a v1 file (v1 files never had one). The loader refuses it
  with `ThemeError::V1File`, whose message names section 8 of this spec. There is no
  automatic v1-to-v2 conversion: v1's single `[palette]` cannot say what a light mode
  should be.
- **A newer schema** (`schema = 3` read by a 2.x library) is refused with
  `ThemeError::SchemaTooNew { found, supported }`.
- **Unknown keys** produce warnings, not errors, so a file written for 2.3 still loads
  in 2.1 (the newer optional role is just ignored). The key walk is hand-written
  against the known role list: `midgard-theme` keeps its three dependencies
  (serde, toml, thiserror), so no `serde_ignored`.

### 2.6 Validation and refusal

Loading a theme runs, in order: parse, `extends` merge, reference resolution, mode
mapping checks (every mode names existing grounds and a terminal), required-role
checks, then the accessibility rules in section 4.4 for every ground in use.

- **Errors refuse a theme.** A schema or parse error (a bad value, a missing required
  role, an unresolved reference, a mode that names a missing ground, a number outside
  the ranges below, `schema` too new) is refused: the loader returns the error, the app
  keeps its current theme (or Index, at start-up), and the error is reported through the
  live channel (section 5.4).
- **Numbers that would crash an app, or use all its memory, are out of range:**

  | Value | Accepted |
  |---|---|
  | type `size` | 1 to 200 |
  | `type.metrics.line_height` | above 0, at most 1000 |
  | a line: type `size` times `type.metrics.line_height` | 1 px or more (a shorter one crashes a text editor on Page Up or Page Down) |
  | `geometry.radius.*` | a finite number of 0 or more (no upper limit: a renderer cuts a radius to half of the widget) |
  | `geometry.stroke.*` except `icon` | -1000 to 1000 |
  | shadow `y` | -1000 to 1000 |
  | shadow `blur` | -200 to 200 |
  | transition `travel` | -1000 to 1000 |
  | transition `scale` | -10 to 10 |
  | scrim alphas | 0 to 1 |

  `stroke.icon` is not checked: the library clamps it where it draws the icon.
- **Contrast rules never refuse a theme.** The rules A1 to A14 (section 4.4) are
  advisory. A failure is a warning that names the rule and the measured contrast, and
  the theme loads. Contrast is the theme author's call (decided 2026-12-19). This
  applies to every theme, including Index and Classic.
- Warnings never block loading: unknown keys, any A1 to A14 failure, a category pair
  closer than ΔE 20. They are reported through the same live channel as errors.
- `cargo test` runs the rules over the built-ins in all four combinations and checks
  that the rules work (a value edited below a minimum produces the right warning). It
  does not fail because a built-in has a warning.

---

## 3. Roles, type, geometry, elevation, motion

### 3.1 Color roles (per ground)

Every ground defines these. "Derived" roles may be omitted; the resolver fills them
with the rule shown. Everything else is required.

#### Surfaces

| Role | Meaning | Derived from |
|---|---|---|
| `surface.base` | The ground itself: window background, panel bar, the island pills | required |
| `surface.raised` | Popovers, menus, cards, dialogs, tooltips | `surface.base` |
| `surface.sunken` | Wells, inset panels, sidebars, code blocks | `fill.subtle` over `surface.base` |

#### Text tiers

| Role | Meaning | Minimum (section 4.4) |
|---|---|---|
| `text.primary` | Titles, labels, everything you read first | 4.5:1 |
| `text.secondary` | Body and row text | 4.5:1 |
| `text.tertiary` | Metadata, captions | 4.5:1 |
| `text.placeholder` | Empty-field hint (derived: `text.tertiary`) | 4.5:1 |
| `text.disabled` | Disabled labels and glyphs | exempt (WCAG 1.4.3) |

v1 had a fifth tier, `quaternary` (0.40). It is dropped: at its v1 alpha it failed
4.5:1 on both grounds, and its uses were placeholders. Those now read
`text.placeholder`.

#### Rules and dividers

| Role | Meaning |
|---|---|
| `rule.hairline` | Dividers, list separators, popover and card outlines |
| `rule.strong` | A heavy rule: the line above a section (Index), the strong edge of a table header |

Rules are decoration, so no contrast minimum applies, except where an outline is the
only boundary of a control (that is `control.border`).

#### Fills (the neutral state ladder)

| Role | Meaning |
|---|---|
| `fill.subtle` | Hover on a bare element; zebra rows |
| `fill.default` | Pressed bare element; chips; secondary controls at rest where the theme fills them |
| `fill.strong` | Strongest neutral fill |
| `fill.track` | Slider, progress and meter tracks |

Hover and press move through these steps, never through new hues (v1's rule, kept for
every theme).

#### Controls at rest

| Role | Meaning | Derived from |
|---|---|---|
| `control.rest` | Fill of a control at rest (may be `none`) | required |
| `control.rest_text` | Its label | required |
| `control.rest_hover` | Hover fill | `fill.subtle` laid over `control.rest` with `Color::over`, always |
| `control.rest_pressed` | Pressed fill | `fill.default` laid over `control.rest` with `Color::over`, always |
| `control.border` | Boundary of fields, checkboxes, radios, toggle tracks: anything without a text label | required, 3:1 |

The hover and pressed rule is one compositing step whatever the rest fill is. Over an
opaque rest the result is opaque. Over `none` it is the fill step itself. Over a
translucent rest it is a translucent layer more opaque than the rest, so hover and press
always read stronger than rest. (An earlier draft used plain `fill.subtle` over any
translucent rest. That made Classic's `ink-window` and `paper` controls hover weaker
than they rest; changed 2026-12-19, see the decision record.) The derived values are a
default, not a promise of any exact alpha. A theme that wants exact values writes
`rest_hover` and `rest_pressed` itself: Classic does, to match v1 (section 4.3).

#### Interaction (fixed roles every theme fills)

| Role | Meaning | Derived from |
|---|---|---|
| `interaction.focus` | Keyboard focus ring (width and offset from `geometry.stroke`) | required |
| `interaction.active` | On, live, the primary action: toggle on, primary button, progress fill | required |
| `interaction.on_active` | Text and glyphs on `active` | required |
| `interaction.active_hover` | | `on_active` at 0.07 over `active` (v1's recipe) |
| `interaction.active_pressed` | | `on_active` at 0.12 over `active` |
| `interaction.selection` | Selected row, tile, segment, breadcrumb | `active` |
| `interaction.on_selection` | | `on_active` |
| `interaction.text_highlight` | Selected text in fields and editors | `selection` at 0.30 |
| `interaction.on_text_highlight` | | `text.primary` |
| `interaction.accent_text` | Hint copy, prompt highlights, links | required |

#### Status (fixed roles every theme fills)

| Role | Meaning | Derived from |
|---|---|---|
| `status.info`, `status.success`, `status.warning`, `status.danger` | Marks, icons, badge fills, and text in that status | required |
| `status.on_info` … `status.on_danger` | Text on a status fill | `surface.base` |

One value per status serves as both mark and text, so every status value should clear
**4.5:1** against `surface.base` and `surface.raised` (stricter than the 3:1 a mark
alone needs). This keeps the role list short; if a future theme needs separate mark
and text values, `status.<x>_text` is a compatible addition (derived from
`status.<x>`).

Status colors are for marks, icons, badges, banners and status text. **Controls still
use `interaction.active` for the live action**, including a destructive confirm
button: the wording and a second step carry the danger (v1's rule, kept), and the
dialog may add a `status.danger` icon beside the text. One exception, for agent icons in
the panel, is in `design/MIDGARD-STYLE-GUIDE.md`, "Agent icons".

#### Category (free slots)

| Role | Meaning |
|---|---|
| `category.c1`, `category.c2`, `category.c3` | Colors an app gives meaning to: a file-type dot, a calendar, a tag |

Categories are **marks only** (dots, chips, swatches, a 2 px edge). Their label text
stays `text.*`. Minimum 3:1 against the ground; mutually at least ΔE 20.

#### Scrims

| Role | Meaning |
|---|---|
| `scrim.tint` | The color every scrim is made of |
| `scrim.boot`, `scrim.shutdown`, `scrim.lock_awake`, `scrim.launcher`, `scrim.overview`, `scrim.capture`, `scrim.modal`, `scrim.canvas`, `scrim.translucent_panel` | Alpha overrides; default is the v1 ladder: 0.78, 0.88, 0.62, 0.52, 0.55, 0.62, 0.62, 0.55, 0.60 |
| `scrim.lock_rest` | The rest gradient behind the lock and greeter clock. Stop positions (0, 0.34, 1) and angle (180) are fixed; a theme overrides the three stop alphas as `[top, middle, bottom]`. Default `[0.55, 0.55, 0.55]` (proposed), the highest of the built-in minimums in section 4.4 |

The wallpaper never changes between shell states; only the scrim does (v1 rule, kept).

v1's rest gradient (0.18 at the top, 0.02 at 0.34, 0.34 at the bottom) left the clock
on an almost clear band, which fails 3:1 on any bright wallpaper. The owner decided
(Q9) that the clock should clear 3:1 on any wallpaper, so the built-in stops are
raised to at least the computed minimum (rule A12, section 4.4, guidance for authors).
Because the clock may sit anywhere in that band depending on screen height, no stop
should fall below the minimum for that goal to hold, so the built-in rest scrims become
flat. The alphas are the theme author's call. A theme may still make the edges heavier
than the middle.

#### The session semaphore, mapped

v1's five `status_*` tokens were a scoped exception to "three colors". v2 has status
roles, so the semaphore draws from them. The mapping is fixed by Midgard, so every theme
gets it for free:

| v1 token | v1 hex | State | v2 role | Motion |
|---|---|---|---|---|
| `status_working` | `#DDA23F` | Agent generating | `status.warning` | breathes |
| `status_subagents` | `#A481C7` | Subagents running | `status.info` | breathes |
| `status_attention` | `#D0544A` | Blocked on you | `status.danger` | steady |
| `status_done` | `#6D9EC6` | Finished, awaiting review | `status.success` | steady |
| `status_idle` | `#82A878` | Open, nothing happening | `text.tertiary`, drawn as a **ring** (hollow dot, `stroke.ring` wide) | steady |

Why this shape:

- The two breathing states get the two hues that are not "something went right or
  wrong" (warning amber, info blue); the three settled states get danger, success and
  a neutral.
- Idle as a hollow neutral ring is the quietest possible mark, and the shape
  difference (ring against dot) keeps idle apart from `success` even where the hues
  are close: sage and grey are only ΔE 20 to 25 apart in both themes, which fails the
  semaphore's own ΔE 25 rule as two filled dots.
- Violet leaves the system. The Index brief rules out indigo and violet, and
  subagents now reads as info blue.
- In Classic, three of the four filled hues are exactly the v1 values; only their
  state assignment moves (done turns sage, subagents turns blue). The owner accepted
  this (Q2, 2026-12-19).

The panel may show a session as its agent's brand icon instead of a dot: see
`design/MIDGARD-STYLE-GUIDE.md`, "Agent icons".

The breathing rule is unchanged: 2.4 s, opacity 0.45 to 1 to 0.45, the two running
states only. Under reduced motion the running states still breathe, but gentler:
4.8 s, opacity 0.70 to 1 to 0.70 (proposed; section 3.5).

### 3.2 Typography roles

Each role is `{ family, size, weight, tracking, case }`; `family` names a key of
`[families]`. Role names are fixed by Midgard; values are the theme's.

| Role | v1 name | Used for |
|---|---|---|
| `clock` | `lock_clock` | Lock and greeter clock |
| `title` | `screen_title` | Full-screen titles |
| `heading` | `panel_heading` | Panel headings |
| `dialog_title` | `dialog_title` | Dialog titles |
| `section` | `section_heading` | Section heading inside a window |
| `input_large` | `launcher_input` | Launcher field |
| `body` | `body` (400) | Body text |
| `body_strong` | `body` (500), row title | Row titles, emphasized body |
| `bar` | `bar` | Panel and bar text |
| `secondary` | `secondary` | Secondary row text |
| `meta` | `meta` | Metadata |
| `label` | `label` | Section labels |
| `keycap` | `keycap` | Keycaps |
| `code` | (mono uses) | Paths, hex, D-Bus names |
| `date` | `lock_date`, `avatar_initials` | Lock date line, avatar initials |

`dialog_title` is its own role, as v1's `dialog_title` was (Q8, 2026-12-19). Classic
keeps v1's 24 px. Index's value (Plex Sans 500, 24 px, −0.01 em) is **(proposed)**:
the site has no dialog title, so it takes `heading`'s family, weight and tracking
and repeats Classic's 2 px step above `heading` (22 → 24).

Midgard-fixed type rules:

- `bar` is at least **13 px**; no role is below **11 px**.
- `clock`, `bar`, `meta` and anything counting must use a face whose default figures
  are tabular (IBM Plex, verified in `docs/decisions/tabular-numerals.md`), or the
  mono family. The loader cannot check font metrics, so this is a style-guide rule and
  a theme-review checklist item.
- `type.metrics.line_height` is a theme value; v1's 1.25 is kept in both themes.

### 3.3 Geometry

All geometry is themeable. Midgard fixes only the floors noted.

| Token | Meaning | Floor |
|---|---|---|
| `radius.control` | Buttons, chips, fields, toggle tracks, segmented controls | |
| `radius.row` | List and menu rows | |
| `radius.checkbox` | | |
| `radius.knob` | Toggle knob, slider handle | |
| `radius.tile` | Grid tiles, icon tiles, keycaps | |
| `radius.inset` | Inset panels, media rows | |
| `radius.card` | Notification cards | |
| `radius.popover`, `radius.popover_wide` | Popovers, quick settings, launcher, power menu | |
| `radius.window` | Midgard window corners (and the niri config Midgard writes) | |
| `radius.selection` | Capture selection | |
| `radius.indicator` | Status and category dots | |
| `radius.avatar` | Avatar disc or square | |
| `stroke.hairline` | Divider width | |
| `stroke.rule_strong` | Heavy rule width | |
| `stroke.ring` | Focus ring width | **2 px** |
| `stroke.ring_offset` | Gap between widget and ring; negative draws inside (v1: −2, inset) | |
| `stroke.window_border` | niri focus border | **2 px** |
| `stroke.control_border` | Outline on buttons at rest (0 = none) | |
| `stroke.checkbox_border` | Checkbox and radio ring | |
| `stroke.icon` | Lucide stroke width | |

Layout sizes are **not** geometry. They stay Midgard-fixed in a `Sizes` constant
(`midgard_theme::SIZES`), with the same field names and values as v1's `Sizes` minus
the four that move here (`hairline`, `ring`, `window_border`, `icon_stroke`) and the
three scrim blurs (which stay in `Sizes`: blur is a compositor concern, not a theme
one). `Paddings` stay fixed too.

### 3.4 Elevation

Per ground, three levels, each `{ shadow, outline }`:

| Level | Used by |
|---|---|
| `popover` | Popovers, menus, tooltips, pick-list menus |
| `overlay` | Dialogs, the launcher, notification cards |
| `window` | Midgard-drawn windows, and niri's window and workspace shadows in its export (usually none) |

A shadow is `{ color, y, blur }` or `"none"`; an outline is a color or `"none"`, drawn
at `stroke.hairline`. Shadows only on true overlays stays a Midgard rule; a theme may
use outlines instead (Index does).

On a dark ground, a popover, a menu and a dialog whose level has no outline still get a
`rule.hairline` edge, because a shadow cannot be seen there. The style guide says how it
is drawn.

### 3.5 Motion

**Themeable** (`[motion]`): `hover`, `popover` (with `travel` px and `scale`), `wake`
(with `scale`), `toast_in`, `toast_out`, `flash`. Each is `{ duration, easing }`.

**Midgard-fixed behaviour** (constants in `midgard_theme::BEHAVIOUR`, not in theme files):

| Constant | Value | Why fixed |
|---|---|---|
| `frame` | 32 ms | One redraw cadence for every animated shell surface |
| `toast_idle` | 5000 ms | How long a notification stays is behaviour, not look |
| `toast_max_stack` | 3 | |
| `toast_pause_on_hover`, `urgent_auto_dismiss` | true, false | |
| `breathe` | 2400 ms, floor 0.45 | The semaphore's meaning depends on it |
| `breathe_reduced` | 4800 ms, floor 0.70 (proposed) | The semaphore under reduced motion: still breathing, gentler (Q4) |
| `marquee_speed`, `marquee_dwell` | 24 px/s, 2000 ms | |
| `progress` | 1000 ms linear | A countdown's tick |
| `boot_rule` | 1800 ms ease-in-out | |

`toast_total` is no longer a token: it is `toast_in + toast_idle + toast_out` for the
resolved theme (6350 ms in Classic, as in v1).

**Reduced motion** is applied by the resolver, so apps cannot forget it. When the
effective reduced-motion preference is on:

- every themeable duration resolves to 0, `travel` to 0 and `scale` to 1;
- the marquee resolves to `truncate` whatever the app config says;
- the indeterminate rule is drawn static (a full-width `fill.track` rule with a
  centred `interaction.active` segment);
- the semaphore's running states keep breathing, at `breathe_reduced` instead of
  `breathe`: a 4.8 s cycle between opacity 0.70 and 1 (proposed). The dot's shape
  does not change, so the breathing is still what tells "running" from "settled";
- notification timing (5 s at rest, hover pause) is unchanged: it is not motion.

**Why the semaphore keeps breathing.** The owner decided (Q4, 2026-12-19) that the
semaphore breathes under reduced motion, but gentler, rather than switching to a
static stand-in. The proposed values halve the rate and roughly halve the depth:

| | Cycle | Opacity range | Change per second (range ÷ half cycle) |
|---|---|---|---|
| `breathe` | 2.4 s | 0.45 to 1 (0.55) | 0.55 ÷ 1.2 s = 0.46 per s |
| `breathe_reduced` (proposed) | 4.8 s | 0.70 to 1 (0.30) | 0.30 ÷ 2.4 s = 0.125 per s |

So the reduced pulse changes about a quarter as fast as the normal one. At 0.21 cycles
per second it is far below the three-flashes-per-second threshold of WCAG 2.3.1, it is
a smooth cosine fade with no hard steps, it moves nothing (opacity only, on one small
dot), and it runs only while an agent is working. The resolver still
applies the curve, so apps cannot forget it. This is a deliberate exception to "reduced
motion stops ambient animation"; risk R11 records it.

### 3.6 Motifs

`[motifs]` holds the few non-token look features a theme carries onto the desktop.

| Key | Index | Classic | Effect |
|---|---|---|---|
| `section_mark` | `"§"` | `""` | `widget::section_heading(t, cx, Some(2), "Display")` renders "§2 Display" in Index and "Display" in Classic. The mark is `text.tertiary`. |
| `label_case` | `"none"` | `"upper"` | Section labels are upper-cased by the helper (Classic, as v1) or left as written (Index). |

Those two, plus Plex Mono labels (a `type.label` value, not a motif), are all the
Index motifs on the desktop. The grid, the typed cursor and the worn texture are
web-only (section 1).

---

## 4. The two themes: values and contrast

All ratios are WCAG 2.x relative-luminance contrast, measured on the composited color
(translucent roles laid over their ground first, as v1's tests do). ΔE is CIE76 in
L\*a\*b\* (D65), the same formula v1's semaphore test uses.

### 4.1 Index, light mode (shell and window share the `light` ground)

| Role | Value | Contrast | Need | |
|---|---|---|---|---|
| `surface.base` / `raised` | `#FFFFFF` | | | |
| `surface.sunken` | `#F7F7F6` | | | |
| `text.primary` | `#000000` | 21.00 | 4.5 | pass |
| `text.secondary` | `#4D4D4D` | 8.45 (7.89 on sunken) | 4.5 | pass |
| `text.tertiary`, `placeholder` | `#707070` | 4.95 (4.62 on sunken) | 4.5 | pass |
| `text.disabled` | `#A8A8A8` (proposed) | 2.38 | exempt | |
| `rule.hairline` | `#DEDEDE` | 1.35 | none | |
| `rule.strong` | `#000000` | | | |
| `control.border` | `#8A8A8A` (proposed) | 3.45 | 3.0 | pass |
| `interaction.focus` | `#000000` | 21.00 | 3.0 | pass |
| `interaction.active` / `on_active` | `#000000` / `#FFFFFF` | 21.00 | 4.5 | pass |
| `interaction.selection` / `on_selection` | `#000000` / `#FFFFFF` | 21.00 | 4.5 | pass |
| `interaction.accent_text` | `#000000` | 21.00 | 4.5 | pass |
| `status.info` | `#3D6A8F` | 5.74 | 4.5 | pass |
| `status.success` | `#56745A` | 5.20 | 4.5 | pass |
| `status.warning` | `#8A6100` (proposed) | 5.54 (5.17 on sunken) | 4.5 | pass |
| `status.danger` | `#B0173F` (proposed) | 6.91 | 4.5 | pass |
| `on_<status>` (white on each status) | `#FFFFFF` | 5.20 to 6.91 | 4.5 | pass |
| `category.c1` terracotta | `#AD5438` (site `--code`) | 5.12 (4.78 on sunken) | 3.0 | pass |
| `category.c2` sage | `#56745A` | 5.20 | 3.0 | pass |
| `category.c3` blue | `#3D6A8F` | 5.74 | 3.0 | pass |

### 4.2 Index, dark mode (shell and window share the `dark` ground)

| Role | Value | Contrast | Need | |
|---|---|---|---|---|
| `surface.base` / `raised` | `#111111` | | | |
| `surface.sunken` | `#151514` | | | |
| `text.primary` | `#ECE9E3` | 15.58 | 4.5 | pass |
| `text.secondary` | `#B3AFA8` | 8.64 | 4.5 | pass |
| `text.tertiary`, `placeholder` | `#8F8B85` | 5.57 (5.39 on sunken) | 4.5 | pass |
| `text.disabled` | `#5C5955` (proposed) | 2.71 | exempt | |
| `rule.hairline` | `#2A2A28` | 1.31 | none | |
| `control.border` | `#6E6A64` (proposed) | 3.51 | 3.0 | pass |
| `interaction.focus` | `#ECE9E3` | 15.58 | 3.0 | pass |
| `interaction.active` / `on_active` | `#ECE9E3` / `#111111` | 15.58 | 4.5 | pass |
| `interaction.selection` / `on_selection` | `#ECE9E3` / `#111111` | 15.58 | 4.5 | pass |
| `status.info` | `#7FA6C6` | 7.35 | 4.5 | pass |
| `status.success` | `#9CB89E` | 8.78 | 4.5 | pass |
| `status.warning` | `#D9B25F` (proposed) | 9.43 | 4.5 | pass |
| `status.danger` | `#EE6F85` (proposed) | 6.52 | 4.5 | pass |
| `on_<status>` (`#111111` on each) | `#111111` | 6.52 to 9.43 | 4.5 | pass |
| `category.c1` | `#D98A6C` | 7.02 | 3.0 | pass |
| `category.c2` | `#9CB89E` | 8.78 | 3.0 | pass |
| `category.c3` | `#7FA6C6` | 7.35 | 3.0 | pass |

**Index design notes.**

- **Interaction is monochrome.** Focus, active and selection are the foreground
  color with inverted text, exactly as the site's `:focus-visible` and `::selection`.
  Color in Index only ever means a status or a category. This also keeps
  `category.c1` (terracotta) from reading as "live". The owner chose this over
  terracotta as `active` (Q1, 2026-12-19).
- **Status and category share hues.** `success` is the same sage as `c2`, and `info`
  the same blue as `c3`. Index has three accent hues by design. The style guide rule
  is: in one view, do not use a status and a category as the same kind of mark.
- **Danger is crimson, not brick.** A brick red sat ΔE 12 from the dark terracotta
  (`#F08A7E` against `#D98A6C`); `#EE6F85` is ΔE 29.3 and `#B0173F` is ΔE 29.9 from
  their terracottas.
- **Flat elevation.** Popovers are the base color with a hairline outline and no
  shadow; overlays add a small shadow so a dialog separates from a same-colored
  window.

### 4.3 Classic

Classic is v1. Its three grounds:

- `ink-shell`: v1's ink surface with full-ivory rest pills (v1 `Chrome::Shell`).
- `ink-window`: `extends`-style copy of `ink-shell` whose `control.rest` is the
  translucent ivory ladder (v1 `Chrome::Window` on ink).
- `paper`: v1's ivory window.

| Mode | `shell` | `window` | `terminal` |
|---|---|---|---|
| light | `ink-shell` | `paper` | `light` (proposed) |
| dark | `ink-shell` | `ink-window` | `dark` (v1) |

So **Classic light is exactly v1's default** (ink shell, ivory windows) and **Classic
dark is v1's "ink window" preference** promoted to a mode. The shell is ink in both
modes, as v1 required.

Within a ground, ground-local references let one ground reuse another's values:
`[grounds.ink-window] extends = "ink-shell"` is allowed inside a file (one level), in
addition to the file-level `extends`.

#### Classic `ink-shell` and `ink-window` (base `#0C0A00`)

| Role | Value | Composited | Contrast | Need | |
|---|---|---|---|---|---|
| `surface.base` / `raised` | `#0C0A00` | | | | |
| `surface.sunken` | ivory 0.07 | `#1D1B11` | | | |
| `text.primary` | `#FFFFF0` | | 19.65 | 4.5 | pass |
| `text.secondary` | ivory 0.72 | `#BBBAAD` | 10.14 | 4.5 | pass |
| `text.tertiary` | ivory 0.55 | `#929184` | 6.24 | 4.5 | pass |
| `text.placeholder` | ivory **0.46** (v1 `quaternary` 0.40 = 3.74, fail) | `#7C7B6E` | 4.64 | 4.5 | pass |
| `text.disabled` | ivory 0.35 | `#616054` | 3.12 | exempt | |
| `rule.hairline` | ivory 0.12 | `#29271D` | 1.32 | none | |
| `rule.strong` | ivory 0.55 | `#929184` | | | |
| `fill.subtle` / `default` / `strong` / `track` | ivory 0.07 / 0.12 / 0.16 / 0.16 | | | | |
| `control.rest` (`ink-shell`) | `#FFFFF0`, label `#0C0A00` | | 19.65 | 4.5 | pass |
| `control.rest` (`ink-window`) | ivory 0.12, label `#FFFFF0` | | 14.84 | 4.5 | pass |
| `control.border` | ivory **0.40** (v1 ring 0.30 = 2.59, fail) | `#6D6C60` | 3.74 | 3.0 | pass |
| `interaction.focus` | `#A85A28` (see below) | | 3.93 | 3.0 | pass |
| `interaction.active` / `on_active` | `#A85A28` / `#FFFFF0` | | 5.01 | 4.5 | pass |
| `interaction.selection` / `on_selection` | `#A85A28` / `#FFFFF0` | | 5.01 | 4.5 | pass |
| `interaction.text_highlight` | `#A85A28` at 0.30 | | | | |
| `interaction.accent_text` | `#F6A06B` (v1 `accent_light`) | | 9.59 | 4.5 | pass |
| `status.info` | `#6D9EC6` (v1 done) | | 6.95 | 4.5 | pass |
| `status.success` | `#82A878` (v1 idle) | | 7.39 | 4.5 | pass |
| `status.warning` | `#DDA23F` (v1 working) | | 8.80 | 4.5 | pass |
| `status.danger` | `#D0544A` (v1 attention) | | 4.77 | 4.5 | pass |
| `on_<status>` (ink on each) | `#0C0A00` | | 4.77 to 8.80 | 4.5 | pass |
| `category.c1` | `#9CB077` (v1 terminal bright green) | | 8.39 | 3.0 | pass |
| `category.c2` | `#7C9CAE` (v1 terminal bright blue) | | 6.82 | 3.0 | pass |
| `category.c3` | `#C08A99` (v1 terminal bright magenta) | | 6.93 | 3.0 | pass |
| scrims | v1 values, tint `#0C0A00`, except `lock_rest` `[0.45, 0.45, 0.45]` (proposed; v1 had 0.02 behind the clock, section 4.4) | | | | |
| elevation | v1 shadows: popover 0/18/48 ink 0.50; overlay 0/24/64 ink 0.60; window 0/24/64 ink 0.50; no outlines | | | | |

#### Classic `paper` (base `#FFFFF0`)

| Role | Value | Composited | Contrast | Need | |
|---|---|---|---|---|---|
| `surface.base` / `raised` | `#FFFFF0` | | | | |
| `surface.sunken` | ink 0.04 | `#F5F5E6` | | | |
| `text.primary` | `#0C0A00` | | 19.65 | 4.5 | pass |
| `text.secondary` | ink 0.70 | `#555448` | 7.57 | 4.5 | pass |
| `text.tertiary` | ink **0.57** (v1 0.55 = 4.41, fail; 0.56 was 4.46 on sunken, fail) | `#747367` | 4.74 (4.61 on sunken) | 4.5 | pass |
| `text.placeholder` | ink **0.57** (v1 `quaternary` 0.45 = 3.15, fail) | `#747367` | 4.74 (4.61 on sunken) | 4.5 | pass |
| `text.disabled` | ink 0.35 | `#AAA99C` | 2.35 | exempt | |
| `rule.hairline` | ink 0.10 | `#E7E6D8` | 1.25 | none | |
| `rule.strong` | ink 0.56 | | | | |
| `fill.subtle` / `default` / `strong` / `track` | ink 0.04 / 0.08 / 0.14 / 0.14 | | | | |
| `control.rest` | ink 0.08, label `#0C0A00` | | | | |
| `control.border` | ink **0.45** (v1 ring 0.30 = 2.03, fail) | `#929184` | 3.15 | 3.0 | pass |
| `interaction.focus` | `#A85A28` | | 5.01 | 3.0 | pass |
| `interaction.active` / `on_active` | `#A85A28` / `#FFFFF0` | | 5.01 | 4.5 | pass |
| `interaction.accent_text` | `#8C491A` (v1 `accent_dark`) | | 6.75 | 4.5 | pass |
| `status.info` | `#3F6E94` (proposed) | | 5.38 | 4.5 | pass |
| `status.success` | `#4F7046` (proposed) | | 5.57 | 4.5 | pass |
| `status.warning` | `#8A6416` (proposed) | | 5.32 | 4.5 | pass |
| `status.danger` | `#A93A30` (proposed) | | 6.24 | 4.5 | pass |
| `on_<status>` (ivory on each) | `#FFFFF0` | | 5.32 to 6.24 | 4.5 | pass |
| `category.c1` | `#7A8A5E` (v1 terminal green) | | 3.70 | 3.0 | pass |
| `category.c2` | `#5E7A8A` (v1 terminal blue) | | 4.50 | 3.0 | pass |
| `category.c3` | `#9E6B7A` (v1 terminal magenta) | | 4.30 | 3.0 | pass |
| scrims | tint `#0C0A00` (v1: scrims are ink even over ivory windows) | | | | |

**Control hover and press.** Classic writes `control.rest_hover` and
`control.rest_pressed` in all three grounds instead of taking the derived values
(section 3.1), so it hovers and presses exactly as v1 did. `ink-shell`: ink 0.04 and
ink 0.08 composited over ivory (v1 hovered its solid ivory pill through the on-paper
steps, which the derivation from the ground's ivory fills cannot give). `ink-window`:
ivory 0.16 and ivory 0.16 (v1's `fill_strong` and `track`). `paper`: ink 0.14 and ink
0.14 (the same two steps on paper).

#### The terracotta problem

v1's identity terracotta `#C67139` with an ivory label measures **3.57:1**. v1's test
only asked 3:1 ("large text"), but every label on it is 13 to 13.5 px, which is normal
text and would need 4.5:1. Rule A3 reports that as a warning. The owner chose to meet
it rather than carry a warning, so Classic does not keep both `#C67139` and ivory
labels.

The proposed fix keeps ivory labels and darkens the fill to **`#A85A28`**: 5.01:1 with
ivory, 3.93:1 against ink as a mark, 5.01:1 against ivory as a focus ring, ΔE 10 from
`#C67139` (visibly the same family, a little deeper). The owner chose this fix over
the alternatives listed in Q3 (2026-12-19).

`status.warning` (`#DDA23F`, the v1 working amber) stays ΔE 32.7 from the new
terracotta, above v1's 20 rule against the accent.

#### Classic type, geometry, motion

v1 values, unchanged:

- Families: Plex Sans (ui), **Plex Serif** (display), Plex Mono.
- Type: `clock` Serif 400 168 (−0.025 em); `title` Serif 400 44; `heading` Serif 400
  22; `dialog_title` Serif 400 24; `section` Serif 400 20; `input_large` Sans 400 22;
  `body` Sans 400 13.5; `body_strong` Sans 500 13.5; `bar` Sans 500 13; `secondary`
  Sans 400 12.5; `meta` Sans 400 12; `label` Mono 500 11, upper, 0.12 em; `keycap`
  Mono 500 11; `code` Mono 400 12.5; `date` Sans 400 22. `dialog_title` is v1's
  `dialogTitle` (24) in the display face at v1's display weight (400); v1 had no
  per-role line height, so it uses the shared `type.metrics.line_height` (1.25), like
  every role (Q8, 2026-12-19: a separate role, not folded into `heading`).
- Radii: control, row 999; checkbox 7; knob 999; tile 13; inset 20; card 26; popover
  30; popover_wide 34; window 24; selection 6; indicator 999; avatar 999.
- Stroke: hairline 1; rule_strong 1; ring 2; ring_offset −2; window_border 2;
  control_border 0; checkbox_border 2; icon 2.75.
- Motion: hover 140 ease; popover 160 ease-out, travel 6, scale 0.985; wake 450 ease,
  scale 0.97; toast_in 350 ease-out; toast_out 1000 linear; flash 150 linear.
- Motifs: `section_mark = ""`, `label_case = "upper"`.
- Classic-only rules carried in Part II of the style guide: the serif appears at most
  twice per screen and never in the bar; one terracotta element per surface.

### 4.4 The contrast rules (advisory, checked in code)

`midgard_theme::rules::check(&Theme) -> Vec<Warning>` runs these for both contexts of a
resolved theme. Every rule is **advisory** (decided 2026-12-19): a theme that fails one
loads, and the loader reports a warning that names the rule and the measured contrast,
for example `A3: control.rest_text on control.rest is 3.57:1, minimum 4.5:1`. No rule
refuses a theme (section 2.6). This applies to every theme, the built-ins included:
their values were chosen to meet the rules, and nothing enforces that. A theme author
may knowingly accept a warning.

| # | Rule | Advisory minimum | Output |
|---|---|---|---|
| A1 | `text.primary`, `secondary`, `tertiary`, `placeholder` on `surface.base`, `raised`, `sunken` | 4.5:1 | warning |
| A2 | `control.rest_text` on `control.rest` (composited on base) | 4.5:1 | warning |
| A3 | `on_active` on `active`; `on_selection` on `selection`; `on_<status>` on `status.<x>` | 4.5:1 | warning |
| A4 | `interaction.accent_text` and each `status.<x>` on base and raised | 4.5:1 | warning |
| A5 | `interaction.focus` on base, and on `selection` where the ring offset is ≤ 0 | 3:1 | warning |
| A6 | `control.border` on base | 3:1 | warning |
| A7 | `interaction.active` on base (toggle-on track, slider fill) | 3:1 | warning |
| A8 | `category.c1..c3` on base | 3:1 | warning |
| A9 | `stroke.ring` ≥ 2 and `stroke.window_border` ≥ 2 | 2 px | warning |
| A10 | `type.bar.size` ≥ 13; every type size ≥ 11 | | warning |
| A11 | Status hues mutually ΔE ≥ 25; each ΔE ≥ 20 from `active` when `active` is not neutral | | warning |
| A12 | `text.primary` over `scrim.boot`, `shutdown`, `lock_awake` laid over the worst-case wallpaper (pure white for a dark tint, pure black for a light one); and `text.primary` (the clock) over every stop of `scrim.lock_rest` on the same worst-case wallpaper | 4.5:1; 3:1 for `lock_rest` (the clock is large text) | warning |
| A13 | Category hues mutually ΔE ≥ 20 | | warning |
| A14 | Terminal: `foreground` and normal red..cyan on `background` ≥ 4.5; bright red..cyan ≥ 3.0 | | warning |

Measured for A12 (worst-case wallpaper, `lock_awake`): Classic 5.62, Index light 7.84,
Index dark 4.67 at the raised 0.64. `launcher`, `overview`, `capture`, `modal` carry
no text on the scrim itself (their text sits on an opaque surface), so A12 skips them.

**The lock rest scrim (Q9).** A12 is the theme author's call: a theme may set any
scrim alpha, and a low one produces a warning, not a refusal. The arithmetic below is
guidance for authors. v1's rest gradient is 0.02 behind the clock, which gives 1.03:1
to 1.16:1 on the worst-case wallpaper in every theme. The owner chose (Q9, 2026-12-19)
to raise the built-ins so the clock clears 3:1 (WCAG large text) on any wallpaper. The
arithmetic, per ground that draws the lock screen (the shell ground):

1. Composite the scrim over the worst-case wallpaper per sRGB channel:
   `bg = α × tint + (1 − α) × wallpaper`, with `α` stored as `round(α × 255) / 255`.
2. Take the relative luminance `L` of `bg` and of the clock color (WCAG 2.x).
3. Contrast is `(L_lighter + 0.05) / (L_darker + 0.05)`; A12 wants at least 3.

For light clock text the background must satisfy `L_bg ≤ (L_text + 0.05) / 3 − 0.05`;
for dark clock text, `L_bg ≥ 3 × (L_text + 0.05) − 0.05`.

| Theme, mode | Tint | Clock (`L`) | Worst wallpaper | Wanted `L_bg` | Minimum α | Proposed α | `bg` at proposed α (`L`) | Contrast |
|---|---|---|---|---|---|---|---|---|
| Classic, light and dark (`ink-shell` in both) | `#0C0A00` | `#FFFFF0` (0.9907) | white | ≤ 0.2969 | 0.436 (byte 111) | **0.45** | `#91918C` (0.2816) | (0.9907 + 0.05) / (0.2816 + 0.05) = **3.14** |
| Index light | `#FFFFFF` | `#000000` (0.0000) | black | ≥ 0.1000 | 0.349 (byte 90, as 0.35 rounds to byte 89 and gives 2.99) | **0.40** | `#666666` (0.1329) | (0.1329 + 0.05) / (0.0000 + 0.05) = **3.66** |
| Index dark | `#111111` | `#ECE9E3` (0.8166) | white | ≤ 0.2389 | 0.508 (byte 130) | **0.55** | `#7C7C7C` (0.2016) | (0.8166 + 0.05) / (0.2016 + 0.05) = **3.44** |

Each minimum is rounded up to the next 0.05 step. All three values are **(proposed)**:
they come from this arithmetic, not from a design source. Every stop takes the value
(`[α, α, α]`), so the rest scrims are flat (section 3.1). The rest scrim stays lighter
than `lock_awake` in every theme (0.45 against 0.62; 0.40 against 0.62; 0.55 against
0.64), so waking still darkens the screen. The cost is a dimmer wallpaper at rest,
most of all in Index dark.

The Classic dark terminal (v1's palette) keeps its selection colour at v1 terracotta
`#C671394D`, not the darkened `#A85A28`. This was the owner's explicit choice at the
Q11 sign-off (V33, 2026-12-19), and it is the one place the v1 terracotta `#C67139`
survives in v2. The selection is a 30% wash behind terminal text, not a label fill, so
the 4.5:1 reason for darkening (Q3) does not apply to it.

Measured for A14: v1's Classic terminal normal blue `#5E7A8A` is 4.37:1 on ink.
Proposed fix `#62808F` (4.72). All other v1 slots pass. Index and Classic-light
terminal palettes (all proposed) pass with every normal slot ≥ 5.7 and every bright
chromatic slot ≥ 5.2.

ΔE checks on the proposed statuses: Index light info/success 38.1, warning/danger
60.1, danger/terracotta 29.9 (against the shipped `#AD5438`; 30.4 against the
mockup's `#B5583A`); Index dark info/success 32.6, danger/terracotta 29.3;
Classic ink info/success 49.3, warning/danger 48.4, danger/active 23.6; Classic paper
warning/active 20.5, danger/active 20.9. All clear A11.

### 4.5 Classic light terminal (proposed)

| Slot | Normal | Bright |
|---|---|---|
| black | `#0C0A00` | `#79786C` |
| red | `#A3432A` | `#8E3A24` |
| green | `#4F6B3C` | `#455E35` |
| yellow | `#7E5F16` | `#6E5313` |
| blue | `#3F6274` | `#375666` |
| magenta | `#7E4D5C` | `#6E4350` |
| cyan | `#3E6A60` | `#365D54` |
| white | `#555448` | `#3A342A` |

Background `#FFFFF0`, foreground `#0C0A00`, cursor `#0C0A00`, selection `#A85A284D`.
On a light ground "bright" means *more contrast*, so the bright slots are darker.
Terracotta stays out of the sixteen slots, as v1 requires.

### 4.6 nodetwo.io and the desktop Index theme

nodetwo.io keeps its own Index tokens and gets no exporter. The site's values and
`themes/index.toml` are **kept in step by hand**: a change to either side's shared
values (the eighteen palette entries in section 2.3, the two families) is mirrored in
the other in the same week, with a commit on each side naming the other.

The site's Index tokens live in **`nodetwo_io/src/styles/site.css`**, on nodetwo_io's
`main` branch: the `:root` block is light mode and the `.dark` block is dark mode. The
file is hand-edited. The restyle started from the mockup
(`nodetwo_io/docs/design/2026-12-restyle/05-index-v2/index.html`, `:root` and `.dark`).
Where the two differ, the shipped CSS wins: light terracotta is `#AD5438` (`--code`),
not the mockup's `#B5583A` (owner decision, 2026-12-19).

---

## 5. Live switching

### 5.1 Where the code goes

| Crate | Gets | Dependencies | Why here |
|---|---|---|---|
| `midgard-theme` | Theme file parsing, `extends`, resolution, rules, discovery (`paths`), the selection file type, `Mode`, `SystemAppearance` | serde, toml, thiserror (unchanged) | Pure data. Exporters, CLIs and build scripts resolve themes without a GUI, a D-Bus connection or an async runtime. `cargo tree` stays the proof. |
| **`saola-appearance`** (new, starts at 2.0.0) | Watching: inotify on the config dir and the active user theme file, the settings portal over D-Bus, debounce, and a `Stream` of resolved themes. A blocking `current()` for start-up. Writing the system `color-scheme` (section 5.5). | midgard-theme, zbus 5 (`tokio` feature), inotify 0.11 (`stream`), tokio (`net`, `time`), futures-core; for the write, zvariant 5 with its `gvariant` feature (section 5.5, needs owner approval) | No iced, so a daemon (saola-session) or a future `--watch` exporter can follow the theme too. Keeps zbus and inotify out of both other crates. |
| `libmidgard` | Feature `live` (off by default): an iced `Subscription` over `saola-appearance`'s stream | saola-appearance (optional) | The only place iced meets the stream. An app without a session bus (the greeter) can still use file-only watching, or skip `live`. |

zbus with `tokio` and inotify through tokio's `AsyncFd` are exactly what saola-panel
already uses (its `Cargo.toml` and `src/config_watch.rs`), so the six apps add no new
runtime. This reverses the v1 boundary "No zbus in this repo; live D-Bus theme
switching lives in consumers"; the owner's v2 decision is the authority, and the
`CLAUDE.md` Boundaries section changes with task T1.

The owner approved this dependency set (zbus, inotify, tokio and futures-core) up
front on 2026-12-19, so T9 needs no separate sign-off. Any dependency beyond it,
including the zvariant `gvariant` feature for section 5.5, still needs approval.

**Version.** `saola-appearance` starts at **2.0.0**, aligned with `midgard-theme` and
`libmidgard` (Q10, 2026-12-19), and versions independently from there (section 7.4).

### 5.2 Choosing the effective mode and motion

Inputs: the selection file, and what the portal says (`SystemAppearance`).

```text
mode = selection.mode                      if light or dark
     = portal color-scheme 1 -> dark       if selection.mode = auto
       portal color-scheme 2 -> light
       portal color-scheme 0, absent, or no portal -> theme.default_mode

reduce_motion = selection.reduce_motion    if on or off
              = portal reduced-motion == 1 if auto (absent or no portal -> off)
```

Portal details (verified against the local
`/usr/share/dbus-1/interfaces/org.freedesktop.portal.Settings.xml`, xdg-desktop-portal
1.22.1, interface version 2):

- Service `org.freedesktop.portal.Desktop`, path `/org/freedesktop/portal/desktop`,
  interface `org.freedesktop.portal.Settings`.
- Read with `ReadOne("org.freedesktop.appearance", key)` (version 2); fall back to the
  deprecated `Read` when the `version` property is 1.
- Keys used: `color-scheme` (`u`: 0 none, 1 prefer dark, 2 prefer light),
  `reduced-motion` (`u`: 0 none, 1 reduce), `contrast` (`u`: 0 normal, 1 higher;
  exposed in `SystemAppearance`, not acted on in 2.0: Q7, decided).
- Changes arrive as the `SettingChanged(namespace, key, value)` signal, matched on
  namespace `org.freedesktop.appearance`.

The portal is read-only. A Midgard light/dark switch writes `mode` in `theme.toml` and
then writes the system `color-scheme` through `saola-appearance` (section 5.5), so GTK
and Qt apps follow it (Q6, decided 2026-12-19, in 2.0 scope).

### 5.3 The watcher

`midgard::live::watch(options) -> impl Stream<Item = AppearanceEvent>`:

1. Resolve `<config>` with `midgard_theme::paths::config_dir()`.
2. **inotify on `<config>/`** (the directory, not the file: atomic saves replace the
   inode; the panel's `config_watch.rs` explains this) for `CLOSE_WRITE`,
   `MOVED_TO`, `CREATE`, `DELETE` on `theme.toml`.
3. **inotify on the active theme file's directory** when the active theme is a user
   file, so editing a theme restyles live. Re-targeted when the selection changes.
   The places searched before that file are followed too, and all of them while the
   selected theme is not found, so a theme file that appears later is picked up.
   A theme named by `extends` is followed in the same way. Built-ins need no watch.
4. **Portal signal** subscription for `SettingChanged`.
5. **Debounce**: the first relevant event opens a 100 ms window; later events in the
   window are drained; then the selection and theme are re-read once and re-resolved.
   A `theme.toml` that may be half saved in place is not believed yet: an empty or
   broken file counts after half a second without a change, one that parses after
   100 ms. Until then the last selection stays in force, also for a change of the
   system mode, and one timer brings the next look. While saves never pause, the file
   is taken as it is after 3 s and 0.2 s.
6. **Emit only on change**: the resolved `Theme` is compared with the last one
   (`PartialEq`) and nothing is emitted for a no-op save.
7. **Absent services**: a config directory that does not exist yet, or is deleted
   while the app runs → inotify waits on the nearest directory above it that exists,
   and the watch moves back when the directory is made. After every burst of events the
   watches are placed again before the files are read, so a file written in between is
   not missed. Theme directories work the same way. No config directory can be named
   (no `HOME`), or inotify is unavailable → file watching is off and a single stderr
   line says so (the panel's rule); no session bus or no portal → mode falls back as in
   5.2 and the stream carries on with file events only. Nothing here polls.
   Not noticed: a directory further up than the config directory's parent that is moved
   or relinked while the config directory exists; a relink of the config directory's
   parent when that is a symbolic link (a `~/.config` that points elsewhere); a
   directory the user may not list; and changes another machine makes on a network
   file system.

For start-up, `midgard::live::current(options) -> Loaded` does the same reads
synchronously (blocking zbus with a 250 ms timeout), so an app's first frame already
has the right theme and mode. No flash of the default theme. If `theme.toml` is empty or
broken and has just changed, `current` gives the save at most 100 ms to end.

`watch` reports only what changes after it is called. The iced
`live::subscription()` also reports the theme at its own start as its first `Changed`,
so a change between `live::initial()` and the subscription reaches the app. That event
waits for the portal's first answer, for at most one second, so that it has the right
mode.

### 5.4 The API

In `midgard-theme`:

```rust
pub enum Mode { Light, Dark }
pub enum Chrome { Shell, Window }          // the v1 enum, kept as the context axis
pub enum Preference<T> { Auto, Fixed(T) }  // serialized "auto" / the value

pub struct Selection {                      // theme.toml
    pub theme: String,
    pub mode: Preference<Mode>,
    pub reduce_motion: Preference<bool>,
}

pub struct SystemAppearance {               // what the portal said; None = no preference / unavailable
    pub color_scheme: Option<Mode>,
    pub reduced_motion: Option<bool>,
    pub high_contrast: Option<bool>,
}

pub struct ThemeFile { /* the parsed file, both modes, before resolution */ }
impl ThemeFile {
    pub fn index() -> &'static ThemeFile;   // built-in, parsed once (OnceLock)
    pub fn classic() -> &'static ThemeFile;
    pub fn from_toml_str(s: &str) -> Result<ThemeFile, ThemeError>;
    pub fn from_path(p: impl AsRef<Path>) -> Result<ThemeFile, ThemeError>;
}

pub struct Catalog { /* ids -> sources, built from the search path */ }
impl Catalog {
    pub fn discover() -> Catalog;                      // section 2.4 search path
    pub fn ids(&self) -> impl Iterator<Item = &str>;   // for a theme picker
    pub fn load(&self, id: &str) -> Result<ThemeFile, ThemeError>;  // merges `extends`
}

pub struct ResolveOptions { pub mode: Mode, pub reduce_motion: bool }

/// One theme in one mode, every derived role filled, rules checked.
pub struct Theme {
    pub id: String,
    pub name: String,
    pub mode: Mode,
    pub reduce_motion: bool,
    pub shell: Ground,
    pub window: Ground,
    pub typography: Typography,
    pub geometry: Geometry,
    pub motion: Motion,          // already zeroed under reduced motion
    pub motifs: Motifs,
    pub terminal: Terminal,
    pub sizes: Sizes,            // a copy of the fixed SIZES, for v1-style `t.sizes.x` access
}
impl Theme {
    pub fn resolve(file: &ThemeFile, opts: ResolveOptions) -> Result<Theme, ThemeError>;
    pub fn index(mode: Mode) -> Theme;     // convenience for tests and the gallery
    pub fn classic(mode: Mode) -> Theme;
    pub fn ground(&self, c: Chrome) -> &Ground;
}
impl Default for Theme { /* Theme::index(Mode::Light) */ }

pub struct Ground {
    pub surface: Surfaces, pub text: TextRoles, pub rule: Rules, pub fill: Fills,
    pub control: Controls, pub interaction: Interaction, pub status: Status,
    pub category: Category, pub scrim: Scrim, pub elevation: Elevation,
}

/// The one-call loader the watcher and the exporter use.
pub fn load(sel: &Selection, sys: &SystemAppearance) -> Loaded;
pub struct Loaded { pub theme: Theme, pub error: Option<ThemeError>, pub warnings: Vec<Warning> }
```

`load` never fails: on any error it returns Index in the effective mode plus the
error, so a broken user theme cannot leave an app unstyled.

In `midgard::live`:

```rust
pub struct WatchOptions { pub config_dir: Option<PathBuf>, pub portal: bool }
pub fn current(o: &WatchOptions) -> Loaded;
pub fn watch(o: WatchOptions) -> impl Stream<Item = AppearanceEvent> + Send;
pub enum AppearanceEvent {
    Changed(Arc<Theme>),
    Rejected { error: Arc<ThemeError>, kept: Arc<Theme> },
}
```

In `libmidgard` with feature `live`:

```rust
pub mod live {
    pub fn initial() -> Arc<Theme>;                          // wraps midgard::live::current
    pub fn subscription() -> iced::Subscription<AppearanceEvent>;
}
```

Apps hold `Arc<Theme>` in their state, map the subscription to a message, and replace
the `Arc` on `Changed`. Every style helper reads `&Theme` during `view()` and copies
values into its closure (section 6), so the next `view()` after the swap is fully
restyled. The app's `theme()` function returns `to_iced_theme(&self.theme, chrome)`
so iced's own palette follows too.

### 5.5 Writing the system color scheme

The owner decided (Q6, 2026-12-19) that a Midgard light/dark switch also sets the
system preference, in 2.0, so GTK and Qt apps follow it. GTK 4 and libadwaita apps,
and Qt 6.5 and later, read `color-scheme` from the settings portal.

**How a session sets it.** `org.freedesktop.portal.Settings` has no write method. The
portal backends a niri session uses, xdg-desktop-portal-gtk and
xdg-desktop-portal-gnome, serve `org.freedesktop.appearance color-scheme` from the
GSettings key `org.gnome.desktop.interface color-scheme` (an enum: `default`,
`prefer-dark`, `prefer-light`) and emit `SettingChanged` when that key changes. So
Midgard writes the GSettings key. On this machine: the key's range is that enum
(`gsettings range`), the xdg-desktop-portal-gtk binary names that schema and key, and
dconf 51 installs the D-Bus-activatable service `ca.desrt.dconf`, whose object
`/ca/desrt/dconf/Writer/user` has interface `ca.desrt.dconf.Writer` with
`Change(ay blob) -> s tag`.

| Route | New dependency | For | Against |
|---|---|---|---|
| **zbus call to dconf's writer** (chosen) | zvariant 5 with feature `gvariant` as a direct dependency. zvariant is already in the tree under zbus, but zbus 5 does not pass the feature through. | Same session bus and runtime as the watcher; no process spawn; typed errors | The blob is a GVariant-serialized dconf changeset (`a{smv}`), not D-Bus wire format; it skips GSettings schema checks; it works only when the GSettings backend is dconf (the default on every mainstream distribution) |
| Spawn `gsettings set org.gnome.desktop.interface color-scheme …` | None at build time; needs `gsettings` (glib2) at run time | Schema-checked; simplest code | A process per switch; exit codes and stderr as the error channel; fails when glib2 or gsettings-desktop-schemas is missing |
| A GIO binding (`gio` crate) | gio, glib and their sys crates; links libglib | The real GSettings API | A large C-linked dependency in a crate meant to stay light |

**Choice: zbus to dconf**, because zbus is already approved for this crate and the
call shares the watcher's connection. It still adds a direct zvariant dependency with
the `gvariant` feature, which **needs the owner's approval** (T21). If that is refused,
the fallback is spawning `gsettings`, which adds no dependency.

The changeset is one entry: key `/org/gnome/desktop/interface/color-scheme`, value
`Just(<'prefer-dark'>)` (GSettings stores an enum as its nick string). T21 checks the
encoding against dconf's own `dconf_changeset_serialise` before relying on it.

**API** (in `midgard::live::system`):

```rust
pub enum SystemScheme { Default, PreferDark, PreferLight }
pub enum WriteOutcome { Written, Unavailable(Unavailable) }
pub enum Unavailable { NoSessionBus, NoDconf }

pub async fn set_color_scheme(s: SystemScheme) -> Result<WriteOutcome, WriteError>;
pub fn set_color_scheme_blocking(s: SystemScheme) -> Result<WriteOutcome, WriteError>;

/// Writes the scheme for a mode the user just switched to: Fixed(Light) -> PreferLight,
/// Fixed(Dark) -> PreferDark, Auto -> Default. Call it only when the mode changed.
pub async fn sync_color_scheme(sel: &Selection) -> Result<Option<WriteOutcome>, WriteError>;

/// sync_color_scheme(after) if the mode changed; else no write (returns Ok(None)).
pub async fn sync_color_scheme_change(before: &Selection, after: &Selection)
    -> Result<Option<WriteOutcome>, WriteError>;
```

**Rules.**

- **Only an explicit mode switch writes.** The code that changes `mode` in
  `theme.toml` (the gallery's mode picker in T14, a future settings app) saves the
  file first, then calls `sync_color_scheme_change`, or `sync_color_scheme` if it
  already knows that the mode changed. A refused save writes nothing. The watcher never
  writes, and running apps never write: six apps writing on every theme change would
  race each other.
- **A switch to `mode = "auto"` writes `default`** (no preference; changed 2026-12-27,
  issue #291). The key still holds the light or dark that Midgard wrote before, and
  `auto` would follow that. The theme's `default_mode` then applies until another
  program sets a preference, which Midgard follows and does not overwrite. The accepted
  cost: a preference that another program had set before the switch is cleared, until
  that program sets it again.
- **A save that keeps the mode writes nothing**, such as a new theme under `auto`. It
  would clear another program's preference.
- **No feedback loop.** After a write the portal emits `SettingChanged` and the watcher
  re-resolves. A fixed selection gives the same theme, so nothing is emitted (section
  5.3, step 6). After a switch to `auto` the theme may change once, to `default_mode`;
  the watcher does not write, so it ends there.
- **No backend.** With no session bus (the greeter runs as the greeter user and must
  not call this) the result is `Unavailable(NoSessionBus)`; when `ca.desrt.dconf` is
  neither owned nor activatable it is `Unavailable(NoDconf)`. Either returns within
  250 ms with one stderr line. The Midgard switch still works, because Midgard apps read
  `theme.toml`; only GTK and Qt apps miss it.
- **No portal that reads GSettings** (niri with only xdg-desktop-portal-wlr, or a KDE
  portal, which reads `kdeglobals`): the dconf write succeeds and reports `Written`,
  but no portal passes it on, so GTK 4 and Qt apps do not follow. Midgard cannot fix
  that from here; the style guide documents that the GTK or GNOME portal backend is
  needed. GTK 3 apps read `gtk-theme`, not `color-scheme`; Midgard does not write
  `gtk-theme`.
- **Contrast is untouched (Q7).** Midgard writes only `color-scheme`. It never writes a
  contrast setting (GNOME's `org.gnome.desktop.a11y.interface high-contrast`), and its
  handling of the portal's `contrast` key stays read and expose only.

---

## 6. The libmidgard helper API

### 6.1 The pattern

v1: `fn helper(t: &Theme, s: Surface[, c: Chrome]) -> impl Fn(&iced::Theme, Status) -> Style + Clone`.

v2: `fn helper(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme, Status) -> Style + Clone`.

- `Surface` is removed. The ground a widget sits on is `t.ground(cx)`; the mode is
  already inside `t`.
- `Chrome` (kept from v1, same two variants) is the only context argument.
- Helpers that took both `Surface` and `Chrome` take only `Chrome`.
- Helpers that were ink-only in v1 (`popover`, `bar_pill`, `tooltip`,
  `notification_card`, `status_dot`, `dash`, `badge`, `icon_placeholder`) take
  `Chrome` too, because shell is no longer always dark.
- The copy-before-`move` rule, the `+ Clone` bound and the container-shaped
  `impl Fn(&iced::Theme) -> Style` shape are unchanged.
- Every radius read moves from `t.radii.pill` and friends to `t.geometry.radius.*`;
  every hard-coded "pill" becomes `radius.control` or `radius.row`.
- Opaque-fill pre-compositing moves out of helpers into the resolver
  (`control.rest_hover`, `interaction.active_hover`, and so on are finished colors).

### 6.2 Before and after

| v1 | v2 |
|---|---|
| `button::rest(t, Surface, Chrome)` | `button::rest(t, Chrome)` |
| `button::rest_faded(t, Surface, Chrome, alpha)` | `button::rest_faded(t, Chrome, alpha)` |
| `button::active(t, Surface)` | `button::active(t, Chrome)` |
| `button::muted`, `bare`, `list_row`, `selection_tile`, `app_tile`, `menu_row`, `emphasis`, `breadcrumb` `(t, Surface, …)` | same names, `(t, Chrome, …)` |
| `container::ink_surface(t)` | `container::surface(t, Chrome)` (ink no longer exists as a name) |
| `container::popover(t)`, `bar_pill(t)`, `tooltip(t)` | `(t, Chrome)` |
| `container::window(t, Surface)`, `card`, `tile`, `inset`, `keycap`, `chip`, `disc` | `(t, Chrome)` |
| `container::status_dot(t, SessionStatus, breath)` | `container::status_dot(t, Chrome, SessionStatus, breath)` with the section 3.1 mapping |
| `motion::breath(t, elapsed)` over `motion.breathe` and `breathe_min_opacity` | same signature; reads `BEHAVIOUR.breathe`, or `BEHAVIOUR.breathe_reduced` when `t.reduce_motion` is set; the dot keeps its shape either way |
| `style::dialog` recipe: title at `typography.size.dialog_title` in `display_font` | title through `widget::text::role(t, Chrome, TypeRole::DialogTitle, TextTier::Primary, …)` |
| (none) | `container::indicator(t, Chrome, Indicator)`, `Indicator::{Info, Success, Warning, Danger, Category(1..=3)}` |
| `container::scrim(t, ScrimKind)` | `container::scrim(t, Chrome, ScrimKind)` |
| `notification::*(t, alpha)` | `(t, Chrome, alpha)` |
| `text_input::rest/rejected/prompt/search(t, Surface)` | `(t, Chrome)`; `rejected` reads `status.danger` |
| `widget::text::error(t, Surface, …)` | `(t, Chrome, …)`, colored `status.danger` (v1: accent text) |
| `widget::text::hint(t, Surface, …)` | `(t, Chrome, …)`, colored `interaction.accent_text` |
| `widget::section_label(t, Surface, …)` | `(t, Chrome, …)`, honours `motifs.label_case` |
| (none) | `widget::section_heading(t, Chrome, number: Option<u32>, title)` honours `motifs.section_mark` |
| (none) | `widget::focus_frame(t, Chrome, focused: bool, content)` draws an outset ring when `stroke.ring_offset > 0` |
| `style::focus_border(t, radius)`, `accent_ring(t, radius)` | `(t, Chrome, radius)` |
| `convert::to_iced_theme(t)` | `to_iced_theme(t, Chrome)`; `success`, `warning`, `danger` now map to the status roles |
| `convert::ui_font(t)`, `ui_font_regular`, `display_font`, `mono_font`, `mono_font_medium` | kept; plus `convert::font(t, TypeRole)` and `widget::text::role(t, Chrome, TypeRole, TextTier, content)` |
| `t.palette.ink` / `paper` / `accent` | `t.ground(cx).surface.base` / `control.rest` / `interaction.active` |
| `t.on(Surface::Ink).secondary` | `t.ground(Chrome::Shell).text.secondary` |
| `Theme::saola()`, `Theme::with_palette(p)` | `Theme::index(mode)`, `Theme::classic(mode)`, `live::initial()`; `with_palette` is removed (write a theme with `extends`) |

A worked example, the most-used helper:

```rust
// v1
pub fn rest(t: &Theme, s: Surface, c: Chrome) -> impl Fn(&iced::Theme, Status) -> Style + Clone

// v2
pub fn rest(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    let g = t.ground(cx);
    // Copy everything before the move closure (E0700 otherwise).
    let (rest, hover, press, label) =
        (g.control.rest, g.control.rest_hover, g.control.rest_pressed, g.control.rest_text);
    let (disabled_bg, disabled_fg) = (g.fill.subtle, g.text.disabled);
    let (outline, outline_width) = (g.rule.hairline, t.geometry.stroke.control_border);
    let radius = t.geometry.radius.control;
    move |_, status| { /* match status, as v1 */ }
}
```

The v1 `match (s, c)` on four arms disappears: the theme file now says what a rest
control looks like in each context.

### 6.3 The `Box::leak` site in `convert.rs`

v1 leaks a font family name on **every call** of `ui_font` and friends, and documents
"call once per theme load". With live switching, theme loads are no longer once per
process, and apps already call these inside `view()`.

v2 keeps exactly one `Box::leak`, still in `convert.rs`, behind an interner:

```rust
/// The only Box::leak in the crate. Each distinct family name is leaked once per
/// process; later calls return the same &'static str.
fn intern_font_name(name: &str) -> &'static str {
    static NAMES: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    let mut names = NAMES.get_or_init(Default::default).lock().expect("font interner");
    if let Some(n) = names.get(name) { return n; }
    let leaked: &'static str = Box::leak(name.to_owned().into_boxed_str());
    names.insert(leaked);
    leaked
}
```

- `leak_font_name` becomes `intern_font_name` (private). Its public use was only
  inside `convert.rs`; apps that called `leak_font_name` directly switch to
  `convert::font`.
- Memory is bounded by the number of **distinct** family names ever loaded: three for
  Index and Classic together. A user editing a theme file through many different
  family names leaks each once; that is the accepted cost.
- Calling `ui_font` in `view()` becomes cheap and safe, so the "call once" warning is
  removed from the docs.

---

## 7. Breaking changes and releasing 2.0.0

### 7.1 Breaking changes

`midgard-theme`:

- `Palette`, `OnSurface`, `Surface`, `Radii` are removed; `Ground`, `Geometry`,
  `Mode`, `Selection`, `SystemAppearance`, `ThemeFile`, `Catalog` are added.
- `Theme` is now a resolved theme-in-a-mode; `Theme::saola()`, `Theme::on()` and
  `Theme::with_palette()` are removed.
- `Sizes` loses `hairline`, `ring`, `window_border`, `icon_stroke`; `Motion` loses the
  fixed behaviour fields (now `BEHAVIOUR`) and `toast_total`.
- `FontSizes`/`FontWeights` become `Typography { families, roles }`.
- Theme files need `schema = 2`; v1 files are refused.
- `themes/saola.toml` is replaced by `themes/index.toml` and `themes/classic.toml`.
- `design/saola-tokens.json` is retired (kept in git history and at tag
  `saola-tokens-v0.10.0`).

`libmidgard`:

- Every helper's signature changes (section 6.2). `Surface` is no longer re-exported.
- `leak_font_name` is removed from the public API.
- `to_iced_theme` takes a `Chrome`.
- New optional feature `live`.

`saola-export-alacritty`: CLI gains `--theme` and `--mode`; the output depends on the
mode.

### 7.2 Where the work happens

- The work lands on **`dev`**, the repo's permanent integration branch (issue #69).
  v2 task branches are `task/<n>-<slug>` cut from `dev`, and their PRs squash-merge into
  `dev`, like every other task. CI runs on every pull request whatever its base, and
  `push` gains `dev` (task T2) so the integration branch's own head is checked.
- release-plz runs only on `main`, so nothing on `dev` is released until a `dev` →
  `main` release PR merges.
- Every release is a `dev` → `main` release PR merged with a merge commit, and `dev` is
  levelled with `main` after each release, so release-plz commits on `main` are not
  lost.
- Because v1 `theme-request` work also lands on `dev`, a `dev` → `main` release cut
  after the first v2 task merges would ship half-built v2 to the six apps on 0.x
  (risk R8). The owner decided on 2026-12-19: no `dev` → `main` release PR opens until
  T19. An urgent 0.x fix, or a request a consumer needs before 2.0, takes the hotfix
  lane (`docs/DISPATCH.md`): a `hotfix/<n>-<slug>` branch off `main`, squash-merged into
  `main` and released from there as 0.21, 0.22, …; then `main` is merged into `dev`
  with a merge commit, so the T19 merge stays clean.

### 7.3 Reaching 2.0.0

release-plz on its own cannot produce 2.0.0: pre-1.0 a breaking change bumps the
minor. 2.0.0 shipped on 2026-12-23; the exact steps are in
[`docs/DISPATCH.md` at that tag](https://github.com/MidgardDesktop/libmidgard/blob/libmidgard-v2.0.0/docs/DISPATCH.md#the-20-release),
"The 2.0 release". In short, checked on a scratch clone with release-plz 0.5.0:

- A PR into `dev` sets both crates to 2.0.0 with `release-plz set-version`, which also
  updates the path dependency's `version` requirement, and adds the 2.0.0 changelog
  sections with a script. release-plz cannot write them, because it picks commits by
  folder and the crates changed folders. This is the one sanctioned exception to
  "never edit versions or changelogs by hand".
- The `dev` → `main` release PR then merges with a **merge commit**. On that push the
  `release` job creates the two tags, `midgard-theme-v2.0.0` and
  `libmidgard-v2.0.0`. No `chore: release` PR follows.
- Every path dependency keeps a `version` next to its `path`: release-plz runs
  `cargo package --workspace` at the last tag (commit 957ee68).
- From 2.0 on, release-plz's normal semver applies (`feat:` → minor, `fix:` → patch,
  `!`/`BREAKING CHANGE` → major), and the crates share one version (section 7.4).

### 7.4 Semver after 2.0

All three crates, `midgard-theme`, `libmidgard` and `midgard-config`, share one version
(`version_group` in `release-plz.toml`). A change to any one releases all three at the
highest level, so a theme change never reaches an app, which pins a `libmidgard` tag,
at a lower level than it is. `libmidgard`'s changelog also lists the `midgard-theme`
entries; `midgard-config` (added after 2.0, 2026-12-23) lists its own.

- Adding a theme, adding an optional derived role, adding a helper: minor.
- Changing a built-in theme's *values* (a color, a radius): minor, with the change in
  the changelog, because apps do not break but screenshots do.
- Removing or renaming a role or helper, changing a helper signature, a new schema
  major: major.
- The exporters are part of `midgard-theme` and the live code is part of `libmidgard`,
  so neither has a version of its own.

---

## 8. App migration guide

For saola-panel, saola-capture, saola-files, saola-greeter, saola-lockscreen and
saola-notifications, each currently pinned to `saola-theme-v0.15.0`. Each app migrates
in its own repo, in its own PR, after `libmidgard-v2.0.0` is tagged. There is no need
to pass through 0.16 to 0.20 first. The library was renamed before 2.0: the pin below
replaces the `saola-theme` line, and the [README](../../README.md#coming-from-0x) lists
the new package, import, folder and variable names.

### 8.1 Steps for every app

1. **Bump the pin.**
   ```toml
   libmidgard = { git = "https://github.com/MidgardDesktop/libmidgard", tag = "libmidgard-v2.0.0", version = "2.0.0", features = ["live"] }
   ```
   Make sure the app's iced uses the `tokio` executor (`live` needs it; the panel
   already does).
2. **Hold the theme in state.** Replace `Theme::saola()` (or a `Theme` built from
   config) with `live::initial()` stored as `Arc<Theme>`; add
   `live::subscription().map(Message::Appearance)` to `subscription()`; on
   `AppearanceEvent::Changed(t)` replace the `Arc`; on `Rejected` keep it and surface
   the error the way the app surfaces config errors.
3. **Replace `Surface` with `Chrome`.**

   | v1 call site | v2 |
   |---|---|
   | `Surface::Ink` in shell code (panel, popovers, launcher, notifications, lock, greeter, overlays) | `Chrome::Shell` |
   | `Surface::Paper` in a window | `Chrome::Window` |
   | `Surface::Ink` inside an app window (ink window) | `Chrome::Window`; dark comes from the mode now |
   | `(Surface::X, Chrome::Y)` pairs | `Chrome::Y` |

4. **Replace token reads** using the table at the end of section 6.2 and these:

   | v1 | v2 |
   |---|---|
   | `palette.status_working` / `subagents` / `attention` / `done` / `idle` | use `status_dot(t, cx, SessionStatus::…, breath)`; never read the colors directly |
   | `on_*.quaternary` | `text.placeholder` |
   | `on_*.fill_subtle`, `fill`, `fill_strong`, `track` | `fill.subtle`, `fill.default`, `fill.strong`, `fill.track` |
   | `radii.pill` | `geometry.radius.control` (controls) or `radius.row` (rows) or `radius.indicator` (dots) |
   | `sizes.hairline`, `ring`, `window_border`, `icon_stroke` | `geometry.stroke.hairline`, `ring`, `window_border`, `icon` |
   | `motion.toast_total` | `motion::toast_total(t)` |
   | `typography.size.lock_clock` etc. | `typography.role(TypeRole::Clock).size` (names in section 3.2) |
   | `typography.size.panel_heading` / `dialog_title` | `TypeRole::Heading` / `TypeRole::DialogTitle` (two roles, as in v1) |
   | `palette.accent_light` / `accent_dark` | `ground(cx).interaction.accent_text` |
   | the window clear color `palette.ink` / `paper` | `ground(Chrome::Window).surface.base` |

5. **Remove hard-coded shape assumptions.** Search for `999.0`, `radii.pill`, and any
   code that assumes rounded ends (for example padding chosen to clear a pill's curve).
   Index is square; layout sizes are unchanged, so nothing should move, but anything
   tuned to a curve will look off.
6. **Remove local color decisions.** Anything that decided "dark background, so light
   text" by itself now reads the ground. Search for `ink`, `paper`, `ivory`,
   `#0C0A00`, `#FFFFF0`, `#C67139`.
7. **Delete the vendored style guide.** Remove `docs/SAOLA-STYLE-GUIDE.md` (and any
   vendored `TOUCH.md`). Replace references in `CLAUDE.md`/`AGENTS.md`/`README.md`
   with links to the canonical files **at the pinned tag**:
   `https://github.com/MidgardDesktop/libmidgard/blob/libmidgard-v2.0.0/design/MIDGARD-STYLE-GUIDE.md`
   and `…/design/TOUCH.md`. Update the link with every pin bump, so the guide an app
   reads always matches the API it builds against.
8. **Check all four combinations** (Index and Classic, light and dark) by editing
   `~/.config/midgard/theme.toml` while the app runs; each must restyle without restart.
9. **Gate:** the app's own fmt, clippy, tests, and a visual check of the four
   combinations.

### 8.2 Notes per app

- **saola-panel.** Move config-dir resolution to `midgard_theme::paths::config_dir()`.
  The `[colors]` table in `panel.toml` (built on `Theme::with_palette`) is removed:
  warn once at start-up when it is present, and point to writing a theme with
  `extends`. The semaphore now uses `status_dot(t, Chrome::Shell, …)`; idle draws as a
  ring. Under reduced motion the running states still breathe, on the gentler curve
  that `motion::breath` returns; the panel must not stop the animation itself. Panel
  settings live in the `[panel]` table of the shared `config.toml`: read them with
  `midgard_config::Config::load` and follow them with `Config::watch` (feature `watch`),
  in place of the panel's own watcher for `panel.toml`. `midgard-config` came after
  2.0.0, so the panel pins both libraries to a release that has it. Theme watching comes
  from `live`.
- **saola-capture.** `canvas::SelectionChrome::new(theme, cx, scrim)` takes a `Chrome`
  now; pass `Chrome::Shell`. The dashed selection edge and handles read
  `interaction.active`; the selection radius reads `radius.selection` (0 in Index). The
  editor window is `Chrome::Window`.
- **saola-files.** A window app: `Chrome::Window` throughout. Selection rows, tiles,
  breadcrumbs and the status bar meter change look per theme without code changes once
  migrated. File-type dots, if any, move to `category.c1..c3`. Check that grid tile
  truncation still fits (sizes are fixed, so it should).
- **saola-greeter.** Runs as the greeter user with no user session bus: use `live`
  with `WatchOptions { portal: false, .. }` or skip `live` and call
  `midgard_theme::load` once. The greeter's selection comes from its own config dir or
  the system default `/etc/xdg/midgard/theme.toml` (section 2.4). Avatar shape reads
  `radius.avatar`. The greeter never calls `midgard::live::system` (section 5.5):
  it has no user session bus, and the system color scheme belongs to the user. Its
  clock sits on the raised rest scrim, as on the lock screen.
- **saola-lockscreen.** `Chrome::Shell`. The rest and awake scrims come from the
  shell ground. The rest scrim is darker than v1's (flat, 0.40 to 0.55 by theme,
  section 4.4) so the clock clears 3:1 on any wallpaper; draw it as given, do not
  lighten it locally. Under reduced motion the wake resolves to an instant change. Keep the
  pre-decoded wallpaper handling as is. Switching theme while locked must not unlock
  or drop the prompt: test it.
- **saola-notifications.** `notification_card(t, Chrome::Shell, alpha)`; the life
  rule reads `interaction.active`; toast timing reads `t.motion` (themeable in/out)
  plus `BEHAVIOUR.toast_idle`. Urgent cards keep v1's ring at `stroke.ring`, now
  colored `interaction.active` (urgency is "live", not "danger"; the card's wording
  carries severity).

---

## 9. Style guide rewrite

The canonical guide is `design/MIDGARD-STYLE-GUIDE.md`, rewritten for v2. v1's text stays readable at tag
`saola-theme-v0.20.0`. `design/TOUCH.md` stays as is, apart from its "vendor this file"
line, which becomes "link to this file".

Outline:

**Front matter.** What Midgard is; how to read the guide (Part I binds every theme,
Part II describes each theme); "link, do not copy" for app repos; where theme files
live.

**Part I: Midgard (every theme, every mode)**

1. Structure: modes, contexts (shell and window), grounds, and the full role list
   with meanings (section 3.1 of this spec, in prose).
2. The state rules: rest, hover, pressed, disabled, selected, focused, live, in role
   terms; one live element per surface; hover and press move through fills, never new
   hues; a destructive action is still `active` plus wording.
3. Status and category: when to use each, the "not the same mark kind in one view"
   rule, the session semaphore mapping and breathing split.
4. Contrast: the A1 to A14 table (advisory warnings), focus visibility, touch targets (links
   `TOUCH.md`), reduced motion behaviour (including the semaphore's gentler breathing,
   which does not stop), tabular numerals, minimum type sizes.
5. Layout sizes: the fixed `SIZES` table (v1 section 4 "Sizes", unchanged values).
6. Behaviour and motion: what may animate (v1's list), the fixed behaviour constants,
   notification timing, the marquee, popovers (one open at a time, grow away from the
   trigger, hug content).
7. Surface inventory (v1 section 7, reworded from "ink"/"ivory" to shell/window
   grounds).
8. Components (v1 section 6), every recipe written in roles, not hex.
9. niri specifics, the mark (v1 sections 7 and 8).
10. Configuration: `theme.toml`, theme files and the search path, panel settings in the
    `[panel]` table of the shared `config.toml`, read and watched through
    `midgard-config`; how a Midgard mode switch sets the system color scheme, and the
    portal backend GTK and Qt apps need to follow it (section 5.5).
11. Checklist for any new surface, rewritten in role terms.

**Part II: The themes**

12. Index: values (light and dark tables), monochrome interaction, the § and Plex Mono
    motifs, what stays web-only (grid, typed cursor, worn texture), the hand-kept link
    to nodetwo.io.
13. Classic: v1's identity (three colors, ivory rest and terracotta live, pills and
    over-rounded rectangles, the serif at most twice), the light and dark mapping, the
    darkened terracotta and why.

**Appendices.** A: terminal palettes (four). B: v1 to v2 glossary (`ink` → shell
ground in Classic, `on_paper.secondary` → `text.secondary`, …). C: dated decision log
(v1's dated entries kept, v2 entries added).

Rules that are Classic's look rather than Midgard's structure move from Part I to
Part II: "three colours, never a fourth", "everything is a pill", "serif at most
twice", "icons at stroke 2.75".

The owner approved (2026-12-19) rewriting the `CLAUDE.md` rule "three colours, never a
fourth" into this spec's role vocabulary (status, category and interaction roles).
Task T1 makes that edit; T17 does the same for the style guide.

---

## 10. Risks and open questions

### Risks

| # | Risk | Mitigation |
|---|---|---|
| R1 | iced 0.14 has no letter-spacing and no outset border; Index's tracking and the site's offset focus ring cannot be drawn exactly. | Tracking is stored, not rendered (section 1). The outset ring is `widget::focus_frame` (a padded container); apps must wrap focusable controls in it, which the migration checklist covers. |
| R2 | A live theme change mid-interaction (a dialog open, a drag) could jump layout. | Layout sizes are fixed by Saola, so a switch changes color, type and shape but not sizes. Type sizes are themeable, but Index and Classic share the size of every role, including `dialog_title` (24 px in both; Index's is proposed, Q8). |
| R3 | The settings portal is missing (greeter, bare niri session without xdg-desktop-portal-gtk/gnome). | Mode falls back to the selection, then `default_mode`; documented, tested with no bus. The `color-scheme` write reports `Unavailable` or has no reader (section 5.5); Saola apps still follow `theme.toml`. |
| R4 | All six apps need tokio for `live`. | The panel uses it already; each app's migration starts by checking. Without tokio, an app can call `load` once and miss live updates. |
| R5 | Many values had no design source (the list under Q11). | Every one was marked **(proposed)**. The owner signed them all off on 2026-12-19 (Q11) from a values sheet, with two outcomes: V39 raised to ink 0.57, and the Classic dark terminal selection kept at `#C671394D`. The theme files in T5 and T6 are no longer gated on sign-off. |
| R6 | The lock-screen rest scrim is darker than v1's (flat 0.45 in Classic, 0.40 in Index light, 0.55 in Index dark), so the wallpaper reads less clearly at rest, most of all in Index dark. | Accepted by the owner (Q9) so the clock clears 3:1 on any wallpaper; the alphas are the computed minimums rounded up to 0.05 (section 4.4) and are part of the Q11 sign-off. |
| R7 | Classic's terracotta darkens (`#C67139` → `#A85A28`); the identity shifts slightly. | Chosen to meet 4.5:1 for labels (rule A3, advisory); the owner chose it (Q3). |
| R8 | v2 and v1 work share `dev`, so a `dev` → `main` release between the first v2 merge and T19 would ship half-built v2 to apps on 0.x. Decided 2026-12-19: `dev` releases are held until T19; urgent 0.x fixes take the hotfix lane off `main`, and `main` is merged into `dev` with a merge commit after each one (section 7.2). |
| R9 | release-plz behaviour with a hand-set 2.0.0 in `git_only` mode: the `release` job tags any untagged manifest version on each push to `main`, and release-plz cannot write a changelog across the folder renames. | Checked on a scratch clone; the order of steps is in `docs/DISPATCH.md` (section 7.3). |
| R10 | Theme files on disk change under a running app at any time; a half-written save could flash a broken theme. | Debounce, then validate; refusal keeps the last good theme (section 2.6, 5.3). |
| R11 | The semaphore keeps breathing when the user asks for reduced motion (Q4). Someone who needs reduced motion may still find a looping fade unwelcome, and WCAG 2.2.2 asks that blinking content running longer than 5 s can be paused. | The owner chose this. The reduced curve is a quarter as fast and much shallower (section 3.5), opacity only, and only while an agent runs. If it proves a problem, a `semaphore_motion = "static"` key in `theme.toml` is a compatible addition. |
| R12 | Writing `org.gnome.desktop.interface color-scheme` changes a setting other tools also write (GNOME Settings, darkman and similar); the last writer wins. | Saola writes only on an explicit mode switch, never on a save that keeps the mode and never from the watcher (section 5.5), so it does not fight a tool that the user runs. A switch to `auto` clears the key once; the tool's next write is followed. |

### Open questions for the owner

The owner answered Q1 to Q11 on 2026-12-19 (recorded on issue #48). None is open.

| # | Question | Default in the draft | Decision (2026-12-19) |
|---|---|---|---|
| Q1 | Index `interaction.active`: monochrome (foreground fill) or terracotta? | Monochrome, matching the site's focus, selection and buttons; terracotta stays a category. | **Monochrome**, as drafted. |
| Q2 | Semaphore mapping changes Classic's state colors (done turns sage, subagents turns blue, idle becomes a grey ring). Accept, or keep v1's five hues as a Classic-only special case? | Accept the mapping. | **Accept the mapping**, as drafted. |
| Q3 | Classic terracotta fails 4.5:1 under ivory labels. (a) darken to `#A85A28`; (b) keep `#C67139` and use ink labels on it (5.50:1), breaking "terracotta takes ivory"; (c) keep both and record an exception, which Saola now allows, since contrast is advisory (2026-12-19), but the owner declined it. | (a) | **(a) darken to `#A85A28`**, as drafted. |
| Q4 | Reduced motion and the semaphore: is a centre hole the right static stand-in for breathing? | Centre hole. | **Changed: no centre hole.** The semaphore still breathes under reduced motion, but gentler: `breathe_reduced`, 4.8 s, opacity 0.70 to 1 (proposed; section 3.5, risk R11). |
| Q5 | Merge `v2` into `main` with a merge commit (keeps per-task changelog lines) as a one-off exception to squash-only? | Yes, merge commit. | **Merge commit**, as drafted (section 7.3). Since issue #69 the work is on `dev`, and every `dev` → `main` release PR merges with a merge commit, so no exception is needed. |
| Q6 | Should Saola ever write the system `color-scheme` (so GTK and Qt apps follow a Saola mode switch), for example from a future settings app? | Not in 2.0. | **Changed: yes, in 2.0.** `saola-appearance` gets a write API (section 5.5, task T21). |
| Q7 | High contrast: act on the portal's `contrast` key in a later 2.x (a third mode per theme, or a contrast boost in the resolver)? | Read and expose only in 2.0. | **Read and expose only**, as drafted. Writing `color-scheme` does not touch it (section 5.5). |
| Q8 | Classic `heading` merges v1's 22 px panel heading and 24 px dialog title. Keep one role at 22, or add a `dialog_title` role? | One role at 22. | **Changed: add `dialog_title`.** Classic Serif 400 24 (v1); Index Sans 500 24 (proposed). Section 3.2. |
| Q9 | Lock-screen rest scrim: raise the clock band's alpha so the clock clears 3:1 (large text) on any wallpaper, at the cost of a less-clear wallpaper? | Unchanged from v1. | **Changed: raise it.** Flat `lock_rest` of 0.45 (Classic), 0.40 (Index light), 0.55 (Index dark), all proposed; arithmetic in section 4.4, rule A12. |
| Q10 | Version of the new `saola-appearance` crate: 0.1.0 (its own track) or 2.0.0 (aligned)? | 0.1.0. | **Changed: 2.0.0, aligned** (sections 5.1, 7.3). |
| Q11 | Sign off the proposed values (R5), including the four terminal palettes. | Needed before T5 and T6 merge. | **Decided 2026-12-19: approved** from a values sheet built from the list below. V39: Classic paper `text.tertiary` and `placeholder` raised to ink 0.57. Classic dark terminal selection kept at `#C671394D`. |

Other owner decisions on 2026-12-19:

- Index light `category.c1` is `#AD5438`, the shipped nodetwo.io value, not the
  mockup's `#B5583A` (sections 2.3, 4.1, 4.6).
- The `CLAUDE.md` rewrite of "three colours, never a fourth" into the role vocabulary
  is approved; T1 makes the edit (section 9).
- The `saola-appearance` dependency set (zbus, inotify, tokio, futures-core) is
  approved up front, so T9 needs no separate sign-off. A new dependency for the
  `color-scheme` write (zvariant's `gvariant` feature) still needs approval (T21).
- The 2.0.0 release (T19) keeps waiting on T15.

#### Values for the Q11 sign-off

Every value marked **(proposed)** in this spec, as listed on the values sheet. The owner approved all of them on 2026-12-19, except that V39 is now ink 0.57:

| Group | Values | Where |
|---|---|---|
| Index light | `text.disabled` `#A8A8A8`; `fill.subtle` / `default` / `strong` black 0.04 / 0.08 / 0.14; `control.border` `#8A8A8A`; `status.warning` `#8A6100`; `status.danger` `#B0173F`; overlay shadow black 0.16, y 12, blur 32; `scrim.lock_rest` `[0.40, 0.40, 0.40]` | 2.3, 4.1, 4.4 |
| Index dark | `text.disabled` `#5C5955`; `fill.subtle` / `default` / `strong` bone 0.06 / 0.10 / 0.16; `control.border` `#6E6A64`; `status.warning` `#D9B25F`; `status.danger` `#EE6F85`; overlay shadow black 0.55, y 12, blur 32; `scrim.lock_rest` `[0.55, 0.55, 0.55]` | 2.3, 4.2, 4.4 |
| Index type | `dialog_title` Plex Sans 500, 24 px, −0.01 em | 2.3, 3.2 |
| Index motion | hover 120 ease-out; popover 120 ease-out, travel 4, scale 1.0; wake 300 ease-out, scale 1.0; toast_in 250 ease-out; toast_out 600 linear | 2.3 |
| Index terminals | the full `light` and `dark` palettes | 2.3 |
| Classic paper | `status.info` `#3F6E94`; `status.success` `#4F7046`; `status.warning` `#8A6416`; `status.danger` `#A93A30` | 4.3 |
| Classic scrim | `scrim.lock_rest` `[0.45, 0.45, 0.45]` (both modes, `ink-shell`) | 4.3, 4.4 |
| Classic terminals | the full `light` palette (section 4.5); in `dark` (v1), normal blue `#5E7A8A` → `#62808F` | 4.4, 4.5 |
| Scrim default | `scrim.lock_rest` default `[0.55, 0.55, 0.55]` for themes that leave it out | 3.1 |
| Behaviour | `breathe_reduced` 4800 ms, floor 0.70 | 3.1, 3.5 |

Not marked proposed, but new in v2 and computed against the rules rather than taken
from a design, so worth a look on the same sheet: Classic `#A85A28` (decided, Q3);
Classic ink `text.placeholder` ivory 0.46 and `control.border` ivory 0.40; Classic
paper `text.tertiary` and `placeholder` ink 0.57 (raised from 0.56 at sign-off, V39) and `control.border` ink 0.45; Index
dark `scrim.lock_awake` 0.64.

---

## 11. Epic and tasks

**Epic: Saola v2 theme system.** Done when `midgard-theme-v2.0.0`
and `libmidgard-v2.0.0` are tagged, Index and Classic ship
in both modes, live switching works in the gallery, a Saola mode switch sets the
system color scheme, the Alacritty exporter takes a theme and mode, and the canonical
style guide is rewritten. App migrations are separate epics in the app repos.

Ordered; each task names what blocks it. Labels follow `docs/DISPATCH.md`. Base branch
for every task is `dev` (section 7.2). T21 was added after the owner's Q6 decision and
keeps its number, so it sits after T20 even though T14 and T19 wait on it.

| # | Task | Blocked by | Labels | Acceptance check |
|---|---|---|---|---|
| T0 | Owner decisions: Q1 to Q11 decided 2026-12-19; recorded in the ADR. Done when this lands | | `needs-human` | Every question in section 10 has a recorded answer in the ADR, and every value in the Q11 list is signed off or replaced (done: all approved, V39 replaced by 0.57). |
| T1 | Update `CLAUDE.md` Design language and Boundaries for v2 (modes, roles, zbus allowed in `saola-appearance`). The rewrite of "three colours, never a fourth" into the role vocabulary was approved by the owner on 2026-12-19 | T0 | `area:docs` | `CLAUDE.md` no longer says "No zbus in this repo" or "Surface contexts replace dark/light". |
| T2 | Add `dev` to CI `push` branches (done by issue #69) | T0 | `area:ci` | A push to `dev` runs fmt, clippy, test and gallery jobs. |
| T3 | `saola-tokens`: schema types, value grammar, `@ref` resolution, `extends` (file and ground), unknown-key warnings | T2 | `area:tokens`, `lock:tokens`, `model:opus` | Round-trip and refusal tests pass for v1 files, `schema = 3`, unknown keys, cycles-free `extends`. |
| T4 | `saola-tokens`: `Theme`, `Ground`, derivation rules, `Sizes`/`BEHAVIOUR` constants (including `breathe_reduced`), reduced-motion resolution, the `dialog_title` type role, `scrim.lock_rest` as three stop alphas | T3 | `area:tokens`, `lock:tokens`, `model:opus` | A test resolves a minimal file and checks every derived role against its rule; under reduced motion durations are 0 and the semaphore curve is `breathe_reduced` (4800 ms, floor 0.70), not static. |
| T5 | `themes/index.toml`, embedded built-in | T4, T0 | `area:tokens`, `lock:tokens` | `Theme::index(Light)` and `(Dark)` resolve and pass `rules::check`. |
| T6 | `themes/classic.toml`, embedded built-in; delete `themes/saola.toml`, retire `design/saola-tokens.json` | T4, T0 | `area:tokens`, `lock:tokens` | `Theme::classic(Light)` equals v1 values in every role except those section 4.3 marks as changed. |
| T7 | `saola-tokens::rules`: A1 to A14 as code that reports warnings (never refusals), run over both built-ins in all four combinations | T5, T6 | `area:tokens` | `cargo test -p saola-tokens` shows `rules::check` reports a warning naming the rule and the measured contrast when a value is edited below its minimum, including a `lock_rest` stop below the section 4.4 minimum (3:1 for the clock), and that no warning ever makes a theme fail to load. Built-in warnings do not fail the tests. |
| T8 | `saola-tokens`: `paths::config_dir`, `Catalog` search path, `Selection`, `load()` with fallback | T4 | `area:tokens` | Tests with temp `SAOLA_CONFIG_DIR`/`XDG_*` find user, data-dir and built-in themes in order; reserved ids are ignored. |
| T9 | New crate `saola-appearance` at version 2.0.0: inotify, portal, debounce, `current()`, `watch()`. Dependency set (zbus, inotify, tokio, futures-core) approved up front by the owner on 2026-12-19 | T8 | `area:tokens`, `model:opus` | An integration test edits `theme.toml` in a temp dir and receives exactly one `Changed`; without a bus, `current()` returns within 300 ms. |
| T10 | `saola-theme`: migrate `convert.rs` (interner, `font`, `to_iced_theme(t, Chrome)`) | T5 | `area:style`, `lock:tokens` | `grep -c Box::leak` over the crate is 1; a test calls `ui_font` 1000 times and the interner holds one entry. |
| T11 | `saola-theme`: migrate every style helper and widget to `(&Theme, Chrome)` | T10 | `area:style`, `solo`, `model:opus` | No `Surface` symbol remains in the crate; `style_closures_are_clone` passes for all helpers. |
| T12 | `saola-theme`: new helpers (`indicator`, `section_heading`, `focus_frame`, `text::role`), the semaphore mapping and its reduced-motion curve, the dialog recipe on `TypeRole::DialogTitle` | T11 | `area:style` | Gallery Widgets page shows each new helper in all four combinations; with reduced motion on, the running semaphore dots still breathe on the gentler curve. |
| T13 | `saola-theme` feature `live` | T9, T11 | `area:style` | The gallery restyles within one frame of an edit to `theme.toml`, with no restart. |
| T14 | Gallery: theme picker, mode picker, "follow system", shell and window side by side, a 2×2 matrix page. The mode picker saves `theme.toml`, then calls T21's `sync_color_scheme` | T12, T13, T21 | `area:gallery` | `cargo run --example gallery` shows Index and Classic in light and dark; switching the system color scheme flips "follow system"; choosing light or dark in the picker changes `gsettings get org.gnome.desktop.interface color-scheme`. |
| T15 | Record the nodetwo.io Index token file path in section 4.6 and the guide | site restyle lands | `area:docs`, `needs-human` | Section 4.6 names a file that exists in nodetwo_io. |
| T16 | `saola-export-alacritty`: `--theme`, `--mode`, reading `theme.toml` by default | T5, T6, T8 | `area:export` | Exporting each theme in each mode matches a checked-in fixture. |
| T17 | Rewrite `design/SAOLA-STYLE-GUIDE.md` to the section 9 outline; `TOUCH.md` "link, don't vendor" | T5, T6, T12 | `area:docs`, `needs-human` (Design language change) | Every Part I rule is stated in roles; no hex value appears in Part I. |
| T18 | README and crate docs for v2 (no "three colors only" in the crate-level docs) | T17 | `area:docs` | `cargo doc` builds with no broken intra-doc links. |
| T19 | Release: versions and changelog sections into `dev`, then the `dev` → `main` release PR with a merge commit (Q5) | T0 to T18 and T21 | `solo`, `needs-human` | Tags `midgard-theme-v2.0.0` and `libmidgard-v2.0.0` exist and `cargo package --workspace` passes at them. |
| T20 | File one migration epic per app repo pointing at section 8 | T19 | `area:docs` | Six epics exist, one per app, each linking section 8 at the 2.0.0 tag. |
| T21 | `saola-appearance`: write the system `color-scheme` (module `system`: `set_color_scheme`, `sync_color_scheme`) through dconf's writer over zbus, as section 5.5 | T9 | `area:tokens`, `model:opus`, `needs-human` (new direct dependency: zvariant with the `gvariant` feature) | On a private session bus with a fake `ca.desrt.dconf` writer, `sync_color_scheme` for a fixed dark selection sends one `Change` whose blob decodes to `/org/gnome/desktop/interface/color-scheme` = `'prefer-dark'`, for a switch to `auto` sends `'default'`, and `sync_color_scheme_change` for a save that keeps the mode sends nothing; without a bus it returns `Unavailable(NoSessionBus)` within 300 ms; the blob matches one produced by dconf itself. |
