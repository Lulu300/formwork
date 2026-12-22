# Checks

`./fw verify` checks the committed tree of a clean worktree. It compares `HEAD` with `origin/main`, runs the suites that the changed paths need and prints the test counts. A failure also prints the end of `target/fw.log`.

`./fw ci <suite>` runs one suite whatever changed. The CI jobs use it too. On Windows, replace `./fw` with `node scripts/fw.mjs`. The exact commands are in `scripts/fw/checks.mjs`, and nowhere else.

## Suites

| Suite | Covers | Runs in `verify` |
|---|---|---|
| `rust` | Format, Clippy and tests of every crate except the app | Always |
| `tooling` | Tests in `scripts/fw`: the checks themselves, workflows, release scripts, pitfall evidence, page sizes and Markdown links | Always |
| `scripts` | ShellCheck and actionlint on scripts and workflows | When one changed |
| `cli` | Build of the standalone CLI | When the CLI can change |
| `app` | The CLI build, then the front end's checks, tests and build, then Clippy and tests of the native app | When the app can change |

`verify` and `tooling` also reject a private `samples` path in any commit since `origin/main`, even one removed later. They fail in a shallow checkout.

An unknown path selects both `cli` and `app`. The app tests need the CLI beside them and fail without it. New Rust test binaries are rejected, except `store` (ops) and `libreoffice` (pdf), which need their own process.

A test that prints `skipped:` counts as unavailable, not as passed. An empty run fails. `scripts` needs the exact ShellCheck and actionlint versions named in `scripts/fw/script-checks.mjs`; the `tooling` job of `ci.yml` shows where to download them. It does not lint PowerShell.

To run a single test, call `cargo test -p <crate> <name>`, `npx vitest run <file>` in `app/`, or `node --test scripts/fw/<file>`.

## CI

| Workflow | Runs on | Covers |
|---|---|---|
| `ci.yml` | Pull requests, pushes to `main` and `release/**`, by hand | Every suite, speed, LibreOffice, schema, math and PDF checks on the [corpus](corpus-checks.md), licences and advisories, minimum Rust version |
| `windows.yml` | Pull requests, by hand | Lint, tests and PDF check on Windows, installer by hand |
| `macos.yml` | By hand | Engine and app checks on macOS, installer |
| `linux.yml` | By hand | App suite and installers on Ubuntu 22.04 |

Every automatic run covers the whole tree. A skipped or cancelled job proves nothing. [RELEASE.md](RELEASE.md#ci-runs) explains manual runs and queues.

## Pitfall evidence

`docs/pitfalls/evidence.json` links each pitfall ID to its tests or to a dated manual check. A new ID without either fails `tooling`. So does a test name that no longer exists, or an expired manual check. A skipped test or a fixture folder name is not evidence. `node scripts/fw/pitfalls.mjs` prints the inventory.
