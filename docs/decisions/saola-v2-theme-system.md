# Decision: Saola v2 is a theme system with light and dark modes

**Date:** 2026-12-12
**Status:** accepted in outline by the owner; details proposed in
[`docs/saola-v2/SPEC.md`](../saola-v2/SPEC.md), open questions Q1 to Q11 pending.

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
  names, layout sizes, accessibility rules and behaviour.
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
   This keeps `saola-tokens` pure and lets non-GUI consumers follow the theme.
2. **Theme files are the source of truth.** The built-ins are TOML embedded with
   `include_str!`; `design/saola-tokens.json` and the JSON → Rust → TOML chain retire.
3. **A theme is grounds plus a mode map.** Each mode maps the shell and window
   contexts to named grounds, so Classic light is exactly v1's default and Classic
   dark is v1's ink-window preference.
4. **Accessibility is enforced at load.** A theme that breaks a hard contrast rule is
   refused and the previous theme stays; reduced motion is applied by the resolver.
5. **Index interaction is monochrome**, and Classic's terracotta darkens to `#A85A28`
   because `#C67139` under ivory labels is 3.57:1 (both pending owner answers).

## Consequences

- Every `saola-theme` helper changes signature from `(&Theme, Surface[, Chrome])` to
  `(&Theme, Chrome)`. The single `Box::leak` stays in `convert.rs` behind an interner.
- The `CLAUDE.md` Boundaries line "No zbus in this repo" is superseded for
  `saola-appearance`.
- Reaching 2.0.0 needs `release-plz set-version` (pre-1.0 breaking changes only bump
  the minor), developed on a `v2` integration branch so `main` keeps serving 0.x.
- Several v1 values fail WCAG minimums at desktop text sizes (Classic paper tertiary,
  placeholders, checkbox rings, terminal blue, ivory on terracotta); v2 corrects them.

## Revisit when

- The portal's `contrast` key should drive a high-contrast mode.
- iced grows letter-spacing or outset borders (Index tracking and the offset focus
  ring become drawable directly).
