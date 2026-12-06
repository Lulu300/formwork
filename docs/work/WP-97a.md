# WP-97a: desktop app front-end memory and debouncing (Sonnet)

Goal: lower the app's idle and post-browse memory from the Svelte side, and stop per-keystroke IPC calls.

Read:
- AGENTS.md;
- SPEC §14 (`docs/spec/app.md`), §15 (`docs/spec/README.md`: idle memory target, `scripts/app-memory.sh`);
- `app/src/routes/+page.svelte`, `app/src/lib/screens/{ConvertScreen.svelte, SettingsScreen.svelte}`;
- `app/src/lib/screens/home/{Home.svelte, FolderView.svelte, home.ts}`;
- `app/src/lib/screens/profiles/{Editor.svelte, ThemePreview.svelte, PreviewPage.svelte, ThemeGallery.svelte, TemplatePreview.svelte, AppearanceTab.svelte, FieldsTab.svelte, GeneralTab.svelte, TypographyTab.svelte, FieldEditor.svelte, profile-editor.svelte.ts, theme-catalog.svelte.ts}`;
- `app/src/lib/ui/{Select.svelte, Menu.svelte}`.

Owns:
- `app/src/**` except `app/src/lib/api.ts`;
- vitest tests in `app/src/`.

## Deliver

1. **Less DOM and fewer live images.**
   - Unmount or blank the `ThemePreview.svelte` `<iframe>` (rendered at 200% then scaled) while the Profiles tab is hidden (`+page.svelte:120-130`, `ThemePreview.svelte:151-158, 274-284`).
   - `loading="lazy" decoding="async"` on preview `<img>`s (`PreviewPage.svelte:14`, `ThemeGallery.svelte:47`, `TemplatePreview.svelte:113`, `ThemePreview.svelte:146`, `AppearanceTab.svelte:352`).
   - `Select.svelte:186-212` and `Menu.svelte:118-146`: `{#if open}` instead of `hidden={!open}` (removes 900–1,800 hidden font `<li>`s from `AppearanceTab.svelte:331-342`), keeping keyboard navigation and ARIA.
   - Mount Settings sections on demand (`SettingsScreen.svelte:66-75`).
   - Clear `covers` on `reloadProfiles()` (`theme-catalog.svelte.ts:74-76`); drop stale `FolderView.svelte` `lines` entries and timers (`ui/copy.svelte.ts:23`, `FieldsTab.svelte:140-142`).
2. **Debounce and stale guards.**
   - Debounce `api.outputPaths` (`ConvertScreen.svelte:267-287`, about 200 ms) and re-run it only when a field or setting that affects output paths changes.
   - Debounce `api.slug()` (`GeneralTab.svelte:372`, `FieldEditor.svelte:94-99, 119`). Do not copy the slug rules into TypeScript.
   - `FieldsTab.svelte:73-86`: cache template places for the active language and template, recompute `used_by` locally on label or default edits; add stale-response guards there and in `GeneralTab.svelte:117` and `TypographyTab.svelte:91`.
3. **Theme preview reactivity.** `ThemePreview.svelte:42` derives only the theme fields of the active language (no `structuredClone` + `JSON.stringify` of the whole family per keystroke; avoid redundant clones in `profile-editor.svelte.ts:165-179`). Keep its state across section switches (`Editor.svelte:321-338`). Load the theme gallery when the Appearance tab opens, not when any themed profile opens (`Editor.svelte:126-128`); cap `loadThemeCover` at 2–3 concurrent calls (`theme-catalog.svelte.ts:87-96`).
4. **Listeners and formatters.** The drag-and-drop listener in `Home.svelte:76-97` does not run while Settings is shown; fix `onMount` returning a `Promise` in `ConvertScreen.svelte:289-300`; cache `Intl.PluralRules`, `Intl.ListFormat` and `Intl.RelativeTimeFormat` per locale (`screens/profiles/shared.ts:47`, `home.ts:88, 224`).

## Tests

vitest: closed `Select`/`Menu` have no option DOM and keyboard navigation still works; `outputPaths` debounce; `ThemePreview` ignores non-theme edits; `covers` cleared on reload; `Intl` formatters cached.

## Acceptance

- "Done means" passes, including `cd app && npm run check` and vitest. No visual change (reuse existing tokens and components).
- No real organization name; never read `samples/`.
- Branch `wp/97a-app-front-memory` from `main`, in `../md2docx-wp97a`.
- Report in at most 15 lines, with what you cleaned up.
