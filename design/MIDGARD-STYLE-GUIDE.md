# Midgard Design System

Midgard is a niri-based Wayland desktop. Its panel, launcher, greeter, lock screen,
notifications and apps are written in Rust with iced, and they all take their look from
this repository.

This document is the source of truth. If an implementation disagrees with it, the
implementation is wrong.

**How to read it.** [Part I](#part-i-midgard) holds for every theme and every mode. It
names roles, never colors. [Part II](#part-ii-the-themes) describes each built-in theme:
its values and the rules that belong to its look only. The [appendices](#appendices)
hold the terminal palettes, the v1 glossary and the decision log.

**Link, do not copy.** An app repository links to this file and to [TOUCH.md](TOUCH.md)
at the release tag it builds against
(`https://github.com/MidgardDesktop/libmidgard/blob/<tag>/design/MIDGARD-STYLE-GUIDE.md`). Move
the link when you move the pin. The v1 text stays readable at tag
`saola-theme-v0.20.0`.

**Where themes live.** The two built-in themes are
[`themes/index.toml`](../crates/midgard-theme/themes/index.toml) (the default) and
[`themes/classic.toml`](../crates/midgard-theme/themes/classic.toml). Both are compiled into `midgard-theme`.
To change a value of a built-in theme, change the TOML file. [Configuration](#10-configuration)
says where user themes go. The full technical design is
[`docs/midgard-v2/SPEC.md`](../docs/midgard-v2/SPEC.md).

**What Midgard fixes, and what a theme may change.**

| Midgard fixes, for every theme | A theme may change |
|---|---|
| Role names and what each role means | Every color |
| Layout sizes ([section 5](#5-layout-sizes)) | Type: families, sizes, weights, tracking, case |
| What may animate, and the behaviour timings ([section 6](#6-behaviour-and-motion)) | Motion: durations, easing, travel, scale |
| Focus visibility, touch targets, reduced motion | Geometry: radii, borders, strokes |
| The two contexts and the two modes | Elevation: how an overlay's shadow looks, and outlines |

Contrast is the theme author's choice. Midgard measures it and reports it
([section 4](#4-contrast-and-accessibility)).

---

## Part I: Midgard

### 1. Structure

#### Modes, contexts and grounds

- A **mode** is light or dark. Every theme has both.
- A **context** says where a widget sits. `Chrome::Shell` is everything the shell draws:
  panel, popovers, launcher, overview, notifications, lock, greeter, overlays and boot.
  `Chrome::Window` is an application window and its content.
- A **ground** is one complete set of color roles. For each mode, a theme says which
  ground the shell uses and which ground windows use. Two contexts may share a ground.

A style helper takes `(&Theme, Chrome)`. The `Theme` is already resolved for one mode,
so an app never branches on light or dark. It reads a ground with `theme.ground(chrome)`
and reads the geometry from `theme.geometry`.

```rust
let wifi = button("Wi-Fi").style(style::button::rest(&theme, Chrome::Shell));
```

Do not put a color value or a theme's own color name in an app. A widget written against
roles looks right in every theme and mode.

#### Surfaces

| Role | Meaning |
|---|---|
| `surface.base` | The ground itself: window background, panel bar, islands |
| `surface.raised` | Popovers, menus, cards, dialogs, tooltips |
| `surface.sunken` | Wells, inset panels, sidebars, code blocks |

#### Text

| Role | Meaning |
|---|---|
| `text.primary` | Titles, labels, everything you read first |
| `text.secondary` | Body and row text |
| `text.tertiary` | Metadata and captions |
| `text.placeholder` | The hint in an empty field |
| `text.disabled` | Disabled labels and glyphs. Never the only sign that something is disabled |

#### Rules and fills

| Role | Meaning |
|---|---|
| `rule.hairline` | Dividers, list separators, popover and card outlines |
| `rule.strong` | A heavy rule, such as the line above a section |
| `fill.subtle` | Hover on a bare element; zebra rows |
| `fill.default` | Pressed bare element; chips |
| `fill.strong` | The strongest neutral fill |
| `fill.track` | Slider, progress and meter tracks |

#### Controls

| Role | Meaning |
|---|---|
| `control.rest` | The fill of a control at rest. A theme may leave it fully transparent |
| `control.rest_text` | Its label |
| `control.rest_hover`, `control.rest_pressed` | Hover and pressed fills |
| `control.border` | The boundary of fields, checkboxes, radios and toggle tracks |

#### Interaction

| Role | Meaning |
|---|---|
| `interaction.focus` | The keyboard focus ring |
| `interaction.active` | On, live, or the primary action |
| `interaction.on_active` | Text and glyphs on `active` |
| `interaction.active_hover`, `interaction.active_pressed` | Hover and pressed fills of an active control |
| `interaction.selection` | The selected row, tile, segment or breadcrumb |
| `interaction.on_selection` | Text and glyphs on `selection` |
| `interaction.text_highlight` | Selected text in fields and editors |
| `interaction.on_text_highlight` | The color of that selected text |
| `interaction.accent_text` | Hint copy, prompt highlights, links and a hovered [bare icon](#bare-icon-menu) |

#### Status, category and scrim

| Role | Meaning |
|---|---|
| `status.info`, `status.success`, `status.warning`, `status.danger` | Marks, icons, badges, banners and status text |
| `status.on_info`, `status.on_success`, `status.on_warning`, `status.on_danger` | Text on a status fill |
| `category.c1`, `category.c2`, `category.c3` | Three free slots that an app gives meaning to |
| `scrim.*` | What darkens or lightens the wallpaper ([section 7](#scrims-over-the-wallpaper)) |

#### Derived roles

A theme file may leave these out. The resolver fills them in.

| Role | Rule when the file leaves it out |
|---|---|
| `surface.raised` | `surface.base` |
| `surface.sunken` | `fill.subtle` over `surface.base` |
| `text.placeholder` | `text.tertiary` |
| `control.rest_hover`, `control.rest_pressed` | `fill.subtle` or `fill.default` laid over `control.rest` |
| `interaction.active_hover`, `interaction.active_pressed` | `on_active` at 0.07 or 0.12 over `active` |
| `interaction.selection`, `interaction.on_selection` | `active`, `on_active` |
| `interaction.text_highlight` | `selection` at 0.30 |
| `interaction.on_text_highlight` | `text.primary` |
| `status.on_*` | `surface.base` |

The `scrim.lock_rest` and other scrim alphas may be left out too; they take the
[defaults](#scrims-over-the-wallpaper). Every other role is required. A theme file with a
required role missing does not load.

#### Type, geometry and elevation

A theme defines three families: `ui` for everything you scan, `display` for headings,
titles, clocks, the wordmark and workspace numerals, and `mono` for keycaps, paths, hex values, terminals, versions and
D-Bus names. Both built-in themes use IBM Plex.

Type roles are fixed. Each one is a family, size, weight, tracking and case, read with
`theme.typography.role(TypeRole::...)`. All roles share `theme.typography.line_height`.
iced cannot set letter-spacing, so tracking is stored and not drawn.

Every size and the line height must be a finite number above 0, and no size may be above
200 px, the clock included. A theme with any other value is refused when it loads,
because an app that drew with it could crash or freeze. The line height has no upper
limit. A size that is only small loads, with the warning of rule A10.

| `TypeRole` | Used for |
|---|---|
| `Clock` | Lock and greeter clock |
| `Title` | Full-screen titles |
| `Heading` | Panel headings |
| `DialogTitle` | Dialog titles |
| `Section` | Section heading inside a window |
| `InputLarge` | Launcher field |
| `Body` | Body text |
| `BodyStrong` | Row titles and emphasised body |
| `Bar` | Panel and bar text |
| `Secondary` | Secondary row text |
| `Meta` | Dates, sizes, counts |
| `Label` | Section labels |
| `Keycap` | Keycaps |
| `Code` | Paths, hex values, D-Bus names |
| `Date` | Lock-screen date line, avatar initials |

`widget::text` builds text from these roles: `role`, `body`, `secondary`, `label`,
`meta`, `hint` (in `accent_text`) and `error` (in `status.danger`).

Geometry is themeable. Use the token that names your element, and never a fixed radius.

| Token | Applies to |
|---|---|
| `radius.control` | Buttons, chips, fields, toggle tracks, segmented controls, tabs, badges |
| `radius.row` | List and menu rows |
| `radius.checkbox` | Checkboxes and [agent session tiles](#agent-icons) |
| `radius.knob` | Toggle knob, slider handle (for the toggle knob see [the gap](#toggle-checkbox-and-radio)) |
| `radius.tile` | Grid tiles, icon tiles, keycaps, tooltips |
| `radius.inset` | Inset panels, media rows |
| `radius.card` | Notification cards and dialogs |
| `radius.popover`, `radius.popover_wide` | Popovers, quick settings, launcher, power menu |
| `radius.window` | Midgard window corners and niri's window corners |
| `radius.selection` | Capture selection |
| `radius.indicator` | Status and category dots |
| `radius.avatar` | Avatars: initials, placeholder and photo (both renderers cut a non-square photo to its slot; the software renderer draws it square) |
| `stroke.hairline`, `stroke.rule_strong` | Divider and heavy rule widths |
| `stroke.ring`, `stroke.ring_offset` | Focus ring width and offset. A negative offset draws inside, except in a [focus stop](#focus) and the [sidebar list](#sidebar-list) |
| `stroke.window_border` | The niri focus border |
| `stroke.control_border` | Outline of a control at rest; 0 means none |
| `stroke.checkbox_border` | Checkbox and radio ring |
| `stroke.icon` | Lucide stroke width, in units of the icon's 24 by 24 view box |

Elevation has three levels, each a shadow and an outline, either of which may be absent:
`popover` (popovers and menus, tooltips), `overlay` (dialogs, launcher, notification
cards) and `window` (Midgard-drawn windows, and the windows niri draws through the
[niri export](#niri)).

Only true overlays cast shadows: popovers and menus (and tooltips), dialogs, the
launcher, notification cards and windows. Plain cards, tiles, insets and controls
never cast one. A theme may use outlines instead of shadows.

A shadow cannot be seen on a dark ground. So on a dark ground, [menus and popovers](#popovers-1)
and [dialogs](#dialogs) always have an edge, and a theme with no outline for their level does
not remove it.

### 2. State rules

| State | How it is drawn |
|---|---|
| Rest | `control.rest` with `control.rest_text`. Content that is not a control, such as a list row, has no fill |
| Hover | `control.rest_hover` on a control; `fill.subtle` on a bare element. A [bare icon](#bare-icon-menu) changes its tint instead |
| Pressed | `control.rest_pressed` on a control; `fill.default` on a bare element. A bare icon takes no fill |
| On, live, primary action | `interaction.active` with `interaction.on_active`; hover and press use `active_hover` and `active_pressed` |
| Selected | `interaction.selection` with `interaction.on_selection` |
| Focused | A ring in `interaction.focus`, `stroke.ring` wide |
| Selected and focused, a row or tile | The selected fill, with a [ring inside it](#focus) in `interaction.on_selection` |
| Disabled | `text.disabled` on `fill.subtle`, or no fill where the element has none at rest |

- `active` is never decoration. An element in `active` is on, is running, or is what
  Enter will do.
- A surface has one live element. The exception: a list may have one selected row while
  a separate toggle is on.
- Hover and press move through the fill steps or the derived hover and pressed roles.
  They never introduce a new hue.
- A destructive action is still `interaction.active`, because it is the live action. The
  wording and a second step carry the danger. There is no danger button. A dialog may
  add a `status.danger` icon beside its text.
- A muted or unavailable reading, such as sound muted, is `button::muted`: `fill.subtle`
  with `text.secondary`.

### 3. Status and category

**Status** says how something is: information, success, warning or danger. Use it for
marks, icons, badges, banners and status text. A control's live action stays `active`.
A wrong password is status too: `text_input::rejected` rings the field in
`status.danger`.

**Category** is a slot an app gives meaning to, such as a file type, a calendar or a
tag. Use it for marks only: dots, chips, swatches, a 2 px edge. Label text stays in a
`text` role.

A theme may give a status and a category the same hue. So do not use both as the same
kind of mark in one view. Put the meaning in nearby text or shape too, never in color
alone. `container::indicator` draws a status or category dot.

#### The session semaphore

The panel shows each running agent session as a round dot, `sizes.dash_height` across.
The five states must be readable out of the corner of your eye. Midgard fixes the mapping
for every theme. `container::status_dot` draws it.

| `SessionStatus` | State | Role | Motion |
|---|---|---|---|
| `Working` | The agent is generating | `status.warning` | Breathes |
| `Subagents` | Subagents are running under the session | `status.info` | Breathes |
| `Attention` | Blocked on you: a prompt, a permission, a question | `status.danger` | Steady |
| `Done` | Finished; output awaits review | `status.success` | Steady |
| `Idle` | Session open, nothing happening | `text.tertiary`, a hollow ring `stroke.ring` wide | Steady |

**Movement means work in progress.** The two running states breathe and the three
settled states do not. Never breathe `Attention` to make it shout. Never freeze
`Working` to calm the bar. Get the opacity from `motion::breath` for a running state and
pass `1.0` for a settled one. The semaphore is not a severity scale.

#### Agent icons

The panel may show each agent session as its agent's brand icon in one AI island, in place
of a dot. The maintainer approved this rule on 2026-12-25:

> The five status colors may also tint an agent's brand icon or fill its session tile, in the panel's AI island only. They're still never used on controls, buttons, rows or borders.

The five status colors are the five roles of the table above. There are three looks. The
library maps the state as `status_dot` does, and the brand icons stay in the panel. Each
icon is `sizes.icon_bar`.

| Look | What it draws | `Idle` | Helpers |
|---|---|---|---|
| `tint` | The icon in the status color | The icon in `text.tertiary` | `agent::tint` |
| `badge` | The icon in `text.primary`, with a status dot, `sizes.agent_badge_dot` across, on its corner | The dot is a ring, `stroke.ring` wide, in `text.tertiary` | `agent::badge_icon`, `widget::agent_badge` |
| `tile` | A tile, `sizes.agent_tile` square at `radius.checkbox`, filled with the status color, with the icon in `surface.base` | An outline, `stroke.ring` wide, in `text.tertiary`, with the icon in `text.tertiary` | `agent::tile_icon`, `widget::agent_tile` |

- **A tile stays square.** It takes `radius.checkbox`, the theme's radius for a small
  square, not `radius.tile`: Classic's tile radius of 13 would turn a 24 tile into a
  disc, which reads as the semaphore dot.
- **The badge dot** is centred on the bottom-right corner of the icon. A gap `stroke.ring`
  wide, in `surface.base`, is cut around it. Its paint is opaque, so the icon never shows
  through: the breathing color is laid over `surface.base`, and the inside of the idle
  ring is `surface.base`. The dot's overhang is part of the element's size, so it is not
  clipped.
- **Movement** follows the semaphore: the two running states breathe by opacity, under
  reduced motion too. In `tint` the icon breathes. In `badge` only the dot breathes. In
  `tile` only the tile breathes, not the icon.
- **A tile breathes less deeply**, from 0.75 to 1. Its icon is in the ground color, and at
  the usual floor of 0.45 that icon falls to between 1.8:1 and 2.8:1 against the fill in the
  built-in themes. From 0.75 up it keeps at least 3:1. `agent::tile` maps the value of
  `motion::breath` onto this range, so an app passes the same value to every look.

These looks are for the AI island only. The island is not a control: the colors say how
each session is. Everywhere else a session is a dot.

### 4. Contrast and accessibility

#### Contrast is measured, not enforced

`midgard-theme` runs fourteen rules over a loaded theme. A theme that fails one still
loads, with a warning that names the rule and the measured value. Nothing refuses a
theme for contrast, the built-in themes included. Only schema and parse errors refuse a
theme.

| Rule | What is measured | Advisory minimum |
|---|---|---|
| A1 | `text.primary`, `secondary`, `tertiary`, `placeholder` on each surface role | 4.5:1 |
| A2 | `control.rest_text` on `control.rest` | 4.5:1 |
| A3 | `on_active` on `active`; `on_selection` on `selection`; each `status.on_*` on its status | 4.5:1 |
| A4 | `accent_text` and each status on `surface.base` and `surface.raised` | 4.5:1 |
| A5 | `focus` on `surface.base`; also on `selection` when `ring_offset` is 0 or less | 3:1 |
| A6 | `control.border` on `surface.base` | 3:1 |
| A7 | `active` on `surface.base` | 3:1 |
| A8 | Each category on `surface.base` | 3:1 |
| A9 | `stroke.ring` and `stroke.window_border` | 2 px |
| A10 | `bar` type size; every type size | 13 px; 11 px |
| A11 | Status hues from each other; each from `active` when `active` is not a neutral | ΔE 25; ΔE 20 |
| A12 | `text.primary` over the boot, shutdown and lock-awake scrims, and over each lock-rest stop, on the worst-case wallpaper | 4.5:1; 3:1 for lock rest |
| A13 | Category hues from each other | ΔE 20 |
| A14 | Terminal foreground and normal red to cyan on the background; bright red to cyan | 4.5:1; 3:1 |

`text.disabled` is exempt. Rules are decoration and have no minimum.

#### Focus

Keyboard focus is always visible: a ring in `interaction.focus`, at least 2 px wide.
Never use a platform default ring. Text fields, the [bare icon](#bare-icon-menu) and the
[sidebar list](#sidebar-list) draw their own ring. A toggler, slider, segmented
control or button takes no focus in iced: `widget::focus_stop` gives it one, with its keys
and its ring. The [pick list](#pick-lists) has its stop built in, and its open menu has the
ring. For other
widgets, track focus yourself and use `style::focus_border` (inside the widget) or
`widget::focus_frame`. The frame draws an outside ring when `stroke.ring_offset` is
above zero, and reserves its space whether or not the control has focus. The close pill
of a [window header](#window-header) and the clear button of the
[search field](#text-fields) have their stop and ring built in, with the ring
outside or inside as the offset says.

Two exceptions draw the ring outside in every theme: the sidebar list, and
`widget::focus_stop` with the components built on it. In Classic, `focus`, `active` and
`selection` are the same color, so a ring inside a filled button or a selected row would
not show. The space between the ring and the target is `stroke.ring_offset`, or
`stroke.ring` where the offset is not above zero, and it shows the ground. That space and
the ring's own are always reserved, so focus moves nothing. The maintainer approved the
exception for the sidebar list on 2026-12-26 and the one for `focus_stop` on 2026-12-27.

One exception changes the color. A list row, a grid tile, a launcher tile or a tree row that
is **both selected and focused** has its ring in `interaction.on_selection`, the color of its
text. The ring is `stroke.ring` wide and lies inside the item, `stroke.ring` in from its
edge, so the selection shows on both sides of it. In both built-in themes `focus` and
`selection` are the same color, so a ring in `focus` would not show there, and a ring
outside would need space round every row. Nothing moves, and the ring lies over the content.
`widget::disclosure_row` draws it itself. Put `widget::row_cursor_ring` round a list row and
`widget::tile_cursor_ring` round a tile, because a button style has only one border. An item
that has the focus and is not selected keeps its ring in `focus`, at its edge. The
maintainer approved the exception on 2026-12-28.

#### Touch

`sizes.hit_target_bar` is the minimum target in the bar. `sizes.hit_target_touch` is the
minimum for touch and for the lock screen and greeter. `sizes.list_row` is under the
touch minimum, so a finger-driven list uses `sizes.list_row_touch`. The 30 row of the
first [zoom step](#zoom-steps) is for a pointer only. Screen edges and gestures are in
[TOUCH.md](TOUCH.md).

#### Reduced motion

The resolver applies it to every theme value, so an app gets those without asking. When
it is on:

- every themeable duration is 0, travel is 0 and scale is 1;
- the window title truncates with `…` and does not scroll;
- the indeterminate rule is still, with a centred segment;
- the two running semaphore states **still breathe**, more gently. Do not stop them;
- notification rest time and pause on hover stay as they are.

#### Type

- Bar text is at least 13 px. No text is under 11 px.
- Every clock, percentage, timer, countdown and count uses tabular numerals, so nothing
  moves from tick to tick. IBM Plex's default figures are tabular
  ([decision record](../docs/decisions/tabular-numerals.md)). A theme that changes
  family must check this.

### 5. Layout sizes

Layout sizes are the same in every theme. Read them from `theme.sizes`; do not copy the
numbers into an app. All values are logical pixels.

| Group | Token | Value | Use |
|---|---|---|---|
| Panel | `panel_pill` | 40 | Island height |
| Panel | `panel_bar` | 48 | Ledger bar height |
| Panel | `panel_pill_clock` | 32 | Clock chip inside the ledger bar |
| Panel | `panel_margin_islands` | 20 | Islands side margin |
| Panel | `panel_margin_ledger` | 20 | Ledger bar side margin |
| Panel | `panel_margin_ledger_top` | 18 | Panel margin from the top, both styles |
| Panel | `island_gap` | 10 | Gap between islands; a window's outer gutter |
| Panel | `pill_gap` | 8 | Icon to label inside a control |
| Panel | `pill_max_width` | 280 | Widest labelled control in the bar before its text truncates |
| Panel | `bar_element_gap` | 14 | Between elements along the ledger bar |
| Panel | `bar_cluster_gap` | 15 | Between readouts in the status cluster |
| Panel | `bar_icon_gap` | 7 | Icon to value inside one readout |
| Panel | `dash_height` | 16 | Status dot size; height of a `container::dash` mark |
| Panel | `dash_width_rest` | 16 | `container::dash`, unfocused column |
| Panel | `dash_width_focused` | 34 | `container::dash`, focused column |
| Panel | `dash_width_stub` | 10 | `container::dash`, off-screen column |
| Panel | `dash_gap` | 5 | Between `container::dash` marks |
| Panel | `braid_height` | 16 | Height of [the braid](#the-braid) |
| Panel | `braid_span` | 12.4 | Between the centres of the braid's two outer strands |
| Panel | `braid_strand` | 2.2 | Line width of a strand |
| Panel | `braid_strand_focused` | 3.1 | Line width in the focused column of `beard` |
| Panel | `braid_column` | 19 | Length of a column in `knotwork` and `twist` |
| Panel | `braid_column_focused` | 27 | Length of the focused column, in all three shapes |
| Panel | `braid_column_beard` | 18 | Length of an unfocused column in `beard` |
| Panel | `braid_crossing_gap` | 1.3 | Clear ground on each side of a strand, where another passes under it |
| Panel | `agent_badge_dot` | 8 | Status dot on an agent icon's corner |
| Panel | `agent_tile` | 24 | Agent session tile |
| Shell | `shell_edge_gap` | 26 | Popovers, toasts and the notification centre from the screen edge |
| Popover | `popover_top` | 72 | Top of a popover from the screen top |
| Popover | `popover_width` | 440 | Panel popover |
| Popover | `popover_padding` | 20 | Content padding |
| Popover | `popover_separator_gap` | 5 | Above and below a separator |
| Popover | `menu_width` | 250 | Context or popover menu |
| Popover | `dialog_width` | 380 | Modal dialog |
| Notification | `notification_card_width` | 440 | Card |
| Notification | `notification_centre_width` | 460 | Centre |
| Notification | `notification_centre_padding` | 20 | Outer vertical padding |
| Notification | `notification_centre_group_gap` | 10 | Between app groups |
| Notification | `notification_centre_card_gap` | 4 | Inside a group |
| Notification | `notification_centre_row` | 38 | One card or entry row |
| Notification | `icon_tile` | 36 | Icon tile in a card |
| Notification | `life_rule` | 3 | Lifetime rule thickness |
| Launcher | `launcher_width` | 640 | Launcher |
| Launcher | `launcher_tile` | 84 | Grid cell |
| Launcher | `launcher_tile_icon` | 48 | Icon in a cell |
| Launcher | `launcher_tile_label` | 32 | Label band in a cell |
| Launcher | `launcher_tile_gap` | 16 | Between cells |
| Controls | `toggle_height` | 28 | [Toggle](#toggle-checkbox-and-radio) track height |
| Controls | `toggle_knob` | 22 | Toggle knob |
| Controls | `field_height` | 38 | [Text field or pick list](#text-fields) |
| Targets | `hit_target_bar` | 40 | Bar controls, header bands, buttons |
| Targets | `hit_target_touch` | 44 | Touch, lock and greeter |
| Targets | `bare_icon_target` | 84 | Item in a bare-icon menu |
| Rows | `list_row` | 38 | Menu and list row |
| Rows | `list_row_touch` | 48 | Row on a touch layout |
| Rows | `tree_indent` | 20 | Indent for each depth level of a tree row |
| Icons | `icon_bar` | 16 | In the bar, except the mark |
| Icons | `icon_bar_mark` | 24 | [The mark](#the-mark) in the bar |
| Icons | `mark_stroke` | 3.5 | Line of the mark in the bar, in units of its 24 by 24 view box, not px |
| Icons | `icon_row` | 16 | In rows and buttons |
| Icons | `icon_menu` | 19 | In menus |
| Icons | `icon_bare` | 32 | In a bare-icon menu |
| Window | `window_header` | 46 | Title bar |
| Window | `window_sidebar` | 200 | Navigation sidebar |
| Window | `tab_min_width` | 120 | Narrowest tab in a window's tab bar |
| Window | `tab_max_width` | 240 | Widest tab in a window's tab bar |
| Window | `split_handle` | 8 | Grab area of a split view's divider |
| Window | `pane_min_width` | 240 | Narrowest pane in a split view |
| Window | `panel_side_default` | 240 | Default width of a docked side panel |
| Window | `panel_side_min` | 180 | Narrowest docked side panel |
| Window | `panel_bottom_default` | 220 | Default height of a docked bottom panel |
| Window | `panel_bottom_min` | 120 | Shortest docked bottom panel |
| Window | `ops_strip` | 56 | Footer strip, at least |
| Window | `grid_tile` | 96 | File grid tile |
| Window | `grid_tile_label` | 34 | Label band under a grid tile |
| Window | `grid_tile_gap` | 12 | Between grid tiles |
| Controls | `segment_inset` | 4 | Between segments |
| Controls | `track_inset` | 4 | Segmented track padding |
| Controls | `gap_tight` | 4 | Tightly related elements |
| Controls | `progress_girth` | 6 | Progress bar thickness |
| Controls | `meter_width` | 96 | Capacity meter beside its reading |
| Lock | `avatar_lock` | 88 | Avatar |
| Lock | `avatar_glyph` | 40 | Glyph in a placeholder avatar |
| Lock | `field_lock` | 62 | Password field height |
| Lock | `lock_stack_gap` | 20 | Between avatar, name and field |
| Capture | `handle_radius` | 5 | Drag handle |
| Capture | `readout_width` | 136 | Size readout |
| Capture | `selection_dash_fill` | 6 | Dash of the selection outline |
| Capture | `selection_dash_gap` | 4 | Gap between dashes |
| Touch | `edge_strip` | 8 | Bottom gesture strip |
| Touch | `swipe_threshold` | 48 | Least travel for a swipe |
| Touch | `tap_tolerance` | 10 | Most travel for a tap |
| Blur | `scrim_blur_launcher` | 4 | Behind the launcher |
| Blur | `scrim_blur_overview` | 6 | Behind the overview |
| Blur | `scrim_blur_modal` | 7 | Behind a dialog |

#### Zoom steps

A file view has five zoom steps, smallest first. They are `sizes.zoom`, and
`sizes.zoom_step(i)` reads one; an index past the last step gives the last step.
`sizes.zoom_default` is 1. The maintainer chose the values on 2026-12-22.

| Step | `list_row` | `list_icon` | `grid_tile` | `grid_label` | `grid_gap` | `thumb_px` |
|---|---|---|---|---|---|---|
| 0 | 30 | 16 | 72 | 34 | 8 | 256 |
| 1 (default) | 38 | 16 | 96 | 34 | 12 | 256 |
| 2 | 44 | 24 | 128 | 34 | 12 | 256 |
| 3 | 52 | 32 | 160 | 34 | 16 | 512 |
| 4 | 64 | 48 | 224 | 34 | 16 | 512 |

`thumb_px` is the size in pixels of the thumbnail to request. The other columns are
layout sizes. Step 1 equals `list_row`, `icon_row`, `grid_tile`, `grid_tile_label` and
`grid_tile_gap`.

A file view may leave the normal row height (`list_row`) and row icon size (`icon_row`)
through these steps. Only file views do. The 30 row of step 0 is for a pointer only; a
touch list uses `sizes.list_row_touch`.

#### Panel margins

The panel sits 20 from the sides of the screen and 18 from the top, in both styles
(islands matched to ledger, 2026-08-01). The side margin is `panel_margin_islands` for islands and
`panel_margin_ledger` for the ledger bar. The top margin of both is `panel_margin_ledger_top`.

`grid_tile*` and `launcher_tile*` are separate on purpose: one is the file grid, the
other the app grid.

A tab in a window's [tab bar](#tab-bar) is `list_row` tall and from `tab_min_width` to
`tab_max_width` wide. The maintainer chose the two widths on 2026-12-22.

The visible divider between the panes of a [split view](#split-view) is a
`stroke.hairline` line in `rule.hairline`. The area that can be grabbed to move it is
`split_handle` wide, and a pane is never narrower than `pane_min_width` in a view that has
room for all its panes and dividers (see [split view](#split-view)). The maintainer chose
the two sizes on 2026-12-22.

A docked panel sits inside an app window, at its side or along its bottom. A side panel
opens `panel_side_default` wide and is never narrower than `panel_side_min`. A bottom
panel opens `panel_bottom_default` tall and is never shorter than `panel_bottom_min`.
These four sizes are not for the desktop's panel, which the Panel rows of the table
size. The maintainer chose the values on 2026-12-22. See [docked panel](#docked-panel).

A tree row is indented `tree_indent` for each level of depth: one row icon (`icon_row`)
plus `gap_tight`, so a child's chevron lines up under its parent's icon. Depth shows by
indent only, never by color. The maintainer chose the value on 2026-12-22. See
[tree rows](#tree-rows).

A capacity meter beside its reading, as in a [status bar](#status-bar), is `meter_width`
wide. The meter fills the width that it is given, so put it in a container of this width.
The maintainer chose the value on 2026-12-22.

The notification centre's side padding is `island_gap`: the centre is two island gaps
wider than a card. The gap reserved below the panel equals its top margin, so tiled
windows have the same space under the panel as above it.

Control paddings are fixed too, in `PADDINGS`, as `[vertical, horizontal]`:
`pill_button` 6 and 14, `icon_button` 6 and 12, `strip` 6 and 10, `breadcrumb` 4 and 10,
`dialog_button` 10 and 16.

### 6. Behaviour and motion

Motion is short and only where it carries meaning. This is the whole list of what may
animate:

| What | Timing | Source |
|---|---|---|
| Hover color change | `motion.hover` | Theme |
| Popover, launcher open and dismiss | `motion.popover`: fade, `travel` px down into place, from `scale` | Theme |
| Lock and greeter wake | `motion.wake`: opacity and `scale` | Theme |
| Notification popup | `motion.toast_in`, rest, `motion.toast_out` | Theme and Midgard |
| Flash | `motion.flash` | Theme |
| Countdown or progress tick | 1000 ms linear | Midgard |
| Indeterminate boot rule | A segment crosses the track in 1800 ms ease-in-out and comes back the same way: a 3600 ms loop | Midgard |
| Session status breath | [below](#the-session-status-breath) | Midgard |
| Window-title marquee | [below](#the-window-title-marquee) | Midgard, opt-in |

A surface uses the `frame` cadence below. Do not pick a new redraw interval for a
surface.

Nothing else animates: no spinners, no parallax, no other pulsing or continuous motion.
The shell polls as little as possible and its visuals show that. The launcher has no
motion token of its own.

The fixed timings are in `BEHAVIOUR`:

| Constant | Value |
|---|---|
| `frame` | 32 ms. Every animated shell surface redraws at this cadence |
| `toast_idle` | 5000 ms |
| `toast_max_stack` | 3 |
| `toast_pause_on_hover` | true |
| `urgent_auto_dismiss` | false |
| `breathe` | 2400 ms cycle, floor 0.45 |
| `breathe_reduced` | 4800 ms cycle, floor 0.70 |
| `marquee_speed`, `marquee_dwell` | 24 px per second, 2000 ms |
| `progress` | 1000 ms linear |
| `boot_rule` | 1800 ms ease-in-out for one pass, edge to edge |

#### The session status breath

A running dot fades from full opacity down to the floor and back once per cycle. Nothing
else about it moves: no scale, no travel, no color change. The floor is above zero so a
dot never disappears.

The same breath drives the [agent icons](#agent-icons). A session tile fades less far,
to 0.75, so that the icon on it stays readable; its cycle is the same.

#### The window-title marquee

The focused-window title truncates with a single `…` by default, without motion
(`overflow::truncate`). The marquee is a second mode that a user turns on. It is opt-in, so
what loops on a stock Midgard desktop is the indeterminate rule and the breath of a running
session dot, and no title scrolls. It moves an overflowing title like this:

1. Stay at the head of the title for 2 s.
2. Sweep left at 24 px per second until the tail is visible.
3. Stay at the tail for 2 s.
4. Sweep back the same way.

The text only moves sideways: no fade, scale or color change, and no wrapping. A title
within its limit never moves, and the loop stops when the title fits or focus is lost.
`marquee::marquee` draws it.

Under reduced motion the title truncates with `…`. The marquee widget does this itself: it stands still in the
same window and keeps a long head of the title that fits with the `…` by measured width, not by character
count. The head is not promised to be the longest that would fit.

#### Notification popups

1. The card slides in from the right edge, starting 120% of its width away, and fades in
   over `motion.toast_in`.
2. It rests for `toast_idle`.
3. It fades out over `motion.toast_out` **without moving**. It leaves in place.

A life rule under the card shows the rest time that is left. It stays full while the card
arrives, drains from full to empty while the card rests, and is empty while the card
fades out. Hover pauses the card and the rule. An urgent notification has no life rule and never dismisses
itself. At most three popups show; a fourth replaces the oldest. A second notification
from an app already on screen replaces its card and restarts its time.

`motion::toast_alpha` gives the card's opacity, `motion::life_fraction` the rule's
value and `motion::toast_total` the whole life. The slide itself is the app's to draw.

Arrival and exit use the easing of `motion.toast_in` and `motion.toast_out`.
`motion::toast_alpha` applies both, and `motion::ease` is the curve behind each easing
name.

#### Popovers

- Only one popover is open at a time. Opening one closes the others.
- A popover grows away from its trigger. Near the top of the screen it grows downward.
- A popover never covers the control that opened it.
- A popover or the notification centre is as tall as its content, up to the space
  available, and then scrolls.

#### Signals, not polls

Every panel module maps to a signal: niri IPC, `org.freedesktop.UPower`,
NetworkManager, `org.bluez`, `org.mpris.MediaPlayer2`, StatusNotifierItem. A module that
needs a timer faster than 1 Hz does not belong in the panel. Settings shows each
module's source, because "which of these costs me battery" is the question it answers.

### 7. Surface inventory

| Surface | Context | Notes |
|---|---|---|
| Panel, islands (default) | Shell | Opaque islands over the wallpaper: mark, window title (only while a window has focus), clock and column strip, status, notifications. Five separate layer-shell surfaces that redraw on their own |
| Panel, ledger | Shell | One bar, edge to edge, with the same modules in fixed slots. The clock is its only shaped chip |
| Launcher | Shell | One field, ranked rows, group header in the `display` family. The selected row uses `selection` |
| Launcher (grid) | Shell | [Below](#launcher-grid) |
| Overview | Shell | Workspaces as horizontal strips, stacked, with window widths in proportion to real column widths, over the overview scrim |
| Notification centre | Shell | Right side. Grouped, collapsible, do-not-disturb toggle, media footer |
| Quick settings | Shell | Right side. Power profile selector, battery and Wi-Fi readouts, volume slider, media. Buttons follow [section 2](#2-state-rules) |
| Lock | Shell | Wallpaper with clock, date and temperature centred, nothing else. A click shows avatar, name and password |
| Greeter | Shell | The lock screen without temperature. User tiles below the field, with a "Not listed?" tile always present. Battery readout and power cluster top right: shutdown, reboot and suspend as [bare icons](#bare-icon-menu), two-step confirm, over the [top scrim](#scrims-over-the-wallpaper). Session choices only when configured and more than one session is installed |
| Power menu | Shell | Centred. [Bare icons](#bare-icon-menu) |
| Boot menu | Shell | Bare icons and text, the chosen entry as in the [bare-icon menu](#bare-icon-menu), a progress rule as the countdown. The wallpaper is optional, under the boot scrim |
| Boot and shutdown splash | Shell | The mark and one indeterminate rule. Shutdown shows nothing in `active` |
| Settings | Window | Sidebar and pages. Every module row names its D-Bus source |
| File picker (portal) | Window | Places sidebar, breadcrumbs, list or grid |
| Capture overlay | Shell | Capture scrim outside the selection, dashed `active` edge with round handles, size readout, floating toolbar |
| Terminal | Window | See [appendix A](#a-terminal-palettes). Inside another window: [embedded terminal](#embedded-terminal) |

A surface with a title bar is a window. A window sits beside GTK and Qt apps and should
not look like shell chrome.

#### Scrims over the wallpaper

The wallpaper image never changes between states. Only the scrim over it does, so boot,
greeter, lock and desktop show no jump. A scrim is `scrim.tint` at an alpha. A theme may
set the alphas; these are the defaults. `container::scrim` paints one, and
`canvas::SelectionChrome` paints the capture scrim on a canvas.

| State | `ScrimKind` | Default alpha |
|---|---|---|
| Desktop | none | |
| Boot menu and boot splash | `Boot` | 0.78 |
| Shutdown | `Shutdown` | 0.88 |
| Lock or greeter at rest | `LockRest` | Gradient, top to bottom, stops at 0, 0.34 and 1; each 0.55 |
| Lock or greeter awake | `LockAwake` | 0.62 |
| Launcher open | `Launcher` | 0.52, with `scrim_blur_launcher` |
| Overview | `Overview` | 0.55, with `scrim_blur_overview` |
| Capture, outside the selection | `Capture` | 0.62 |
| Modal dialog backdrop | `Modal` | 0.62, with `scrim_blur_modal` |
| Editor canvas dimming | `Canvas` | 0.55 |
| Translucent panel over the wallpaper | `TranslucentPanel` | 0.60 |

The lock scrims are set for the clock, not for icons. [Bare icons](#bare-icon-menu) at the
top edge of the greeter therefore get a second scrim over the first, at rest and awake: a
band across the top, at the `Boot` alpha behind the icons and fading to nothing below them.
In the built-in themes it keeps `text.tertiary` and `interaction.accent_text` at 3:1 or more
on any wallpaper. At rest, on a screen about 720 px high or more, it ends above the clock.
On a lower screen the two overlap, which does the clock no harm. Use `widget::top_scrim`.
The lock screen has nothing at its top edge and does not use it.

The resting panel, popovers, launcher and dialogs are opaque. The translucent panel
scrim is for overlay states only.

iced cannot blur what is behind a window, so a blur exists only where the compositor
draws it. Under niri the launcher blur is dropped: paint that scrim flat.

#### Focused window title

Ambient text to the right of the mark: bare text on the ledger bar; an island of its own
in islands style. It is context, not state: `text.secondary` in the `Bar` role, never
`active`, and never a control: the text never takes a control fill of its own, and in
islands style the island is its surface, as for the clock. With no focused window or an empty title, nothing shows,
and in islands style the whole island goes. Titles change from niri IPC events. The only motion this module may ever
make is the opt-in marquee.

Titles stop at a configurable number of characters (default 50) with two overflow modes:
`truncate` (default) and [`marquee`](#the-window-title-marquee). The limit counts
characters, not pixels, so it is approximate in a proportional face.

#### Media in the status cluster

Now-playing is one glyph beside volume and battery, shown only while an MPRIS player
exists: a solid play glyph in `interaction.active` while playing, in `text.primary`
while paused. Title, artist and transport controls live in the quick-settings media
row. A click on the glyph opens quick settings; it is a readout, not a transport button.

#### Launcher (grid)

The touch layout, full screen and opaque. The search field is on top, then a vertically
scrolling grid of `button::app_tile` cells. Columns are the width divided by
`launcher_tile` plus `launcher_tile_gap`. Ranked rows use `list_row_touch`. A missing app
icon is `container::icon_placeholder` with `Icon::LayoutGrid`. Its glyph is
`text.primary`, and `interaction.on_selection` on a selected cell. A pressed cell takes the
selection fill, except where `selection` is the color of `text.primary` (Index): there an
unselected cell takes `fill.default`, so the glyph stays visible. It opens and dismisses on
`motion.popover`. The edge swipe that opens it is in [TOUCH.md](TOUCH.md).

### 8. Components

Every recipe is in roles. Where a helper exists, use it instead of restating the recipe.

#### Buttons

Height `hit_target_bar`, `radius.control`, padding `PADDINGS.pill_button`, `Body` type at
medium weight (`widget::pill_button`, `widget::icon_button`). In overlays a button is 46
to 48 tall; no token holds that height.

| Variant | Recipe | Helper |
|---|---|---|
| Primary, the live action | `active`, `on_active` | `button::active` |
| At rest | `control.rest`, `rest_text`, `rule.hairline` outline at `stroke.control_border` | `button::rest` |
| Either, chosen by a flag | The two above | `button::emphasis` |
| Muted | `fill.subtle`, `text.secondary` | `button::muted` |
| Label only | No fill at rest; `text.primary` | `button::bare` |
| Disabled | `text.disabled` on `fill.subtle`; label only has no fill | The helpers above, when there is no `on_press` |

For an accent-colored label, color the text with `interaction.accent_text`. For a button
inside a fading card, use `button::rest_faded` or `button::emphasis_faded`.

#### Bare-icon menu

The power menu and boot menu. Icons sit directly on the surface, with no fill in any
state. An icon is `text.tertiary` at rest and `interaction.accent_text` when hovered. A
menu draws its chosen entry the same way. The hovered icon's label appears below that
icon, in the same tint and in `Secondary` type. Every icon reserves a block of
`grid_tile_label` height for its label, so the height of the row never changes.

Each icon is `icon_bare` in a square target of `bare_icon_target` (84). Use
`widget::bare_icon_item`. The target has a fixed size. The label takes at most two
lines of about 11 narrow characters each, and what does not fit ends in `…`.
`libmidgard` does not do this yet for a very wide label, such as one in all capitals: it
can clip at the side instead. A menu whose names differ only at the end must show the
full name elsewhere.

Keyboard focus also shows the [ring](#focus), as on every control, at `radius.tile`.
Track focus yourself and pass it as the `focused` argument of `bare_icon_item`. The item
draws the ring itself, so do not wrap it in `widget::focus_frame`. When
`stroke.ring_offset` is above zero the ring is outside the target, and the item reserves
its space with or without focus. Otherwise the ring is inside the target. Focus does not
change the tint. Focus alone shows no label,
so a keyboard-driven menu also passes `hovered` for its chosen entry.

#### Toggle, checkbox and radio

Off is a control at rest. A toggle that is off has its track filled `control.rest` and its
knob in `control.rest_text`. A checkbox or radio that is off is filled `control.rest`,
inside a `control.border` ring `stroke.checkbox_border` wide. A theme may leave
`control.rest` transparent, and then the boundary shows with no fill. A toggle still
shows its knob.

On is filled `active`: a toggle shows its knob in `on_active`, a checkbox shows a tick in
`on_active`, and a selected radio shows a dot in `on_active`. A toggle's track is
`radius.control` and its knob `radius.knob`; a checkbox is `radius.checkbox`.
Helpers: `toggles::toggler`, `toggles::checkbox`, `radio::radio`.

A toggle's boundary is `control.border`, drawn `stroke.control_border` wide. Where a theme
sets that to 0, as Classic does, the track has no boundary.

A toggle track is 48 by 28 with a 22 knob: `sizes.toggle_height` and `sizes.toggle_knob`.
Give iced's toggler the height as its size, `.size(t.sizes.toggle_height)`;
`toggles::toggler` then draws the 22 knob. No size token exists for a checkbox or radio,
which is 20.

`libmidgard` cannot do two things with iced's toggler:

- The track is 56 wide, not 48: iced draws it twice as wide as it is tall.
- The knob takes `radius.control`, not `radius.knob`: `toggler::Style` has one
  `border_radius` for the track and the knob.

A slider handle is 16 across and takes `radius.knob`. A radius of 8 or more draws a
circle. A smaller one draws a handle that is as tall as a slider, or as wide as a
vertical slider. It is square at 16, iced's default for both. Helper: `slider::rest`.

#### Text fields

Height 38, `radius.control`. A form field is a control at rest: it is filled
`control.rest`, and its value is `control.rest_text`. A field on a scrim, such as the
password prompt, and the search field have a subtle fill (`fill.subtle`). The height of a
form field, a pick list included, is `sizes.field_height`; the search field uses `list_row`,
and the password field on the lock screen and greeter `field_lock`. `widget::text_field`
and `widget::pick_list` have the height already. iced's `text_input` has no height: give one
of your own vertical padding of half of `field_height` less the line height of its text. The
boundary of a form field or a prompt is `control.border`, drawn `stroke.control_border`
wide, so a theme with 0, as Classic, shows none at rest. The search field has no boundary.
Focus is the ring, and never a platform default ring. A form field is `widget::text_field`,
with the style `text_input::rest`; its text is `Body`. A field on a scrim is
`text_input::prompt`. `text_input::rejected` and `prompt_rejected` ring it in
`status.danger`. The search field is `widget::search_field`. The caret takes the text color.

A password is typed in `widget::password_field`, which shows each character as a dot and
lets no text be copied or cut. A form field for an address, a path, a hex value or a D-Bus
name is `widget::mono_field`: its text is `Code`. Both have the look and size of a form
field, and a disabled form (`widget::password_field_disabled`,
`widget::mono_field_disabled`).

The clear button of the search field is a bare `Icon::X` at the end, shown only while there
is text. It is a stop for the Tab key after the field, and its [ring](#focus) is inside the
field, outside or inside the button as the theme says. Where the ring is outside, the button
is smaller by the ring and its offset. After a press the focus goes to the field.

At the end of a [settings row](#settings-row), a form field has no width of its own: it
fills the width, so it gets half of the row, and all the fields of a page line up. This
covers a text field, a pick list and a field with a unit or step buttons. In the last one,
the unit and the buttons are inside that half: they keep their own width, the text field
takes the rest, and the parts are `gap_tight` apart. `widget::pick_list` fills the width.
A button gets its focus stop from `widget::focus_stop`, which keeps room round it for its
ring, and a pick list has one. A text field has no stop: `widget::text_field` keeps the same
room by itself, and `widget::stop_room` gives it to a field of your own.

A disabled form field is `widget::text_field_disabled`: `text.disabled` on `fill.subtle`. It
takes no pointer, key or focus.

#### Lists, menus and grids

A row is `radius.row`, transparent at rest, and `selection` with `on_selection` when
selected, including its metadata (`button::list_row`). In a pane of a
[split view](#split-view) without the keyboard focus it is softer. A grid tile is the same at
`radius.tile` (`button::selection_tile`). The keyboard cursor on a selected row or tile is a
[ring inside it](#focus) (`widget::row_cursor_ring`, `widget::tile_cursor_ring`). In a menu, hover previews the selection
(`button::menu_row`, `widget::menu_row`). Breadcrumbs are `widget::breadcrumb`; the scroll
bar of a trail that does not fit is `gap_tight` under it, never over the names. A list
with nothing to show uses `widget::empty_state` or `widget::empty_state_row`.

A file browser shows where it is with a path bar (`widget::path_bar`): breadcrumbs from
the root, or in their place a [text field](#text-fields) with the path, for typing one.
The bar is as high in both, so nothing moves, and the trail starts in line with the edge
of the field.

The names in the trail and in the places sidebar are drawn by the same rule as in a
[directory list or grid](#directory-list-and-grid): hidden direction characters show as
`�`. The text of the field is the app's own, and is drawn as it is.

#### Directory list and grid

The entries of a directory in a file browser, as a list (`widget::directory_list`) or as
tiles (`widget::directory_grid`). Both are built from the parts of
[lists and grids](#lists-menus-and-grids), and show the same `widget::Directory`.

| Part | Recipe |
|---|---|
| Row | A list row, `list_row` tall, with an `icon_row` icon and the name in `Body` type. Then the size and the date, in `Secondary` size and the mono family |
| Column heads | A `list_row` band over the rows, with buttons in `Label` type (`button::bare`). The one that sorts has an `ArrowDownAZ` icon, or `ArrowUpAZ` when the order is descending. The size and its head are at the right of their column, three times `pill_gap` before the date, so that the two do not read as one value |
| Tile | A grid tile, `grid_tile` wide and `grid_tile_label` taller than that, with `grid_tile_gap` between tiles and round them. An `icon_bare` icon over the name in `Secondary` type |
| Picture | The [thumbnail](#thumbnail) of the entry in place of its icon, if the app has one. In a tile it is `gap_tight` in from each side, so that the ring and the selection show round it |
| Link | A `Link` icon after the name, as large as its type |
| Nothing to show | `widget::empty_state`: "Loading…", "This folder is empty", "No items to show" when all are hidden, or the app's error |

The icon shows the kind of file by its shape, never by a color. Icons are `text.primary`,
and `on_selection` on a selected row or tile.

A name stays on one line and ends in `…` where it does not fit. No name changes the height
of a row or a tile, and no hidden character can turn the letters of a name round: a
character that sets the direction of text shows as `�`, as bytes that are not UTF-8 do.
Visible letters of a script from right to left still run that way, as they should. A control
character shows as a space.

Dates are in UTC unless the app writes them itself (`DirectoryView::dates`), such as in the
time zone of the user.

The grid has as many columns as the width holds, and the scrollbar is beside the entries.

The view is one stop for the Tab key. The [ring](#focus) is on the entry with the cursor,
as on any row or tile, and only while the view has the focus. While there is no cursor, as in
an empty folder, the ring is round the inside of the view.

Rows and tiles are for a pointer and the keyboard. `list_row` is under the
[touch minimum](#touch).

#### Tree rows

A tree row is a list row with an indent and a chevron (`widget::disclosure_row`). It
takes the list row's states, the selection and the cursor ring included. The app sets its
height: `list_row`, the `list_row` of a [zoom step](#zoom-steps), or `list_row_touch`.
The chevron stays `icon_row` and the indent `tree_indent` at every height.

From the left: the left padding of `PADDINGS.strip`, the
[indent](#5-layout-sizes), the chevron, `gap_tight`, then the content. Content that
starts with an icon, of any size, puts a child's chevron under the left edge of its
parent's icon. The name follows the icon at `pill_gap`, as in other rows.

The chevron points right on a folded row and down on an open one. A row with nothing
under it has no chevron and keeps its space. The chevron is `text.secondary`, and
`on_selection` on a selected row. In a pane of a [split view](#split-view) without the
keyboard focus, the chevron of a selected row is the undimmed `text.primary` instead.

Pressing the chevron folds or opens the row and does not select it. Its press area is the
full row height, from the left padding to the content: 30 wide, under the
[touch minimum](#touch). Under the pointer it takes a fill at `radius.control`: a square
`gap_tight` wider than the glyph on every side, clear of the ring and the row's corners. Only
in the lowest row, 30 high, does the ring inside a selected row cross it, by 1 px.
The fill is `fill.default` on hover and `fill.strong` when pressed. On a selected row it
is `on_selection` at 0.12 and 0.22, and in an unfocused pane `text.primary` at the same
two steps.

Depth shows by the indent only. The fill and the ring span the whole row. A name that
does not fit is clipped, and never widens the row. The indent stops growing where it
would squeeze the chevron: in a row 200 wide that is past depth 8. In a
[split view](#split-view), take the row from the pane's theme
(`PaneTheme::disclosure_row`).

#### Sidebar list

The list of pages at the side of a window (`widget::sidebar_list`). The sidebar is
`surface.sunken` at `radius.inset`, `window_sidebar` wide and as tall as the window's
content. An entry is a [list row](#lists-menus-and-grids), `list_row` tall, with an
`icon_row` icon if it has one. A title that does not fit ends in `…`.

The selected entry is the page that is open. The keyboard focus can be on another entry:
the arrow keys, Home and End move it, and Enter or Space opens the page. The list is one
stop for the Tab key.

The [ring](#focus) goes round the outside of the entry, in every theme. This is an
exception to the rule that a negative `stroke.ring_offset` draws the ring inside, as a
[focus stop](#focus) is. The maintainer approved it on 2026-12-26. In Classic, `focus` and
`selection` are the same color, so a ring inside the selected entry would not show. The
space between the ring and the entry's fill is `stroke.ring_offset`, or `stroke.ring` where
the offset is not above zero. That space and the ring's own are always reserved, and one
ring fits between two entries.

A long list scrolls, with the scrollbar beside the entries, and keeps the focused entry
in view.

The entries are for a pointer and the keyboard: `list_row` is under the
[touch minimum](#touch).

The places sidebar of a file browser (`widget::places_sidebar`) is this list: Home, the
user's directories and bookmarks, then the app's own rows, such as Trash. The selected
entry is where the user is.

#### Settings row

One setting on a page of settings: a label, an optional help line and one control
(`widget::settings_row`). The row has no fill and no state of its own. It is at least
`list_row_touch` tall, with the vertical padding of `PADDINGS.strip`.

| Part | Recipe |
|---|---|
| Label | `BodyStrong`, `text.primary` |
| Help line | `Secondary`, `text.secondary`, `gap_tight` under the label |
| Control | At the end of the row, `island_gap` from the text |
| Disabled | Label and help in `text.disabled`; the reason under them, `Secondary` in `text.secondary`; the control does not answer |

Always give the reason in words. Also give the control its own disabled look where it has
one. A slider, a pick list and a segmented control have none in `libmidgard` yet.

The text wraps and the row grows. A control that fills the width, such as a slider or a
text field, gets half of the row. Any other control keeps its width. Where that leaves
the text less than a third of the row, the control goes under the text.

Rows stack into a group: a section heading and an optional help text, `pill_gap`, then
the rows with a `rule.hairline` divider between them. `widget::settings_group` takes a
title. `widget::settings_group_with` takes a `SettingsGroup`, where the title and the help
are both optional.

| Part of a group | Recipe |
|---|---|
| Title | `widget::section_heading` without a number |
| Help text | `Secondary`, `text.secondary`, `gap_tight` under the title |

With no title, the help text is the first thing in the group. With neither, the group is
its rows alone, with no space above them. An empty string is the same as no text. The title
and the help wrap, also inside a long word, and the section mark stays with the first line
of the title.

The row is no stop for the Tab key; its control is. A text field takes the focus itself,
and the other controls take it from `widget::focus_stop`. Such a target is at least
`hit_target_bar` tall. A lower control, such as a toggle or a slider, sits in the middle
of its target with `gap_tight` at each end, and a press anywhere in the target counts.
The [ring](#focus) is outside the target in every theme, so it also shows on an active
button.

A page of settings scrolls inside `widget::keep_focus_in_view`, which brings the row of
the focused control into view. A message that appears under a control, such as a failed
save, is brought into view with `widget::show_in_view`.

#### Tab bar

A window's tab bar sits under its header. It is a row of tabs `gap_tight` apart, then a
new-tab button (`widget::tab_bar`; the styles are `tab::tab` and `tab::close`).

| Tab | Recipe |
|---|---|
| Rest | No fill, `text.secondary`; `fill.subtle` on hover, `fill.default` on press |
| Active | `fill.strong`, `text.primary`, the same on hover and press |
| Focused | The [ring](#focus), inside the tab in every theme |

The active tab never takes `selection`. The selected row in the content below it stays
the only strong color in the window. In a [split view](#split-view) that is the selected
row of the focused pane. The grid of an [embedded terminal](#embedded-terminal) is the
exception: it has colors of its own.

A tab is `radius.control` and as wide as its title needs, within the
[two widths](#5-layout-sizes). The title is in `BodyStrong`, on one line, and ends in `…`
when it does not fit. Tabs that do not fit the bar scroll sideways and never wrap. The
new-tab button follows the last tab and stays in view.

The close button shows on the active tab and on the tab under the pointer. Its space is
always reserved, so a title never moves. It is a bare element: `fill.subtle` on hover,
`fill.default` on press. A tap with a finger on a tab that is not active always selects
it, even when its close button shows. The close button takes no keyboard focus: a key
closes the focused tab.

The close button and the new-tab button are both 40 wide and `list_row` tall, like the
tabs, which is under `hit_target_bar`.

#### Split view

A split view shows two or more panes with a divider that the pointer can drag
(`widget::split_view`; the styles are in `style::pane_grid`).

| Divider | Recipe |
|---|---|
| Rest | A `rule.hairline` line, `stroke.hairline` wide, in the middle of the handle |
| Hovered | `fill.default` over the whole handle |
| Dragged | `fill.strong` over the whole handle |

The handle is a gap of `split_handle` between the panes, in every state, so nothing moves
on hover. Only the line is visible at rest. A strip this thin starts one fill step deeper
than a bare element does, because `fill.subtle` hardly shows on it. The handle is for a
pointer: it is under the [touch minimum](#touch).

The pane with the keyboard focus looks normal, and the others are dimmed: their
`text.primary` drops to `text.secondary`. There is no ring around a pane and no
`selection` on it.

For text, the rule is the role: everything that draws in `text.primary` dims, and no
other text changes.

- Dimmed: the names in rows and tiles that are not selected, body text and icons in
  `text.primary`, a label-only button, the label of a toggle, checkbox or radio, the
  typed text of the search field and the prompt, and the active tab's title.
- Not dimmed: a selected segment or breadcrumb, a control labelled in
  `control.rest_text` (a button at rest, a form field, a pick list), anything `active`,
  accent text, status and category colors, and text that is already `text.secondary` or
  lower.

There can be one selected row or tile in each pane:

| Selected row or tile | Recipe |
|---|---|
| In the focused pane | `selection` with `on_selection`, as in any list |
| In any other pane | `fill.strong` with the undimmed `text.primary`, icon and metadata included; `fill.subtle` on hover and `fill.default` on press lie over it |

So the selected row of the focused pane is the only strong color in the window, and it
shows which file the keyboard acts on. The grid of an
[embedded terminal](#embedded-terminal) is the exception: it has colors of its own. Style
the rows with the pane's own theme
(`PaneTheme::list_row`, `disclosure_row`, `selection_tile` and `selected_text`). The keyboard cursor, which
is the [ring](#focus) on one row, shows in the focused pane only. On a selected row or tile
it comes from `PaneTheme::row_cursor_ring` and `tile_cursor_ring`.

A window needs a minimum width that holds its panes and their dividers. iced does not
hold `pane_min_width` in a narrower one: the first pane shrinks, and the others keep
their width.

#### Status bar

The band at the bottom of a window (`widget::status_bar`): `ops_strip` tall with a
`rule.hairline` top edge, no fill and no shadow. Each of its two slots holds plain text or
an element (`widget::StatusSlot`). Plain text is in the `Meta` role in `text.tertiary`, on
one line, ending in `…` when it does not fit. A capacity meter in a slot is
[`meter_width`](#5-layout-sizes) wide.

The end slot keeps its width, and the start slot gets the rest less `pill_gap`, so the
start text gives way first. The end slot can take all of the band but that gap, and then
the start slot shows nothing. End text that needs more ends in `…` too; an end element
that needs more is clipped. The bar shortens plain text only, not text inside an element.

That holds for plain text and for an end element with a width of its own. An end element
that fills, such as a capacity meter with no container of `meter_width` round it, shares
the band with the start slot.

#### Docked panel

A docked panel sits at the start or the end of a window's content, or below it, and has a
header and an edge that resizes it (`widget::panel`).

| Part | Recipe |
|---|---|
| Panel | `surface.sunken` at `radius.inset` |
| Title | The section label: `Label` role in `text.tertiary`, on one line, ending in `…`; never serif |
| Close button | A bare `Icon::X` in `text.secondary`: `fill.subtle` on hover, `fill.default` on press, and the [ring](#focus) when focused |
| Resize edge | The divider of a [split view](#split-view), on the side that faces the content |

The header is `hit_target_bar` tall, plus the space of the focus ring where the ring sits
outside. The panel pads its header and content by `pill_gap`, so the content clears the
round corners, and clips the content there.

The resize handle is `split_handle` wide in every state, beside the panel and on top of
its [size](#5-layout-sizes), so nothing moves on hover. The pointer shows a resize cursor
on it. A panel never dims: it is not a pane of a split view. A hidden panel takes no
space, its handle included.

A drag keeps a panel between its [minimum](#5-layout-sizes) and what the room leaves after
the handle and the room to keep beside the panel. That is the panel's minimum again, unless
the app asks for more or for less (`keep_beside`). The room is what the row or column offers
the panel: all of it, less what was laid out before the panel.

A drag starts from the size on screen. If the room changes before the drag has changed the
size, the drag starts again from the size on screen then. A move along the edge changes
nothing.

In a window too small for the minimum, the handle and the room to keep, the panel stays at
its minimum and what is beside it gets less, down to nothing. In one too small even for the
minimum and the handle, the panel is drawn under its minimum. The app gives its window a
minimum size. A drag in a room that holds no size over the minimum changes nothing.

A start panel does not see an end panel. With a panel at each side, the app has the start
panel keep the end panel, its handle and the content's own minimum, and the end panel keep
the content's minimum. A narrowing window then takes room from the content down to its
minimum, then from the start panel down to its minimum, then from the end panel down to its
minimum, then from the content again, and then draws the end panel and at last the start
panel under their minimums. Without this, a wide start panel leaves the content nothing and
draws the end panel under its minimum. The app sets a window minimum that holds both panel
minimums, both handles and the content's minimum. That does not stop the panels from
shrinking to their minimums: it keeps the content at its minimum or more, and the panels
from being drawn under theirs.

#### Embedded terminal

A Midgard window may hold an embedded terminal, such as a terminal panel in a file manager.
The character grid of that terminal draws the terminal palette of the theme,
`theme.terminal`, and not color roles. The maintainer approved this exception on
2026-12-22.

| Field of `theme.terminal` | Draws, inside the grid |
|---|---|
| `foreground`, `background` | Text with no ANSI color, and the cells behind it |
| `normal`, `bright` | The sixteen ANSI colors, `black` to `white` in each |
| `cursor`, `cursor_text` | The cursor and the character under it |
| `selection` | The wash behind selected text |

**The terminal follows the mode.** A theme file names one palette for each mode
([appendix A](#a-terminal-palettes)), and `theme.terminal` is the one for the mode in
force. So a light window shows the light palette and a dark window the dark one. The
terminal is not always dark.

**A program may ask for more colors.** The grid also draws the 256-color and 24-bit colors
that a program in the terminal asks for. They are the program's output, not the theme's.
The maintainer approved this on 2026-12-22.

**These colors stay in the grid.** Neither the palette nor a color that a program asks for
ever colors a control, a fill, a border or text outside the grid. What surrounds the grid
takes the normal roles: the panel, its header, the scrollbar, the padding and the focus
ring. In a [docked panel](#docked-panel) the padding around the grid is therefore the
panel's own `surface.sunken`.

`midgard::terminal_palette` returns the palette as iced colors, with the sixteen ANSI
colors in one array: `normal` at 0 to 7 and `bright` at 8 to 15.

#### Color picker

A swatch button that opens a picker for a color (`widget::color_picker`). The button is a
[button at rest](#buttons) with a square swatch, `pill_gap` from its top and bottom, and
the color as text in `Code` type. The text always has the alpha, `#RRGGBBAA`. A theme
editor stays usable by that text when the colors on screen have poor contrast.

A translucent color lies over a checker of `surface.raised` and `rule.strong`. The colors
in the swatch and in the picker are content, so they are not roles. All the rest is.

The picker is a [popover](#popovers-1), `menu_width` wide with `popover_padding`,
`gap_tight` from the button, and at least `island_gap` from the edges of the window,
except beside a button that is partly out of it. It
follows the [popover rules](#popovers): it opens downward, or upward where it only fits
there, never covers its button, and scrolls where the window is too low. From the top it
holds:

| Part | Recipe |
|---|---|
| Area | Saturation across, value up. A square as wide as the popover's content, at `radius.tile` |
| Hue and alpha strips | As high as a [slider handle](#toggle-checkbox-and-radio), in a target of `hit_target_bar` |
| Hex field | A [form field](#text-fields) in `Code` type, `list_row` tall |

The area and the strips have a `control.border` outline, at least a hairline. The mark at
the chosen place has the size and shape of a slider handle. It is filled with the color and
has a ring in `surface.raised` inside a line in `text.primary`, so that one of them shows
on any color.

A hex text that does not parse changes nothing. The field is rejected, and an `Info` icon
in `status.danger` stands at its end, because a theme can have one color for the focus and
for danger. While such a field has the focus, the [ring](#focus) goes round its danger ring.

The button and each part are stops for the Tab key. Every part has clear space between
its picture and its ring. The arrow keys move by 1 %, Page Up and Page Down by 10 %, and
Home and End go to the ends. Enter accepts. Escape closes and goes back to the color from
before. Both return the focus to the button. A press outside and the Tab key past either
end close the picker and keep the color.

The popover moves with its button when the page scrolls. When no part of the button is in
view any more, because the page scrolled or the window became smaller, the picker closes
and keeps the last color. The focus is then nowhere, as after a press outside.

#### Font picker

A button that shows a font family and opens a list of the installed ones
(`widget::font_picker`). The button is a [button at rest](#buttons) with the family's name
and a `ChevronDown`, `pill_gap` apart. The name is at most `pill_max_width` wide and ends in
`…` where it does not fit. A family that is not installed is still shown, after an `Info`
icon and the words "Not installed:" in `Secondary` type. All of it is in
`control.rest_text`, because a button takes no status color. While the app has no list yet,
nothing is called missing.

The list is a [popover](#popovers-1), `popover_width` wide with `popover_padding`. It has
the same place, distances and ways to close as the [color picker](#color-picker). From the
top it holds:

| Part | Recipe |
|---|---|
| Search | The [search field](#text-fields) |
| Rows | [List rows](#lists-menus-and-grids), `list_row_touch` tall, `gap_tight` under the field, each a name in `Body` type |
| Current family | A `Check` icon at the end of its row, `icon_row` in the color of the row's text |
| No rows | One line that says why, as in an empty list |

The popover is as tall as the matches, or one row for the line that says why there are
none, up to the space available. Then the rows scroll and the search field stays. The side
of the button is chosen for the height of all the families, so a search never moves the
popover to the other side. Over the button, its lower edge stays at the button. A new
window size, or a page that scrolls, can change the side. Where there is no room for the
search field and one row, the popover scrolls as a whole: to the field when the user types,
and to the row when the highlight moves. With the button in the middle of a window under
about 240 high there is not even room for all of the field: its ring is cut, and after the
highlight has moved the field is out of view until the user types.

The keyboard focus stays in the search field, with its [ring](#focus). The highlighted row
is `selection`, as in a menu. It is the current family when the list opens, and the first
match after typing. Up, Down, Page Up, Page Down and the pointer move it. Enter chooses it,
or first brings it back when the wheel or a low window has put it partly or wholly out of
view. Escape closes the list and changes nothing. Both return the focus to the button.

Names are in the type of the theme, not each in its own font: a font of symbols would not
be readable, and each preview would have to load a font.

#### Thumbnail

An image in a box of a given size (`widget::thumbnail`), such as a file's preview or the
chosen wallpaper. The app decodes the image, off the thread that draws, for the box and the
scale factor of the window.

| Part | Recipe |
|---|---|
| Box | `surface.sunken` at `radius.tile`. The same size in every state |
| Image | All of it, in its own proportions, in the middle. A larger one is made smaller; a smaller one is not enlarged |
| See-through image | Over a checker of `fill.strong` on the box, in squares of `pill_gap` or larger, with none in the corners of the box |
| Loading | An `Image` icon over the words "Loading…" |
| Cannot be read | An `ImageOff` icon over the words "Can't read image" |

The icons are `icon_menu` and the words `Secondary` type, both in `text.secondary` and
`gap_tight` apart. The words wrap. A box with a side shorter than the smallest `grid_tile`
of the [zoom steps](#zoom-steps) has the icon only; the two differ in shape. Nothing moves
while the image loads.

A tile in a file grid takes the `grid_tile` of its zoom step. In a
[directory grid](#directory-list-and-grid) the box is inset from that.

A large preview is an image that is the main thing on a page, such as the chosen wallpaper on
a settings page. It has no size token of its own. It is as wide as the narrowest pane,
`pane_min_width`, less the space around a control, so that it fits, and its shape is 16:9.
The space around a control is, on each side:

- the frame of a thumbnail that can be pressed, `gap_tight`;
- the space between a control and its [focus ring](#focus): `stroke.ring_offset`, or
  `stroke.ring` where the offset is not above zero;
- the ring itself, `stroke.ring`.

The width is `pane_min_width` less twice the sum of the three, and the height is the width
times 9 / 16. In both built-in themes that is 224 by 126. A preview that cannot be pressed
has the same size. The strokes come from `theme.geometry`, so a theme with a wider ring has
a smaller preview: compute the size from the tokens, and do not copy the numbers into an app.

A thumbnail that can be pressed is a stop for the Tab key in every state, and Enter or Space
presses it. It has a frame of `gap_tight` round the box: `fill.subtle` on hover and
`fill.default` on press, because the image covers the box. The [ring](#focus) is outside the
frame in every theme, and never touches the image. A thumbnail that cannot be pressed
takes no focus. There is no selected look.

#### Banner

A message inside a page, such as a save that failed (`widget::banner`). It has a status
(information, success, warning or danger), a short text, and optionally one action button
and a dismiss button. The app writes all the words.

| Part | Recipe |
|---|---|
| Ground | `surface.raised`, `radius.inset`, `pill_gap` padding, no shadow |
| Edge | The status color, `stroke.hairline` |
| Mark | A Lucide icon in the status color, `icon_row`, `pill_gap` before the text |
| Text | `Body`, `text.primary`; it wraps, a long word too |
| Action | A button at rest (`button::rest`), at least `hit_target_touch` tall |
| Dismiss | An X in `text.secondary` on a `button::bare`, `hit_target_touch` square |

The status never shows by color alone: each has a shape of its own, information `info`,
success `check`, warning `triangle-alert` and danger `octagon-alert`. The buttons take no
status color.

The action stands before the dismiss button. Where that leaves the text less than a third
of the banner, the action goes under the text.

Each button is a stop for the Tab key (`widget::focus_stop`); the banner itself is none.
A banner does not move when it appears or leaves. After a dismiss nothing has the focus:
the app gives it to the field that the message was about, if there is one. The app also
keeps the banner's place in the view.

In the built-in themes the text on the ground is from 15.6:1 to 21:1, and each status
color on it is at least 4.7:1, in both modes and contexts.

#### Segmented controls, sliders and progress

A segmented control is a `fill.track` track; the chosen segment is `selection` and the
rest are controls at rest (`widget::segmented_row`). A slider's filled part is `active`
over `fill.track` (`slider::rest`). A progress bar is `active` over `fill.track`
(`widget::progress_rule`). A capacity reading, such as disk space, is neutral,
`fill.strong` over `fill.subtle`, because "how full" is not a live state
(`widget::capacity_meter`). Beside its reading it is `meter_width` wide.

#### Pick lists

`widget::pick_list` shows one of a few choices and opens a menu of them. Use it, not
iced's `pick_list`, which answers no key and cuts a long label without a sign.

| Part | Recipe |
|---|---|
| Field | `pick_list::field`, `field_height` tall, with a chevron at the end |
| Menu | `pick_list::menu`, as wide as the field, `gap_tight` under it, or over it where there is more room |
| Row | `list_row` tall, `radius.popover`; the highlighted one is `selection` with `on_selection` |
| Focus | The [ring](#focus) round the field when closed and round the menu when open |

A label that does not fit ends in "…", in the field and in the menu. The menu is as tall as
its choices, up to the room in the window, and then it scrolls. Above and below the rows is
half of `radius.popover`, or the room of a ring where that is more.

Enter or Space opens the menu at the current choice. Up and Down, Page Up and Page Down,
Home and End move the highlight, and nothing is saved until Enter or Space chooses it.
Escape, a press outside and the Tab key close the menu without a change. While the menu is
closed, the arrow keys do nothing to the value.

#### Combo boxes, scrollbars, editors and tables

`combo_box::field` with `combo_box::menu`, `scrollable::rest`, `text_editor::rest`,
`table::rest`. A dropdown is `surface.raised` at `radius.popover`.

#### Popovers

`container::popover`: opaque `surface.raised`, `radius.popover`, the `popover`
elevation, `popover_padding`. It sits `popover_top` from the screen top and
`shell_edge_gap` from the near side. The [popover rules](#popovers) apply. It is also the
surface of a context menu, `menu_width` wide.

On a dark ground it has an [edge](#edge-on-a-dark-ground).

#### Dialogs

A `Modal` scrim, then `dialog::surface` at `dialog_width` in the centre: `surface.raised`,
`radius.card`, the `overlay` elevation. The title uses `TypeRole::DialogTitle`. Actions
sit in a footer: `button::rest` to dismiss, `button::active` to confirm. On a dark ground
it has an [edge](#edge-on-a-dark-ground).

#### Edge on a dark ground

A ground is dark when its `text.primary` is lighter than its `surface.base`. It is the
ground that counts, not the mode: the Classic shell is a dark ground in both modes, and
the Classic window is one in dark mode only.

On a dark ground a menu, a popover and a dialog have an edge. Where the theme's elevation
level has an outline, as in Index, that outline is the edge. Where it has none, as in
Classic, the edge is `rule.hairline` laid over `surface.raised`, `stroke.hairline` wide. On
a light ground the theme's outline and shadow stand as they are. Tooltips and
notification cards get no added edge. The menu of a [pick list](#pick-lists) and of a
combo box has a `rule.hairline` outline on every ground. An app sets nothing.

#### Notification card

`container::notification_card`: `notification_card_width`, `surface.raised`,
`radius.card`, the `overlay` elevation. It holds an `icon_tile` square
(`notification::icon_tile`: `fill.subtle`, `radius.tile`), a title in `BodyStrong` with
the app name right-aligned in `text.tertiary`, body text, optional buttons at rest, and
a life rule along the bottom (`widget::life_rule`, in `active` on a `fill.subtle`
track). The rule and its track are inset from each side by `radius.card`, so they stay on
the straight part of the edge and never show outside a rounded corner; on a square card
they run from edge to edge. An urgent card
is `notification_card_urgent`: a ring in `interaction.active` at `stroke.ring` and no
life rule. The ring says "live"; the wording says how serious it is.

#### Notification centre

`notification_centre_width` wide, at `popover_top` and `shell_edge_gap`. It is as tall as
its content, up to the screen height less those two, and then the list scrolls. Entries
are grouped by app; each group folds and has a count chip (`widget::group_header`).
Spacing uses the four `notification_centre_*` sizes. A second consumer of this shape,
such as an indicator popover or a settings preview, uses the same four. The header row
holds the title and the do-not-disturb toggle in a `widget::bar_row_container`.

#### Small parts

| Part | Recipe | Helper |
|---|---|---|
| Badge | `active`, `on_active` | `container::badge` |
| Chip, static readout | `fill.default` over the ground | `container::chip` |
| Keycap | `fill.subtle` with a `fill.default` outline, `radius.tile` | `container::keycap` |
| Tooltip | `surface.raised`, `radius.tile`, `popover` elevation | `container::tooltip` |
| Card | `surface.raised`, `radius.card`, `rule.hairline` outline | `container::card`, `card_urgent` |
| Recess | `surface.sunken` | `container::inset`, `tile`, `disc` |
| Divider | `rule.hairline` | `widget::hairline`, `widget::separator` |
| Section label | `Label` role in `text.tertiary` | `widget::section_label` |
| Window section heading | `Section` role, with the theme's section mark | `widget::section_heading` |
| Status band, footer strip | `ops_strip` tall; a footer strip grows with taller content | `widget::status_bar`, `widget::footer_strip` |

#### Icons

Icons are [Lucide](https://lucide.dev), from `midgard::icon`. No filled icons except
play, next, record and stop. Tint a glyph with a role. The glyph is drawn at the role's
alpha, so a see-through role such as Classic's `text.disabled` gives a weaker glyph, as
it does weaker text. A file type changes the glyph's shape, never its color.

Icons are drawn at the theme's `stroke.icon`. The width is in the units of the icon's 24
by 24 view box, so it scales with the icon: 1.5 is 1.5 px in a 24 px icon and 1 px in a
16 px one. Solid icons and the solid parts of an icon look the same in every theme.

[The mark](#the-mark) in the bar is the one exception. It is `icon_bar_mark` (24) with a
heavy line of `mark_stroke` (3.5) in every theme. The other bar icons do not change: they
are `icon_bar`, at the theme's `stroke.icon`.

### 9. niri and the mark

#### niri

- niri is a **scrollable strip**, not a grid. The panel's centre module is a live view of
  the strip, drawn as [a braid](#the-braid).
- niri decorates a window with a border of `stroke.window_border`, the theme's window
  corners and, where `elevation.window` has one, its shadow. There is no focus ring: the
  border shows focus, in `interaction.focus`. Ordinary apps get no title bar. Midgard's own
  windows draw a `window_header` (`chrome::window_header`, `chrome::window_frame`).
- `midgard-theme export niri` writes this look as a file that the user includes from their
  niri config, from the shell ground:

  | niri | From |
  |---|---|
  | `layout.border`: width and active color | `stroke.window_border`, `interaction.focus` |
  | border inactive and urgent colors | `rule.hairline`, `status.danger` |
  | `layout.focus-ring` | off |
  | `layout.shadow` | `elevation.window`, unfocused windows at three quarters of its alpha; off when the theme has none |
  | `layout.tab-indicator` colors | as the border |
  | `layout.insert-hint` color | `interaction.focus` at half its alpha |
  | `overview` backdrop | `surface.base` |
  | `overview` workspace shadow | `elevation.window`; off when the theme has none |
  | a `window-rule` for all windows | `radius.window`, with clipping to the window |

  Gaps, struts, keys, outputs, the title bar preference and the wallpaper stay the user's.
- **There is no minimise and no taskbar.** Do not add a minimise button. The closest
  thing is "Send to workspace", which belongs in the window menu. A Midgard header has a
  close button only; a double click maximises.

##### Window header

The close button is a bare `Icon::X` pill, 18 from the window's end. It is a stop for the
Tab key, with the [ring](#focus) round its target, inside the header. The target is
`hit_target_bar` tall, with the ring's space in it.

#### The braid

The column strip is a braid. It has one part for each niri column and grows with the
number of columns. The maintainer approved the design on 2026-12-25. There are three
shapes. The shape is the panel's setting, not part of a theme:

| Shape | Strands | Form |
|---|---|---|
| `knotwork` (default) | Two | Straight edges: each column is one loop |
| `twist` | Two | The same, rounded |
| `beard` | Three | A plait |

| Part | Color | Form |
|---|---|---|
| Focused column | `text.primary` | Longer. In `knotwork` and `twist` its loop is filled; in `beard` its strands are thicker |
| Other columns | `text.placeholder` | Open loops |
| Columns past the limit, up to two at each end | `text.disabled` | As the others |

- The focused column is solid `text.primary`, the one "on" mark that does not use
  `active`.
- Where one strand passes under another, it stops short of it and leaves
  `braid_crossing_gap` of clear ground on each side.
- The panel draws the braid. The library gives the colors (`style::braid::strand`) and
  the sizes (`theme.sizes.braid_*`, in [section 5](#5-layout-sizes)). The sizes are the
  starting values drawn in the mockup.
- A strand color is opaque: the text tier laid over `surface.base`, which is the ground
  the braid is drawn on. Classic's `text.placeholder` and `text.disabled` are see-through,
  and overlapping strands would otherwise show brighter joins.

#### The mark

Midgard ships six marks and can read an SVG from disk.

- **Woven Mannaz** (default, `Icon::MarkMannaz`, `builtin:mannaz`): the M rune, whose name
  means "human", with one diagonal passing under the other.
- **Plain Mannaz** (`Icon::MarkMannazPlain`, `builtin:mannaz-plain`): the same rune without
  the gap. It suits small sizes where the gap would close up.
- **Loops** (`Icon::MarkLoops`, `builtin:loops`): two linked loops, one upright and one
  flat. It suits a mark that should not read as a letter.
- **Triquetra** (`Icon::MarkTriquetra`, `builtin:triquetra`): a three-cornered knot. It is
  better at larger sizes.
- **Horns** (`Icon::MarkHorns`, `builtin:horns`): two strokes rising and splaying. It reads
  as an antelope at large sizes and as a scroll cue at small ones.
- **Notch** (`Icon::MarkNotch`, `builtin:notch`): a ring broken by the focused column, with
  a dot at the break.
- **Custom**: any single-path SVG on a 24 by 24 view box. It takes the color and stroke
  weight of the surface.

In the bar the mark is `icon_bar_mark` (24 px) with a heavy line of `mark_stroke` (3.5
units of the view box), in every theme. `icon::heavy_mark` draws every built-in mark this
way. Outside the bar the mark is drawn at the theme's `stroke.icon`: 46 px on boot, 76 px
on the splash and 112 px on the lock screen. No size token exists for these three.

Each built-in drawing is a `mark-*.svg` file, named after its setting, in
`crates/libmidgard/assets/icons/`. Three marks have a second drawing for the heavy line,
`mark-*-heavy.svg`, so that their gaps do not close up: the woven Mannaz and the triquetra
are cut wider, and the notch has a larger dot and a wider break.

### 10. Configuration

Midgard reads TOML. The config directory is `$MIDGARD_CONFIG_DIR`, then
`$XDG_CONFIG_HOME/midgard`, then `~/.config/midgard`.

#### `theme.toml`: which theme

```toml
# ~/.config/midgard/theme.toml
schema = 2
theme = "index"          # a theme id
mode = "auto"            # "auto" | "light" | "dark"
reduce_motion = "auto"   # "auto" | "on" | "off"
```

Missing keys take the values above. Without this file, each `$XDG_CONFIG_DIRS` entry
(default `/etc/xdg`) is tried for `midgard/theme.toml`. `auto` follows the settings portal.
With no system preference, the mode is the theme's `default_mode` and motion is on.

#### Theme files

A theme's id is its file name without `.toml`. The first match wins:

1. `<config>/themes/<id>.toml`
2. `$XDG_DATA_HOME/midgard/themes/<id>.toml` (default `~/.local/share/midgard/themes`)
3. `midgard/themes/<id>.toml` under each `$XDG_DATA_DIRS` entry
4. the built-ins, `index` and `classic`

The built-in ids are reserved: a file with one of them is ignored with a warning. To
adjust a theme, give your file a new id and `extends` the theme:

```toml
schema = 2
id = "index-grey"
name = "Index, grey ground"
extends = "index"
default_mode = "light"

[grounds.light.surface]
base = "@panel"             # a name from the parent's palette
raised = "@panel"
```

A theme that does not load leaves the app on the theme it already has, or on Index at
start-up, and the error is reported. A v1 theme file does not load.

#### Live switching

A change to `theme.toml`, to the active theme file, to a theme that it names in
`extends` or to the system color scheme restyles running apps without a restart. Apps do
not watch these themselves. With the `live` feature of `libmidgard`, take the first theme
from `live::initial()` and follow `live::subscription()`. An app with no session bus, such
as the greeter, sets `portal: false` in `WatchOptions` and passes it to
`live::initial_with` and `live::subscription_with`.

#### The system color scheme

A Midgard switch to light or dark also sets the system `color-scheme`, so GTK and Qt apps
follow. The code that changes `mode` saves `theme.toml` and then calls
`midgard::live::system::sync_color_scheme_change`. A switch to `auto` clears the setting:
the theme's `default_mode` applies until another program sets a preference. A save that
keeps the mode writes nothing, and a running app never writes. GTK 4 and Qt 6.5 or later
follow only with the GTK or GNOME portal backend (`xdg-desktop-portal-gtk` or
`xdg-desktop-portal-gnome`). GTK 3 apps do not follow.

`midgard-theme export alacritty` and `midgard-theme export ghostty` take `--theme` and
`--mode` and print the terminal colors. `midgard-theme export niri` takes the same flags
and prints the [niri look](#niri).
`midgard-theme export oh-my-posh` takes `--theme` and `--layout` and prints a shell prompt
or a Claude Code status line. Both name the terminal's colors, so they have no `--mode`.
The theme gives only the shape of the prompt's blocks: rounded where `radius.control` makes
a control a pill, square otherwise.

#### `config.toml`: app settings

The settings of all Midgard apps are in one file, `config.toml`, in the config directory.
It is a separate file from `theme.toml`. Each app owns one table in it, named by what the
app does: the panel's table is `[panel]`. If the user has no `config.toml`, each
`$XDG_CONFIG_DIRS` entry is tried for `midgard/config.toml`; the first file that exists is
read, and files are not merged.

An app reads its table with `Config::load` from `midgard-config`, and follows changes with
`Config::watch` (feature `watch`). No file, or no table in it, gives the app's defaults.

The panel's nested tables are named under `[panel]`, such as `[panel.window-title]`. Both
panel styles are one renderer with two layouts and one module list.

```toml
# ~/.config/midgard/config.toml
[panel]
style  = "islands"          # or "ledger"
edge   = "top"
margin = 20                 # side margin; the default already is 20
height = 40

left   = ["mark", "window-title"]
center = ["clock", "niri-columns"]
right  = ["mpris", "volume", "network", "battery", "tray", "notifications"]

mark = "builtin:mannaz"     # or another built-in mark, "file:~/.icons/arch.svg", "none"

[panel.window-title]
max-chars = 50              # cap before the overflow mode applies
overflow  = "truncate"      # or "marquee", the opt-in loop
```

A panel built on v2 has no `[colors]` table: colors come from the theme.

### 11. Checklist for a new surface

1. Is it shell or window? Does every helper get the matching `Chrome`?
2. Does every color come from a role, with no color value in the app? The grid of an
   [embedded terminal](#embedded-terminal) is the exception: it draws the terminal palette
   and the colors that a program in it asks for.
3. Is there exactly one live element, and is it the only one in `active`?
4. Is every control at rest `control.rest` with `control.rest_text`?
5. Do hover and press use the fill steps or the derived roles?
6. Are status roles on marks and status text only, and category slots on marks only?
   The one exception is the panel's [agent icons](#agent-icons).
7. Does keyboard focus show a ring on every control?
8. Is bar text at least 13 px, with tabular numerals on anything that counts?
9. Do radii and strokes come from `theme.geometry` and sizes from `theme.sizes`?
10. Are touch targets large enough, if a finger can reach it?
11. Does anything animate that is not in [section 6](#6-behaviour-and-motion)?
12. Does every popover close its siblings, grow away from its trigger and hug its content?
13. Have you checked Index and Classic in both light and dark?

---

## Part II: The themes

"Derived" in a table means the file leaves the role out and the
[derivation rule](#derived-roles) fills it. Alphas are written as "at 0.72".

### 12. Index

The default theme: monochrome, square, hairlines, IBM Plex Sans and Mono. It has no
serif: the `display` family is the sans. Its shell and windows share one ground per mode.

| Role | Light | Dark |
|---|---|---|
| `surface.base` | `#FFFFFF` | `#111111` |
| `surface.raised` | `#FFFFFF` | `#111111` |
| `surface.sunken` | `#F7F7F6` | `#151514` |
| `text.primary` | `#000000` | `#ECE9E3` |
| `text.secondary` | `#4D4D4D` | `#B3AFA8` |
| `text.tertiary` | `#707070` | `#8F8B85` |
| `text.placeholder` | `#707070` | `#8F8B85` |
| `text.disabled` | `#A8A8A8` | `#5C5955` |
| `rule.hairline` | `#DEDEDE` | `#2A2A28` |
| `rule.strong` | `#000000` | `#ECE9E3` |
| `fill.subtle` | `#000000` at 0.04 | `#ECE9E3` at 0.06 |
| `fill.default` | `#000000` at 0.08 | `#ECE9E3` at 0.10 |
| `fill.strong` | `#000000` at 0.14 | `#ECE9E3` at 0.16 |
| `fill.track` | `#DEDEDE` | `#2A2A28` |
| `control.rest` | none | none |
| `control.rest_text` | `#000000` | `#ECE9E3` |
| `control.border` | `#8A8A8A` | `#6E6A64` |
| `interaction.focus` | `#000000` | `#ECE9E3` |
| `interaction.active` | `#000000` | `#ECE9E3` |
| `interaction.on_active` | `#FFFFFF` | `#111111` |
| `interaction.selection` | `#000000` | `#ECE9E3` |
| `interaction.on_selection` | `#FFFFFF` | `#111111` |
| `interaction.text_highlight` | `#000000` | `#ECE9E3` |
| `interaction.on_text_highlight` | `#FFFFFF` | `#111111` |
| `interaction.accent_text` | `#000000` | `#ECE9E3` |
| `status.info` | `#3D6A8F` | `#7FA6C6` |
| `status.success` | `#56745A` | `#9CB89E` |
| `status.warning` | `#8A6100` | `#D9B25F` |
| `status.danger` | `#B0173F` | `#EE6F85` |
| `category.c1` | `#AD5438` | `#D98A6C` |
| `category.c2` | `#56745A` | `#9CB89E` |
| `category.c3` | `#3D6A8F` | `#7FA6C6` |
| `scrim.tint` | `#FFFFFF` | `#111111` |
| `scrim.lock_rest` | `[0.40, 0.40, 0.40]` | `[0.55, 0.55, 0.55]` |
| `scrim.lock_awake` | derived | 0.64 |
| `elevation.popover` | no shadow; outline `#DEDEDE` | no shadow; outline `#2A2A28` |
| `elevation.overlay` | shadow `#000000` at 0.16, y 12, blur 32; outline `#DEDEDE` | shadow `#000000` at 0.55, y 12, blur 32; outline `#2A2A28` |
| `elevation.window` | no shadow; no outline | no shadow; no outline |

The other scrim alphas are the [defaults](#scrims-over-the-wallpaper). The lock-rest
alphas are raised enough for the clock to clear 3:1 on any wallpaper.

**Interaction is monochrome.** Focus, active and selection are the foreground color with
inverted text. In Index, color only ever means a status or a category, except in the
grid of an [embedded terminal](#embedded-terminal). So terracotta
(`category.c1`) never reads as "live". `success` and `c2` share a hue, as do `info` and
`c3`. Danger is crimson, held apart from terracotta.

**Flat elevation.** Popovers are the base color with a hairline outline and no shadow.
Only the `overlay` level (dialogs, launcher, notification cards) adds a small shadow.
Midgard windows have neither.

**Icons** are thin, at `stroke.icon` 1.5. [The mark](#the-mark) in the bar is heavier.

**Motifs.** `section_mark = "§"`, so a numbered section heading reads "§2 Display", with
the mark in `text.tertiary`. Section labels are Plex Mono, as written (`label_case =
"none"`). These are the only Index motifs on the desktop. The 12-column grid rules, the
blinking typed cursor and the worn print texture belong to nodetwo.io only and never
appear in a Midgard app.

**nodetwo.io.** The site is not configured from Midgard's files. It keeps its own Index
tokens in `nodetwo_io/src/styles/site.css` (`:root` for light, `.dark` for dark), kept in
step by hand with this repository's `themes/index.toml`. When you change a shared color
or family in one, change the other in the same week, with a commit on each side that
names the other.

### 13. Classic

Classic is Saola v1: the shell is near-black ink, windows are ivory, and there is one
terracotta accent.

#### The one rule

Three identity colors carry the look: **ink** `#0C0A00`, **ivory** `#FFFFF0` and
**terracotta** `#A85A28`. An ivory fill is a control at rest and takes ink text. A
terracotta fill is on, selected or live and takes ivory text.

- Interaction, rest controls, text, fills and rules use these three colors, their alpha
  steps and the two accent-text shades below. Never introduce a grey.
- The status and category roles are the only other hues, and they are marks. Do not add
  a fourth color to controls. The one place a status role tints an icon or fills a tile as
  a session's mark is the panel's [AI island](#agent-icons).
- One element per surface is terracotta, with the list-selection exception of
  [section 2](#2-state-rules).
- None of these three rules applies inside the grid of an
  [embedded terminal](#embedded-terminal). The grid draws the terminal palette and the
  colors that a program in it asks for.

#### Grounds and modes

| Mode | Shell | Window | Terminal |
|---|---|---|---|
| Light (default) | `ink-shell` | `paper` | `light` |
| Dark | `ink-shell` | `ink-window` | `dark` |

The shell is ink in both modes. Light mode is v1's default, with ivory windows. Dark mode
is v1's ink window.

`ink-window` differs from `ink-shell` in one thing. In the shell, a control at rest is a
full ivory pill: it is the whole object, with nothing beside it to compete with. In an
ink window that pill would read louder than the one terracotta control beside it, so a
control at rest steps back into the ivory fills, with an ivory label. In `paper`, a control
at rest is a light ink fill with an ink label.

#### Values

| Role | `ink-shell` | `ink-window` | `paper` |
|---|---|---|---|
| `surface.base` | `#0C0A00` | `#0C0A00` | `#FFFFF0` |
| `surface.raised` | `#0C0A00` | `#0C0A00` | `#FFFFF0` |
| `surface.sunken` | `#FFFFF0` at 0.07 | `#FFFFF0` at 0.07 | `#0C0A00` at 0.04 |
| `text.primary` | `#FFFFF0` | `#FFFFF0` | `#0C0A00` |
| `text.secondary` | `#FFFFF0` at 0.72 | `#FFFFF0` at 0.72 | `#0C0A00` at 0.70 |
| `text.tertiary` | `#FFFFF0` at 0.55 | `#FFFFF0` at 0.55 | `#0C0A00` at 0.57 |
| `text.placeholder` | `#FFFFF0` at 0.46 | `#FFFFF0` at 0.46 | `#0C0A00` at 0.57 |
| `text.disabled` | `#FFFFF0` at 0.35 | `#FFFFF0` at 0.35 | `#0C0A00` at 0.35 |
| `rule.hairline` | `#FFFFF0` at 0.12 | `#FFFFF0` at 0.12 | `#0C0A00` at 0.10 |
| `rule.strong` | `#FFFFF0` at 0.55 | `#FFFFF0` at 0.55 | `#0C0A00` at 0.56 |
| `fill.subtle` | `#FFFFF0` at 0.07 | `#FFFFF0` at 0.07 | `#0C0A00` at 0.04 |
| `fill.default` | `#FFFFF0` at 0.12 | `#FFFFF0` at 0.12 | `#0C0A00` at 0.08 |
| `fill.strong` | `#FFFFF0` at 0.16 | `#FFFFF0` at 0.16 | `#0C0A00` at 0.14 |
| `fill.track` | `#FFFFF0` at 0.16 | `#FFFFF0` at 0.16 | `#0C0A00` at 0.14 |
| `control.rest` | `#FFFFF0` | `#FFFFF0` at 0.12 | `#0C0A00` at 0.08 |
| `control.rest_text` | `#0C0A00` | `#FFFFF0` | `#0C0A00` |
| `control.border` | `#FFFFF0` at 0.40 | `#FFFFF0` at 0.40 | `#0C0A00` at 0.45 |
| `control.rest_hover` | `#F5F5E7` | `#FFFFF0` at 0.16 | `#0C0A00` at 0.14 |
| `control.rest_pressed` | `#ECECDD` | `#FFFFF0` at 0.16 | `#0C0A00` at 0.14 |
| `interaction.focus` | `#A85A28` | `#A85A28` | `#A85A28` |
| `interaction.active` | `#A85A28` | `#A85A28` | `#A85A28` |
| `interaction.on_active` | `#FFFFF0` | `#FFFFF0` | `#FFFFF0` |
| `interaction.selection` | `#A85A28` | `#A85A28` | `#A85A28` |
| `interaction.on_selection` | `#FFFFF0` | `#FFFFF0` | `#FFFFF0` |
| `interaction.text_highlight` | `#A85A28` at 0.30 | `#A85A28` at 0.30 | `#A85A28` at 0.30 |
| `interaction.accent_text` | `#F6A06B` | `#F6A06B` | `#8C491A` |
| `status.info` | `#6D9EC6` | `#6D9EC6` | `#3F6E94` |
| `status.success` | `#82A878` | `#82A878` | `#4F7046` |
| `status.warning` | `#DDA23F` | `#DDA23F` | `#8A6416` |
| `status.danger` | `#D0544A` | `#D0544A` | `#A93A30` |
| `category.c1` | `#9CB077` | `#9CB077` | `#7A8A5E` |
| `category.c2` | `#7C9CAE` | `#7C9CAE` | `#5E7A8A` |
| `category.c3` | `#C08A99` | `#C08A99` | `#9E6B7A` |
| `scrim.tint` | `#0C0A00` | `#0C0A00` | `#0C0A00` |
| `scrim.lock_rest` | `[0.45, 0.45, 0.45]` | `[0.45, 0.45, 0.45]` | derived |
| `elevation.popover` | shadow `#0C0A00` at 0.50, y 18, blur 48; no outline | shadow `#0C0A00` at 0.50, y 18, blur 48; no outline | shadow `#0C0A00` at 0.50, y 18, blur 48; no outline |
| `elevation.overlay` | shadow `#0C0A00` at 0.60, y 24, blur 64; no outline | shadow `#0C0A00` at 0.60, y 24, blur 64; no outline | shadow `#0C0A00` at 0.60, y 24, blur 64; no outline |
| `elevation.window` | shadow `#0C0A00` at 0.50, y 24, blur 64; no outline | shadow `#0C0A00` at 0.50, y 24, blur 64; no outline | shadow `#0C0A00` at 0.50, y 24, blur 64; no outline |

The other scrim alphas are the [defaults](#scrims-over-the-wallpaper), and every scrim is
ink, even over ivory windows. The lock screen draws from the shell ground.

**Accent text.** Terracotta text on ink fails contrast, so `accent_text` is a lighter
terracotta on ink and a darker one on ivory.

**Why the terracotta is darker than v1's.** v1's `#C67139` under an ivory label measures
3.57:1, and every such label is small text that needs 4.5:1. `#A85A28` gives 5.01:1. The
v1 value survives in one place: the selection of the dark terminal, which is a wash
behind text and not a label fill.

#### Shape, type and icons

- Everything is a pill or an over-rounded rectangle. There are no sharp corners. A
  checkbox and the capture selection are the smallest radii.
- IBM Plex Serif is the `display` family: the wordmark, the lock and greeter clock,
  panel headings, dialog titles and workspace numerals. The serif appears at most twice
  per screen, never in the panel bar, and never mixed with sans inside one bar, pill or
  row.
- An off toggle knob takes the label color of a control at rest: ink in the shell and in
  light windows, ivory in an ink window. An on knob is ivory.
- Icons are drawn at `stroke.icon` 2.75, at every icon size except
  [the mark](#the-mark) in the bar. The unit is that of the icon's 24 by 24 view box, not
  px: see [Icons](#icons).
- Keyboard focus is a 2 px terracotta ring inside the control's target. In a
  [focus stop](#focus) and in the [sidebar list](#sidebar-list), the ring is outside, 2 px
  from the control.
- Section labels are upper case (`label_case = "upper"`) and there is no section mark.
- Notification popups live 6.35 s in all: 350 ms in, 5 s at rest, 1 s out.

### Type, geometry and motion of both themes

| Role | Index | Classic |
|---|---|---|
| `clock` | Sans 500, 168 px, -0.035 em | Serif 400, 168 px, -0.025 em |
| `title` | Sans 500, 44 px, -0.03 em | Serif 400, 44 px |
| `heading` | Sans 500, 22 px, -0.01 em | Serif 400, 22 px |
| `dialog_title` | Sans 500, 24 px, -0.01 em | Serif 400, 24 px |
| `section` | Sans 500, 20 px | Serif 400, 20 px |
| `input_large` | Sans 400, 22 px | Sans 400, 22 px |
| `body` | Sans 400, 13.5 px | Sans 400, 13.5 px |
| `body_strong` | Sans 500, 13.5 px | Sans 500, 13.5 px |
| `bar` | Sans 500, 13 px | Sans 500, 13 px |
| `secondary` | Sans 400, 12.5 px | Sans 400, 12.5 px |
| `meta` | Mono 400, 12 px | Sans 400, 12 px |
| `label` | Mono 400, 11 px, 0.02 em | Mono 500, 11 px, 0.12 em, upper case |
| `keycap` | Mono 500, 11 px | Mono 500, 11 px |
| `code` | Mono 400, 12.5 px | Mono 400, 12.5 px |
| `date` | Sans 400, 22 px | Sans 400, 22 px |

Both themes use a line height of 1.25.

| Token | Index | Classic |
|---|---|---|
| `radius.control` | 2 | 999 |
| `radius.row` | 0 | 999 |
| `radius.checkbox` | 2 | 7 |
| `radius.knob` | 1 | 999 |
| `radius.tile` | 2 | 13 |
| `radius.inset` | 0 | 20 |
| `radius.card` | 0 | 26 |
| `radius.popover` | 0 | 30 |
| `radius.popover_wide` | 0 | 34 |
| `radius.window` | 0 | 24 |
| `radius.selection` | 0 | 6 |
| `radius.indicator` | 999 | 999 |
| `radius.avatar` | 2 | 999 |
| `stroke.hairline` | 1 | 1 |
| `stroke.rule_strong` | 1 | 1 |
| `stroke.ring` | 2 | 2 |
| `stroke.ring_offset` | 2 | -2 |
| `stroke.window_border` | 2 | 2 |
| `stroke.control_border` | 1 | 0 |
| `stroke.checkbox_border` | 1 | 2 |
| `stroke.icon` | 1.5 | 2.75 |

| Token | Index | Classic |
|---|---|---|
| `motion.hover` | 120 ms ease-out | 140 ms ease |
| `motion.popover` | 120 ms ease-out, travel 4 px, scale 1.0 | 160 ms ease-out, travel 6 px, scale 0.985 |
| `motion.wake` | 300 ms ease-out, scale 1.0 | 450 ms ease, scale 0.97 |
| `motion.toast_in` | 250 ms ease-out | 350 ms ease-out |
| `motion.toast_out` | 600 ms linear | 1000 ms linear |
| `motion.flash` | 150 ms linear | 150 ms linear |

---

## Appendices

### A. Terminal palettes

Each theme has one palette per mode. The terminal selection is translucent; the
Alacritty and Ghostty exporters composite it over the background. Classic keeps
terracotta out of the sixteen ANSI slots: if it were "red", every listing would shout
the accent. Slot 1 is a warm brick.

#### Index light

background `#FFFFFF`, foreground `#000000`, cursor `#000000`, cursor_text `#FFFFFF`, selection `#0000002E`

| Slot | Normal | Bright |
|---|---|---|
| black | `#000000` | `#707070` |
| red | `#B3261E` | `#A0331F` |
| green | `#4F6B53` | `#56745A` |
| yellow | `#7A5600` | `#8A6100` |
| blue | `#3D6A8F` | `#335E80` |
| magenta | `#8A4F6A` | `#7A4560` |
| cyan | `#2F6E6A` | `#2A625E` |
| white | `#4D4D4D` | `#707070` |

#### Index dark

background `#111111`, foreground `#ECE9E3`, cursor `#ECE9E3`, cursor_text `#111111`, selection `#ECE9E333`

| Slot | Normal | Bright |
|---|---|---|
| black | `#111111` | `#5C5955` |
| red | `#F08A7E` | `#F6A59B` |
| green | `#9CB89E` | `#B4CDB6` |
| yellow | `#D9B25F` | `#E6C67F` |
| blue | `#7FA6C6` | `#9DBCD6` |
| magenta | `#C99AB0` | `#DBB3C5` |
| cyan | `#8CBDB6` | `#A8D0CA` |
| white | `#B3AFA8` | `#ECE9E3` |

#### Classic light

background `#FFFFF0`, foreground `#0C0A00`, cursor `#0C0A00`, cursor_text `#FFFFF0`, selection `#A85A284D`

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

#### Classic dark

background `#0C0A00`, foreground `#E8E0CE`, cursor `#FFFFF0`, cursor_text `#0C0A00`, selection `#C671394D`

| Slot | Normal | Bright |
|---|---|---|
| black | `#0C0A00` | `#3A342A` |
| red | `#C05B3C` | `#E07A57` |
| green | `#7A8A5E` | `#9CB077` |
| yellow | `#C69139` | `#E0B25C` |
| blue | `#62808F` | `#7C9CAE` |
| magenta | `#9E6B7A` | `#C08A99` |
| cyan | `#6E9188` | `#8FB3A8` |
| white | `#E8E0CE` | `#FFFFF0` |

#### Shell prompt

`midgard-theme export oh-my-posh` writes the prompt for oh-my-posh, in zsh, bash or fish.
It is one line: user, folder and git state as separate filled blocks, then the `❯` input
mark. The text in a filled block takes the terminal's background color.

- **Terminal colors only.** The prompt names ANSI slots and has no hex values, so the
  terminal theme decides how it looks in light and dark. Bright black is never used for
  text: it is not readable on a dark background.
- **Shape by theme.** Blocks are rounded where `radius.control` makes a control a pill,
  and square otherwise. A space keeps them apart.
- **User** is white. Over SSH it is cyan and reads `user@host`. For root it is red with a
  lightning mark, over SSH too.
- **Folder** is blue: the path, shortened when it is deep.
- **Git** appears in a repository. It shows the branch and how far it is ahead or behind,
  in green when clean. Staged or unstaged changes turn it yellow and add their counts.
- **A failed command** turns the input mark red and adds `exit n` on the right.
- **The prompt does not reflow without need.** A state changes a color and adds only the
  text it needs; the blocks keep their order.
- **The right side** holds the exit code, tool versions where the folder calls for them,
  the duration of a command that ran for more than two seconds, and the time. It is
  hidden when the line has no room. bash shows it only with ble.sh.

The prompt needs a [Nerd Font](https://www.nerdfonts.com). The bare Linux console has
none, so it gets no Midgard prompt: keep the shell's plain one there, as the README shows.

`--layout claude` writes the Claude Code status line, with the same color rule and no
filled blocks. It shows the model, context use, and the five-hour and seven-day limits,
each level going from green to yellow to red, with the repository on the right. Bright
black draws only its dividers.

### B. v1 to v2 glossary

| v1 | v2 |
|---|---|
| `Surface::Ink` in shell code | `Chrome::Shell` |
| `Surface::Paper`, or `Surface::Ink` inside a window | `Chrome::Window` |
| `ink` | `surface.base` of the shell ground in Classic |
| `t.on(Surface::Ink)` | `t.ground(Chrome::Shell)` |
| `t.on(Surface::Paper)` | `t.ground(Chrome::Window)` |
| `on_ink`, `on_paper` | A ground: `ink-shell`, `ink-window` or `paper` in Classic |
| `on_paper.secondary` | `text.secondary` |
| `t.palette.ink`, `.paper`, `.accent` | `surface.base`, `control.rest`, `interaction.active` of a ground |
| `accent_light`, `accent_dark` in code | `interaction.accent_text` |
| `fill_subtle`, `fill`, `fill_strong`, `track` in code | `fill.subtle`, `fill.default`, `fill.strong`, `fill.track` |
| `paper`, ivory | `control.rest` or `text.primary` in the Classic shell; `surface.base` of Classic `paper` |
| `accent`, terracotta | `interaction.active`, `focus`, `selection` |
| `accent-light`, `accent-dark` | `interaction.accent_text` |
| Primary, secondary, tertiary, disabled label text | `text.primary`, `secondary`, `tertiary`, `disabled` |
| `quaternary` | `text.placeholder` |
| Hairline | `rule.hairline` |
| Subtle fill, fill, strong fill, track | `fill.subtle`, `fill.default`, `fill.strong`, `fill.track` |
| `status-working`, `-subagents`, `-attention`, `-done`, `-idle` | `status.warning`, `info`, `danger`, `success`; `text.tertiary` ring |
| `radii.pill` | `radius.control`, `radius.row` or `radius.indicator` |
| `lock_clock`, `screen_title`, `panel_heading`, `dialog_title`, `section_heading`, `launcher_input` | `Clock`, `Title`, `Heading`, `DialogTitle`, `Section`, `InputLarge` |
| `lock_date`, `avatar_initials` | `Date` |
| `themes/saola.toml`, `design/saola-tokens.json` | `themes/classic.toml` |

### C. Decision log

| Date | Decision |
|---|---|
| 2026-07-31 | The session status semaphore is added as the one exception to "three colours, never a fourth": five dot-only hues `#DDA23F`, `#A481C7`, `#D0544A`, `#6D9EC6`, `#82A878`, each at least 3:1 on ink and ΔE 25 apart, with the working hue ΔE 20 from the accent. Superseded on 2026-12-19 by the status roles |
| 2026-07-31 | The focused minimap dash is a solid ivory dot about twice as wide as the others, not terracotta |
| 2026-08-01 | The panel is opaque ink in both styles: island pills are solid ink like the ledger bar, not a translucent scrim. Panel margin from the screen edge is 20 sides and 18 top in both styles (islands matched to ledger) |
| 2026-08-01 | Bar icons are 16 px: in icon-only readouts the glyph is the whole readout |
| 2026-08-01 | The focused window title joins the left region, with an opt-in marquee |
| 2026-08-01 | Media moves to a status glyph. In ledger style the clock is the bar's only pill |
| 2026-08-13 | Inside an ink window, a control at rest steps back into the ivory fills. Full ivory pills are shell only |
| 2026-08-14 | The semaphore covers any agent session, not one agent only. A second signal source earns no color of its own |
| 2026-12-12 | Saola v2: themes with light and dark modes, roles in place of fixed colors, Index as the default and Classic as v1 |
| 2026-12-19 | Index interaction is monochrome |
| 2026-12-19 | The semaphore draws from the status roles, idle as a grey ring |
| 2026-12-19 | Under reduced motion the semaphore still breathes, more gently |
| 2026-12-19 | Classic terracotta darkens to `#A85A28`; the dark terminal selection keeps `#C671394D` |
| 2026-12-19 | A separate dialog title type role |
| 2026-12-19 | The lock-rest scrim is raised so the clock clears 3:1 on any wallpaper |
| 2026-12-19 | Saola writes the system color scheme on an explicit mode switch; the portal's contrast setting is read only |
| 2026-12-19 | Contrast rules are advisory for every theme, built-ins included |
| 2026-12-19 | Control hover and press are the fill step laid over the rest fill |
| 2026-12-22 | Only true overlays cast shadows: popovers and menus, dialogs, the launcher, notification cards and Saola-drawn windows. A theme may use outlines instead |
| 2026-12-22 | The v2 look of controls is the rule: an off toggle, checkbox or radio is a control at rest in both themes (Classic's knob is no longer ivory in both states), a selected radio shows a dot, a form field is filled as a control at rest, a hovered bare icon takes the accent text color with its own label below it, and the toast life rule counts down the rest time only |
| 2026-12-22 | The terminal palette may be drawn inside a Saola window, in the character grid of an [embedded terminal](#embedded-terminal) only, and it follows the theme's light or dark mode. The 256-color and 24-bit colors that a program in the terminal asks for are allowed in the grid too |
| 2026-12-25 | The five status colors may also tint an agent's brand icon or fill its session tile, in the panel's AI island only, as three looks: [agent icons](#agent-icons). They are still never used on controls, buttons, rows or borders |
| 2026-12-25 | An agent tile breathes from 0.75 to 1, under reduced motion too, so the icon on it stays readable. Set from measured contrast while building the looks |
| 2026-12-25 | The panel's column strip is a [braid](#the-braid), in place of one dash per column, with three shapes (`knotwork`, the default, `twist` and `beard`) and three color levels. The maintainer approved the design; its sizes start at the mockup's values |
| 2026-12-25 | [The mark](#the-mark) in the bar is 24 px with a heavy line, in place of 16 px with the theme's icon line, for every built-in mark. The other bar icons do not change. The maintainer approved the change; the size and line are the mockup's values |
| 2026-12-25 | No text size in a theme is above 200 px, the clock included. A theme with a larger one is refused when it loads. The maintainer chose the limit |
| 2026-12-26 | The [sidebar list](#sidebar-list) draws its focus ring outside the entry in every theme, Classic included, where a negative `stroke.ring_offset` otherwise draws it inside. `focus` and `selection` are the same color there, so a ring inside the selected entry would not show. The maintainer approved the exception, for this component only |
| 2026-12-26 | The greeter's power icons sit on a [top scrim](#scrims-over-the-wallpaper), at the existing `Boot` alpha, so they clear 3:1 on any wallpaper. The lock scrims and the icon colors do not change. Set from measured contrast |
| 2026-12-27 | `widget::focus_stop`, and the components built on it, draw the [focus ring](#focus) outside the control in every theme, with a gap: the second exception to the rule for a negative `stroke.ring_offset`, after the sidebar list. In Classic, a ring inside a filled button or a selected row would not show. No color changes. The maintainer approved the exception |
| 2026-12-28 | A row or tile that is selected and has the focus draws its [ring](#focus) inside itself, in `interaction.on_selection`: an exception to the rule that the ring is in `interaction.focus`, for such an item only. In both built-in themes `focus` and `selection` are the same color, so the ring did not show. No color and no layout changes. The maintainer approved the exception |
| 2026-12-29 | A large image preview has no size token. It is as wide as the narrowest pane (`pane_min_width`) less the space around a control, in the shape 16:9: [thumbnail](#thumbnail) |
