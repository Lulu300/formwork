# FIX-18 — Profiles list state and PDF retry detail (3.0.2)

Goal: the Profiles list keeps its search and grouping across a visit to the editor, and a failed PDF retry from the file detail lets the user read its technical detail.

Read: AGENTS.md (with Disk hygiene and Private files) · SPEC §14 (app) · `app/src/lib/screens/ProfilesScreen.svelte`, `profiles/ProfileList.svelte`, `profiles/Editor.svelte` · `app/src/lib/nav.svelte.ts` · `app/src/lib/screens/home/FileDetail.svelte`, `home/Home.svelte`, `home/home.ts` · `app/src/lib/components/PdfFailedDialog.svelte`, `ResultSection.svelte` · `app/src/lib/screens/ConvertScreen.svelte` (how the work screen shows a failed PDF) · the 3.0.1 gate report `<scratchpad>/gate-301-report.md` (Remarks)
Owns: `app/src/**`, app tests, SPEC §14 where it describes these screens, one line under `[Unreleased]` in `CHANGELOG.md`

## Context

Patch release 3.0.2, wave 1, in parallel with FIX-17 (documents only). Both defects come from the 3.0.1 gate.

## Deliver

1. **Profiles list state.**
   - The defect: the search text, the grouping and the language filter of the Profiles list reset when the user opens a profile in the editor and comes back. The list is unmounted while the editor is shown (`ProfilesScreen.svelte`).
   - Keep that state for the session: back from the editor (saved or cancelled), after a tab switch, and after visiting other tabs.
   - Also keep the scroll position if it costs little.
   - A profile saved, added or removed in the editor must show in the list as before.
   - Do not keep the list mounted behind the editor just for this if a small state store does the job: FIX-16 cut idle memory, and it must stay under 100 MB.
2. **PDF retry from the file detail.**
   - The defect: "Réessayer le PDF" in the home file detail reports a failure only as a toast. The technical detail (FIX-14, `render_apart`) cannot be read afterwards.
   - Show the failure as the work screen and the home retry do: the same `PdfFailedDialog`, with the folded "Détail technique", "Copier le détail" and "Réessayer le PDF".
   - Reuse the existing component and logic; do not duplicate them.
   - The entry keeps its `pdf_error` and its status as today.
3. Tests (vitest) for both. Run the manual check in the built app:
   - launch it with `open -g`, with `FORMWORK_HOME` set to a `mktemp -d -t formwork-XXXX` folder and synthetic files only;
   - for a failing PDF, use LibreOffice through a failing `SOFFICE` wrapper, as the FIX-12 and FIX-14 verifiers did;
   - no Word;
   - drive the app with `orca computer` in the background (guide: `orca skills get computer-use`), and keep screenshots in your scratchpad.

## Acceptance

- The "Done means" checks in AGENTS.md pass, including `npm run check`, `npx vitest run` and `cargo test -p formwork-app`.
- Both defects are fixed, shown by tests and screenshots.
- Idle memory is still under 100 MB: run `scripts/app-memory.sh` three times on a release bundle, on a quiet machine.
- The CI pushed for your branch is green on Linux. Quote the run.
- Test files are synthetic. Never read `samples/` or the user's real Formwork folder. Never write the user's real organization name, or anything derived from it, into the repo, a commit or a test: use fictitious names such as Acme.

## Out of scope

- Document rendering (FIX-17).
- Native file dialogs and drag and drop: the user tests them by hand.
