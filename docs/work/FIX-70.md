# FIX-70: Layout hints follow the table style, bake window and UI text (Sonnet)

Goal: the Layout tab's "Modèle :" hint for table width and split rows says what an unset setting really gives, the bake window says that baking changes the template's own tables that use the style, and the small UI text issues are fixed.

Read:
- AGENTS.md (Done means, principles, Disk hygiene);
- `docs/work/GATE-4.12.md` code findings 2, 3, 6 and doc finding 6; `docs/work/V4.12.md` points 9 and 10;
- `docs/spec/app.md` (Layout tab, bake window), PITFALLS LAY-09;
- `crates/docx/src/template/layout_report.rs` (lines 45–60, `table_facts`), `crates/cli/src/mcp/guide.md` (line 39), `app/src/lib/screens/profiles/layout.ts` (style names), `BakeDialog.svelte`, `app/src/lib/i18n/fr.json` (lines 373, 407).

Owns: the files above, their tests (docx test binary; vitest), the app strings (fr, en), LAY-09 in `docs/pitfalls/LAY.md`, the bake sentences of `docs/spec/profile.md`, `docs/spec/md-to-docx.md` line 40, the `docs/spec/app.md` sentences, a CHANGELOG `[Unreleased]` line.

## User decisions

- 2026-12-12: "Pour les options de mises en pages, certaines n'ont pas le choix "Comme le modele" comme par exemple celle des tableaux, il faut que toutes aies l'option"
- 2026-12-12: "Pour l'integration dans le modele, la disposition des tableaux peut etre defini dans un template word, et la j'avais passé de auto  pleine largeur et je n'ai pas pu integrer."

## Deliver

1. The layout report gives the table width and split rows from the table style first (`table_facts`: `full_width`, `cant_split`), then from the sample tables, so "Modèle : …" matches what "Comme le modèle" writes. The MCP guide line says the same.
2. The bake window, LAY-09 and the spec bake sentences say in one line that baking into the table style also changes the template's own tables that use it (cover, header, version table).
3. `docs/spec/md-to-docx.md:40` no longer calls `width: content` the default.
4. The style name shows as Word shows it in the UI language ("Grille du tableau" in French for `Table Grid`), reusing the existing style-name translation; French strings use ’ like the rest of the catalog (fr.json 373, 407; 406 quotes the user and stays).

## Acceptance

- "Done means" passes, with `cargo clippy -p formwork-app --all-targets -- -D warnings`, `cargo test -p formwork-app`, `npm run check`, vitest.
- Tests: a template whose samples fit content but whose style is 100 % wide reports full width; one whose style keeps rows whole reports it; the style name in French.
- Visual check: resized screenshots (`sips -Z 1000`) of the Layout tab hint and the bake window line.
- Branch `fix/70-layout-hints`, worktree `../md2docx-fix70`. Report (at most 15 lines) to the file the coordinator names. Keep the worktree for the verifier.

Out of scope: fields (FIX-69); CHANGELOG Library API, Compatibility and GUIDE (WP-155).
