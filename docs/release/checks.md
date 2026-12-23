# Release §2: run the checks

## Commands

From a clean checkout of the release commit:

```sh
./fw ci rust
./fw ci tooling
./fw ci scripts
./fw ci app                                           # builds the CLI first
scripts/libreoffice-check.sh                          # finds soffice via $SOFFICE, PATH or LibreOffice.app
cargo run --release -p formwork-ops --example perf    # under 2 s each way
```

`scripts/fw/checks.mjs` holds the commands of each suite ([Checks](../checks.md#suites)). `./fw verify` is not enough here: it runs only the suites that the changed paths need.

Locally on the Mac, also run:

- `scripts/samples-check.sh` on the real files in `samples/`, never committed or quoted. It prints only counts, exit codes and warning IDs.
- The [feature round trips](features.md).

## CI runs

The CI runs of the commit must be green on the three systems. [CI](../ci.md#ci-runs) says what starts them.

| System | Run |
|---|---|
| Linux | `ci.yml`: tests, speed, LibreOffice, schema and PDF checks, minimum Rust version, and its `app` job |
| macOS | The `macos` job of `macos.yml` on the Mac runner. Start the runner before the job and stop it after |
| Windows | `windows.yml` on the Windows runner |

For a manual run, use the Actions page or the Forgejo dispatch API:

- `ci.yml`: `jobs=linux` for the five Linux jobs, `jobs=lint` for formatting and strict Clippy with front-end preparation.
- `windows.yml`: `lint`, `tests`, `package` or `all` (default). `macos.yml`: `tests`, `package` or `all` (default). Use `tests` for checks without installers.
- `linux.yml` only builds the installers.
- For a toolchain change, build the new [CI image](../ci.md#linux-image) first.

## Speed and memory

Measure on a quiet machine and record the load average. Measure again when the load is above the number of cores. [Quality](../spec/quality.md#targets) holds the targets and what moves the numbers.

- **App memory.** Targets: under 100 MB idle, about 100 MB after the tour, in physical footprint. Run `scripts/app-memory.sh --tour convert,profiles,settings` three times on the release app. Build it with `cd app && npm run tauri build -- --bundles app`, then copy `target/release/formwork` to `Contents/MacOS/formwork`, so that theme previews and gallery covers render. Set `FORMWORK_HOME` to an empty temporary folder, so that your own settings and profiles stay out of it. The app runs in the background and never takes the screen.
- **Idle CPU.** After `FORMWORK_TOUR=profiles,profiles,profiles,profiles,profiles`, which opens and leaves a themed profile's Appearance section each time, the app and its helpers use 0 % CPU and no font process is left.
- **Conversions.** `perf --full`, and `node scripts/mcp-measure.mjs` for the MCP server.
- **Pictures.** `scripts/app-screenshots.sh` (macOS, background, no clicks) when a visual check is needed.

Compare with the previous release, measured on the same day and with the same folder: numbers from another day differ by about 10 MB on an unchanged system. Reference values of 4.15.0, on a busy Mac:

| Measure | Value |
|---|---|
| App idle, after the tour | 92 to 100 MB, 115 to 121 MB |
| App process alone, app binary | 31 to 38 MB, 25.5 MB |
| `perf --full`, MD to DOCX, DOCX to MD | about 0.1 s, 0.09 s |
| `perf --full`, peak memory, footprint | 95 MiB, 59 to 61 MB |
| MCP server idle, after a conversion, after a PDF export | 7 MB each |
| MCP `ping` during an export, engine stopped after a cancel | 0 ms, under 0.25 s, and no PDF is written |
