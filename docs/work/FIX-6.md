# FIX-6 — Extra table cells, warning lines

Goal: fix the two defects found by the ACCEPT-3 CLI tests, so that no table text is lost and every warning points to the right line.

Read: AGENTS.md · SPEC §7 (tables) · PITFALLS TBL-* · `crates/docx/src/markdown.rs` (`parse`, `check`), `crates/docx/src/template/convert.rs` (`markdown_to_docx`), `crates/docx/src/write.rs` (tables), `crates/docx/src/emit.rs` (tables)
Owns: `crates/docx/src/markdown.rs`, `crates/docx/src/template/convert.rs`, table code in `crates/docx/src/write.rs` and `crates/docx/src/emit.rs` if needed, docx tests, `tests/fixtures/` (new fixture), SPEC §7, PITFALLS TBL rows

## Defects

1. **Extra cells are lost silently.** In a GFM table, a body row with more cells than the header loses the extra cells. GFM ignores them, and comrak drops them. Example: header `| A | B |`, row `| une cellule | deux | trois |`. "trois" is missing from the DOCX, and neither `check` nor `convert` warns.
2. **Warning lines differ.** `check` reports lines in the whole file. `convert` reports them in the body without the front matter. With a 3-line front matter, `check` says line 7 and `convert` says line 4 for the same HTML.

## Deliver

- **New TBL-08** (user decision: keep and warn). A table gets as many columns as its longest row:
  - the header and shorter rows are padded with empty cells;
  - the extra cells keep their inline content (code spans, escaped `\|`).
  - One TBL-08 warning per table, with the line of the first long row, at conversion and in `check`.
  - Column alignment for the added columns is the default.
  - Emitting Markdown from that table gives a well-formed GFM table: same column count in every row, header included.
- **One line offset.** `convert` warnings use whole-file lines, like `check`. Extract the front matter line offset that `check` computes into one helper, and use it from both. No second copy.
- **Docs.** The TBL-08 row in PITFALLS, and SPEC §7 if it describes tables.

## Acceptance

- The "Done means" checks in AGENTS.md pass.
- Tests:
  - TBL-08: `parse` and `check` on a table with one long row (content kept, one warning, right line);
  - a long row holding inline code with `\|`;
  - MD → DOCX keeps the extra text;
  - MD → MD emits a table with equal column counts;
  - a new fixture in `tests/fixtures/` covered by the round-trip harness.
- A test proves `convert` and `check` report the same line for the same warning in a file with front matter.

## Out of scope

- Rows with fewer cells than the header: GFM already pads them, so they are unchanged.
