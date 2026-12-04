# FIX-9 — Two tables in a row become one table in Word

Goal: two tables that follow each other in Markdown stay two tables in Word and LibreOffice.

Read: AGENTS.md · SPEC §7 (tables) · PITFALLS TBL rows · `crates/docx/src/write.rs` and its body emission, `crates/docx/src/html_table.rs`, `crates/docx/src/read/{mod.rs,table.rs}` · the fixture layout in `tests/fixtures/tbl/`
Owns: `crates/docx/src/write.rs` (and `write/`), the reader only if it must skip the separator, their tests, one new fixture `tests/fixtures/tbl/TBL-10-adjacent-tables/`, a new PITFALLS row TBL-10, one line under "Fixed" in the `[2.0.0]` entry of `CHANGELOG.md`

## Defect

Found at the phase 10 gate. The Markdown had a pipe table, a blank line, then an HTML `<table>` with merged cells. The DOCX body holds `</w:tbl><w:tbl>`, with no paragraph between the two tables. Word draws and edits them as one table, and its columns do not line up, because each part keeps its own grid. Two pipe tables separated by a blank line hit the same defect. This is an OOXML rule: two tables must be separated by a paragraph, or Word joins them.

## Deliver

- **Writer.** Between two consecutive tables in the body, write one empty paragraph. Use the same empty-paragraph style the writer already uses elsewhere; if none exists, use `Normal`. Do the same for tables nested in a quote or alert, if the writer can emit two tables in a row there.
- **Reader.** DOCX → Markdown must give back two tables and no stray empty paragraph or blank block. Check the source reuse path (`reuse.rs`): an unchanged pair of tables still comes back byte for byte.
- **Fixture.** `TBL-10-adjacent-tables` holds two pipe tables, then a pipe table followed by an HTML table with `rowspan` and `colspan`. Follow the layout of the other `tbl/` fixtures; the round-trip test must pass.
- **PITFALLS.** A new row: TBL-10, ⇄, "Two tables with nothing between them become one table in Word.", "→ an empty paragraph between them. ← that paragraph is not content."

## Acceptance

- The "Done means" checks in AGENTS.md pass, including the round trip of the new fixture.
- A unit test asserts the paragraph between two tables in `document.xml`.
- `scripts/libreoffice-check.sh` and `scripts/schema-check.sh` pass on the fixtures. They run in the Linux CI on push; quote the run.
- Do not drive Word. The coordinator checks it in Word on the user's Mac after the merge.

## Out of scope

- Tables directly before the end of the body or a section: check that the writer already ends with a paragraph, and report if it does not, but do not change it here.
