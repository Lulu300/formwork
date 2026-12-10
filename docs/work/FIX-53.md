# FIX-53: An empty Formwork folder is a first start, not an update (Sonnet)

Goal: the app treats a Formwork folder that holds nothing a former version left as a first start, so it shows no "updated" window, and `scripts/app-memory.sh` measures without that window.

Read:
- AGENTS.md;
- SPEC `docs/spec/app.md` **Updates** (the note after an update);
- `app/src-tauri/src/update_note.rs`, `app/src-tauri/src/lib.rs` (`had_home`), `scripts/app-memory.sh` (header and `FORMWORK_HOME`).

Owns: the `had_home` rule (`lib.rs`, `update_note.rs` and its tests), the SPEC sentence if it names the rule, the comments of `scripts/app-memory.sh` that mention `FORMWORK_HOME`.

User decision (2026-12-10), word for word: "Parfait, peux-tu lancer les taches 1,2,4 et 5". Task 5 was: "`scripts/app-memory.sh`: an existing empty `FORMWORK_HOME` reads as an upgrade from 4.7.0 and shows the \"updated\" dialog (+6–10 MB); measure with a folder that does not exist yet."

## Deliver

1. Today `had_home` is `home.is_dir()`. Make it true only when the folder holds what a 4.7.0 install leaves there (check which files 4.7.0 writes at its first start: settings, profiles, history…), so an empty or foreign folder is a first start. Keep it one small function with a test for: no folder, an empty folder, a 4.7.0 folder.
2. `app-memory.sh` needs no workaround after that; say in its header that an empty `FORMWORK_HOME` is fine.

## Acceptance

- "Done means" passes, `npm run check` included.
- An update from 4.7.0 (folder with its files, no recorded version) still shows the note; a first install and an empty folder do not.
- Branch `fix/53-empty-home-first-start` from `main`, worktree `../md2docx-fix53`. Report (at most 15 lines) to the file the coordinator names. Clean up per Disk hygiene.

Note: another agent works on app idle memory (task 3) at the same time and may touch `app-memory.sh` or the update dialog. Change only the lines above; if you meet a conflict on `main`, report it.
