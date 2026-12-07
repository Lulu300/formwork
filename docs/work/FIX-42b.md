# FIX-42b: app language and polish (Opus)

Goal: fix the app's language slips and the small polish items left from 4.2 and 4.3, and add the FIX-42a switch to the profile editor.

Read:
- AGENTS.md, including Disk hygiene;
- `docs/spec/app.md` (§14) for the screens below;
- `docs/work/V4.md`, D15 (inner scroll boxes in the place lists);
- the FIX-42a report and its change to `docs/spec/profile.md` (the proofing option);
- the files named below.

Owns:
- `app/src/**` and `app/src-tauri/src/**`, with their tests;
- `scripts/app-screenshots.sh` (new), for item 7;
- `docs/spec/app.md`, for the items below.

## Deliver

1. **"Convert again" keeps `und`** as the language (`app/src/lib/work.svelte.ts`). It must keep the language of the first conversion.
2. **One rule for a profile's parts when the pinned language is missing.** `ConvertScreen.svelte` uses `variantParts`; `home/home.ts` `folderParts` falls back to `familyParts`. Pick one rule, put it in one function, call it from both.
3. **D15.** The place lists (`profiles/PlacePicker.svelte`) keep an inner scroll box in short windows. Let the page scroll instead, as D15 asks.
4. **An inherited theme text** shows as a "Comme FR : …" placeholder in the empty field, not as a separate tag.
5. **A re-mark inside a field save** gives no "previews stale" line. Show the line, as other changes that make previews stale do.
6. **`ThemeWordsDialog`** has no component test. Add one in the existing vitest setup.
7. **An app screenshot script** (`scripts/app-screenshots.sh`): WP-99 and WP-101 each built their own. It launches the release bundle in the background with a temporary `FORMWORK_HOME`, uses the `FORMWORK_TOUR` mode of `app-memory.sh` to reach a screen, and saves a window capture resized with `sips -Z 1000`. It never sends clicks or keys and never takes over the screen. Reuse `app-memory.sh`'s helpers; do not duplicate them.
8. **The proofing option** of FIX-42a: the variant key `align_proofing` (bool, absent = off; not under `options:`), which `get_profile` shows only when true and a save that leaves it out keeps. Add a switch for it on each language of the profile editor, in French and English, with one line saying what it does. The `TPL-14.other-languages` problem that `check_template` and replace report has no `fix` yet: if the app shows that problem, offer turning the switch on from there.
9. **A visual pass at the minimum window size (900 × 600)** with the script: every screen, and the language row of a built-in theme's work screen. Fix what is cut or overlaps. List the screens checked in the report.

## Tests

- vitest for items 1, 2, 4, 5, 6 and 8, in the existing test files where one fits.
- `cargo test -p formwork-app` for any Rust change.

## Acceptance

- "Done means" passes, with `cargo test -p formwork-app`, `cd app && npm run check` and vitest.
- The screenshots of item 9 are reviewed by you before the report; attach their paths (in your scratchpad, not the repository).
- Never touch `/Applications/Formwork.app`, `/usr/local/bin/formwork` or the real Formwork folder. Never start Word on the Mac: previews with `--pdf-engine libreoffice` or a theme only.
- Branch `fix/42b-app-polish` from `main` after FIX-42a and FIX-39 are merged (FIX-39 also changes `app/src`), in `../md2docx-fix42b`.
- Report in at most 15 lines, with the changelog lines and what you cleaned up.
