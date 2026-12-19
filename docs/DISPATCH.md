# Dispatch

Repo-specific settings for running the board on saola-theme. The loop, the
task and release lifecycle, the ready queue and concurrency belong to the
github-orchestrator, github-issues and github-pullrequests skills; this file
holds only the facts that differ per repo.

## Board

-   Owner: JorDunn
-   Project: 2
-   Repo: JorDunn/saola-theme

The "Saola" user Project (<https://github.com/users/JorDunn/projects/2>)
spans several Saola repos. Never create a second project. The owner is a
personal account in legacy mode: epics and bugs are the `epic` and `bug`
labels, not issue types.

## Branches

-   Integration: dev
-   Release: main
-   Release merge: confirm

## Gate

-   Read first: CLAUDE.md

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build -p saola-theme --example gallery
cargo tree -p saola-tokens -e normal   # must show only serde, toml and thiserror
```

## Labels

| Label          | Meaning                                                                                   |
| -------------- | ----------------------------------------------------------------------------------------- |
| `lock:tokens`  | Changes a token struct, `Theme::saola()` or `themes/saola.toml`.                          |
| `lock:icons`   | Changes the `Icon` enum or its assets.                                                    |
| `area:tokens`  | Token structs, `Theme::saola()`, TOML I/O. Informational.                                 |
| `area:style`   | iced style helpers and widgets. Informational.                                            |
| `area:icons`   | `Icon` enum and glyph assets. Informational.                                              |
| `area:gallery` | Gallery example and specimens. Informational.                                             |
| `area:docs`    | Documentation and style guide. Informational.                                             |
| `area:export`  | Exporter crates. Informational.                                                           |
| `area:ci`      | CI, release rig, repo workflow. Informational.                                            |

`themes/saola.toml` is regenerated whole from `Theme::saola()`, so two
branches that each add a token always conflict there. That is what
`lock:tokens` prevents.

## Needs human

-   a fourth colour, or any new style-guide exception;
-   a new dependency in any crate, and any GUI dependency in `saola-tokens`;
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
check becomes a `bug` issue described in words.

## Sibling repos

| Repo                  | Path                      | Worked by     |
| --------------------- | ------------------------- | ------------- |
| `JorDunn/saola-files` | `~/Developer/saola-files` | `saola-files` |

## Release notes

-   Consumers pin saola-theme by release tag, so a change reaches them when
    its tag exists. `theme-request` issues still close at merge (`Closes
    #n`); the release comments the tag on the epic as usual.
-   release-plz runs only on `main`, in `git_only` mode: versions come from
    git tags, not crates.io. Config is `release-plz.toml`; the workflow is
    `.github/workflows/release-plz.yml`. Never bump a version or edit a
    `CHANGELOG.md` by hand.
-   release-plz runs `cargo package --workspace` at the last tag, so every
    workspace path dependency must carry a `version` next to its `path`. A
    path-only dependency poisons the next tag and breaks every later
    release-pr run (commit 957ee68).
-   The release sequence: Jordan merges the `dev` → `main` release PR with a
    merge commit. Each push to `main` then makes release-plz open or update
    its `chore: release` PR on `main` (per-crate version bumps and
    changelog entries; never edit it by hand). The dispatcher squash-merges
    that PR once its required checks are green, confirms the new tags with
    `git fetch --tags origin`, and then levels `dev` with `main`.
-   If a release changed no crate (docs or CI only), release-plz opens no
    `chore: release` PR and no tag is coming; level `dev` with `main` and
    stop there.
