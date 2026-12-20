# saola-theme — agent instructions

Design-system crate for Saola, a Linux desktop environment built in Rust (iced + zbus).
Every Saola component (panel, greeter, notifications, launcher) consumes this crate.

## Commands

```bash
cargo build --workspace
cargo test --workspace                                  # hex parsing, serde round-trips, contrast invariants
cargo clippy --workspace --all-targets -- -D warnings   # CI gate — keep it green
cargo fmt --check                                       # CI gate
cargo run --example gallery                             # visual preview (needs a Wayland/X11 session)
cargo tree -p saola-tokens -e normal                    # must show ONLY serde/toml/thiserror
```

All four build jobs (fmt, clippy, test, gallery build) must pass before any change is done;
on a PR, CI also runs `pr-title`.

## Task workflow

- **The board is the plan.** Work is GitHub issues on the "Saola" user Project
  (https://github.com/users/JorDunn/projects/2): epics are milestones with sub-issues,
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
  level with `main`.
- **Until 2.0 ships, `dev` is not released** (decided 2026-12-19): no `dev` → `main`
  release PR opens before the v2 release task (#67). An urgent 0.x fix, or a
  theme-request a consumer needs sooner, goes through the hotfix lane: a
  `hotfix/<issue>-<slug>` branch off `main`, squash-merged into `main` and released from
  there, then `main` merged back into `dev` with a merge commit. Details: the "Hotfix
  lane" procedure in `docs/DISPATCH.md`.
- Dispatching, review, merge and release mechanics: `docs/DISPATCH.md`.

## Architecture

Crates in a virtual workspace, plus a directory example:

- `crates/saola-tokens` — **pure data**: colors, typography, radii, sizes, shadows, motion,
  terminal palette, with TOML I/O (serde + toml + thiserror). **Never add a GUI dependency
  here** — the crate boundary exists so future exporters (GRUB, Plymouth, Alacritty) can
  depend on tokens without iced. `cargo tree` is the proof. In v2 it also holds theme
  parsing and resolution, the contrast rules and theme discovery, still with no async
  runtime and no D-Bus.
- `crates/saola-theme` — the iced integration layer consumers import. `convert.rs` bridges
  token types to iced types; `style/*.rs` holds the style helpers; `examples/gallery/` is
  the preview app (an example, not its own crate).
- `crates/saola-export-alacritty` — the terminal-palette exporter.
- `crates/saola-appearance` — **new in v2, not yet in the tree on every branch.** Watches
  the theme selection and the system light/dark setting and hands out resolved themes. It
  has no iced dependency. It is the only crate allowed zbus, inotify and tokio (see
  Boundaries).

Target: **stable iced 0.14** (`iced_layershell` 0.19.x tracks it).

## Design language (binding — not suggestions)

**Which version binds.** Saola v2 is the target, built on `dev`. Much of the code on
`dev` still implements v1 until each v2 task lands, and `main` (the 0.x line) stays v1
until 2.0 ships. Rules marked *v2* bind all new code on `dev`. Rules marked *v1* describe
code that exists today and bind work on `main` (hotfixes) and the v1 code that has not
been migrated yet. When v1 code and a v2 rule disagree, the v2 rule wins for anything you
write or rewrite. The full v2 design is `docs/saola-v2/SPEC.md`.

**v2 rules**

- **Themes and modes.** There are two built-in themes, Index (the default) and Classic
  (the v1 look, ported). Every theme ships a light and a dark mode. A mode replaces the
  v1 `Surface::Ink`/`Surface::Paper` axis.
- **What Saola fixes, what a theme may change.** Saola fixes role names, layout sizes
  and behaviour: what may animate, focus visibility, touch targets, reduced motion, the
  semaphore's breathing, popover rules. A theme may change colors, type, geometry,
  elevation and motion values.
- **Style against roles, never against a theme's named colors.** Roles are surfaces,
  text tiers, rules, fills, controls at rest, interaction (focus, active, selection,
  accent text), status (info, success, warning, danger), three free category slots, and
  scrims. A widget written once must look right in every theme and mode. Do not
  hard-code a hex value or a theme's raw color in a style helper.
- **Status and category roles replace "three colors, never a fourth".** The four status
  roles are for marks, icons, badges, banners and status text. Category slots are for
  marks only (dots, chips, swatches); their label text stays in a `text` role. A
  control's live action still uses `interaction.active`, including a destructive
  confirm: the wording and a second step carry the danger, not a red button.
- **The session semaphore draws from the status roles.** Working is `status.warning`,
  subagents `status.info`, attention `status.danger`, done `status.success`, idle a
  hollow ring in `text.tertiary`. Saola fixes this mapping for every theme. Only the two
  running states breathe. Under reduced motion they still breathe, on a gentler curve
  (4.8 s, opacity 0.70 to 1); the semaphore is never made static.
  The v1 `status_*` tokens and their exception are gone.
- **Context axis.** Once the helper migration (every style helper moves to `Chrome`)
  lands, `Chrome::Shell` and `Chrome::Window` are the only context argument
  to a style helper, `(&Theme, Chrome)`. The ground a widget sits on is
  `t.ground(cx)`; the mode is already inside the theme. Hover and press move through the
  neutral fill ladder (`fill.subtle`, `fill.default`, `fill.strong`) or the derived
  hover and pressed roles, never through new hues. Until that migration lands, new
  helpers keep the v1 `(&Theme, Surface)` pattern in Conventions.
- **Shape and focus.** Radii, borders and strokes come from the theme's geometry tokens
  (`radius.control`, `radius.row`, and so on), not from a fixed pill. Keyboard focus is
  always visible, drawn as a ring in `interaction.focus` at least 2 px wide, never a
  platform default.
- **Contrast is measured, not enforced.** The rules A1 to A14 live in
  `saola-tokens::rules`. A theme that fails one loads and produces a warning naming the
  rule and the measured contrast. Nothing refuses a theme for contrast, the built-in
  themes included, and built-in warnings must not fail tests. Only schema and parse
  errors refuse a theme.
- **Theme files are the source of truth.** `themes/index.toml` and `themes/classic.toml`
  hold the canonical values and are embedded in `saola-tokens`. Change a value in the
  TOML, not in hand-written Rust. The JSON-to-Rust-to-TOML chain is retired with v2.
  The hex wire format stays `#RRGGBBAA`.

**v1 rules** (current code on `main`, and `dev` until migrated)

- **Three colors, never a fourth:** ink `#0C0A00` (every shell surface), paper/ivory
  `#FFFFF0` (a control at rest; light window backgrounds), terracotta `#C67139`
  (on/selected/focused/live). `accent_light` is accent text on ink only; `accent_dark` is
  accent text on paper only. There is no danger/success/warning color — destructive
  confirmation is a consumer pattern, not a palette entry. One scoped exception (style
  guide §1, "Session status semaphore," 2026-07-31): five `status_*` tokens for the
  Claude Code session-status semaphore. Semaphore dots only — never a control, never a
  fill, never a fourth "real" color.
- **The one rule:** ivory fill = a control at rest (takes ink text); terracotta fill =
  on/selected/live (takes ivory text).
- **Ink and paper surfaces.** The axis is `Surface::Ink` vs `Surface::Paper`;
  text/divider/fill roles are the identity colors alpha-stepped, one `OnSurface` set per
  context (`Theme::on(surface)`). Hover/press move through
  `fill_subtle → fill → fill_strong`, never through new colors.
- **Shape:** everything is a pill (`radii.pill` = 999) or an over-rounded rectangle.
  Checkbox radius is `radii.checkbox` (7.0), not pill. Keyboard focus is a 2 px terracotta
  ring (`style::focus_border`), never a platform default.
- **Source of truth is `design/saola-tokens.json`.** If token values change there,
  update `Theme::saola()` by hand (CSS `rgba(r,g,b,a)` → `Color` with
  `alpha = round(a × 255)`; TOML wire format stays hex `#RRGGBBAA`), then regenerate
  `themes/saola.toml` from `Theme::saola().to_toml_string()`. `design/saola-theme.rs` is a
  frozen prototype (shape reference only, not compiled); `design/saola-alacritty.toml`
  shows the terminal-export target format.

## Conventions

- **Style helper pattern** (copy it exactly for new widgets): helpers take
  `(&Theme, Chrome)` — `saola_theme::Theme` is the resolved v2 theme — read colors from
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
  Pre-1.0, a breaking change bumps the minor version (Cargo semantics), and so does a
  plain `feat:` (`features_always_increment_minor` in `release-plz.toml`).
- Never bump versions in Cargo.toml or edit CHANGELOG.md files by hand — the release-plz
  release PR does both, per crate, only for crates that changed. Config lives in
  `release-plz.toml`; the workflow is `.github/workflows/release-plz.yml`.
- release-plz runs in `git_only` mode (versions come from git tags, not crates.io) and
  runs `cargo package --workspace` at the last tag — so every workspace path dependency
  must carry a `version` alongside its `path` (a new exporter crate depending on
  `saola-tokens` by path alone would poison the next tag and break every release-pr run
  after it; see commit 957ee68).
- Changes that shouldn't appear in a changelog use `chore:`/`ci:`/`docs:`/`test:` types.

## Boundaries

- **Dependencies.** Don't add dependencies without a reason tied to the design system.
  `saola-tokens` stays pure data: serde, toml and thiserror only, and no GUI, async or
  D-Bus crate, ever.
- **zbus, inotify, tokio and zvariant (with its `gvariant` feature) are allowed in
  `saola-appearance` only.** They serve watching the theme selection and the system
  light/dark setting, and writing the system `color-scheme`. `saola-theme` may depend on
  `saola-appearance` only through an optional `live` feature. Any other new dependency in
  any crate still needs maintainer approval.
- **Live switching.** The `saola-appearance` crate watches the shared selection file
  (`<config>/theme.toml`) and the settings portal's `color-scheme`, and apps restyle
  without a restart. Consumers do not run their own watchers for the theme or the color scheme
  (watching their own config files is fine). On `main` (v1)
  this repo has no D-Bus code and live switching stays in consumers.
- Renderer choice belongs to consumers (the lib depends on iced with
  `default-features = false`, `features = ["wayland", "thread-pool"]`; only the gallery
  dev-dependency gets defaults).
- Alternate themes are TOML files in the theme format. v1 ships only `Theme::saola()`
  (`Default == saola()`); v2 ships Index and Classic.
- Out of scope for now: the JSON's `mark` logo paths, `"$ref"` token references, easing
  strings, tabular-numeral metadata.
