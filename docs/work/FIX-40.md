# FIX-40: round trips (Opus)

Goal: a heading in a list item and a table in a quote come back where they were written, and an engine option that cannot apply says so.

Read:
- AGENTS.md, including Private files;
- `docs/pitfalls/LST.md`: LST-04; `docs/pitfalls/QUO.md`: QUO-02, QUO-05; `docs/pitfalls/TBL.md`: TBL-10;
- `docs/spec/docx-to-md.md` (§8) for lists, quotes and source reuse;
- `crates/docx/src/read/` and `crates/docx/src/reuse.rs`; `crates/cli/src/main.rs` and `crates/ops/src/convert.rs` for item 3.

Owns:
- `crates/docx/src/read/**`, `crates/docx/src/reuse.rs`, `crates/docx/src/write.rs` and `crates/docx/src/write/` (only for the quote and list bookmarks), and their tests;
- `crates/ops/src/convert.rs` and `crates/cli/src/main.rs`, for item 3 only;
- the message catalog entries a new warning needs;
- `docs/pitfalls/LST.md`, `QUO.md`, `TBL.md`, and `tests/fixtures/` for a new or changed fixture.

## Deliver

1. **A heading inside a list item** comes back as a separate heading before the list after DOCX → MD (same in 4.2.0). LST-04 says a heading of a list item reads back after its item, and unchanged, source reuse restores the list as written.
   - Reproduce it with the CLI on a synthetic file, in both cases: unchanged, and with the list edited (no reuse).
   - Fix it so that it matches LST-04. If LST-04 itself is wrong for this case, fix the rule and say why.
2. **A table inside a quote** leaves the quote after a Word save, with no warning.
   - Reproduce it on the Windows VM first: convert a synthetic Markdown file with a table in a quote, open and save it in Word (COM `Save`; see the Notes in `STATUS.md` for session 0), convert it back. Compare with the same file not saved by Word.
   - Find what Word changes (likely the `_FormworkQuote<n>` bookmark range around the table, QUO-02).
   - Fix it so the table stays in the quote. If it cannot stay, it comes back after the quote with a warning and a pitfall ID, never silently.
   - Use synthetic files only. Start Word only if WINWORD.EXE is not running; quit it after and kill only the process you started. Install nothing on the VM.
3. **`--pdf-engine` with no PDF output** (for example `--to docx --pdf-engine theme`) is accepted silently. Warn that the option has no effect, in the CLI and wherever ops takes the same input (MCP `pdf_engine`). One warning, through the message catalog, in English and French.

## Tests

In the existing test binaries:
- a heading in a list item: unchanged round trip gives the source back; edited, it comes back per LST-04 with its warning;
- a table in a quote, with the DOCX made as Word saves it (synthetic, built in the test from what you found in step 2);
- the `--pdf-engine` warning.
Add or update a fixture in `tests/fixtures/` only if the pitfall rule changes.

## Acceptance

- "Done means" passes.
- The Word check of item 2 is in the report: what Word changed and the result after the fix.
- No real organization name; never read `samples/`.
- Branch `fix/40-round-trips` from `main`, in `../md2docx-fix40`.
- Report in at most 15 lines, with the changelog lines and what you cleaned up (VM files included).
