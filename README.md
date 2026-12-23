# saola-theme

The design system for **Saola**, a Linux desktop environment written in Rust.

This is the one place the Saola look is defined. The panel, greeter, launcher, and
notifications all pull their colors, typography, shapes, and widget styles from here —
so the whole desktop stays a single coherent thing instead of a collection of apps that
happen to ship together.

<!-- screenshot: gallery, Widgets page, shell chrome -->

## The look

Saola's look is a theme. A theme is one TOML file. It sets the colors, the type, the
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

You pick the theme and mode in `~/.config/saola/theme.toml`:

```toml
schema = 2
theme = "index"   # "index", "classic" or the id of your own theme
mode = "auto"     # "auto", "light" or "dark"
```

The [style guide](design/SAOLA-STYLE-GUIDE.md) holds the design rules. The
[v2 spec](docs/saola-v2/SPEC.md) holds the technical design. The built-in themes are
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

- **`saola-tokens`**: the design tokens and theme files as pure data (serde and TOML, no
  GUI dependencies).
- **`saola-appearance`**: watches `theme.toml`, the active theme file and the system
  appearance, and hands out resolved themes.
- **`saola-theme`**: style helpers for [iced](https://iced.rs) 0.14. This is what Saola
  apps import.
- **`saola-export-alacritty`**: prints an Alacritty `colors.*` config for a theme and mode.

## Use it

Pin a release tag:

```toml
[dependencies]
iced = "0.14"
saola-theme = { git = "https://github.com/JorDunn/saola-theme", tag = "saola-theme-v2.0.0", version = "2.0.0", features = ["live"] }
```

```rust
use iced::widget::button;
use saola_theme::tokens::Mode;
use saola_theme::{style, Chrome, Theme};

let theme = Theme::index(Mode::Dark);
let wifi: iced::widget::Button<'_, ()> =
    button("Wi-Fi").style(style::button::rest(&theme, Chrome::Shell));
```

Every style helper takes the theme and the chrome context it renders in. The API docs
cover the rest.

The `live` feature adds `saola_theme::live`. Take the first theme from `live::initial()`
and follow `live::subscription()`. The app then restyles without a restart. `live` also
turns on iced's `tokio` feature, so iced's default executor is the Tokio one. An app that
sets its own executor has to use a Tokio one.

If your app depends on `saola-appearance` directly and keeps the `linux-theme-detection`
feature of iced or of `iced_layershell` (both on by default), turn on iced's `tokio`
feature yourself:

```toml
iced = { version = "0.14", features = ["tokio"] }
```

`saola-appearance` turns on zbus's `tokio` feature for the whole build, including the zbus
that iced and `iced_layershell` use to read the color scheme at start. Without a Tokio
runtime the app panics with "there is no reactor running".

## Versions

Apps pin a release tag and move it when they choose. From 2.0, `saola-theme` and
`saola-tokens` follow semantic versioning: removing or renaming a role or a helper is a
major release.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in this work by you, as defined in the Apache-2.0 license, shall
be dual licensed as above, without any additional terms or conditions.
