# libmidgard — agent instructions

Design-system crate for Midgard, a Linux desktop environment built in Rust (iced + zbus).
Every Midgard component (panel, greeter, notifications, launcher) consumes this crate.

## Commands

```bash
cargo build --workspace
cargo test --workspace                                  # token, theme-file, contrast and widget tests
cargo clippy --workspace --all-targets -- -D warnings   # CI gate — keep it green
cargo clippy -p libmidgard -- -D warnings               # CI gate — the library without `live`
cargo clippy -p midgard-config -- -D warnings           # local gate — the crate without its features
cargo clippy -p midgard-config --features state -- -D warnings  # local gate — `state` without `watch`
cargo clippy -p midgard-config --features write -- -D warnings  # local gate — `write` alone
cargo fmt --check                                       # CI gate
cargo run --example gallery                             # visual preview (needs a Wayland/X11 session)
cargo run -p midgard-theme -- export alacritty          # print an Alacritty colours config
cargo run -p midgard-theme -- export ghostty            # print a Ghostty theme file
cargo run -p midgard-theme -- export niri               # print a niri config file
cargo run -p midgard-theme -- export oh-my-posh         # print an oh-my-posh shell prompt
cargo tree -p midgard-theme -e normal                   # must show ONLY serde/toml/thiserror
cargo tree -p midgard-config -e normal                  # must show no iced, inotify, tokio, SQLite or toml_edit
```

All four build jobs (fmt, clippy, test, gallery build) must pass before any change is done;
on a PR, CI also runs `pr-title`.

## Task workflow

