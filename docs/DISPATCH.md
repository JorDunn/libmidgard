# Dispatch

Repo-specific settings for running the board on libmidgard. The loop, the
task and release lifecycle, the ready queue and concurrency belong to the
github-orchestrator, github-issues and github-pullrequests skills; this file
holds only the facts that differ per repo.

## Board

-   Owner: JorDunn
-   Project: 2
-   Repo: JorDunn/libmidgard

The "Saola" user Project (<https://github.com/users/JorDunn/projects/2>)
spans several Midgard repos. Never create a second project. The owner is a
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
cargo clippy -p libmidgard -- -D warnings   # the library without the `live` feature
cargo test --workspace
cargo build -p libmidgard --example gallery
cargo tree -p midgard-theme -e normal   # must show only serde, toml and thiserror
```

## Labels

| Label          | Meaning                                                                                   |
| -------------- | ----------------------------------------------------------------------------------------- |
| `lock:tokens`  | Changes a token struct or a `themes/*.toml` file.                                         |
| `lock:icons`   | Changes the `Icon` enum or its assets.                                                    |
| `area:tokens`  | Token structs, TOML I/O. Informational.                                                   |
| `area:style`   | iced style helpers and widgets. Informational.                                            |
| `area:icons`   | `Icon` enum and glyph assets. Informational.                                              |
| `area:gallery` | Gallery example and specimens. Informational.                                             |
| `area:docs`    | Documentation and style guide. Informational.                                             |
| `area:export`  | Exporters (`midgard_theme::export`). Informational.                                       |
| `area:ci`      | CI, release rig, repo workflow. Informational.                                            |

Two branches that each add a token touch the same token structs and the
same `themes/*.toml` files, so they conflict. That is what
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
check becomes a `bug` issue described in words.

## Procedures

### One task in flight

Board runs in this repo keep at most one task in flight, from claim to
merge (decided 2026-12-19): run the ready queue with `--slots 1`
(`ready_queue.py --json --slots 1`) for every queue read, and spawn one
implement agent at a time. Review and fix agents ride inside that task's
slot as usual.

### Hotfix lane

For an urgent 0.x fix, or a `theme-request` a consumer needs before 2.0,
while `dev` releases are held (see Release notes). The main session works
this lane by hand; the board loop never dispatches it.

1.  The issue body carries the line `Hotfix lane: yes`, and the issue stays
    in `Backlog` so the ready queue never returns it. When work starts, the
    main session assigns itself and sets `In Progress`.
2.  Cut `hotfix/<issue>-<slug>` from `origin/main`. Run the gate as usual.
3.  Open a PR into `main`. Its title is the Conventional Commit and its body
    says `Closes #<n>`. Squash-merge it on green.
4.  release-plz opens or updates its `chore: release` PR on `main`;
    squash-merge it on green and confirm the tags with
    `git fetch --tags origin`.
5.  Bring `main` back into `dev`: open a PR from `main` (or from a
    `sync/main-into-dev-<date>` branch cut at `main`'s head) into `dev`, and
    merge it with a merge commit, never a squash, so `dev` keeps `main`'s
    history and the final `dev` → `main` merge stays clean. The `dev`
    ruleset allows merge commits for this.

### The 2.0 release

A one-time procedure (issue #67). It creates exactly two tags,
`midgard-theme-v2.0.0` and `libmidgard-v2.0.0`, on the merge commit of the
`dev` → `main` release PR.

Two facts about release-plz 0.5.0 set the order:

-   The `release` job runs on every push to `main` and tags any manifest
    version that has no tag. No tag exists yet under the new names, so
    `main` must receive version 2.0.0 and the changelog sections in the same
    push as the rename. A merge without them tags `libmidgard-v0.20.1` and
    `midgard-theme-v0.10.0` at once.
-   release-plz picks commits by folder, and the crates changed folders, so
    it cannot write the 2.0.0 changelog sections. The script in step 2 does.
    This is the one exception to "never edit a version or a `CHANGELOG.md`
    by hand".

Do not add `libmidgard-v0.x` or `midgard-theme-v0.x` baseline tags: the
`release-pr` job then fails with `cannot find package`.

Steps 1 to 4 are for the session that works #67. Step 5 is Jordan's.

1.  **Check the start state.** Every other blocker of #67 is closed, the push
    run on `dev` is green, and nothing else merges into `dev` until step 6.

    ```bash
    git fetch origin --tags
    git log --oneline origin/dev..origin/main           # expect nothing
    git tag -l 'libmidgard-v*' 'midgard-theme-v*'       # expect nothing
    cargo install release-plz --version 0.5.0 --locked  # the version CI's action runs
    git switch -c task/67-release-2.0.0 origin/dev
    ```

    If `main` has commits that `dev` lacks, finish step 5 of the Hotfix lane
    first. If a tag is listed, see "When it looks wrong".

2.  **Set the versions and write the changelog sections.** `set-version`
    also updates `libmidgard`'s requirement on `midgard-theme` and
    `Cargo.lock`. It renames the newest changelog heading to 2.0.0, which is
    wrong, so restore the changelogs before the script runs.

    ```bash
    release-plz set-version midgard-theme@2.0.0 libmidgard@2.0.0
    git restore 'crates/*/CHANGELOG.md'
    python3 -I - <<'EOF'
    import datetime, pathlib, re, subprocess, sys

    REPO = 'https://github.com/JorDunn/libmidgard'
    # crate: (tag prefix of its last 0.x release, every folder it has lived in)
    CRATES = {
        'libmidgard': ('saola-theme', ['crates/saola-theme', 'crates/saola-appearance', 'crates/libmidgard']),
        'midgard-theme': ('saola-tokens', ['crates/saola-tokens', 'crates/saola-export-alacritty', 'crates/midgard-theme', 'themes']),
    }
    GROUPS = {'feat': 'Added', 'fix': 'Fixed', 'perf': 'Changed', 'refactor': 'Changed'}
    SKIP = {'docs', 'chore', 'ci', 'style', 'test', 'build'}

    def git(*args):
        return subprocess.check_output(('git', *args), text=True)

    for crate, (old, dirs) in CRATES.items():
        base = git('tag', '--list', f'{old}-v0.*', '--sort=-v:refname').split()[0]
        entries = {'Added': [], 'Changed': [], 'Fixed': []}
        for subject in git('log', '--no-merges', '--reverse', '--format=%s', f'{base}..HEAD', '--', *dirs).splitlines():
            match = re.fullmatch(r'(\w+)(?:\((.*?)\))?(!?): (.*?)(?: \(#(\d+)\))?', subject)
            if not match:
                sys.exit(f'{crate}: not a Conventional Commit, add it by hand: {subject}')
            kind, scope, bang, text, pr = match.groups()
            group = 'Changed' if bang else GROUPS.get(kind)
            if group is None:
                if kind in SKIP:
                    continue
                sys.exit(f'{crate}: unknown commit type, add it by hand: {subject}')
            line = '- ' + (f'*({scope})* ' if scope else '') + ('[**breaking**] ' if bang else '') + text
            entries[group].append(line + (f' ([#{pr}]({REPO}/pull/{pr}))' if pr else ''))
        today = datetime.date.today().isoformat()
        section = (
            f'## [2.0.0]({REPO}/compare/{base}...{crate}-v2.0.0) - {today}\n\n'
            'The desktop is now called Midgard and the API changed. To move from 0.x, follow the\n'
            f'[migration guide]({REPO}/blob/{crate}-v2.0.0/README.md#coming-from-0x).\n\n'
        )
        for group, lines in entries.items():
            if lines:
                section += f'### {group}\n\n' + '\n'.join(lines) + '\n\n'
        path = pathlib.Path(f'crates/{crate}/CHANGELOG.md')
        old_text = re.sub(r'(?ms)^## \[2\.0\.0\].*?(?=^## \[)', '', path.read_text())
        at = old_text.index('\n## [') + 1
        path.write_text(old_text[:at] + section + old_text[at:])
        print(f'{crate}: {sum(map(len, entries.values()))} entries since {base}')
    EOF
    git diff
    ```

    Expect: both crates at 2.0.0, `midgard-theme = { ..., version = "2.0.0" }`
    in `crates/libmidgard/Cargo.toml`, and one new `## [2.0.0]` section above
    the old entries in each `CHANGELOG.md`, with no old line changed. The
    script prints the number of entries per crate and stops at a commit
    subject it cannot read; add that entry by hand. Running it again replaces
    the 2.0.0 sections.

3.  **Check and merge into `dev`.** Commit as
    `chore: set the versions to 2.0.0 and write the changelogs`, then run the
    gate and:

    ```bash
    cargo package --workspace   # expect: both crates package and build
    ```

    Open the PR into `dev` with `Refs #67`, and squash-merge it on green. If
    anything else reaches `dev` after this, run the script of step 2 again in
    a new PR.

4.  **Open the release PR**, `dev` → `main`, titled
    `feat!: introduce Midgard v2 themes, modes and live switching`, with a
    `BREAKING CHANGE:` footer that links `docs/midgard-v2/SPEC.md` section 8.

5.  **Jordan checks and merges** the release PR with a **merge commit**.
    Check first:

    ```bash
    git fetch origin
    git grep -h '^version\|^midgard-theme = ' origin/dev -- 'crates/*/Cargo.toml'
    ```

    Expect `version = "2.0.0"` twice and the `midgard-theme` requirement at
    `2.0.0`. Do not merge on anything else.

6.  **Check the push run**, then level `dev` with `main` as after any release.

    ```bash
    gh run list --workflow release-plz.yml --branch main -L 1
    git fetch origin --tags
    git tag --points-at origin/main          # expect the two 2.0.0 tags only
    gh release list -L 3                     # expect one release for each tag
    gh pr list --base main --state open      # expect no `chore: release` PR
    ```

    Both jobs pass. `release` logs `released ... 2.0.0` twice; `release-pr`
    logs `the repository is already up-to-date`. From here the normal release
    sequence applies: `feat:` gives 2.1.0, `fix:` 2.0.1, a breaking change
    3.0.0.

**When it looks wrong**

-   **A 0.x tag with a new name** (`libmidgard-v0.*`, `midgard-theme-v0.*`):
    `main` got the rename without the versions. Jordan deletes each such
    release and its tag (`gh release delete <tag> --cleanup-tag`). Then take
    steps 2 to 6 again; step 4's PR carries only the version commit.
-   **One tag or none, and `release` failed:** rerun it
    (`gh run rerun <run-id> --failed`). It skips a tag that exists.
-   **A `chore: release` PR is open after the merge:** do not merge it.
    Check the tags first. If both 2.0.0 tags exist, close it; the next push
    to `main` opens a correct one if one is due.
-   **`release-pr` fails with `cannot find package`:** a tag with a new name
    points at a commit from before the rename. Delete that tag.

## Sibling repos

| Repo                  | Path                      | Worked by     |
| --------------------- | ------------------------- | ------------- |
| `JorDunn/saola-files` | `~/Developer/saola-files` | `saola-files` |

## Release notes

-   **Releases from `dev` are held until 2.0** (Jordan, 2026-12-19). No
    `dev` → `main` release PR is opened until the v2 release task T19
    (#67); until then release triggers open nothing and changes collect on
    `dev`. After 2.0 ships the hold ends and the normal `dev` → `main` flow
    applies. The hotfix lane (Procedures) stays available either way. The
    steps for that release are in Procedures, "The 2.0 release".
-   Consumers pin libmidgard by release tag, so a change reaches them when
    its tag exists. `theme-request` issues close at merge (`Closes #n`). A
    request a consumer needs before 2.0 goes through the hotfix lane, since
    a merge into `dev` does not ship until 2.0.
-   release-plz runs only on `main`, in `git_only` mode: versions come from
    git tags, not crates.io. Config is `release-plz.toml`; the workflow is
    `.github/workflows/release-plz.yml`. Never bump a version or edit a
    `CHANGELOG.md` by hand; the one exception is the 2.0 release
    (Procedures).
-   release-plz runs `cargo package --workspace` at the last tag, so every
    workspace path dependency must carry a `version` next to its `path`. A
    path-only dependency poisons the next tag and breaks every later
    release-pr run (commit 957ee68). The one exception is `libmidgard`'s
    dev-dependency on itself, which deliberately has no `version`: cargo
    drops it from the packaged manifest.
-   The release sequence: Jordan merges the `dev` → `main` release PR with a
    merge commit. Each push to `main` then makes release-plz open or update
    its `chore: release` PR on `main` (per-crate version bumps and
    changelog entries; never edit it by hand). The dispatcher squash-merges
    that PR once its required checks are green, confirms the new tags with
    `git fetch --tags origin`, and then levels `dev` with `main`. The 2.0
    release differs: it has no `chore: release` PR (Procedures).
-   If a release changed no crate (docs or CI only), release-plz opens no
    `chore: release` PR and no tag is coming; level `dev` with `main` and
    stop there.
