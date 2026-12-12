# FIX-67: Windows watch not always released when the window is minimized (Opus)

Goal: on Windows, minimizing or hiding the app window always releases every watched folder, as WP-143 promised, so renaming the parent of a watched folder succeeds.

Read:
- AGENTS.md (Done means, principles; Disk hygiene);
- `docs/work/WP-143.md` (the user decision "Réduite + éjection"), `docs/work/V4.11.md` point 3;
- `app/src-tauri/src/watch.rs` (the `Msg::Suspend` path, `stop`, `retarget`, `refresh`, the own-write and config watch that may re-arm), `app/src-tauri/src/watch_windows.rs` (the subclass, `WM_SIZE`, `WM_SHOWWINDOW`, `hide`), the front end's focus and `watch:resumed` reload (`app/src/lib/api.ts`, `onFocusBack`);
- STATUS Notes: how to run an app in the Windows VM's interactive session (scheduled task with an interactive token).

Owns: `app/src-tauri/src/watch.rs`, `app/src-tauri/src/watch_windows.rs`, `app/src/lib/api.ts` (only if the reload re-arms a suspended watch), their tests.

## User decisions

- 2026-12-12, Windows watch, option chosen: "Réduite + éjection (Recommandé)" — "Sous Windows, l'app arrête de surveiller quand sa fenêtre est réduite ou cachée, et lâche un lecteur dès que Windows demande à l'éjecter. Le direct reste actif quand la fenêtre est visible à côté d'une autre (ex. Claude via MCP)."

## Finding (WP-146 validation, 2026-12-12, 4.11.0 setup from run #1143)

With the window minimized, renaming the parent of a pinned folder succeeded in about half the runs; in the others it was refused ("access denied") for 16 to 30 s and more: each run was either released or stuck for good. A window minimized right after start, before the watch exists, is always refused. Repro: install the setup, run the app in the interactive session with `FORMWORK_HOME` holding a `pinned.json` that names `...\parent\pinned`; wait 20 s or more; minimize with `ShowWindow(hwnd, SW_MINIMIZE)`; 5 s later `Rename-Item parent parent2`. Guesses from the code, unconfirmed: a minimize that arrives before the watcher exists is lost (the state must be remembered so the watch starts suspended), or something re-arms the watch while suspended (a pending debounced event, an own write, the config watch, `retarget`, a focus or `refresh` call, or `Suspend(true)` not waiting for the handles to close).

## Deliver

1. Find the cause on the Windows VM: build the app there (or a debug build) with temporary logging of every watch start, stop and handle close; reproduce with the script above; remove the logging after.
2. Fix it so that the suspended state is a fact the watch keeps, not an event that can be lost or overridden: while minimized or hidden, nothing re-arms a watch until the window is shown again, and a window minimized before the watch starts never arms it.
3. Tests for the OS-independent part (the state machine: suspend before start, events and retargets while suspended, resume).

## Acceptance

- "Done means" passes, with `cargo clippy -p formwork-app --all-targets -- -D warnings`, `cargo test -p formwork-app`, `npm run check` and vitest.
- On the Windows VM with a build of the branch: 10 runs of the repro script, minimized after 20 s, all rename successfully; 3 runs minimized right after start, all rename successfully; with the window shown, still refused (expected). Give the table.
- Dispatch `windows.yml` with `jobs: lint` on the branch and give the run number (do not wait more than 4 minutes).
- Branch `fix/67-windows-watch-release` from `main`, worktree `../md2docx-fix67`. Report in at most 15 lines to the file the coordinator names. Remove everything you installed or built on the VM; keep the Mac worktree for the verifier.
