# WP-197 report: build the two macOS CLI architectures in parallel

## Change

`scripts/package-macos.sh`: the CLI is built with one `cargo build -p formwork` that takes both
`--target` flags, instead of one call per target. Everything else is as in the base. Two rustc
LTO processes run at the same time.

Tried and dropped: (a) one call for the CLI and the app (`-p formwork -p formwork-app`), and (b) an
app prebuild with both targets in Tauri's own call and environment, with the front end built by the
script. In both, `tauri build` compiled `formwork-app` again for each architecture (about 2m10
each), so they saved nothing for the app.

## Measures

`FORMWORK_DIST=1`, `RUSTC_WRAPPER=sccache`, each run wrapped in `caffeinate -dims`, the worktree's
`target/` cleared before each run, the shared sccache untouched. Seconds of awake time per step
(CLI build, Tauri step, total including packaging). `uptime` load averages (1 min) before and after.

| Run | CLI | Tauri step | Total | Load before / after | sccache |
|---|---|---|---|---|---|
| base 1 | 843 | 450 | 1357 | 7.9 / 5.1 | cold for this path (1758 misses) |
| branch 1 | 333 | 388 | 793 | 5.0 / 13.2 | warm (0 misses) |
| base 2 | 679 | 334 | 1076 | 12.6 / 31.7 | warm |
| branch 2 | 361 | 344 | 771 | 31.7 / 9.6 | warm |

Base 1 is not comparable (cold cache for its path). Warm runs: base 1076 s against branch 771 and
793 s, about 5 minutes less in total, the CLI step 679 s against 333 to 361 s. The load varied
between runs (5 to 32), so the figures are indicative.

Package size: 92.2 MB for every run (92246378, 92246190, 92246274, 92246354 bytes).

## Checks (branch 2 package, `pkgutil --expand-full` into a `formwork-` temporary folder)

- `lipo -archs`: `formwork` and `formwork-app` both `x86_64 arm64`.
- `formwork --version` with a temporary `FORMWORK_HOME`: `formwork 4.14.0`.
- The CLI sits at `Contents/MacOS/formwork`, beside the app executable, where the app looks for it
  (`render-diagrams` answers `{"protocol":1,"version":"4.14.0"}`; the script checks this on each run).
- The payload file list is identical to the base package's (13 entries). The script's own package
  checks (signature, hardened runtime, no build path, one CLI copy) passed in every run.
- GUI not started, package not installed, no CI dispatched.

## Retained

- `~/NAS-Lulu/Lulu/Workspace/Git_Projects/md2docx-wp-197/target` (branch build) and `app/node_modules`.
