# FIX-16 — App memory back under 100 MB (3.0.1)

Goal: the desktop app's idle memory is under the SPEC §15 target again (100 MB physical footprint), with no change in behaviour.

Read: AGENTS.md (with Disk hygiene) · SPEC §3 (principle 7), §15 (memory target) · `scripts/app-memory.sh` · `docs/work/archive/WP-14-results.md` (V1: 79 MB) · the WP-42 report `<scratchpad>/wp42-report.md` (3.0.0: 105–112 MB; WebContent about 47 MB, app 33–42 MB; 2.0.0: 91 MB) · `app/**` (shell, screens kept mounted, styles and fonts, images and the asset protocol, stores) · `app/src-tauri/src/**` (state kept in memory, start-up work)
Owns: `app/**` and `app/src-tauri/**` where a measured saving needs it; `scripts/app-memory.sh` (it may gain a "browse the screens, then measure" mode); tests; SPEC §15 (the new measure); one line under `[Unreleased]` in `CHANGELOG.md`

## Context

Patch release 3.0.1, after wave 1 (FIX-12 to FIX-15, merged). The user decided to optimize the current Tauri app rather than move to another UI framework. Measure first, change second: every change must come with its measured gain.

## Deliver

1. **Measure and break down.**
   - **Where:** run `scripts/app-memory.sh` on a release bundle, in a `FORMWORK_HOME` holding a realistic synthetic set: 6 profiles with previews, 30 history entries, 2 pinned folders with about 50 files.
   - **When:** at idle after start-up, and after visiting every tab and screen once (add a mode to the script, or document a manual sequence).
   - **Split:** the app process and each WebKit helper.
   - **Find the big items:**
     - fonts: all weights and styles loaded?
     - preview images: 800 px PNGs decoded for small cards, or kept for hidden screens?
     - screens: all tabs mounted at start?
     - stores and caches held in Rust or in JavaScript;
     - start-up work: engine detection, previews read at start.
   - Use Web Inspector or `heap`/`vmmap` where useful.
2. **Reduce,** largest first, keeping behaviour and look the same. Likely candidates, to confirm by measure:
   - **Previews:** thumbnails sized for cards (small cached PNGs next to the 800 px pages), and images of hidden screens released;
   - **Screens:** mounted when first opened rather than at start, if the nav store allows it without losing state the user expects;
   - **Fonts:** only the weights used;
   - **Rust:** no data kept in memory that is only needed once (built-in previews, bundles, logs);
   - **Start-up:** work delayed until needed.
3. **Report a before/after table:** footprint and RSS, per process, idle and after browsing, for each change kept. Drop changes that do not measurably help.
4. **SPEC §15:** record the new measure, as WP-14 did.

## Acceptance

- The "Done means" checks in AGENTS.md pass, including `npm run check`, `npx vitest run`, `cargo test -p formwork-app`.
- **Idle footprint** under 100 MB on this Mac (macOS, release bundle), measured with the script, in three runs.
- **No behaviour change:**
  - the screens and flows of the phase 13 gate still work: home, picker, work screen, Profiles, Settings;
  - previews still show at full size in the preview window and the editor.
  - Manual check in a `FORMWORK_HOME` in a `mktemp -d -t formwork-XXXX` folder (synthetic files only; never `samples/`, never the user's real Formwork folder; no Word).
- **CI:** the Linux CI and the app job pass. Quote the runs.

## Out of scope

- Changing the UI framework (decided: not now).
- Windows and Linux memory measures: report them if cheap, but the target is checked on macOS, as in V1.
