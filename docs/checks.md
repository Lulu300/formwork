# Checks

`./fw verify` checks the committed tree of a clean worktree. It compares `HEAD` with `origin/main`, runs the suites that the changed paths need and prints the test counts. A failure also prints the end of `target/fw.log`.

`./fw ci <suite>` runs one suite whatever changed. The CI jobs use it too. On Windows, replace `./fw` with `node scripts/fw.mjs`. The exact commands are in `scripts/fw/checks.mjs`, and nowhere else.

## Suites

| Suite | Covers | Runs in `verify` |
|---|---|---|
| `rust` | Format, Clippy, unused dependencies and tests of every crate except the app | When a crate or an unknown path changed |
| `tooling` | Tests in `scripts/fw`: the checks, workflows, release scripts, pitfall evidence, page sizes, Markdown links. Then new clones | Always |
| `scripts` | ShellCheck and actionlint on scripts and workflows | When one changed |
| `cli` | Build of the standalone CLI | When the CLI can change |
| `app` | The CLI build, the front end's checks, tests and build, then the `rust` checks on the native app | When the app can change |

Clippy checks all targets, then production code alone, which may not `unwrap` or have an unreachable `pub`. Limits are in `clippy.toml`. When splitting a long function would make it harder to follow, use `#[expect(…, reason = "…")]`.

A clone is new when its code has more copies than where the branch left `origin/main`, whatever their place, names, comments and layout. Tests count: helpers can share their setup. Svelte styles do not: each component owns its own.

`verify` and `tooling` reject a shallow checkout, and a private `samples` path in any commit since `origin/main`, even one removed later.

Unknown paths select every suite except `scripts`. So do `docs/GUIDE.md`, `docs/spec/mcp.md` and the pitfall pages, which tests read. The app tests need the CLI beside them and fail without it. New Rust test binaries are rejected, except `store` (ops) and `libreoffice` (pdf), which need their own process.

A test that prints `skipped:` counts as unavailable, not as passed. An empty run fails. Install cargo-shear, ShellCheck and actionlint in the versions of `ci/Dockerfile`. PowerShell is not linted.

To run a single test, call `cargo test -p <crate> <name>`, `npx vitest run <file>` in `app/`, or `node --test scripts/fw/<file>`.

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

A push runs all jobs, or none when it merges a pull request whose gate passed on the same tree. The nightly run on `main` runs all. A new job must be in `allJobs` and in the `needs` of `gate`. [RELEASE.md](RELEASE.md#ci-runs) explains manual runs and queues.

## Pitfall evidence

`docs/pitfalls/evidence.json` links each pitfall ID to its tests or to a dated manual check. A new ID without either fails `tooling`. So does a test name that no longer exists, or an expired manual check. A skipped test or a fixture folder name is not evidence. `node scripts/fw/pitfalls.mjs` prints the inventory.
