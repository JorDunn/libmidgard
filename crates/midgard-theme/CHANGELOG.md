# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2.7.0](https://github.com/MidgardDesktop/libmidgard/compare/midgard-theme-v2.6.0...midgard-theme-v2.7.0) - 2026-12-28

### Added

- add sizes for a toggle and a form field ([#306](https://github.com/MidgardDesktop/libmidgard/pull/306))

## [2.6.0](https://github.com/JorDunn/libmidgard/compare/midgard-theme-v2.5.0...midgard-theme-v2.6.0) - 2026-12-27

### Added

- *(config)* save a user's own theme files ([#268](https://github.com/JorDunn/libmidgard/pull/268))
- list the search folders for page files and plugins ([#271](https://github.com/JorDunn/libmidgard/pull/271))

### Fixed

- refuse a theme with numbers that would crash an app ([#260](https://github.com/JorDunn/libmidgard/pull/260))

## [2.5.0](https://github.com/JorDunn/libmidgard/compare/midgard-theme-v2.4.1...midgard-theme-v2.5.0) - 2026-12-26

### Added

- *(config)* add a shared wallpaper setting for every app ([#249](https://github.com/JorDunn/libmidgard/pull/249))

## [2.4.1](https://github.com/JorDunn/libmidgard/compare/midgard-theme-v2.4.0...midgard-theme-v2.4.1) - 2026-12-25

### Fixed

- keep avatar photos in their slot and limit text sizes to 200 px ([#229](https://github.com/JorDunn/libmidgard/pull/229))

## [2.4.0](https://github.com/JorDunn/libmidgard/compare/midgard-theme-v2.3.0...midgard-theme-v2.4.0) - 2026-12-25

### Added

- add the braid values and a bolder mark for the panel ([#220](https://github.com/JorDunn/libmidgard/pull/220))

### Fixed

- refuse unusable text sizes in themes and round avatar photos ([#223](https://github.com/JorDunn/libmidgard/pull/223))

## [2.3.0](https://github.com/JorDunn/libmidgard/compare/midgard-theme-v2.2.0...midgard-theme-v2.3.0) - 2026-12-25

### Added

- add status-colored looks for agent icons ([#215](https://github.com/JorDunn/libmidgard/pull/215))

## [2.2.0](https://github.com/JorDunn/libmidgard/compare/midgard-theme-v2.1.0...midgard-theme-v2.2.0) - 2026-12-25

### Added

- *(live)* restyle when an extended theme file is edited ([#194](https://github.com/JorDunn/libmidgard/pull/194))

## [2.1.0](https://github.com/JorDunn/libmidgard/compare/midgard-theme-v2.0.0...midgard-theme-v2.1.0) - 2026-12-24

### Added

- *(midgard-config)* give an app its own SQLite database for saved state ([#176](https://github.com/JorDunn/libmidgard/pull/176))

### Fixed

- *(midgard-theme)* release both crates when only a theme file changes ([#173](https://github.com/JorDunn/libmidgard/pull/173))

## [2.0.0](https://github.com/JorDunn/libmidgard/compare/saola-tokens-v0.10.0...midgard-theme-v2.0.0) - 2026-12-23

The desktop is now called Midgard and the API changed. To move from 0.x, follow the
[migration guide](https://github.com/JorDunn/libmidgard/blob/midgard-theme-v2.0.0/README.md#coming-from-0x).

### Added

- *(tokens)* embed the Index theme as a built-in ([#81](https://github.com/JorDunn/libmidgard/pull/81))
- *(tokens)* add config paths, theme catalog, selection and load with fallback ([#84](https://github.com/JorDunn/libmidgard/pull/84))
- *(tokens)* add the tab width bounds to Sizes ([#124](https://github.com/JorDunn/libmidgard/pull/124))
- *(tokens)* add the split view handle and minimum pane width to Sizes ([#126](https://github.com/JorDunn/libmidgard/pull/126))
- *(tokens)* add five zoom steps for file views to Sizes ([#128](https://github.com/JorDunn/libmidgard/pull/128))
- *(tokens)* add the tree indent size ([#129](https://github.com/JorDunn/libmidgard/pull/129))
- *(tokens)* add the docked panel default and minimum sizes ([#131](https://github.com/JorDunn/libmidgard/pull/131))
- *(terminal)* offer the terminal palette as iced colors ([#135](https://github.com/JorDunn/libmidgard/pull/135))
- *(midgard-theme)* export the terminal colors for Ghostty ([#149](https://github.com/JorDunn/libmidgard/pull/149))
- *(midgard-theme)* export the window look for niri ([#157](https://github.com/JorDunn/libmidgard/pull/157))
- *(midgard-theme)* export a prompt and a Claude Code status line for oh-my-posh ([#158](https://github.com/JorDunn/libmidgard/pull/158))

### Changed

- *(saola-tokens)* [**breaking**] parse v2 theme files with extends and palette references ([#79](https://github.com/JorDunn/libmidgard/pull/79))
- *(saola-tokens)* [**breaking**] resolve v2 theme files into a theme for one mode ([#80](https://github.com/JorDunn/libmidgard/pull/80))
- *(tokens)* [**breaking**] add the Classic theme and retire saola.toml ([#82](https://github.com/JorDunn/libmidgard/pull/82))
- *(tokens)* [**breaking**] add accessibility rules A1 to A14 as advisory warnings ([#83](https://github.com/JorDunn/libmidgard/pull/83))
- *(theme)* [**breaking**] migrate every style helper and widget to (&Theme, Chrome) ([#88](https://github.com/JorDunn/libmidgard/pull/88))
- *(export-alacritty)* [**breaking**] add --theme and --mode, read theme.toml by default ([#93](https://github.com/JorDunn/libmidgard/pull/93))
- *(tokens)* [**breaking**] remove the v1 token types ([#95](https://github.com/JorDunn/libmidgard/pull/95))
- *(widget)* [**breaking**] give power menu icons an 84 px target and a focus ring ([#113](https://github.com/JorDunn/libmidgard/pull/113))
- *(icons)* [**breaking**] draw icons at the theme's stroke width ([#119](https://github.com/JorDunn/libmidgard/pull/119))
- *(widget)* [**breaking**] shorten long status bar text and add a meter width ([#136](https://github.com/JorDunn/libmidgard/pull/136))
- *(saola-tokens)* [**breaking**] move the Alacritty exporter into saola-tokens ([#145](https://github.com/JorDunn/libmidgard/pull/145))
- [**breaking**] rename the library to libmidgard and midgard-theme ([#147](https://github.com/JorDunn/libmidgard/pull/147))

### Fixed

- *(tokens)* give the islands panel a 20 px side margin ([#111](https://github.com/JorDunn/libmidgard/pull/111))
- fill the tag icon dots and show the pressed Index launcher glyph ([#123](https://github.com/JorDunn/libmidgard/pull/123))

## [0.10.0](https://github.com/JorDunn/saola-theme/compare/saola-tokens-v0.9.1...saola-tokens-v0.10.0) - 2026-11-03

### Added

- add launcher grid tiles, touch sizes and the touch-edge spec

## [0.9.0](https://github.com/JorDunn/saola-theme/compare/saola-tokens-v0.8.0...saola-tokens-v0.9.0) - 2026-09-06

### Added

- add widget::bar_row_container and the notification_centre_card_gap token
- add avatar::placeholder and the sizes.avatar_glyph token

## [0.8.0](https://github.com/JorDunn/saola-theme/compare/saola-tokens-v0.7.0...saola-tokens-v0.8.0) - 2026-09-06

### Added

- *(saola-tokens)* add shell_edge_gap, frame and notification-centre rhythm tokens

## [0.7.0](https://github.com/JorDunn/saola-theme/compare/saola-tokens-v0.6.0...saola-tokens-v0.7.0) - 2026-08-14

### Changed

- *(saola-theme)* [**breaking**] window-vs-shell chrome context — rest recipes take Chrome

## [0.6.0](https://github.com/JorDunn/saola-theme/compare/saola-tokens-v0.5.0...saola-tokens-v0.6.0) - 2026-08-10

### Added

- dialog kit, toasts, breadcrumbs, progress, combo_box, editor, table

## [0.5.0](https://github.com/JorDunn/saola-theme/compare/saola-tokens-v0.4.0...saola-tokens-v0.5.0) - 2026-08-10

### Added

- add consumer-recon tokens — sizes, lock type sizes, line height, motion, paddings
- re-derive on-surface roles and scrims from a custom palette
- port saola-files feedback — inset/list_row/hairline helpers, hairline and window_sidebar tokens

### Changed

- [**breaking**] remove dead panel_pill_media and media_title_max_width tokens
- [**breaking**] widen Scrim with the lock_rest gradient and a canvas dim

## [0.4.0](https://github.com/JorDunn/saola-theme/compare/saola-tokens-v0.3.0...saola-tokens-v0.4.0) - 2026-08-02

### Added

- add session-status semaphore tokens and status_dot helper
- align column-strip dash with the islands concept

## [0.3.0](https://github.com/JorDunn/saola-theme/compare/saola-tokens-v0.2.0...saola-tokens-v0.3.0) - 2026-07-26

### Added

- add ledger bar tokens, weighted font helpers, and bar_pill container

### Fixed

- *(tokens)* make terminal selection terracotta at 30%

## [0.2.0](https://github.com/JorDunn/saola-theme/compare/saola-tokens-v0.1.0...saola-tokens-v0.2.0) - 2026-07-26

### Added

- minimap dash + popover containers, muted button, panel geometry tokens

## [0.1.0](https://github.com/JorDunn/saola-theme/releases/tag/saola-tokens-v0.1.0) - 2026-07-26

### Added

- Saola design system v0.1 — tokens, iced styles, gallery
