# FIX-12 — Home, history and work screen defects (3.0.1)

Goal: the home page, the history and the work screen behave right in the cases the phase 13 gate found.

Read: AGENTS.md (with Disk hygiene) · `docs/work/archive/V3.md` (D17–D20, D22) · SPEC §14 (Convert, home, history) · `docs/work/STATUS.md` ("Backlog from the phase 13 gate") · the gate report `<scratchpad>/gate13-report.md` (D3–D6) · `app/src/lib/screens/home/**`, `app/src/lib/screens/ConvertScreen.svelte`, `app/src/lib/components/{Output,Result}Section.svelte`, `app/src/lib/{work.svelte.ts,history.svelte.ts,pinned.svelte.ts,convert.ts}`, `app/src-tauri/src/{history.rs,pinned.rs,commands.rs}`
Owns: the files above; their tests; their texts in `app/src/lib/i18n/{en,fr}.json`; SPEC §14 if a rule changes; one line under `[Unreleased]` in `CHANGELOG.md`

## Context

Patch release 3.0.1, wave 1. FIX-13 (settings, profiles, picker texts), FIX-14 (PDF engine and messages) and FIX-15 (engine and built-in template) run in parallel; shared files (`i18n` JSON, `commands.rs`, `lib.rs`, `api.ts`) get additions only, and the coordinator resolves conflicts at merge.

## Deliver

1. **A failed PDF survives a restart.**
   - **History:** when the PDF of a conversion fails, the entry records that it was asked for and failed (with the error key).
   - **After a restart:** the recents and the file detail show it, e.g. "Word à jour · PDF non créé", and offer "Réessayer le PDF", which goes through the same `export_pdf` path and updates the entry.
   - **Rule:** never shown as "à jour" for the PDF.
2. **Statuses refresh on a tab switch** too, not only on window focus or a click in the column: coming back to the Convert tab rereads the statuses of the shown folder and of the recents. Keep it cheap: one read per folder at a time, as today.
3. **After "Reconvertir" from the recents,** the output card shows the names that will really be written (the `_2` names when the existing-file setting keeps both), and it does not show "Revenir au choix par défaut" unless the user changed the folder.
4. **Subfolder chevron:** an expanded subfolder's chevron points down. Check it in a foreground capture; fix it if the state is wrong.
5. **Convert form and profile edits:** if the profile used on the work screen is edited and saved meanwhile in the Profiles tab, the work screen reloads its fields (keeping the values typed), or says that the profile changed. Reproduce first; if it already works, say so and add a test.

## Acceptance

- The "Done means" checks in AGENTS.md pass, including `npm run check`, `npx vitest run`, `cargo test -p formwork-app`.
- One test per item (Rust for the history record, Vitest for the UI logic).
- **Manual check on macOS** (`npm run tauri dev`, `FORMWORK_HOME` in a `mktemp -d -t formwork-XXXX` folder, synthetic files, LibreOffice; force a PDF failure with a failing `SOFFICE` wrapper; never the user's real Formwork folder, never `samples/`): items 1–5. Screenshots listed in the report.
- **CI:** the Linux CI passes on push. Quote the run.
