# WP-194 report

Branch `wp/194-app-template-tools`, base `2350a4c51a1af5b2ce7c4c2d0a1b06dfd15206b9`, rebased onto the new base `57dc210566d082cad5c98055807d6bf01e7e3f0d`, work tips `7063f78c` and `6e088f09` (review fixes) (first base `2350a4c5`, first tip `a9930dbc`).

## Result

1. **Check on demand.** The "⋯" menu of each language card's Word line has "Check the template" ("Vérifier le modèle"), enabled for an installed profile. `checkTemplateNow` (`actions.ts`) runs `checkTemplate` and puts the result in `editor.checked`, so `ReplaceCheck.svelte` shows it. Title "Check of the FR template" when nothing is pending (`check.titleNow`); Accept and Restore show only while `check.pending`, calling the existing `acceptTemplate` and `restoreTemplate`. A check of the language already shown refreshes in place and keeps its matched fields. A failure shows in the editor's error banner; the panel scrolls into view. The check goes through `CardActions.check`, wired in `GeneralTab.svelte`. No change in `app/src-tauri` or `profile-editor.svelte.ts`.
2. **Inspect without a profile.** "Inspect a Word template…" sits in the header actions of `ProfileList.svelte`, before "Import…" and "New profile", same button style (acceptance item 4): pick a `.docx`/`.dotx`, then `InspectDialog.svelte` (read-only): language, proposed fields with their place, every place with the fields using it, body start, named styles, warnings. It calls only `inspectTemplate`, `templateLanguage` and `templatePlaces`. "Create a profile from it" hands the file over (`startFrom`, `takeStartFile` in `inspect.ts`); the new-profile editor takes it on mount and runs `chooseTemplate`.
3. Texts: `check.titleNow`, `card.checkTemplate`, `inspect.*` in `en.json` and `fr.json`. Spec: two bullets in `docs/spec/app.md` (§14).

## Tests

Vitest: `actions.test.ts` (check shown with labels, refresh in place, accept and restore called through a real `ProfileEditor`, no id, failure), `replace-check.test.ts` (on-demand title, no choices), `inspect.test.ts` (reads only, no save or replace, failure, named styles, hand-over once, `startFromHandedOver` starts a new editor from the file and leaves an installed one alone; the editor's `onMount` calls it).

## Evidence

- `fw check WP-194` (fw archived from the new base): scope OK.
- `cargo clippy -p formwork-app --all-targets -- -D warnings`: clean. `npm run check`: 0 errors, 0 warnings.
- `fw verify WP-194 --base 57dc2105…` at tip `6e088f09`, tree `0e55a706`: 258 s; cargo test 1962 (9 unavailable), node 74, `cargo build -p formwork` ok, npm test 578, app tests 136 (2 unavailable). Log: `$TMPDIR/formwork-wp194-scratch.XXXX.FH2Kig2uBA/second.log`.

## Open points

- Screenshot: `$TMPDIR/formwork-wp194-scratch.XXXX.FH2Kig2uBA/profiles-header.png` shows the Profiles header with the new button. Orca refuses to click "Inspect…" (native file dialog) and the card "⋯" menu without taking the foreground, which I did not do: the inspect window and the check panel are unseen on screen (the SSR tests cover the panel).
- The check runs on the stored template, not on unsaved draft fields.
- No component test for the list header or the card menu (no screen harness); the logic they call is tested. Review fix: unused texts `inspect.hint` and `card.checkFailed` removed.

## Cleanup

Removed: temporary Formwork homes, fw archives, the app and Vite processes, my first screenshot copy. Mistake: during the first run I deleted every `*.png` in the shared `$TMPDIR/orca-computer-use` folder, which may have held other sessions' screenshots; I should have removed only my own files. Nothing was recoverable. Retained: worktree `target/` (11 GB), `app/node_modules` (115 MB), scratch (about 0.5 MB).
