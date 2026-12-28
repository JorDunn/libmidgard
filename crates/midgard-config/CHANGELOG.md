# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2.7.0](https://github.com/MidgardDesktop/libmidgard/compare/midgard-config-v2.6.0...midgard-config-v2.7.0) - 2026-12-28

### Added

- clear the system color scheme on a switch to automatic mode ([#293](https://github.com/MidgardDesktop/libmidgard/pull/293))

## [2.6.0](https://github.com/JorDunn/libmidgard/compare/midgard-config-v2.5.0...midgard-config-v2.6.0) - 2026-12-27

### Added

- *(config)* let a user choose a separate login screen image ([#279](https://github.com/JorDunn/libmidgard/pull/279))
- *(config)* save a user's own theme files ([#268](https://github.com/JorDunn/libmidgard/pull/268))
- *(config)* add shared tables for the niri settings ([#270](https://github.com/JorDunn/libmidgard/pull/270))
- *(config)* let an app save the chosen theme, mode and motion setting ([#259](https://github.com/JorDunn/libmidgard/pull/259))
- *(config)* let an app save values to the shared settings file ([#258](https://github.com/JorDunn/libmidgard/pull/258))

### Fixed

- *(config)* find a system file link in a folder that cannot be listed ([#281](https://github.com/JorDunn/libmidgard/pull/281))
- *(config)* refuse a save that would change a system file through a link ([#277](https://github.com/JorDunn/libmidgard/pull/277))
- refuse a theme with numbers that would crash an app ([#260](https://github.com/JorDunn/libmidgard/pull/260))
- mend small faults in the widgets and the wallpaper setting ([#274](https://github.com/JorDunn/libmidgard/pull/274))

## [2.5.0](https://github.com/JorDunn/libmidgard/compare/midgard-config-v2.4.1...midgard-config-v2.5.0) - 2026-12-26

### Added

- *(config)* add a shared wallpaper setting for every app ([#249](https://github.com/JorDunn/libmidgard/pull/249))

## [2.2.0](https://github.com/JorDunn/libmidgard/compare/midgard-config-v2.1.0...midgard-config-v2.2.0) - 2026-12-25

### Fixed

- *(midgard-config)* report a moved damaged database after a crash ([#196](https://github.com/JorDunn/libmidgard/pull/196))

## [2.1.0](https://github.com/JorDunn/libmidgard/releases/tag/midgard-config-v2.1.0) - 2026-12-24

### Added

- *(midgard-config)* give an app its own SQLite database for saved state ([#176](https://github.com/JorDunn/libmidgard/pull/176))
- *(midgard-config)* read every app's settings from one config.toml ([#172](https://github.com/JorDunn/libmidgard/pull/172))

### Fixed

- *(midgard-config)* notice a config folder made again while in use ([#185](https://github.com/JorDunn/libmidgard/pull/185))
- *(midgard-config)* do not report a half-saved file while following it ([#184](https://github.com/JorDunn/libmidgard/pull/184))
