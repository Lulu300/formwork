# FIX-19 — Small-window layout: editor, profiles, settings, picker (3.0.3)

Goal: every screen in this brief is usable and tidy from 900 × 600 at 120 % zoom (750 CSS px) up to the default 1200 × 680.

Read: AGENTS.md (with Disk hygiene and Private files) · SPEC §14 · `docs/work/archive/V3.md` D24–D25 · `docs/work/archive/UI-AUDIT-303.md` (the audit, with causes and suggested fixes) · its screenshots in `<scratchpad>/ui-audit-303-shots/` · `app/src/lib/styles/layout.css`
Owns: `app/src/lib/screens/profiles/**` except `PreviewWindow.svelte`, `app/src/lib/screens/picker/**`, `app/src/lib/screens/settings/**`, `app/src/lib/screens/ProfilesScreen.svelte`, `app/src/lib/screens/SettingsScreen.svelte`, the `--nav-rail` lines of `layout.css`, the editor's i18n labels, app tests, one line under `[Unreleased]` in `CHANGELOG.md`

## Context

Patch release 3.0.3, in parallel with FIX-20 (home, work screen, shared components, preview window) and FIX-21 (documents). The user reported D01 and D02.

## Deliver

Fix these audit defects, following the audit's suggested fixes unless you find a simpler one:
- **D01.** "Typographie" overflows the editor's side rail.
  - The user suggests the short label "Typo", with the full label as tooltip and `aria-label`.
  - Widening the rail is acceptable if it reads better. Check the English label too.
- **D02 (blocks use, also at the default size).** The "Donnera …" example crushes the file-name pattern field.
  - The pattern field must keep a usable width at every size.
  - The example wraps or truncates; it never shrinks the field.
  - The "+ Champ" button stays inside the field.
- **D08.** Search fields fixed at 160 px.
- **D09.** Picker header eats the height at 900 × 600 at 120 %.
- **D12.** Profile card organization · kind unbounded.
- **D13.** Settings default-profile row: the pills stack.
- **D14.** Recent-count select: blank for an unknown value, and its popup overflows.
- **D16.** Typography tab: controls not aligned.
- **D17.** Editor preview column keeps 168 px in T0.

Keep the look of the default size unchanged, apart from what these fixes need. Keep idle memory under 100 MB: no new heavy work at start.

Manual check:
- launch the built app in the background with `open -g -n --env FORMWORK_HOME=<mktemp -d -t formwork-XXXX>`;
- use synthetic stress data like the audit's: long names, long organization and kind, 3 languages, 12 fields with long labels, a long pattern. Use fictitious names only;
- drive it with `orca computer` in the background, and resize your own window with System Events on your process's PID, without activating it;
- for each defect, take screenshots at 900 × 600 at 100 % and 120 %, 1024 × 680 and 1200 × 680, before and after.

## Acceptance

- The "Done means" checks in AGENTS.md pass, including `npm run check`, `npx vitest run` and `cargo test -p formwork-app`.
- Each listed defect is fixed, shown by screenshots in your scratchpad, at the four sizes.
- No regression on the screens you own at the default size.
- The CI pushed for your branch is green on Linux. Quote the run.
- Never read `samples/` or the user's real Formwork folder. Never write the user's real organization name anywhere.

## Out of scope

- Home, the work screen, shared components (Select, Modal), the preview window and `profileTitle` callers: FIX-20.
