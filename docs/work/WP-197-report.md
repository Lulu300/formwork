# WP-197 report: build the two macOS architectures in parallel

Status: change committed, measures and package checks NOT finished (see Open points).

## Change

`scripts/package-macos.sh` now builds the app for both architectures in one `cargo build`
with two `--target` flags, so Cargo's job server shares the cores and the two long
single-threaded LTO links overlap. The CLI is built the same way afterwards.
Tauri's universal step then runs with the front end build turned off.

Findings that shaped the design (measured on the Mac, dist profile):

- `tauri build` calls `cargo build --profile dist --bins --features tauri/custom-protocol --target <t>`
  in `app/src-tauri`, with `TAURI_CONFIG` (the `--config` JSON) and `TAURI_UPDATER_PLUGIN_CONFIG`
  (`plugins.updater` of `tauri.conf.json`) in the environment. The prebuild repeats that call and that
  environment exactly.
- A single call with `-p formwork -p formwork-app` (the preferred approach) gives the app a
  different unit hash than Tauri's own call: Tauri recompiled the app for each architecture
  (about 2.5 minutes each). Rejected for that reason. The CLI is therefore a second call, also
  with both targets.
- `tauri build` runs `npm run build` first. Its new files make Cargo rebuild the app. The script
  builds the front end once itself and passes `build.beforeBuildCommand=""` in the `--config` given
  to both calls (same string, so `TAURI_CONFIG` matches).
- The script warns if the Tauri step prints `Compiling formwork-app`.

## Measures

Not obtained. Observed once, with the Tauri step still unchecked: app for both targets in one
call, 4m51 awake time under load 10 to 15 (1 target alone: 2m31; both targets alone on a quiet
machine: 2m38). One earlier base-flow package run (cold sccache, loads 5 to 7): CLI x2 plus app
about 10 minutes, then 3m29 and 3m22 for the Tauri step per architecture, about 18 minutes to the
signing step. These are not a fair base against branch comparison.

## Checks

Not done: the branch run (`branch-2`) was unfinished when this was written, so `lipo -archs`,
`formwork --version`, the bundled CLI check and the `pkgutil --expand-full` comparison are pending.
The script performs its own package checks at the end of every run.

## Open points

- The Mac sleeps for hours at a time while the session runs, so wall time is unusable. Stamps use
  `CLOCK_UPTIME_RAW` (awake time). Even so the load swings from 5 to over 200, which breaks the
  same-load requirement. Needs a quiet, awake machine.
- Still to do: two base and two branch runs with cleared `target/`, load per run, package time and
  sizes, the Tauri step check ("Fresh", no `Compiling formwork-app`), the package checks.

## Retained

- `~/NAS-Lulu/Lulu/Workspace/Git_Projects/md2docx-wp-197/target` 11G, `app/node_modules` 95M
- `~/NAS-Lulu/Lulu/Workspace/Git_Projects/md2docx-wp197-base` (detached at the base) 24M, no target yet
- `$TMPDIR/formwork-key-4ZBe` (throwaway signing key, run scripts, logs), small
