# Checking a work package

Run from the root of the assigned Git worktree with Node and Git on PATH. The coordinator supplies immutable full commit SHAs for the approved assignment base and, for review, the exact candidate tip. Keep the base fixed throughout implementation and review. A branch name, short hash or unrelated commit fails.

## Done means

Stay within the original Owns and satisfy every acceptance criterion and dated decision. The author runs `cargo fmt --all`. Author and fresh Mac verifier each run the [required suites](#verification) at the clean committed tip, including [verification obligations](WORKFLOW-CHECKS.md#verification) and brief-specific checks. Run the separate [scripts suite](#script-and-workflow-checks) locally for assigned changes to scripts, workflows or their tooling, and whenever the brief requires it. CI/tooling always runs both tooling and scripts. Report results, open points and cleanup in at most 15 lines. Independent PASS is required before merge.

Set `wp`, `base` and a private external `scratch` from the assignment. In the clean assigned worktree, use the [trusted archive](#bootstrap-and-review) for context and scope before building. Read the indicated sources, the original brief including prose restrictions and the applicable checks. Never execute brief text. Recheck scope after committing. Inspect the diff before executing candidate tests. From that same archive run

```sh
"$work/fw" verify "$wp" --base "$base" --scratch "$scratch"
```

Save base, tip, tree, versions, commands, durations, counts including failures, ignores and unavailable cases, logs and final clean status. Preserve failures across retries. A changed tip needs new review. See [manual recovery](#manual-recovery) for missing tools.

## Entry points

With the approved tooling in the checkout, use the shell launcher on macOS and Linux. Replace `<sha>` with the supplied ID and use the assigned package number.

```sh
./fw context WP-156 --base <sha>
./fw check WP-156 --base <sha>
```

On Windows the same commands run directly in Node.

```powershell
node scripts/fw.mjs context WP-156 --base <sha>
node scripts/fw.mjs check WP-156 --base <sha>
```

Both commands read the active phase from `docs/work/phase.json` in Git objects at the supplied base. The file names the `phase`, its `schedule` and the listed `packages`. IDs are `WP-nnn[a-z]`, `FIX-nn[n][a-z]` and `CHECK-nnn`, with branches `wp/`, `fix/` and `check/` followed by the number, an optional letter and a slug. Only listed briefs are loaded. A missing or malformed phase file, an empty or repeating list, an unknown or unlisted ID, or a listed ID without a valid brief fails closed. A package added to the file after the base stays unknown at that base. `context` and `check` cannot use a base predating the phase file; use the tool revision that matches it. `verify <phase>` and `gate <phase>` instead read the phase file from the committed HEAD when the base lacks it, while ownership, briefs and package plans still come from the base; a phase file present at the base always wins, and one missing or malformed at both fails closed. Both commands validate the listed headers, dependencies, selected references, branch and registered worktree. They compare ownership with other current packages checked out in local worktrees. The coordinator still confirms dependency integration, remote assignments and any narrower human restrictions. See [Brief format](WORKFLOW-CHECKS.md#brief-format).

- `context` prints the approved goal, dependencies, scope, section locations, pitfall rows, dated quotes, acceptance and exclusions. Read each section at the indicated file and line in the approved base.
- `check` exits nonzero on a violation. It checks every commit since the base, the index, unstaged changes and non-ignored untracked files. A revert cannot hide a prior violation. Renames count as both a deletion and an addition. Check before building and again before handoff.

Patterns match whole repo-relative names with exact case. A single `*` stays within one component and `**/` covers zero or more directories. A listed Cargo.toml also grants the root Cargo.lock.

The checker compares tracked filenames and their parent directories with the spelling on disk, even when an ignore rule matches the new name. It accepts equivalent Unicode normalization forms in this comparison. Changed links, aliases, unmerged or hidden index entries and tracked private paths fail closed. Keep local `samples/` ignored. The check never stages or removes files.

## Bootstrap and review

WP-156 introduced the tool and WP-166 generalized it from a fixed range to the phase file, bootstrapped the same way. Its base contains the approved brief but no checker. Review the new code, run `node --test scripts/fw/*.test.mjs` on synthetic repositories first, then run both commands on the WP branch against the supplied base. Keep the [Done means](#done-means) checks and independent review.

For later verification, run the **code from the approved base** in the candidate worktree. A branch can edit its own launcher. For example, on the Mac verifier, set `base` and `wp` from the assignment and run this in the worktree root.

```sh
(
  set -eu
  work=$(mktemp -d -t formwork-fw-XXXX)
  trap 'rm -rf "$work"' EXIT
  git archive "$base" fw scripts/fw.mjs scripts/fw > "$work/fw.tar"
  tar -xf "$work/fw.tar" -C "$work"
  "$work/fw" context "$wp" --base "$base"
  "$work/fw" check "$wp" --base "$base"
)
```

The checker reads headers and references from Git objects at the base. Editing a brief in the candidate cannot grant new paths. Historical prose briefs need no changes.

## Verification

Run the [package command](#done-means) inside the archive example after `check`, in the **candidate's working directory**. Use a fresh, private scratch directory outside the checkout for each review. Keep the assigned base fixed.

For a base predating `verify`, still use its own `check` where available. For WP-156 follow the bootstrap procedure above. Use a separately reviewed, coordinator-approved tool revision for the missing command, archived as above with that revision as the argument to `git archive`. Keep passing the **original** base to the commands. The tool reads the original ownership rules and runs tests from the candidate. A prior manual review remains a separate record. Rerun at the original tip to obtain machine evidence if needed.

Start clean on the assigned branch with a committed change. The integrated run (`verify <phase>`) instead runs on main or in a detached worktree at the exact commit, and records the branch (`null` when detached) with the tip SHA. Package runs always require the assigned branch. Verification repeats scope, cleanliness and HEAD checks on exit. It uses a temporary Formwork home and the checkout's normal build directories. It executes candidate code, so review the diff before running it. The author still runs `cargo fmt --all`. Verification checks formatting without writing it.

| Suite | Commands in execution order |
|---|---|
| rust | `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` |
| tooling | `node --test scripts/fw/*.test.mjs` with TAP output |
| scripts (named only) | ShellCheck on tracked scripts, actionlint with ShellCheck on Forgejo workflows, ShellCheck on the Mac runner's shared scripts |
| cli | `cargo build --locked -p formwork` |
| app | In app, `npm ci`, `npm run check`, `npm test`, `npm run build`. At the root, `cargo clippy --locked -p formwork-app --all-targets -- -D warnings`, `cargo test --locked -p formwork-app` |

Full runs always include rust and tooling. Cargo metadata checks default membership and integration targets, including `store` and `libreoffice` by name and path. Local dependency paths determine whether CLI, desktop or both are affected. Front-end edits select app. Unknown inputs and root lock changes select both. Keep the explicit native checks on main after app merges.

Every app run, including a named job, first builds the standalone CLI once in its own Cargo invocation. The trusted verification order is CLI build, npm preparation and checks, then native app checks. Follow it even where historical Rust probe examples in RUST-CHECKS.md prepare npm first. The native test record must have `cliPresent: true`. Verification checks for the debug binary before and after the native tests. A failed build blocks the app run. A missing CLI or a CLI skip diagnostic invalidates the native counts because other tests can return silently.

For a single job, including a detached CI checkout, run `./fw suite app --base <sha> --scratch <dir>` or substitute another row name. Success exits zero with a **partial** result under `CI-app`. It cannot replace a full run. Use the same Node entry point on Windows.

Each run writes `<id>.json`, `<id>.txt` (at most 15 lines) and `<id>.log`. The JSON records revision, selection, tools, exit or signal, duration and case counts. A rerun replaces that run's evidence. Inspect unavailable cases in the JSON and log. Rust tests that print `skipped:` are deducted from libtest's success count. An empty test run cannot succeed. A timing failure such as MTH-01 stays failed. Preserve the log and note load and queue time before a separate rerun.

## Manual recovery

Record the missing tool, failure and unfinished checks. From a fresh local `git clone --no-checkout` of the assigned repo under `formwork-*`, use `git switch -c "$branch" "$tip"` (or switch to the existing assigned branch at that exact tip). Confirm branch, registered worktree, clean status, full base ancestry, HEAD and tree. Read `git show "$base:docs/work/$wp.md"` and its references. Check paths for every intervening commit including both rename sides, index, working files and untracked files against the original scope. Review the diff, decisions and contracts. Keep link, private path and overlap checks in force. A manual diff cannot prove all of them.

Use a temporary `FORMWORK_HOME`. Check `cargo metadata --locked --offline --format-version 1 --no-deps` for membership, dependencies and integration targets. Run the exact table commands manually, including `node --test scripts/fw/*.test.mjs`, CLI before app and both native checks where applicable. When uncertain run all four suites. Keep applicable lint, CI, engine, gate and independent checks. Record actual counts and logs, verify the CLI before and after native tests and recheck HEAD, tree and status. Restore missing prerequisites from trusted sources, then rerun the trusted commands with fresh scratch. Keep missing proof pending. Retain the evidence and remove the disposable clone.

If shorter instructions regress, ask for a scoped reviewed change restoring only AGENTS.md from the activation commit's parent. Keep the role pages, full suites and review. Report the gap. Never reset a shared checkout.

## Script and workflow checks

When [required locally](#done-means), run `"$work/fw" suite scripts --base "$base" --scratch "$scratch"` from the trusted archive in the clean candidate with ShellCheck 0.12.0 and actionlint 1.7.12 on PATH. Keep the separate `CI-scripts` log and JSON with the full verification. The JSON names the inputs of each command. A missing or mismatched tool makes the suite unavailable and exits nonzero. The tooling tests mark the real-linter fixture skipped when either pin is unavailable. The named suite stays separate so a newer verifier can still run the original full plan against a tip predating these checks.

The existing CI/tooling job fetches the two Linux x86-64 release archives into a temporary directory, verifies both SHA-256 digests before extraction, and runs `./fw ci tooling` and `./fw ci scripts`. Use the install step in `.forgejo/workflows/ci.yml` on Linux with `export PATH="$tools:$PATH"` in place of the GITHUB_PATH line. Remove the directory after use. On Apple Silicon the equivalent from the checkout root is

```sh
(
  set -eu
  tools=$(mktemp -d -t formwork-lint)
  trap 'rm -rf "$tools"' EXIT
  (
    cd "$tools"
    curl --proto '=https' --proto-redir '=https' -fsSL -o shellcheck.tar.gz \
      https://github.com/koalaman/shellcheck/releases/download/v0.12.0/shellcheck-v0.12.0.darwin.aarch64.tar.gz
    curl --proto '=https' --proto-redir '=https' -fsSL -o actionlint.tar.gz \
      https://github.com/rhysd/actionlint/releases/download/v1.7.12/actionlint_1.7.12_darwin_arm64.tar.gz
    shasum -a 256 -c - <<'SUMS'
c014f7e5f766d68c9ce6f2cd322f8c2b7e531dc7ad7f008b30ec76b6d606a307  shellcheck.tar.gz
aba9ced2dee8d27fecca3dc7feb1a7f9a52caefa1eb46f3271ea66b6e0e6953f  actionlint.tar.gz
SUMS
    tar -xzf shellcheck.tar.gz --strip-components=1 shellcheck-v0.12.0/shellcheck
    tar -xzf actionlint.tar.gz actionlint
  )
  PATH="$tools:$PATH" ./fw suite scripts --base "$base" --scratch "$scratch"
)
```

For pin changes compare the archive digests with the release assets published by [ShellCheck](https://api.github.com/repos/koalaman/shellcheck/releases/tags/v0.12.0) and [actionlint](https://api.github.com/repos/rhysd/actionlint/releases/tags/v1.7.12). The suite itself runs offline.

Before selecting content, the scripts suite validates the whole tracked index with the scope checker's path rules. For linting, every entry must also be a present, regular file with no links, aliases or linked parents. This includes the workflows and the required tracked `ci/actionlint.yaml`. A private `samples` component in any spelling fails the inventory. Ordinary ownership checks still allow deletions.

The routing and script tests apply the same validation to their own checkout when loaded, including with direct `node --test` calls. They check that all five required workflows and the config are tracked before reading any YAML. Assertions, Bash excerpts and temporary fixtures use that in-memory snapshot even after a test changes directory.

The selection includes shell suffixes, first-line shell shebangs (including `fw`), the sourced Bash helper and every tracked YAML file under `.forgejo/workflows/`. Only selected files and the config are copied to a temporary directory, removed after linting. ShellCheck runs without user settings. For inline run steps, a temporary adapter removes actionlint's `-x` option so even absolute external sources remain unread. It checks the pinned argument prefix and preserves the dialect and diagnostics. Check sourced helpers as standalone files.

For macOS, ShellCheck also reads the shared Bash bodies referenced by `run: eval "$NAME"`, with workflow expressions replaced by placeholders. The extractor accepts plain and single-quoted single lines and literal `|` blocks, including blank lines. Unsupported scalar forms fail the suite. Review the extractor if the runner changes its invocation convention. The Windows workflow gets structural and expression checks only. PowerShell bodies, `scripts/package-windows.ps1` and `app/src-tauri/installer/user-path.ps1` remain unlinted.

`ci/actionlint.yaml` registers the self-hosted `macos-arm64` label and exempts only the GitHub runner retirement message for `actions/upload-artifact@v3` in the three packaging workflows. Forgejo requires the v3 artifact protocol. Linux installer tests substitute shell functions for installation and producers, including a filename with spaces, large output under pipefail and a producer that fails after a match. They install no package.

## Pitfall evidence

`scripts/fw/pitfalls.mjs` reads the pitfall rows in `docs/pitfalls` and the index `docs/work/pitfall-evidence.json`. It runs in the tooling suite through `pitfalls.test.mjs` and alone as `node scripts/fw/pitfalls.mjs`, which prints the inventory (active, moved, retired), the evidence classes (test, manual, skipped only, fixture name only, unknown) and the size of the advisory historical backlog. Errors: an unresolved ID, a missing test file, a test name not found in its file, an expired or future manual check, an expired exception, and a new ID (absent from `baseline`) with no executable test and no valid manual check. A skipped test is a warning and gives no evidence. The check reads the working tree and never infers coverage from a directory name.

## CI routing

The Linux jobs use `./fw ci <suite>` on a clean checkout. This runs the named WP-157 suite with the checked-out HEAD as its evidence base, prints the summary and JSON (also the log on failure) and removes the private scratch directory. On older Ubuntu Git a temporary wrapper denies all transports for probes that request `--no-lazy-fetch`. It changes no Git configuration. A CI suite still supplies only partial evidence.

The workflows select fixed jobs. They never use event text as shell input or infer success from a previous push. Even a shallow, detached checkout contains HEAD. No previous revision is required. Every automatic run covers the whole tree, including after cancellation, a force push, a rename or a deletion. This also covers the embedded MCP guide, translated release notes, fixtures and the capability table in `docs/spec/mcp.md` (CLI tests in the Rust suite). The registry check (WP-163a, `crates/cli/tests/all/mcp.rs`) runs with the CLI tests in the Rust suite, which every run includes.

| Event or dispatch | Required jobs in these three workflows |
|---|---|
| Push to main or release/** | CI runs tooling, cli, linux, app, dependencies and msrv |
| Pull request | Same six CI jobs plus Windows/windows |
| CI, jobs=linux | Same six CI jobs on the selected ref, including on other branches |
| CI, jobs=lint | CI/linux and CI/app, lint with front-end preparation, no tests |
| Linux, either release setting | Linux/app and Linux/package |
| Windows, jobs=lint or tests | Windows/windows, lint only or full checks respectively |
| Windows, jobs=package | Windows/package only |
| Windows, jobs=all | Windows/probe, Windows/windows and Windows/package |

CI/linux runs the Rust suite, performance, LibreOffice, schema, math corpus and PDF checks on Ubuntu 24.04. CI/cli builds the standalone binary separately. The single Linux app job on Ubuntu 22.04 builds its own CLI before npm preparation, Svelte, Vitest, production build and native lint and tests. The notices build with source maps stays separate. Manual runs share the home-server queue. Packaging never counts as tests.

The local routing replay compared each of 80 first-parent revisions ending at `e188ff0784333a2bbd884b4fabb7b9824ad9d607` to its first parent with `git diff --name-only --no-renames -z`, keeping both rename paths. To measure extra work, assume a proven base and count tooling alone for ordinary prose, add linux and cli for the capability table, and require all six jobs for product or uncertain inputs. The full push plan missed zero jobs and selected 255 extra jobs on 51 prose revisions. Eighteen synthetic cases had zero misses and eight extra selections on two events. These counts compare plans, not runner executions. Keep full coverage until per-suite successful ancestry and any proposed skips have been validated.

After review, the coordinator checks the merged revision in Forgejo against this matrix, including the actual checkout SHA, app counts and CLI presence, engine execution, PR parity and manual lint. Record unobserved, cancelled or skipped jobs as pending. Do not start a release to test routing.

## Independent review and gate

A fresh Mac verifier checks the diff, dated decisions, acceptance, original scope and actual execution at the exact tip. Keep WP-00 contract review with the coordinator. Only the verifier issues PASS or FIX. The coordinator retains the full execution JSON and a separate `<id>.review.json` containing the verifier's report, for example

```json
{"id":"WP-157","base":"<base>","tip":"<tip>","tree":"<tree>","verifier":"<reviewer session>","decision":"PASS","report":"<independent findings and evidence>"}
```

Use distinct author and verifier session IDs. The coordinator authenticates the reports and controls the scratch directory. The tool checks consistency and cannot authenticate people. Resolve each FIX and repeat verification and review after a tip change.

On clean integrated main, run `./fw verify <phase> --base <phase-base> --scratch <dir>` (for example `4.13`) for all four suites. Its evidence is `PHASE-<phase>.json`. Collect the selected package records there and create `gate.json` from the approved assignments and real CI reports. This abbreviated example shows one package and one job. Fill in every package listed in the phase file at `base`, all required CI jobs and every open blocking FIX. A listed package without an assignment stays pending. The phase file at the ledger `base` is the only source of the list.

```json
{
  "base": "<phase-base>", "tip": "<integrated-head>", "openFixes": [],
  "packages": {"WP-157": {"base": "<base>", "tip": "<tip>", "author": "<author session>"}},
  "requiredCI": ["<job>"],
  "ci": {"<job>": {"tip": "<integrated-head>", "status": "ok", "executed": 1, "unavailable": 0, "report": "<run reference>"}}
}
```

Use full commit IDs. The trusted gate derives each package plan independently from its assigned base and tip. It includes both sides of renames and all intervening changes, even reverted edits. It uses Git and tar to unpack each tip temporarily in scratch and probes that workspace with offline Cargo metadata. It never runs the archived launcher. This also covers tips before `verify` existed. Missing inputs leave the plan pending. The ordered `required` list and all command records must match the derived plan. Rerun older app proofs missing the standalone build or CLI presence evidence.

Before accepting results, the coordinator enumerates exact job IDs in `requiredCI` independently of the reports received. Use the [CI matrix](#ci-routing) and [gate](GATE-WORKFLOW.md) to cover push, PR, Windows, platform, engine and corpus obligations. Distinguish the same job on different events and check the actual revision for each. Count actual executions and report skipped requirements as unavailable. An optional local engine skip does not invalidate other local cases. Each required CI engine needs its own successful evidence with zero unavailable cases. Preserve absent, cancelled and failed jobs as such. `./fw gate <phase> --scratch <dir>` (the phase must match the phase file at the ledger base) reports pending, failed and stale evidence separately and exits nonzero for any gap. It checks ancestry and the current integrated revision without contacting CI. A clean result leaves the integration review, pilot, handoff and decision to the coordinator.
