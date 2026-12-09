# CHECK-127: app idle memory of 4.8.0 (Opus)

Goal: find out whether 4.8.0 really uses about 20 MB more memory than 4.7.0, and if so, why, then bring it back.

Read:
- AGENTS.md, including Disk hygiene and the context budget;
- SPEC `docs/spec/README.md` §15 (app idle memory: the target, how to measure, past figures);
- `scripts/app-memory.sh`;
- `docs/work/STATUS.md`, "Phase 4.8.0": the WP-124, WP-125, FIX-49 rows and the 4.7.0 figure (101.0–104.5 MB, load 3–4).

The facts so far: WP-126 measured 122.6–124.4 MB footprint (`app-memory.sh --tour convert,profiles,settings`, release build of `wp/126-release-4-8` at bf987487, load 53, 29 and 10 on 18 cores). WP-124 compared debug builds of main and its branch, loaded machine, and saw no growth. The changes since 4.7.0 that the app runs: `git log --oneline v4.7.0..bf987487 -- app crates` (WP-124 update experience: banner progress, `UpdatedDialog`, `update_note.rs`, embedded what's-new files; WP-125: AppImage CLI dispatch at start, `installs()`; FIX-49: `formwork_core::appimage`).

Owns: a branch `fix/51-app-memory` from `wp/126-release-4-8`, in `../md2docx-check127`, with the fix if one is needed (any path the cause lives in, plus a CHANGELOG line if users would notice); the report.

## Deliver

1. **A/B on the same machine, at the same time.** Release builds (`npm run tauri build -- --bundles app`, native arch) of `v4.7.0` and of bf987487, each with an empty `FORMWORK_HOME`, measured alternately (A, B, A, B, A, B) with the same script and options, the load average noted for each run. Also the plain idle figure (no `--tour`). If the two are within the noise, stop: report the numbers, no fix.
2. **If 4.8.0 is higher:** find the cause by bisecting the merges (WP-124, WP-125, FIX-49) or by reasoning on the diff (a dialog or what's-new text mounted at start, a module or Markdown renderer loaded eagerly, a Tauri channel or listener kept alive, a plugin feature). Use `footprint` or `vmmap --summary` to see which process and region grew (app or WebContent).
3. **Fix** on `fix/51-app-memory` when the cause is in Formwork's code: for example load the dialog and the what's-new text only when shown. Measure again A/B. Target: within 1 MB of 4.7.0, under 100 MB if 4.7.0 was.

## Acceptance

- "Done means" passes on the fix branch, `npm run check` and vitest included.
- The report gives the A/B table (version, mode, footprint, RSS, load) before and after the fix.
- Never touch `/Applications/Formwork.app`, `/usr/local/bin/formwork` or the real Formwork folder; never start Word.
- Report in at most 15 lines plus the tables. Keep the worktree for the verifier; remove the 4.7.0 build and temp folders per Disk hygiene.
