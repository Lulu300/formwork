# FIX-41: efficiency leftovers (Sonnet)

Goal: remove the repeated work that WP-91 to WP-96a left, keeping only the changes a timing shows.

Read:
- AGENTS.md;
- `docs/work/EFFICIENCY.md`, the "Rules" and "Baseline" sections;
- the code named below, and its tests.

Owns:
- `crates/docx/src/write.rs`, `crates/docx/src/write/`, `crates/docx/src/template/` (`read_back.rs`, `inspect.rs`, `mod.rs` and what they call), `crates/docx/src/markdown.rs`;
- `crates/core/src/front_matter*` and the YAML reading of variants and themes in `crates/core/src/family.rs` (FIX-38 changes `template_lang` in the same file at the same time: do not touch it);
- `crates/ops/src/convert.rs`, `crates/ops/src/document.rs`, `crates/ops/src/summary.rs`, `crates/ops/examples/perf.rs`, only for the items below;
- the crates' existing test binaries.

## Deliver

Each item: measure before, change, measure after. Keep a change only if the timing or the peak memory improves clearly, or if it removes code with no loss. Drop the others and say so.

1. Typography runs twice on the same text in `write.rs`. Run it once.
2. `template/read_back.rs` parses the document once per field. Parse once per document.
3. `inspect::scan` reopens the package that its caller already opened. Pass the open package.
4. `read_range` (`template/mod.rs`) parses the whole document to read one range. Stop at the end of the range.
5. `check` parses the Markdown twice: the lint tree is not shared with the conversion. Share it.
6. The front matter YAML is parsed twice in one conversion. Parse it once and pass the result.
7. Variant and theme YAML still take several passes (left over from WP-91). Read each once.
8. `toc_entries_xml` calls `find_style_id` inside a loop. Call it once, before the loop.

Use `cargo run --release -p formwork-ops --example perf` (three runs; add `--full` where it covers the item). Add a timing to `perf.rs` only if no existing one covers an item you keep. Note the load average with each set of runs, as AGENTS.md asks.

## Tests

- No new test file. The existing tests must pass unchanged, which shows the output did not change.
- Add a test only where a change opens a new path (for example `read_range` stopping early on a range at the end of the document).

## Acceptance

- "Done means" passes.
- A before and after table in the report: item, measure, before, after, kept or dropped.
- Converted outputs are byte for byte the same as before on the fixtures (`scripts/convert-fixtures.sh` into two `formwork-` temp folders, before and after, then `cmp`; DOCX timestamps aside).
- No public WP-00 contract changes.
- Branch `fix/41-efficiency` from `main`, in `../md2docx-fix41`.
- Report in at most 15 lines plus the table, with the changelog lines and what you cleaned up.
