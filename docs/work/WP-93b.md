# WP-93b: linear-time Markdown parsing, typography and emission (Opus)

Goal: remove the quadratic hotspots in Markdown parsing, HTML tables, typography and round-trip emission, with byte-identical output.

Needs: WP-93a and WP-94a merged to `main` (same files, and `theme.rs` calls `Typographer`).

Read:
- AGENTS.md;
- SPEC §7 (`docs/spec/md-to-docx.md`), §8 (`docs/spec/docx-to-md.md`), §15 (`docs/spec/README.md`);
- `docs/pitfalls/MTH.md` (MTH-01), `TYP.md`, `QUO.md`, `TBL.md` (TBL-08);
- `crates/docx/src/{markdown.rs, html_table.rs, typography.rs, emit.rs}`;
- `crates/docx/src/read/inline.rs` (`nest`).

Owns:
- `crates/docx/src/markdown.rs`, `html_table.rs`, `typography.rs`, `emit.rs`, `read/inline.rs`;
- the `Typographer` call sites in `crates/docx/src/{write.rs, theme.rs, lib.rs, reuse.rs, template/convert.rs}` (only to switch to the in-place form);
- tests in `crates/docx/tests/`.

## Deliver

1. **Dollar math in one pass (`markdown.rs:216-236, 295-296, 334-395`).** Broaden `block_text_openers` so paragraphs with `:`, links, or table cells with `$` amounts (`Budget : 5 M$, 3 M$, …`) resolve text-only dollars in one pass, instead of re-parsing the whole document `k` times into the same `Arena`.
2. **`parse_cells` (`markdown.rs:900-915`):** pass a line offset instead of prepending `"\n".repeat(line - 3)` into the shared `Arena`.
3. **`decode_entity` (`html_table.rs:492-501`):** it runs a full `comrak` parse per `&entity;`. Use a direct decoder (numeric `&#…;` / `&#x…;` plus named entities), preferably from a crate already in the dependency tree.
4. **Typography (`typography.rs`).** Make `Line::matches` (`444-455`), `Line::apply` (`459-485`, one forward rebuild instead of `Vec::splice` per edit), `Line::text_of` (`396-402`) and `Line::em_dash` (`568-569, 605-606`, `sentence_ends()` computed once) linear. Add an in-place form (`apply(&self, blocks: &mut [Block])` or consuming `Vec<Block>`) so callers that own the blocks stop deep-cloning the AST (`161-165`); switch the callers and remove the cloning form if nothing else uses it.
5. **Left by WP-93a.**
   - `Line::literal_matches` (`typography.rs`, the literal scan that replaced the `keep_code_tags` regex) tries every code text at every character: make it linear in the text (e.g. Aho-Corasick from a crate already in the tree, or a first-char index) for documents with thousands of `<code>` texts.
   - In `html_table.rs`, closing a tag whose end tag matches no open tag scans every open tag: make it bounded.
6. **Emitter and reader (`emit.rs`, `read/inline.rs`).** Remove the O(N²) scans in `needs_escape` on `[`, `delimiter_run_is_active`, `merge_inline`, and `nest` (`read/inline.rs:1331-1358`).

## Tests

Add to `crates/docx/tests/all/`:
- A paragraph with 500 `5 M$` amounts and a table with amounts in cells parse in linear time (doubling the input roughly doubles the time) with unchanged output.
- `&amp;`, `&#233;`, `&#xE9;`, `&nbsp;` and an unknown entity decode as before in HTML table cells.
- Typography output is byte-identical on the existing fixtures.

## Acceptance

- "Done means" passes, plus `scripts/schema-check.sh`. All existing fixtures and round trips pass unchanged.
- `cargo run --release -p formwork-ops --example perf` is not slower than the baseline in `EFFICIENCY.md`.
- No real organization name; never read `samples/`.
- Branch `wp/93b-markdown-linear` from `main`, in `../md2docx-wp93b`.
- Report in at most 15 lines, with before/after `perf` timings and what you cleaned up.
