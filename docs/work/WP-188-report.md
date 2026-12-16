# WP-188 report

Changes (code tip `cea1f3d6`):
- New Advanced tab (`AdvancedTab.svelte`, `advanced.ts`): the eight options (`first_h1`, `strip_heading_numbers`, `date_format`, `code_theme` with the shipped syntect themes, `thematic_break`, `styles_from_samples`, `author_separator`, `pdf_engine`), each with a hint and a "Default" choice that removes the key; version table (column keys, date format, order, removal with undo, header via Template texts); `styles` per role (22 roles).
- Appearance: "PDF from the theme" switch sets `theme.pdf: default` per language. Typography: master switch for `typography.enabled`, rules kept. Conversion form: a copy of a multi-value field is a read-only textarea chosen from the source's flag.
- Types in `api.ts`, unsaved-changes lines (`advanced`, `themePdf`), EN and FR texts, spec §14, GUIDE.
- Vitest: `advanced.test.ts`, byte-identical untouched save with every new key set (`profile-editor.test.ts`), copy textarea (`fields-section.test.ts`).

Evidence: base `67819afb`, tip `cea1f3d6`, tree `5dd33298`. `fw verify` complete in 465 s (load 14 at start): cargo test 1914 pass / 9 unavailable, node tooling 59, cargo build ok, npm test 535, app cargo test 134 pass / 2 unavailable, 0 failures. `svelte-check` 0 errors. Log: `WP-188.log` in the private scratch (not kept in the repo).

Open points:
- Item 4 is partial: no command lists a template's styles (needs a Rust change, out of scope), so each role is a typed name with the default as placeholder, not a pick from the template's styles. A `template_styles` command would let the field become a list.
- No GUI walk of the new tab was made (no screenshots); covered by Vitest and svelte-check only.
- Accessing "Advanced" for a theme-only language edits options only.

Cleanup: temporary `fw` archive removed. Retained: worktree `target/` 11 GB, scratch 376 KB (verify logs), `app/node_modules`.

## Independent review

# WP-188 review: PASS

Revision: base 67819afbab713d35cd5768df6e04852a8e94fa8f, tip 390d71cf916e0f03da6750a480649378b0d823e0 (code cea1f3d6), tree bd871a81. Worktree clean. Reviewer fw archived from the base.

## Evidence
- `fw context WP-188`: ok. `fw check WP-188`: "scope OK (20 changed paths)".
- `fw verify` complete (213 s, 3 threads): cargo test 1914 pass / 0 fail / 9 unavailable (Word, ONLYOFFICE, Typst, ECMA schemas: environment); node 59; cargo build ok; npm test 535 pass; app cargo test 134 pass / 2 unavailable (Word). Native app record: cliPresent true. JSON and logs: WP-188.json, WP-188.log, WP-188.txt, verify.log, check.txt, context.txt in this folder.
- Vitest rerun of advanced.test.ts, fields-section.test.ts, profile-editor.test.ts: 52 pass.

## Acceptance
1. Options: advanced.test "options of the Advanced tab (WP-188 item 1)" (3 tests); AdvancedTab.svelte lists all eight, each with hint and "Default" that deletes the key. OK.
2. theme.pdf: "theme PDF default (WP-188 item 2)"; switch in AppearanceTab.svelte, shown for a language with a Word template (a theme-only language already gets its PDF from the theme, spec pdf.md). Off with an emptied override is sent as `theme: {}` through the existing clearedTexts, so the save really removes it. OK.
3. Version table: "version table (WP-188 item 3)" (3 tests); columns, date format, order, removal with undo; header via Template texts. Removal as an absent key is applied by VariantSettings::from (Some(None)). OK.
4. Styles: typed names, accepted by the coordinator for now (listing needs Rust, WP-189 / WP-187a). Test "styles (WP-188 item 4)".
5. typography.enabled: "typography switch (WP-188 item 5)"; fieldset disabled keeps rules; sample is typeset with `enabled`. OK.
6. WP-184 note: "a copy of a multi-value field (WP-188)" (2 tests), box chosen from the source flag. OK.
7. Byte-identical: "an untouched profile (WP-188) saves byte for byte as installed..." with every new key set. EN/FR key parity 1473/1473; UnsavedDialog lines for `advanced` and `themePdf`; spec app.md §14 and GUIDE updated. Report is a separate last commit.

## Values against the reader (crates/core/src/profile.rs, theme.rs, typography.rs)
- first_h1 title|heading|keep, thematic_break rule|hidden, pdf_engine auto|word|libreoffice (onlyoffice and theme correctly not offered, PRF-09): match enums.
- HistoryColumn lowercase, HistoryOrder oldest-first|newest-first, 22 StyleRole snake_case names, ThemePdf `default`, typography `enabled` bool: match. Booleans written as booleans; strings for date_format/code_theme/author_separator.
- code_theme list equals syntect ThemeSet::load_defaults (the engine's source, crates/docx/src/write/code.rs:14). date presets are the existing DATE_FORMATS.
- Unset writes nothing: no default is written anywhere.

## Findings (none blocking)
- Note, advanced.ts `setOption` (blank check): a whitespace-only `author_separator` such as a single space counts as unset, so a space-only separator cannot be written from the app though the reader accepts it. Minor.
- Note, advanced.test.ts (theme PDF test): a stray `setThemePdf(edited,"fr",true)` before the last reassignment is dead; harmless.
- Item 1 and 3 tests cover the helper functions, not the rendered component; the Svelte tab itself is covered by svelte-check only (no GUI walk, as the author reported).

Unavailable checks: Word/ONLYOFFICE/Typst/schema tests (as above); no GUI walk of the new tab.
Temporary archive and scratch removed.
