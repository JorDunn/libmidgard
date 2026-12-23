# Decision: Saola v2 is a theme system with light and dark modes

**Date:** 2026-12-12
**Status:** accepted in outline by the owner; details in
[`docs/midgard-v2/SPEC.md`](../midgard-v2/SPEC.md). Q1 to Q11 all decided by the owner on
2026-12-19 (recorded on issue #48); owner decisions complete.
**Since:** `saola-appearance` is now `saola_theme::live`, behind the `live` feature (issue #140).

## Context

Saola v1 has one look: three colors (ink, ivory, terracotta), pills, Plex Serif
display, and no dark or light mode. The axis that varies is the surface a widget sits
on (`Surface::Ink` or `Surface::Paper`). A second look, "Index" (monochrome, square,
hairlines, Plex Sans and Mono, from the nodetwo.io restyle), is wanted as the new
default, and the desktop should follow the system's light/dark preference live.

## Decision (made by the owner)

- Saola v2 is a major version of this repo: `saola-tokens` and `saola-theme` go to
  2.0.0. No new repo.
- A theme may change colors, type, geometry, elevation and motion. Saola fixes role
  names, layout sizes and behaviour. Contrast is not fixed: it is measured and reported
  (see "Contrast is advisory" below).
- Every theme ships a light and a dark mode; modes replace `Surface`. v1's shell
  versus window idea survives as the `Chrome` context.
- Fixed interaction roles (focus, active, selection) and status roles (info, success,
  warning, danger) every theme fills, plus three free category slots. v1's five
  session-semaphore colors map onto the status roles.
- Two themes: Index (default) and Classic (v1, with a derived dark mode). On the
  desktop Index keeps only Plex Mono labels and `§` section markers; its grid, typed
  cursor and worn texture are web-only.
- Live switching: a shared selection file (`<config>/theme.toml`) and the settings
  portal's `color-scheme`, both watched; apps restyle without a restart.
- `saola-tokens` stays free of GUI, async and D-Bus dependencies.
- The six apps migrate later; v2 ships a migration guide, not app changes.
- nodetwo.io keeps its own Index tokens, kept in step with the desktop by hand.
- One canonical style guide in this repo; apps link to it instead of copying it.

## Choices made in the spec (beyond the owner's decisions)

1. **Watching lives in a new crate, `saola-appearance`** (zbus, inotify, tokio; no
   iced), with an optional `live` feature in `saola-theme` for the iced subscription.
   This keeps `saola-tokens` pure and lets non-GUI consumers follow the theme. The
   owner approved that dependency set up front (2026-12-19). The crate starts at
   2.0.0, aligned with the other two (Q10), and also writes the system
   `color-scheme` (Q6).
2. **Theme files are the source of truth.** The built-ins are TOML embedded with
   `include_str!`; `design/saola-tokens.json` and the JSON → Rust → TOML chain retire.
3. **A theme is grounds plus a mode map.** Each mode maps the shell and window
   contexts to named grounds, so Classic light is exactly v1's default and Classic
   dark is v1's ink-window preference.
4. **Contrast is advisory at load.** A theme that fails a contrast rule loads with a
   warning (superseding the first draft, which refused it; see below). Schema and parse
   errors still refuse and the previous theme stays. Reduced motion is applied by the
   resolver.
5. **Index interaction is monochrome**, and Classic's terracotta darkens to `#A85A28`
   because `#C67139` under ivory labels is 3.57:1 (both accepted by the owner on
   2026-12-19, Q1 and Q3).

## Owner decisions (2026-12-19)

Answers to the spec's open questions, recorded on issue #48:

- **Q1** Index `interaction.active` is monochrome. **Q2** The semaphore mapping is
  accepted. **Q3** Classic terracotta darkens to `#A85A28`. **Q5** The v2 work merges
  into `main` with a merge commit (since issue #69 this is the normal `dev` → `main`
  release PR, so no exception to squash-only is needed). **Q7** The portal's
  `contrast` key is read and exposed only. (All as the draft proposed.)
- **Q4 (changed)** Under reduced motion the semaphore still breathes, but gentler
  (proposed 4.8 s, opacity 0.70 to 1), instead of a static centre hole.
- **Q6 (changed)** Saola writes the system `color-scheme` in 2.0, through
  `saola-appearance` (dconf over zbus; new task T21). The zvariant `gvariant`
  feature it needs still awaits approval.
- **Q8 (changed)** A separate `dialog_title` type role: Classic 24 px (v1), Index
  24 px (proposed).
- **Q9 (changed)** The lock-screen rest scrim is raised so the clock clears 3:1 on any
  wallpaper (proposed flat alphas: Classic 0.45, Index light 0.40, Index dark 0.55).
- **Q10 (changed)** `saola-appearance` starts at 2.0.0.
- **Q11 (approved)** All proposed values, listed in spec section 10, are approved as
  listed, with two outcomes. **V39:** Classic paper `text.tertiary` and `placeholder`
  rise from ink 0.56 to 0.57, because 0.56 is 4.54:1 on `surface.base` but only 4.46:1
  on `surface.sunken`, below rule A1's 4.5:1. **V33:** the Classic dark terminal
  selection stays v1 terracotta `#C671394D` on purpose, the one place v1's terracotta
  survives. These values had no design source; the owner approved them on 2026-12-19.
- Index light `category.c1` is `#AD5438`, the value nodetwo.io ships in
  `src/styles/site.css`, not the mockup's `#B5583A`.
- Rewriting the `CLAUDE.md` rule "three colours, never a fourth" into the spec's role
  vocabulary is approved; T1 makes the edit.
- Releases from `dev` are held until the 2.0 release (T19, #67). Until then urgent 0.x
  fixes and requests a consumer needs sooner take a hotfix lane off `main`, and `main`
  is merged back into `dev` with a merge commit after each one.
- The 2.0.0 release keeps waiting on T15 (recording the nodetwo.io token file path).

## Contrast is advisory (2026-12-19)

The owner decided that contrast, colours and similar choices belong to the theme
author. The rules A1 to A14 stay as code in `saola-tokens::rules`, but they are
advisory: a theme that fails one loads with a warning that names the rule and the
measured contrast, and is never refused. This applies to every theme, **including the
built-in Index and Classic**. Their signed-off values (Q3 `#A85A28`, V39 0.57, the
lock-screen scrim alphas) stay as the authors' choices, and nothing enforces them.
Saola fixes role names, sizes and behaviour. The owner declined two alternatives:
built-in themes still having to pass every rule, and reopening Q3 and V39. Recorded on
issue #48; task #72 amended the spec, and T7 (#55) now reports warnings.

## Control hover and press derive by compositing (2026-12-19)

Spec section 3.1 first derived `control.rest_hover` as `fill.subtle` laid over
`control.rest` when the rest fill is opaque, and as plain `fill.subtle` when it is not
(`rest_pressed` the same with `fill.default`). Over a translucent rest that made a
control hover weaker than it rests: Classic `ink-window` (rest ivory 0.12) would hover
at ivory 0.07 and press at 0.12, and Classic `paper` (rest ink 0.08) at ink 0.04 and
0.08. The owner accepted the resolver's rule instead: the fill step is always laid over
the rest fill with `Color::over`. Over `none` this equals the old rule, and over any
translucent rest it reads stronger than rest. It does not reproduce v1's exact alphas
(v1 stepped up its ladder: 0.16 and 0.16 on ink windows, 0.14 and 0.14 on paper), so
Classic writes `rest_hover` and `rest_pressed` explicitly in all three grounds. The
alternative "step to the next fill on the ladder" was not taken. Recorded on PR #80
(task #52), which amended the spec.

## Consequences

- Every `saola-theme` helper changes signature from `(&Theme, Surface[, Chrome])` to
  `(&Theme, Chrome)`. The single `Box::leak` stays in `convert.rs` behind an interner.
- The `CLAUDE.md` Boundaries line "No zbus in this repo" is superseded for
  `saola-appearance`.
- Reaching 2.0.0 needs `release-plz set-version` (pre-1.0 breaking changes only bump
  the minor), developed on the permanent `dev` integration branch (issue #69); `main` serves 0.x
  until the release PR that carries v2 merges.
  `saola-appearance` gets its first tag at a hand-set 2.0.0.
- Several v1 values fail WCAG minimums at desktop text sizes (Classic paper tertiary,
  placeholders, checkbox rings, terminal blue, ivory on terracotta, the clock over the
  lock rest scrim); v2 corrects them.

## Revisit when

- The portal's `contrast` key should drive a high-contrast mode.
- iced grows letter-spacing or outset borders (Index tracking and the offset focus
  ring become drawable directly).
