<!--
The PR title is the Conventional Commit, e.g. `feat: add the split divider style`.
It becomes the squash commit and the changelog line; CI checks it.
A `BREAKING CHANGE:` footer goes at the end of this body.

Use `Closes #<n>` for every task, `theme-request` issues included.
-->

Closes #

## What and why

## Validation

- [ ] `cargo fmt --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo clippy -p libmidgard -- -D warnings`
- [ ] `cargo clippy -p midgard-config -- -D warnings`
- [ ] `cargo clippy -p midgard-config --features state -- -D warnings`
- [ ] `cargo test --workspace`
- [ ] `cargo build -p libmidgard --example gallery`
- [ ] `cargo tree -p midgard-theme -e normal` shows only serde/toml/thiserror
- [ ] `cargo tree -p midgard-config -e normal` shows no iced, inotify, tokio or SQLite

## Visual check (run by the orchestrator after merge)

<!-- Gallery specimens to look at, on both surfaces. Worded results only; screenshots stay local. -->

## Notes for the next task

<!-- New public API (paths and signatures), token names, and anything a consumer must do on the tag bump. -->
