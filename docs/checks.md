# Checks

`./fw verify` checks the committed tree of a clean worktree. It compares `HEAD` with `origin/main`, runs the suites that the changed paths need and prints the test counts. A failure prints the end of `target/fw.log`.

`./fw ci <suite>` runs one suite whatever changed. On Windows, use `node scripts/fw.mjs`. Only `scripts/fw/checks.mjs` holds the exact commands.

## Suites

| Suite | Covers | Runs in `verify` |
|---|---|---|
| `rust` | Format, Clippy, tests (except the app), unused dependencies | When a crate or an unknown path changed |
| `tooling` | Tests in `scripts/fw`: checks, workflows, release scripts, pitfall evidence, pages. Then new clones | Always |
| `scripts` | ShellCheck and actionlint on scripts and workflows | When one changed |
| `cli` | Build of the standalone CLI | When the CLI can change |
| `app` | The CLI build, all checks of the front end, then the `rust` checks on the native app | When the app can change |

`npm run check` runs svelte-check, ESLint and knip (unused code) and fails on a warning. Each exception gives its reason.

Clippy checks all targets, then production code alone, which may not `unwrap` or have an unreachable `pub`. Limits are in `clippy.toml`. When a split would read worse, use `#[expect(…, reason = "…")]`.

`rust` and `app` also fail on a doc comment that links to a missing item, except in test code.

A clone is new when the branch added one of its places, not when it moved or edited them. Renamed copies are not found. Share the code, or put a justified copy between `jscpd:ignore-start: <reason>` and `jscpd:ignore-end` comments. Tests count: helpers can share setup. Svelte styles do not: each component owns its own.

Comments and pages state a purpose: a task or decision number (`WP-`, `FIX-`, `STUDY-`, `V4-D`) fails `tooling`.

A Rust, Svelte or script source over 1,000 lines fails `tooling`, unless `longFiles` in `scripts/fw/lints.test.mjs` gives a reason.

`verify` and `tooling` reject a shallow checkout, and a private `samples` path in any commit since `origin/main`, even if removed later.

Unknown paths select every suite except `scripts`. So do `docs/GUIDE.md`, `docs/spec/mcp*.md` and the pitfall pages, which tests read. The app tests fail without the CLI beside them. New Rust test binaries are rejected, except `store` (ops) and `libreoffice` (pdf), which need their own process.

A test that prints `skipped:` counts as unavailable, not as passed. An empty run fails. `./fw` requires the versions of ShellCheck, actionlint and cargo-shear that `ci/Dockerfile` pins. PowerShell is not linted.

To run one test, call `cargo test -p <crate> <name>`, `npx vitest run <file>` in `app/`, or `node --test scripts/fw/<file>`.

## CI

| Workflow | Runs on | Covers |
|---|---|---|
| `ci.yml` | Pull requests, pushes to `main` and `release/**`, every night, by hand | Every suite, speed, LibreOffice, schema, math and PDF checks on the [corpus](corpus-checks.md), licences and advisories, minimum Rust version, then Windows |
| `windows.yml` | Called by `ci.yml`, by hand | Clippy, tests and PDF check on Windows, installer by hand |
| `macos.yml` | By hand | Engine and app checks on macOS, installer |
| `linux.yml` | By hand | Installers on Ubuntu 22.04 |

In `ci.yml`, the `changes` job selects the jobs with the rules above (`scripts/fw/changes.mjs`), and `gate` fails unless each selected job succeeded and each other job was skipped. `main` requires only `CI / gate (pull_request)`.

| Change | Jobs of its pull request, with `changes` and `gate` |
|---|---|
| Docs that no test reads | `tooling` |
| Front end | `tooling`, `app`, `windows` |
| Rust crate | The same and `linux`; no `app` when only the CLI uses it |
| Manifest or lockfile | `dependencies` and `msrv` too |
| Unknown path, workflow, `ci/`, `fw` | All |

A push runs all jobs, or none when it merges a pull request whose gate passed on the same tree. The nightly run on `main` runs all and fills the [Rust cache](ci.md#rust-cache-linux). A new job must be in `allJobs` and in the `needs` of `gate`. [CI](ci.md#ci-runs) explains manual runs and queues.

## Pitfall evidence

`docs/pitfalls/evidence.json` links each pitfall ID to its tests or to a dated manual check. A new ID without either, a test that no longer exists or an expired manual check fails `tooling`. A skipped test or a fixture folder name is not evidence. `node scripts/fw/pitfalls.mjs` prints the inventory.
