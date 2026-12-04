# FIX-17 — Code blocks and two-row table headers (3.0.2)

Goal: two code blocks in a row stay two blocks in Word and LibreOffice, and a two-row table header looks the same in LibreOffice as in Word.

Read: AGENTS.md (with Disk hygiene and Private files) · `docs/PITFALLS.md` (COD-*, TBL-*, TPL-05) · SPEC §5–§6 (blocks, tables) · `crates/docx/src/emit.rs` (`code_block`) · `crates/docx/src/write.rs` (tables, `w:tblHeader`) · `crates/docx/tests/default_profile.rs` (`TABLE_HEADER`, the built-in `TableGrid` style) · `scripts/default-previews.sh` · the 3.0.1 Word checks summary `<scratchpad>/word-checks-3.0.1.md`
Owns: `crates/docx/**`, `profiles/default/**` (template and shipped previews, only if the style changes), `tests/fixtures/**` (new synthetic fixtures), `docs/PITFALLS.md`, SPEC §5–§6, one line under `[Unreleased]` in `CHANGELOG.md`

## Context

Patch release 3.0.2, wave 1, in parallel with FIX-18 (app only). Both defects come from the 3.0.1 Word checks.

## Deliver

1. **Two code blocks in a row.**
   - The defect: two fenced code blocks separated only by a blank line render as one continuous grey block in Word and in LibreOffice. The reader cannot see that there are two blocks.
   - Find the cause. The likely one: adjacent paragraphs with the same shading or borders are merged by Word and LibreOffice.
   - Fix it so that each block stands alone in both applications, with a visible gap between them.
   - The look of a single code block must not change.
   - The way back (DOCX → Markdown) must give two blocks again, with the same content. Check what it gives today: if it already merged the blocks, that is content loss, and this fix covers it too.
   - Add a fixture and a pitfall ID (COD-*), and test both directions.
2. **Two-row table header in LibreOffice.**
   - The defect: with the built-in profile, a table whose header has two rows (HTML table with `rowspan` or `colspan` in `<thead>`, see `TBL-09-row-and-column-spans`) gets an accent rule between the two header rows in LibreOffice. Word draws one rule under the whole header.
   - Make LibreOffice draw one rule under the whole header, like Word. Keep Word's rendering as it is, and keep one-row headers unchanged in both.
   - If the built-in template's table style changes, regenerate the shipped previews with `scripts/default-previews.sh`.
     - Word on this Mac is allowed only through Formwork's granted `word-export` folder, as FIX-15 did.
     - Quit Word only if it was not running before, and never close a document you did not open.
     - The staleness test must pass.
   - If the fix is in the writer instead (for example, cell properties on the last header row), make sure company templates with their own table styles are not affected.
3. Look at both fixes in Word and in LibreOffice PDFs (render to PNG), not only in the XML.

## Acceptance

- The "Done means" checks in AGENTS.md pass, plus `scripts/libreoffice-check.sh` and `scripts/schema-check.sh`.
- Both defects are fixed in Word for Mac and LibreOffice, shown by PNG renders kept in your scratchpad.
- No change to documents without consecutive code blocks or two-row headers. Compare the DOCX of all `tests/fixtures/` before and after: only the expected parts may differ.
- The CI pushed for your branch is green on Linux. Quote the run.
- Test files are synthetic. Never read `samples/`. Never write the user's real organization name, or anything derived from it, into the repo, a commit or a test: use fictitious names such as Acme.

## Out of scope

- Any app change (FIX-18).
- Other table styles, and company templates' own styles.
