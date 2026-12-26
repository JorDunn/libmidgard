# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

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
