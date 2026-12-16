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
