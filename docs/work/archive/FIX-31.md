# FIX-31: torture corpus findings, DOCX → Markdown (4.1)

Goal: fix the WP-69 torture failures met on the way back (DOCX → MD and source reuse): items 4, 5, 6, 7, 9, 12, 13, 17, 18, 19 and 20 of `docs/work/archive/WP-69-report.md`. FIX-30 fixes the conversion side in parallel.

Read:
- AGENTS.md;
- `docs/work/archive/WP-69-report.md`: each item gives its case, what happens, where, and a suggested fix;
- `tests/fixtures/torture/README.md`;
- `crates/cli/tests/torture.rs`;
- `crates/docx/src/reuse.rs` (source reuse) and `crates/docx/src/read/`;
- PITFALLS TBL-04/09, HTM-01/02, QUO-01/02/05, LST-04/06, IMG-04/08/10, HDG-06, INL-01, FMT-09.

Owns:
- `crates/docx/src/reuse.rs`;
- `crates/docx/src/read/`;
- `crates/docx/src/html_table.rs`;
- `crates/docx/src/emit.rs` (comments);
- the parts of `crates/docx/src/write.rs` that items 5 and 7 need;
- in `crates/core/src/front_matter.rs`, the writer path only (item 13 and nulls on the way back). FIX-30 owns the parse and load path: keep your edits there small and local;
- the torture sidecars and `known` lines of your cases;
- tests; `docs/PITFALLS.md`; one `CHANGELOG.md` line per user-visible fix, under the unreleased 4.1 section.

## Deliver

1. **Item 4.** HTML tables without merged cells come back as HTML by source reuse when unchanged, and a table without `<thead>` gets no promoted header row (TBL-09, TBL-04).
2. **Item 5.** A multi-line HTML comment comes back as one comment (HTM-02).
3. **Item 6.** Adjacent nested quotes are restored by source reuse when unchanged (QUO-01).
4. **Item 7.** A table or a heading inside a list item:
   - warns with a LST-04 message, not QUO-05;
   - is restored by source reuse when unchanged.
5. **Item 9.** A remote or missing image that the conversion replaced by its alt text comes back as `![alt](url)`, as PITFALLS IMG-08 says.
6. **Item 12.** A list in an HTML table cell keeps its items apart in the Word cell (HTM-01).
7. **Item 13.** The front matter comes back as the user wrote it when the fields read back equal it (key order, quotes, flow lists, block scalars). Only changed keys are patched, by the FMT-09 rules. Use the next free FMT ID after PORT-404 if a new ID is needed. WP-72's patching (history, title) already does this for some keys: extend it, do not duplicate it.
8. **Item 17.** Empty headings come back as `#` / `##`, or are warned (HDG-06).
9. **Item 18.** Redundant nested emphasis no longer blocks source reuse (INL-01).
10. **Item 19.** A task box in a quote in a list item comes back as `[ ]`, not as a "☐" glyph (QUO-02, LST-06).
11. **Item 20.** An image whose name differs from the source only by case reuses the existing file with the same bytes on case-sensitive file systems, instead of writing a second copy (IMG-10).

Each fixed case's `known` lines are removed.

## Acceptance

- The Done-means checks pass, with `cargo test --workspace` (torture included), `scripts/libreoffice-check.sh` and `scripts/schema-check.sh`. Byte-for-byte round trips that pass today still pass.
- CI on Linux is green (ci.yml).
- Hard rules:
  - never read `samples/`;
  - never touch the installed app or the real Formwork folder;
  - never start Word;
  - never open a browser tab;
  - no VMs, `docker` or `rustup`;
  - never write a real organization name.
- Branch `fix/31-torture-back` from `main` after PORT-404, in `../md2docx-fix31`.
- Report in at most 15 lines; clean up per Disk hygiene.