- **The board is the plan.** Work is GitHub issues on the "Saola" organization Project
  (https://github.com/orgs/MidgardDesktop/projects/1): epics are milestones with sub-issues,
  ordering is "blocked by" links. PLAN.md is retired and gitignored — don't recreate it.
- One task = one issue = one branch `task/<issue>-<slug>` = one PR. Task branches are cut
  from `dev`, the permanent integration branch, and their PRs squash-merge into `dev`.
  Never push to `dev` or `main` directly.
- The PR title is the Conventional Commit: it becomes the squash commit and the changelog
  line, and CI's `pr-title` check enforces it. The body follows the PR template; a
  `BREAKING CHANGE:` footer goes in the PR body.
- **Consumer needs arrive as `theme-request` issues.** A request is input, not a spec —
  check it against the design language below before building. Its PR says `Closes #<n>`
  like any other task: the issue closes when the PR merges into `dev`.
- An issue that waits on Jordan carries the `needs-human` label and is never dispatched.
- A release is a `dev` → `main` PR, merged by Jordan with a merge commit (so each task's
  squash commit reaches the changelog). release-plz then opens its `chore: release` PR on
  `main`; the dispatcher squash-merges it once its checks are green and then brings `dev`
  level with `main` (`docs/DISPATCH.md`, "Levelling `dev`").
- **Hotfix lane.** An urgent fix to the released version (or a theme-request a consumer
  cannot wait for), when `dev` holds work that is not ready to release, goes through a
  `hotfix/<issue>-<slug>` branch off `main`, squash-merged into `main` and released from
  there; then `dev` is levelled with `main`. Details: the "Hotfix lane" procedure in
  `docs/DISPATCH.md`.
- Dispatching, review, merge and release mechanics: `docs/DISPATCH.md`.

## Architecture

Crates in a virtual workspace, plus a directory example:

- `crates/midgard-theme` — **pure data**: colors, typography, radii, sizes, shadows, motion,
  terminal palette, with TOML I/O (serde + toml + thiserror). **Never add a GUI dependency
  here** — the crate boundary exists so exporters (Alacritty, Ghostty, niri and
  oh-my-posh) can read tokens without iced. `cargo tree` is the proof. In v2 it also holds
  theme parsing and resolution, the contrast rules and theme discovery, still with no async
  runtime and no D-Bus. The built-in theme files live in `crates/midgard-theme/themes/`;
  `themes/` at the root is a symlink to that folder. Keep them real files inside the crate:
  release-plz does not follow symlinks. The exporters live in
  `midgard_theme::export`, one module per format, and the crate's binary runs them: `midgard-theme export <alacritty|ghostty|niri>
  [--theme <id>] [--mode <light|dark|auto>]` and `midgard-theme export oh-my-posh
  [--layout <prompt|claude>] [--theme <id>]`.
- `crates/libmidgard` — the iced integration layer consumers import: package
  `libmidgard`, imported as `midgard`. `midgard::theme` re-exports `midgard-theme`.
  `convert.rs` bridges token types to iced types; `style/*.rs` holds the style helpers;
  `examples/gallery/` is the preview app (an example, not its own crate). The
  off-by-default `live` feature adds `midgard::live` (`src/live.rs` and `src/live/`): it
  watches the theme selection and the system light/dark setting, hands out resolved
  themes, and writes the system `color-scheme`. It is the only code in the crate allowed
  zbus, inotify and tokio (see Boundaries). The crate dev-depends on itself with `live` on, so the
  gallery and the tests always have it; only `cargo clippy -p libmidgard` (and `build`,
  `check`) sees the library without it.
- `crates/midgard-config` — the shared settings file: `Config::load` reads an app's own
  table from `<config>/config.toml` into the app's serde type. No iced. The folders come
  from `midgard_theme::paths`; never add a second set of path rules. The off-by-default
  `watch` feature adds `Config::watch` (`src/watch.rs` and `src/watch/`), which follows
  the file; it is the only code in the crate allowed inotify and tokio (see Boundaries).
  Tables are named by function (`[panel]`), never by a codename. The off-by-default
  `state` feature adds `midgard_config::state` (`src/state.rs` and `src/state/`): a SQLite
  database per app in `<state>/<app>/state.db`. It is the only code that uses `rusqlite`,
  and it never uses tokio. The crate owns opening, upgrades and errors; each app owns its
  tables. The off-by-default `write` feature adds `Config::edit` (`src/write.rs` and
  `src/write/`), which sets, removes and renames keys and changes list items in the user's
  `config.toml` and keeps every other byte, and `Config::save_selection`, which saves the theme, mode and motion setting
  to `theme.toml`. `Config::create_theme` and `Config::edit_theme` (`src/write/themes.rs`)
  save the user's own theme files in `<config>/themes`, and only with changes that the
  loader accepts. `src/write/text.rs` (the edit) and `src/write/replace.rs` (links, lock
  and one-step replace) know nothing of these files, so that other files can be saved with
  them. The crate dev-depends on itself with all three features on, as `libmidgard` does
  with `live`.

The tables that no single app owns are types in `midgard-config`, without a feature:
`Wallpaper`, and `midgard_config::niri` (`src/niri.rs` and `src/niri/`) for the niri settings.
The niri types leave a wrong value unset and list a warning with its full key, so that it
does not cost the rest of its table. Names and ranges are niri's own.

Names that apps use on D-Bus, as app-ids and in shared settings follow `docs/NAMING.md`
(prefix `io.nodetwo.Midgard`, the function and never the codename).

Target: **stable iced 0.14** (`iced_layershell` 0.19.x tracks it).

## Design language (binding — not suggestions)

These are the Midgard v2 rules. The full design is `docs/midgard-v2/SPEC.md`, and the visual
rules are in `design/MIDGARD-STYLE-GUIDE.md`.

- **Themes and modes.** There are two built-in themes, Index (the default) and Classic
  (the original ink, ivory and terracotta look). Every theme ships a light and a dark mode.
- **What Midgard fixes, what a theme may change.** Midgard fixes role names, layout sizes
  and behaviour: what may animate, focus visibility, touch targets, reduced motion, the
  semaphore's breathing, popover rules. A theme may change colors, type, geometry,
  elevation and motion values.
- **Style against roles, never against a theme's named colors.** Roles are surfaces,
  text tiers, rules, fills, controls at rest, interaction (focus, active, selection,
  accent text), status (info, success, warning, danger), three free category slots, and
  scrims. A widget written once must look right in every theme and mode. Do not
  hard-code a hex value or a theme's raw color in a style helper.
- **Status and category roles.** The four status roles are for marks, icons, badges,
  banners and status text. One exception: in the panel's AI island only, the session
  colors may also tint an agent's brand icon or fill its session tile (approved
  2026-12-25). They are still never used on controls, buttons, rows or borders. Category
  slots are for marks only (dots, chips, swatches); their label text stays in a `text`
  role. A control's live action still uses `interaction.active`, including a destructive
  confirm: the wording and a second step carry the danger, not a red button.
- **The session semaphore draws from the status roles.** Working is `status.warning`,
  subagents `status.info`, attention `status.danger`, done `status.success`, idle a
  hollow ring in `text.tertiary`. Midgard fixes this mapping for every theme. Only the
  two running states breathe. Under reduced motion they still breathe, on a gentler
  curve (4.8 s, opacity 0.70 to 1); the semaphore is never made static. In the panel's
  AI island a session may instead be its agent's brand icon, in one of three looks from
  `style::agent`: `tint`, `badge` or `tile`. They use the same mapping and breath, with
  two differences: idle is a `text.tertiary` icon in `tint` and an outlined tile in
  `tile`, and a tile breathes only between 0.75 and 1, so that the icon on it stays
  readable.
- **Context axis.** `Chrome::Shell` and `Chrome::Window` are the only context argument
  to a style helper, `(&Theme, Chrome)`. The ground a widget sits on is
  `t.ground(cx)`; the mode is already inside the theme. Hover and press move through the
  neutral fill ladder (`fill.subtle`, `fill.default`, `fill.strong`) or the derived
  hover and pressed roles, never through new hues.
- **Shape and focus.** Radii, borders and strokes come from the theme's geometry tokens
  (`radius.control`, `radius.row`, and so on), not from a fixed pill. One line width is
  fixed instead: the mark in the bar is drawn at `sizes.mark_stroke` in every theme.
  Keyboard focus is always visible, drawn as a ring in `interaction.focus` at least 2 px
  wide, never a platform default. One exception: on a list row, tile or tree row that is
  also selected, the ring is drawn inside the item in `interaction.on_selection`.
- **Contrast is measured, not enforced.** The rules A1 to A14 live in
  `midgard-theme::rules`. A theme that fails one loads and produces a warning naming the
  rule and the measured contrast. Nothing refuses a theme for contrast, the built-in
  themes included, and built-in warnings must not fail tests. Only schema and parse
  errors refuse a theme.
- **Theme files are the source of truth.** `themes/index.toml` and `themes/classic.toml`
  hold the canonical values and are embedded in `midgard-theme`. Change a value in the
  TOML, not in hand-written Rust. The hex format is `#RRGGBBAA`.
  Layout sizes are the exception: they are the same in every theme, so they live in the
  `SIZES` constant in `midgard-theme`. `design/midgard-theme.rs` is a frozen prototype (not
  compiled); `design/midgard-alacritty.toml` shows the terminal export format.

## Conventions

- **Style helper pattern** (copy it exactly for new widgets): helpers take
  `(&Theme, Chrome)` — `midgard::Theme` is the resolved v2 theme — read colors from
  `t.ground(cx)` and geometry from `t.geometry`, and return an
  `impl Fn(&iced::Theme, Status) -> Style + Clone` closure. Copy every needed token
  value into locals *before* the `move` closure — reading `t.*` inside the closure body
  is an E0700 lifetime-capture error. Container-shaped widgets (no `Status`) return
  `impl Fn(&iced::Theme) -> Style + Clone`. Add every new helper to
  `style_closures_are_clone` in `style/mod.rs`.
- **No silent defaults in theme files:** a theme file states every role it needs; a
  missing required value is a `ThemeError::MissingKey`, not a fallback (spec section
  2.6). The only `Default` that picks a theme is `Theme::default()` (Index, light).
  (`Terminal` and `AnsiColors` keep a hand-written `Default` and `#[serde(default)]`;
  theme loading does not use them.)
  `Color::default()` is transparent black — never rely on it.
- **Orphan rule:** no `From` impls between token and iced types (both foreign) — use the
  `ColorExt`/`ShadowExt` extension traits in `convert.rs`.
- **`Box::leak` is confined to `convert.rs`** (`leak_font_name`, because
  `iced::Font::with_name` needs `&'static str`). Call once per theme load; never leak
  anywhere else.
- **Opaque-fill state layering:** a flat background can't stack paints, so hover/press on
  opaque fills is pre-composited in token space with `Color::over` (e.g. ivory pill hovers
  through `fill.subtle` over the paper base). Translucent fills just pick a deeper fill
  step and let iced blend.
- Prefer explicit code over generic/dynamic abstraction (e.g. duplicate a `.style(...)`
  call per match arm rather than `Box<dyn Fn>`).
- New style helpers get a specimen in the gallery's Widgets page, shown on both surfaces.

## iced 0.14 gotchas (verified against sources — don't re-derive, don't guess)

- Per-widget `Status` enums vary wildly: `button` has no `Focused`; `slider` has no
  `Disabled`; `checkbox`/`toggler` have no `Pressed` and carry `is_checked`/`is_toggled`
  payloads; `pick_list::Status::Opened` doubles as focus; `scrollable` uses per-axis flags.
  **Read the widget's source in `~/.cargo/registry/src/*/iced_widget-0.14.*/src/` before
  writing a new style module.**
- `pick_list` needs two style closures on two Catalogs: `.style(...)` for the field,
  `.menu_style(...)` for the dropdown; the menu row-highlight radius comes from
  `menu::Style::border.radius`.
- `iced::widget::checkbox` is both a module and a function — alias the import
  (`use iced::widget::checkbox as checkbox_widget;`) before defining your own `checkbox`.
- `horizontal_space`/`vertical_space` don't exist in 0.14; use `Space`.
- `Element` is not `Clone`; consume `Vec<Element>` with `.into_iter()`, never `.chunks()`.
- A button with no `.on_press` renders as `Status::Disabled`.

## Releases

- **PR titles must follow Conventional Commits** (`feat:`, `fix:`, `feat!:` for
  breaking, etc.) — the title becomes the squash commit on `dev`, and release-plz derives
  each crate's semver bump and changelog from it.
- Releases run from `main` only. The `dev` → `main` release PR is merged with a merge
  commit by Jordan; every push to `main` makes release-plz open or update its
  `chore: release` PR there, and merging that PR pushes the tags.
  A breaking change bumps the major version, a `feat:` the minor and a `fix:` the patch.
- Never bump versions in Cargo.toml or edit CHANGELOG.md files by hand — the release-plz
  release PR does both. `libmidgard`, `midgard-theme` and `midgard-config` share one
  version, so a change in any one releases all three. Config lives in `release-plz.toml`;
  the workflow is `.github/workflows/release-plz.yml`.
- release-plz runs in `git_only` mode (versions come from git tags, not crates.io) and
  runs `cargo package --workspace` at the last tag — so every workspace path dependency
  must carry a `version` alongside its `path` (a new crate depending on
  `midgard-theme` by path alone would poison the next tag and break every release-pr run
  after it; see commit 957ee68). The one exception is the dev-dependency of `libmidgard`
  and of `midgard-config` on itself, which deliberately has no `version`: cargo drops it
  from the packaged manifest.
- Changes that shouldn't appear in a changelog use `chore:`/`ci:`/`docs:`/`test:` types.

## Boundaries

- **Dependencies.** Don't add dependencies without a reason tied to the design system.
  `midgard-theme` stays pure data: serde, toml and thiserror only, and no GUI, async or
  D-Bus crate, ever.
- **zbus, inotify, tokio and zvariant (with its `gvariant` feature) are allowed in
  `libmidgard` in the `live` code only,** as optional dependencies that the `live` feature
  turns on. They serve watching the theme selection and the system light/dark setting,
  and writing the system `color-scheme`. `live` and the gallery may turn on iced's
  `tokio` feature. Any other new dependency in any crate still needs maintainer approval.
- **inotify and tokio are also allowed in the `watch` code of `midgard-config`,** as
  optional dependencies that the off-by-default `watch` feature turns on (approved
  2026-12-23). They serve following `config.toml`. The crate never depends on iced.
- **rusqlite (with its `bundled` feature) is allowed in the `state` code of
  `midgard-config` only,** as an optional dependency that the off-by-default
  `state` feature turns on (approved 2026-12-23). It serves the per-app state
  database.
- **toml_edit is allowed in the `write` code of `midgard-config` only,** as an optional
  dependency that the off-by-default `write` feature turns on (approved in #233). It is
  used only to write settings.
- **Live switching.** `midgard::live` watches the shared selection file
  (`<config>/theme.toml`) and the settings portal's `color-scheme`, and apps restyle
  without a restart. Consumers do not run their own watchers for the theme or the color scheme
  (watching their own config files is fine).
- Renderer choice belongs to consumers (the lib depends on iced with
  `default-features = false`, `features = ["wayland", "thread-pool"]`; only the gallery
  dev-dependency gets defaults).
- Alternate themes are TOML files in the theme format. The repo ships Index (the default)
  and Classic.
- Out of scope for now: logo files and tabular-numeral metadata.
