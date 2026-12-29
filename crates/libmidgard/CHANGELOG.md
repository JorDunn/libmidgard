# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2.7.1](https://github.com/MidgardDesktop/libmidgard/compare/libmidgard-v2.7.0...libmidgard-v2.7.1) - 2026-12-29

### Fixed

- *(style)* remove the see-through edge on surfaces with no outline ([#336](https://github.com/MidgardDesktop/libmidgard/pull/336))
- *(avatar)* skip a named pipe at the avatar path instead of hanging ([#334](https://github.com/MidgardDesktop/libmidgard/pull/334))
- *(widget)* stop a click on a disabled field reaching the layer under it ([#333](https://github.com/MidgardDesktop/libmidgard/pull/333))

## [2.7.0](https://github.com/MidgardDesktop/libmidgard/compare/libmidgard-v2.6.0...libmidgard-v2.7.0) - 2026-12-28

### Added

- add a text field for forms ([#312](https://github.com/MidgardDesktop/libmidgard/pull/312))
- *(icon)* add a minus icon ([#311](https://github.com/MidgardDesktop/libmidgard/pull/311))
- let a settings group go without a title and show a help text ([#310](https://github.com/MidgardDesktop/libmidgard/pull/310))
- add a pick list that opens with the keyboard ([#308](https://github.com/MidgardDesktop/libmidgard/pull/308))
- add sizes for a toggle and a form field ([#306](https://github.com/MidgardDesktop/libmidgard/pull/306))
- clear the system color scheme on a switch to automatic mode ([#293](https://github.com/MidgardDesktop/libmidgard/pull/293))

### Fixed

- *(widget)* keep the focus off a disabled search field ([#318](https://github.com/MidgardDesktop/libmidgard/pull/318))
- *(widget)* hold letter keys in pick lists and close pickers on Shift+Tab ([#316](https://github.com/MidgardDesktop/libmidgard/pull/316))
- keep comments in theme.toml when the gallery saves a choice ([#290](https://github.com/MidgardDesktop/libmidgard/pull/290))
- show the focus ring on filled controls in Classic ([#289](https://github.com/MidgardDesktop/libmidgard/pull/289))

## [2.6.0](https://github.com/JorDunn/libmidgard/compare/libmidgard-v2.5.0...libmidgard-v2.6.0) - 2026-12-27

### Added

- *(config)* save a user's own theme files ([#268](https://github.com/JorDunn/libmidgard/pull/268))
- reach the window close button and search clear button by keyboard ([#272](https://github.com/JorDunn/libmidgard/pull/272))
- add a banner for a message inside a page ([#267](https://github.com/JorDunn/libmidgard/pull/267))
- add an image thumbnail with loading and failed states ([#266](https://github.com/JorDunn/libmidgard/pull/266))
- add a font picker that lists installed fonts ([#265](https://github.com/JorDunn/libmidgard/pull/265))
- add a color picker for theme colors ([#263](https://github.com/JorDunn/libmidgard/pull/263))
- add a settings row with a label and a control ([#262](https://github.com/JorDunn/libmidgard/pull/262))
- add a top scrim that keeps power icons visible over any wallpaper ([#261](https://github.com/JorDunn/libmidgard/pull/261))
- *(config)* let an app save the chosen theme, mode and motion setting ([#259](https://github.com/JorDunn/libmidgard/pull/259))
- list the search folders for page files and plugins ([#271](https://github.com/JorDunn/libmidgard/pull/271))

### Fixed

- *(config)* find a system file link in a folder that cannot be listed ([#281](https://github.com/JorDunn/libmidgard/pull/281))
- refuse a theme with numbers that would crash an app ([#260](https://github.com/JorDunn/libmidgard/pull/260))
- mend small faults in the widgets and the wallpaper setting ([#274](https://github.com/JorDunn/libmidgard/pull/274))
- remove the bands in the color picker's area on the GPU renderer ([#273](https://github.com/JorDunn/libmidgard/pull/273))

## [2.5.0](https://github.com/JorDunn/libmidgard/compare/libmidgard-v2.4.1...libmidgard-v2.5.0) - 2026-12-26

### Added

- add a sidebar list for page navigation ([#252](https://github.com/JorDunn/libmidgard/pull/252))
- *(config)* add a shared wallpaper setting for every app ([#249](https://github.com/JorDunn/libmidgard/pull/249))

## [2.4.1](https://github.com/JorDunn/libmidgard/compare/libmidgard-v2.4.0...libmidgard-v2.4.1) - 2026-12-25

### Fixed

- keep avatar photos in their slot and limit text sizes to 200 px ([#229](https://github.com/JorDunn/libmidgard/pull/229))

## [2.4.0](https://github.com/JorDunn/libmidgard/compare/libmidgard-v2.3.0...libmidgard-v2.4.0) - 2026-12-25

### Added

- add the braid values and a bolder mark for the panel ([#220](https://github.com/JorDunn/libmidgard/pull/220))

### Fixed

- refuse unusable text sizes in themes and round avatar photos ([#223](https://github.com/JorDunn/libmidgard/pull/223))

## [2.3.0](https://github.com/JorDunn/libmidgard/compare/libmidgard-v2.2.0...libmidgard-v2.3.0) - 2026-12-25

### Added

- add status-colored looks for agent icons ([#215](https://github.com/JorDunn/libmidgard/pull/215))

## [2.2.0](https://github.com/JorDunn/libmidgard/compare/libmidgard-v2.1.0...libmidgard-v2.2.0) - 2026-12-25

### Added

- *(live)* restyle when an extended theme file is edited ([#194](https://github.com/JorDunn/libmidgard/pull/194))

### Fixed

- *(live)* keep the theme while theme.toml is being saved ([#195](https://github.com/JorDunn/libmidgard/pull/195))
- *(live)* apply a theme change made while an app starts ([#193](https://github.com/JorDunn/libmidgard/pull/193))

## [2.1.0](https://github.com/JorDunn/libmidgard/compare/libmidgard-v2.0.0...libmidgard-v2.1.0) - 2026-12-24

### Added

- *(midgard-config)* give an app its own SQLite database for saved state ([#176](https://github.com/JorDunn/libmidgard/pull/176))

### Fixed

- *(live)* follow theme changes when the config folder is missing ([#177](https://github.com/JorDunn/libmidgard/pull/177))
- *(midgard-theme)* release both crates when only a theme file changes ([#173](https://github.com/JorDunn/libmidgard/pull/173))

## [2.0.0](https://github.com/JorDunn/libmidgard/compare/saola-theme-v0.20.1...libmidgard-v2.0.0) - 2026-12-23

The desktop is now called Midgard and the API changed. To move from 0.x, follow the
[migration guide](https://github.com/JorDunn/libmidgard/blob/libmidgard-v2.0.0/README.md#coming-from-0x).

### Added

- *(tokens)* embed the Index theme as a built-in ([#81](https://github.com/JorDunn/libmidgard/pull/81))
- *(tokens)* add config paths, theme catalog, selection and load with fallback ([#84](https://github.com/JorDunn/libmidgard/pull/84))
- *(theme)* intern font names and add the v2 theme conversion ([#85](https://github.com/JorDunn/libmidgard/pull/85))
- *(appearance)* add the saola-appearance crate for live theme changes ([#86](https://github.com/JorDunn/libmidgard/pull/86))
- *(appearance)* write the system color-scheme through dconf ([#89](https://github.com/JorDunn/libmidgard/pull/89))
- *(theme)* add indicator, section_heading, focus_frame and text::role helpers ([#91](https://github.com/JorDunn/libmidgard/pull/91))
- *(theme)* add the live feature for restyling on theme change ([#92](https://github.com/JorDunn/libmidgard/pull/92))
- *(gallery)* add theme and mode pickers, follow system and a matrix page ([#94](https://github.com/JorDunn/libmidgard/pull/94))
- *(motion)* fade toasts with the theme's own easing ([#115](https://github.com/JorDunn/libmidgard/pull/115))
- *(tokens)* add the tab width bounds to Sizes ([#124](https://github.com/JorDunn/libmidgard/pull/124))
- *(widget)* add a window tab bar with close and new-tab buttons ([#125](https://github.com/JorDunn/libmidgard/pull/125))
- *(tokens)* add the split view handle and minimum pane width to Sizes ([#126](https://github.com/JorDunn/libmidgard/pull/126))
- *(widget)* add a split view that dims the unfocused pane ([#127](https://github.com/JorDunn/libmidgard/pull/127))
- *(tokens)* add five zoom steps for file views to Sizes ([#128](https://github.com/JorDunn/libmidgard/pull/128))
- *(tokens)* add the tree indent size ([#129](https://github.com/JorDunn/libmidgard/pull/129))
- *(widget)* add a disclosure row for trees ([#130](https://github.com/JorDunn/libmidgard/pull/130))
- *(tokens)* add the docked panel default and minimum sizes ([#131](https://github.com/JorDunn/libmidgard/pull/131))
- *(widget)* add a docked panel for app windows ([#132](https://github.com/JorDunn/libmidgard/pull/132))
- *(terminal)* offer the terminal palette as iced colors ([#135](https://github.com/JorDunn/libmidgard/pull/135))
- *(midgard-theme)* export the terminal colors for Ghostty ([#149](https://github.com/JorDunn/libmidgard/pull/149))
- *(icon)* make a woven Mannaz rune the default mark and add three more ([#154](https://github.com/JorDunn/libmidgard/pull/154))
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
- *(saola-theme)* move saola-appearance into saola-theme behind the live feature ([#144](https://github.com/JorDunn/libmidgard/pull/144))
- *(saola-tokens)* [**breaking**] move the Alacritty exporter into saola-tokens ([#145](https://github.com/JorDunn/libmidgard/pull/145))
- [**breaking**] rename the library to libmidgard and midgard-theme ([#147](https://github.com/JorDunn/libmidgard/pull/147))

### Fixed

- *(gallery)* show urgent card, dialog and footer text on the shell ([#97](https://github.com/JorDunn/libmidgard/pull/97))
- *(tokens)* give the islands panel a 20 px side margin ([#111](https://github.com/JorDunn/libmidgard/pull/111))
- *(slider)* draw a square handle in the index theme ([#112](https://github.com/JorDunn/libmidgard/pull/112))
- *(marquee)* end a long title with an ellipsis under reduced motion ([#116](https://github.com/JorDunn/libmidgard/pull/116))
- *(indeterminate)* run the boot rule at 1800 ms with ease-in-out ([#117](https://github.com/JorDunn/libmidgard/pull/117))
- *(icons)* draw icons at the alpha of their color ([#118](https://github.com/JorDunn/libmidgard/pull/118))
- *(widget)* keep a menu label with line breaks to two lines ([#120](https://github.com/JorDunn/libmidgard/pull/120))
- fill the tag icon dots and show the pressed Index launcher glyph ([#123](https://github.com/JorDunn/libmidgard/pull/123))
- *(widget)* stop a squeezed docked panel from jumping during a drag ([#137](https://github.com/JorDunn/libmidgard/pull/137))
- *(saola-theme)* stop the gallery and apps using live from panicking at start ([#139](https://github.com/JorDunn/libmidgard/pull/139))

## [0.20.0](https://github.com/JorDunn/saola-theme/compare/saola-theme-v0.19.0...saola-theme-v0.20.0) - 2026-11-20

### Added

- add the search field widget ([#39](https://github.com/JorDunn/saola-theme/pull/39))

## [0.19.0](https://github.com/JorDunn/saola-theme/compare/saola-theme-v0.18.0...saola-theme-v0.19.0) - 2026-11-20

### Added

- add the window status bar and capacity meter ([#35](https://github.com/JorDunn/saola-theme/pull/35))

## [0.18.0](https://github.com/JorDunn/saola-theme/compare/saola-theme-v0.17.0...saola-theme-v0.18.0) - 2026-11-20

### Added

- add 41 Lucide glyphs for the saola-files backlog ([#36](https://github.com/JorDunn/saola-theme/pull/36))

## [0.17.0](https://github.com/JorDunn/saola-theme/compare/saola-theme-v0.16.0...saola-theme-v0.17.0) - 2026-11-03

### Added

- add launcher grid tiles, touch sizes and the touch-edge spec

## [0.16.0](https://github.com/JorDunn/saola-theme/compare/saola-theme-v0.15.0...saola-theme-v0.16.0) - 2026-09-07

### Added

- *(saola-theme)* add notification::icon_tile_colored for swatch toasts

## [0.15.0](https://github.com/JorDunn/saola-theme/compare/saola-theme-v0.14.0...saola-theme-v0.15.0) - 2026-09-06

### Added

- add widget::bar_row_container and the notification_centre_card_gap token
- add avatar::placeholder and the sizes.avatar_glyph token

## [0.14.0](https://github.com/JorDunn/saola-theme/compare/saola-theme-v0.13.0...saola-theme-v0.14.0) - 2026-09-06

### Added

- *(saola-theme)* add Power, RotateCw, Moon and UserRound icons for the greeter

### Changed

- *(saola-theme)* [**breaking**] bound the avatar file read in Avatar::resolve
- *(saola-theme)* [**breaking**] alpha-aware notification chrome, rest-span toast motion, faded pills

## [0.13.0](https://github.com/JorDunn/saola-theme/compare/saola-theme-v0.12.0...saola-theme-v0.13.0) - 2026-08-14

### Changed

- *(saola-theme)* [**breaking**] breadcrumb width budget — end-anchored scrollable trail
- *(saola-theme)* [**breaking**] window-vs-shell chrome context — rest recipes take Chrome

## [0.12.0](https://github.com/JorDunn/saola-theme/compare/saola-theme-v0.11.0...saola-theme-v0.12.0) - 2026-08-11

### Changed

- *(saola-theme)* [**breaking**] surface-generic window chrome — window(t, s) replaces paper_window

## [0.11.0](https://github.com/JorDunn/saola-theme/compare/saola-theme-v0.10.0...saola-theme-v0.11.0) - 2026-08-11

### Added

- *(saola-theme)* unit_budget — canonical px→width-unit calibration for §7 labels

## [0.10.0](https://github.com/JorDunn/saola-theme/compare/saola-theme-v0.9.0...saola-theme-v0.10.0) - 2026-08-11

### Changed

- *(saola-theme)* [**breaking**] width-aware truncate (UAX #11 East Asian Width)

## [0.9.0](https://github.com/JorDunn/saola-theme/compare/saola-theme-v0.8.0...saola-theme-v0.9.0) - 2026-08-11

### Added

- add overflow::truncate, the default text-overflow mode

## [0.8.0](https://github.com/JorDunn/saola-theme/compare/saola-theme-v0.7.0...saola-theme-v0.8.0) - 2026-08-10

### Added

- add segmented_row_icons, an icon-only segmented control

### Changed

- [**breaking**] accept owned String labels in breadcrumb via IntoFragment

## [0.7.0](https://github.com/JorDunn/saola-theme/compare/saola-theme-v0.6.0...saola-theme-v0.7.0) - 2026-08-10

### Added

- dialog kit, toasts, breadcrumbs, progress, combo_box, editor, table

### Fixed

- make text_input placeholder and icon legible on ink surfaces

## [0.6.0](https://github.com/JorDunn/saola-theme/compare/saola-theme-v0.5.0...saola-theme-v0.6.0) - 2026-08-10

### Added

- gallery specimens for the upstreamed helpers
- add the marquee widget — style guide §5's ping-pong sweep
- add the avatar composite — resolution, initials, and view
- add the motion module — fraction, toast_alpha, breath
- Clone style closures, ring helpers, and consumer-ported styles
- add opacity-scaling and scrim-gradient bridges to convert
- port saola-files feedback — inset/list_row/hairline helpers, hairline and window_sidebar tokens

### Changed

- unify ScrimKind and read selection-chrome values from tokens
- [**breaking**] remove dead panel_pill_media and media_title_max_width tokens

## [0.5.0](https://github.com/JorDunn/saola-theme/compare/saola-theme-v0.4.0...saola-theme-v0.5.0) - 2026-08-02

### Added

- add session-status semaphore tokens and status_dot helper
- align column-strip dash with the islands concept

## [0.4.0](https://github.com/JorDunn/saola-theme/compare/saola-theme-v0.3.0...saola-theme-v0.4.0) - 2026-07-26

### Added

- *(theme)* add radio, segmented, rejected input, and card/keycap/badge kit helpers

## [0.3.0](https://github.com/JorDunn/saola-theme/compare/saola-theme-v0.2.0...saola-theme-v0.3.0) - 2026-07-26

### Added

- add ledger bar tokens, weighted font helpers, and bar_pill container

## [0.2.0](https://github.com/JorDunn/saola-theme/compare/saola-theme-v0.1.0...saola-theme-v0.2.0) - 2026-07-26

### Added

- minimap dash + popover containers, muted button, panel geometry tokens

## [0.1.0](https://github.com/JorDunn/saola-theme/releases/tag/saola-theme-v0.1.0) - 2026-07-26

### Added

- Saola design system v0.1 — tokens, iced styles, gallery
