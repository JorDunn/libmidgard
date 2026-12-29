# Dispatch

Repo-specific settings for running the board on libmidgard. The loop, the
task and release lifecycle, the ready queue and concurrency belong to the
github-orchestrator, github-issues and github-pullrequests skills; this file
holds only the facts that differ per repo.

## Board

-   Owner: MidgardDesktop
-   Project: 1
-   Repo: MidgardDesktop/libmidgard
-   Waiting: #74

The "Saola" organization Project (<https://github.com/orgs/MidgardDesktop/projects/1>)
spans several Midgard repos. Never create a second project. Every issue has
an issue type (`Epic`, `Task`, `Bug`, `Decision` or `Feature`); the old `epic`
and `bug` labels stay only on closed issues.

## Branches

-   Integration: dev
-   Release: main
-   Release merge: confirm

## Gate

-   Read first: CLAUDE.md

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p libmidgard -- -D warnings   # the library without the `live` feature
cargo clippy -p midgard-config -- -D warnings   # the crate without its features
cargo clippy -p midgard-config --features state -- -D warnings   # `state` without `watch`
cargo clippy -p midgard-config --features write -- -D warnings   # `write` alone
cargo test --workspace
cargo build -p libmidgard --example gallery
cargo tree -p midgard-theme -e normal   # must show only serde, toml and thiserror
cargo tree -p midgard-config -e normal   # must show no iced, inotify, tokio, SQLite or toml_edit
```

## Labels

| Label          | Meaning                                                                                   |
| -------------- | ----------------------------------------------------------------------------------------- |
| `lock:tokens`  | Changes a token struct or a theme file (`crates/midgard-theme/themes/*.toml`).            |
| `lock:icons`   | Changes the `Icon` enum or its assets.                                                    |
| `area:tokens`  | Token structs, TOML I/O. Informational.                                                   |
| `area:style`   | iced style helpers and widgets. Informational.                                            |
| `area:icons`   | `Icon` enum and glyph assets. Informational.                                              |
| `area:gallery` | Gallery example and specimens. Informational.                                             |
| `area:docs`    | Documentation and style guide. Informational.                                             |
| `area:export`  | Exporters (`midgard_theme::export`). Informational.                                       |
| `area:ci`      | CI, release rig, repo workflow. Informational.                                            |

Two branches that each add a token touch the same token structs and the
same theme files, so they conflict. That is what
`lock:tokens` prevents.

## Needs human

-   a fourth colour, or any new style-guide exception;
-   a new dependency in any crate, and any GUI dependency in `midgard-theme`;
-   any change to the "Design language" or "Boundaries" sections of
    `CLAUDE.md`.
-   content: a token value with no design source.

## Post-merge checks

After every merge that adds or changes a gallery specimen, run
`cargo run --example gallery` on an up-to-date `dev` (it needs a Wayland or
X11 session) and look at the PR's specimens on both surfaces. Screenshots
stay in the local scratchpad; never attach them to GitHub (public repo).
Comment a worded result on the closed issue. If no graphical session is
available, say so in that comment instead of skipping silently. A failed
check becomes an issue of type `Bug`, described in words.

## Procedures

### One task in flight

Board runs in this repo keep at most one task in flight, from claim to
merge (decided 2026-12-19): run the ready queue with `--slots 1`
(`ready_queue.py --json --slots 1`) for every queue read, and spawn one
implement agent at a time. Review and fix agents ride inside that task's
slot as usual.

### Hotfix lane

This lane is for an urgent fix to the released version, or a `theme-request`
a consumer cannot wait for, when `dev` holds work that is not ready to
release. The main session works it by hand; the board loop never dispatches
it.

1.  The issue body carries the line `Hotfix lane: yes`, and the issue stays
    in `Backlog` so the ready queue never returns it. When work starts, the
    main session assigns itself and sets `In Progress`.
2.  Cut `hotfix/<issue>-<slug>` from `origin/main`. Run the gate as usual.
3.  Open a PR into `main`. Its title is the Conventional Commit and its body
    says `Closes #<n>`. Squash-merge it on green.
4.  release-plz opens or updates its `chore: release` PR on `main`;
    squash-merge it on green and confirm the tags with
    `git fetch --tags origin`.
5.  Level `dev` with `main` (Release notes, "Levelling `dev`").

## Sibling repos

| Repo                  | Path                      | Worked by     |
| --------------------- | ------------------------- | ------------- |
| `MidgardDesktop/skidbladnir` | `~/Developer/saola-files` | `saola-files` |

## Release notes

-   Consumers pin libmidgard by release tag, so a change reaches them when
    its tag exists. `theme-request` issues close at merge (`Closes #n`),
    before the change ships. A request a consumer cannot wait for, while
    `dev` is not ready to release, goes through the hotfix lane
    (Procedures).
-   release-plz runs only on `main`, in `git_only` mode: versions come from
    git tags, not crates.io. Config is `release-plz.toml`; the workflow is
    `.github/workflows/release-plz.yml`. Never bump a version or edit a
    `CHANGELOG.md` by hand.
-   **Versions.** `libmidgard`, `midgard-theme` and `midgard-config` share
    one version (`version_group` in `release-plz.toml`), so an app can pin
    them to one tag. A change to any one releases all three at the highest
    level: from 2.1.0, `fix:` gives 2.1.1, `feat:` 2.2.0 and a breaking
    change (the settings API included) 3.0.0, for all three crates and tags.
    Every tag covers the whole repo, so one tag serves every crate.
-   **Changelogs.** Each crate lists its own commits, and `libmidgard` also
    lists the `midgard-theme` ones (`changelog_include`). A crate that only
    follows the others gets the new version and tag with no changelog
    section. A commit of a type the changelog skips (`docs:`, `chore:`) that
    changes a crate's files still gives all three a patch.
-   The theme files are real files in `crates/midgard-theme/themes/`
    (`themes/` at the root is a symlink to it), so a change to one is
    released. Keep them there: release-plz picks commits by crate folder and
    does not follow symlinks.
-   Tags are cut only when a `chore: release` PR merges (`release_always =
    false`). The first release of a new crate goes through that PR too: it
    keeps the version in the crate's `Cargo.toml` and gets its changelog.
-   release-plz runs `cargo package --workspace` at the last tag, so every
    workspace path dependency must carry a `version` next to its `path`. A
    path-only dependency poisons the next tag and breaks every later
    release-pr run (commit 957ee68). The one exception is the
    dev-dependency of `libmidgard` and of `midgard-config` on itself, which
    deliberately has no `version`: cargo drops it from the packaged
    manifest.
-   The release sequence: Jordan merges the `dev` → `main` release PR with a
    merge commit. Each push to `main` then makes release-plz open or update
    its `chore: release` PR on `main` (version bumps and changelog
    entries; never edit it by hand). The dispatcher squash-merges
    that PR once its required checks are green, confirms the new tags with
    `git fetch --tags origin`, and then levels `dev` with `main`
    ("Levelling `dev`", below).
-   If a release changed no crate (docs or CI only), release-plz opens no
    `chore: release` PR and no tag is coming; level `dev` with `main` and
    stop there.
-   **Levelling `dev`.** `dev`'s ruleset refuses a direct ref fast-forward
    (HTTP 422, "Changes must be made through a pull request"). Instead, cut
    `sync/main-into-dev-<date>` at `main`'s head, open a PR from it into
    `dev`, and merge it with a merge commit, never a squash, so that `dev`
    keeps `main`'s history and the next `dev` → `main` merge stays clean.
-   **A missing tag or release.** Only Jordan deletes a tag or a release, or
    creates a release by hand. If the `release` job fails, rerun it
    (`gh run rerun <run-id> --failed`): it skips a tag that exists and
    creates the missing one. It must be the run of the merged `chore:
    release` PR: a later push to `main` creates no tag. A rerun does not
    create a release for a tag that already exists.
