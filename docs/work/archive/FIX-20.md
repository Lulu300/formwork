# FIX-20 — Small-window layout: home, work screen, shared components (3.0.3)

Goal: home, the work screen, the preview window and the shared components are usable and tidy from 900 × 600 at 120 % zoom (750 CSS px) up to the default 1200 × 680.

Read: AGENTS.md (with Disk hygiene and Private files) · SPEC §14 · `docs/work/archive/V3.md` D24–D25 · `docs/work/archive/UI-AUDIT-303.md` (the audit, with causes and suggested fixes) · its screenshots in `<scratchpad>/ui-audit-303-shots/` · `app/src/lib/styles/layout.css` · `docs/work/STATUS.md` (3.0.2 gate backlog)
Owns: `app/src/lib/screens/home/**`, `app/src/lib/screens/ConvertScreen.svelte`, `app/src/lib/components/**`, `app/src/lib/ui/**`, `app/src/lib/profiles.ts`, `app/src/lib/screens/profiles/PreviewWindow.svelte`, `app/src/routes/+page.svelte`, the `layout.css` lines other than `--nav-rail`, app tests, one line under `[Unreleased]` in `CHANGELOG.md`

## Context

Patch release 3.0.3, in parallel with FIX-19 (editor, profiles, settings, picker) and FIX-21 (documents).

## Deliver

Fix these audit defects, following the audit's suggested fixes unless you find a simpler one:
- **D03 (blocks use).** Pinned folder tree: names unreadable, so files cannot be told apart at 120 %.
- **D04.** "Organization — name" titles hide the profile name: work screen, recents, folder header, pin dialog, preview window. Show the name first, with organization · kind on the second line. Keep the full title in tooltips and `aria-label`.
- **D05.** Output names lose their extension: keep `.docx` and `.pdf` visible.
- **D06.** Field form: long labels wrap over 3–5 lines and the inputs are misaligned. Use one column when the card is narrow.
- **D07.** The output card with "Convertir" scrolls out of view. Make it sticky.
- **D10.** The custom select's popup is clipped by its scroll container.
- **D11.** Dialog titles are unbounded.
- **D15.** Nested scroll areas.
- **D18.** Preview window: centered pages with a horizontal scroll.
- **3.0.2 gate backlog.** A file dropped while a Settings dialog is open switches to Convert and leaves that dialog open in the hidden panel. Close or keep the dialog consistently. `Modal.svelte` already waits for hidden panels; make the drop path respect it.

Keep the look of the default size unchanged, apart from what these fixes need. Keep idle memory under 100 MB.

Manual check:
- launch the built app in the background with `open -g -n --env FORMWORK_HOME=<mktemp -d -t formwork-XXXX>`;
- use synthetic stress data like the audit's: long names, a 5-level pinned folder with long names, a Markdown file raising several warnings. Use fictitious names only;
- use LibreOffice with a failing `SOFFICE` wrapper for the failure dialog. No Word;
- drive it with `orca computer` in the background, and resize your own window with System Events on your process's PID, without activating it;
- take screenshots at 900 × 600 at 100 % and 120 %, 1024 × 680 and 1200 × 680, before and after.

## Acceptance

- The "Done means" checks in AGENTS.md pass, including `npm run check`, `npx vitest run` and `cargo test -p formwork-app`.
- Each listed defect is fixed, shown by screenshots at the four sizes.
- No regression on the screens you own at the default size.
- Idle memory is measured three times with `scripts/app-memory.sh`; report the load with the numbers.
- The CI pushed for your branch is green on Linux. Quote the run.
- Never read `samples/` or the user's real Formwork folder. Never write the user's real organization name anywhere.

## Out of scope

- The editor, the Profiles list, Settings screens and the picker: FIX-19.
