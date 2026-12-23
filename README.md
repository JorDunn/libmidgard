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
[`themes/index.toml`](themes/index.toml) and [`themes/classic.toml`](themes/classic.toml).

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
  Alacritty `colors.*` config for a theme and mode, and `midgard-theme export ghostty`
  prints a [Ghostty theme file](#ghostty-colors).
- **`libmidgard`**: style helpers for [iced](https://iced.rs) 0.14. This is what Midgard
  apps import. Its `live` feature watches `theme.toml`, the active theme file and the
  system appearance, hands out resolved themes, and writes the system color scheme.

## Use it

Pin a release tag:

```toml
[dependencies]
iced = "0.14"
libmidgard = { git = "https://github.com/JorDunn/libmidgard", tag = "libmidgard-v2.0.0", version = "2.0.0", features = ["live"] }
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
and follow `live::subscription()`. The app then restyles without a restart. `live` also
turns on iced's `tokio` feature, so iced's default executor is the Tokio one. An app that
sets its own executor has to use a Tokio one.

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
for example `/usr/share/midgard/themes`. The API also changed in 2.0: the
[migration guide](docs/midgard-v2/SPEC.md#8-app-migration-guide) has the steps.

## Versions

Apps pin a release tag and move it when they choose. From 2.0, `libmidgard` and
`midgard-theme` follow semantic versioning: removing or renaming a role or a helper is a
major release.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in this work by you, as defined in the Apache-2.0 license, shall
be dual licensed as above, without any additional terms or conditions.
