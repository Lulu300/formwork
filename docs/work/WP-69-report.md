# WP-69 report: torture corpus

## Summary

- Corpus: 77 synthetic documents in `tests/fixtures/torture/` (24 CommonMark and GFM, 13
  Formwork extensions, 13 front matter, 8 text traps, 3 nesting, 16 pitfall cases), 58
  sidecars, 10 expected back files and 8 images. Layout and sidecar format:
  `tests/fixtures/torture/README.md`.
- Harness: `crates/cli/tests/torture.rs` runs every document through the `formwork` binary
  with the built-in `default` profile and `torture`, a synthetic French profile with its own
  template (cover with split placeholders, field table, version table, TOC control, numbered
  headings, header). Steps: MD → DOCX warnings, equation count, no word lost, DOCX → MD
  byte for byte or the expected normalisation, `check` against the conversion, theme PDF and
  web page (warnings, equations, no word lost, HTML safety checks). About 30 s in debug.
- `scripts/convert-fixtures.sh` now also writes the 154 torture DOCX files, so
  `scripts/schema-check.sh` and `scripts/libreoffice-check.sh` cover them.
- Results: 20 failures (1 high, 10 medium, 9 low), plus 3 documents that hit the documented
  QUO-02 limitation. Failures 10 and 11 are written as the warnings the sidecars expect
  (`check`, `pdf-warnings`, `html-warnings`), and 20 only shows on Linux; every other one
  is a strict known failure
  (26 `known` lines, 47 failing steps across both profiles). The schema check and LibreOffice pass on every
  torture DOCX.
- Known failures are strict: when a fix makes a step pass, the test fails until the `known`
  line is removed. **When FIX-28 merges, remove the two MTH-01 `known` lines of
  `tests/fixtures/torture/fw-math-dollars-known.expect`.**

## Failures

Severity: high = a conversion fails or content is lost; medium = wrong output or a broken
round trip a user will meet; low = an edge case or a cosmetic difference.

### High

**1. The theme PDF fails on a link with an empty URL** (LNK-04)

- Case: `cm-links-empty-url`, `[text]()`.
- What happens: `formwork convert --theme paper --to pdf` exits with 1, "Typst could not
  export the PDF: URL must not be empty". The DOCX and the web page are fine.
- Where: `crates/typst-writer/src/body.rs`, `link()`, writes `#link("")[…]`.
- Fix: for an empty URL write the link text only, as the DOCX writer does.

### Medium

**2. YAML anchors, aliases and merge keys fail every step** (FMT-01)

- Case: `fm-yaml-anchors`, `base: &b …`, `copy: *b`, `<<: *b`.
- What happens: convert, check, theme PDF and web page all exit with 1, "invalid front
  matter: unsupported YAML construct: Alias(1)".
- Where: `crates/core/src/front_matter.rs:447`, the YAML-to-value conversion.
- Fix: resolve aliases and merge keys while loading (the loader keeps anchors), or at least
  name anchors in the message. The write-back can keep the resolved values (see 13).

**3. `M$`, `k$` and `US$` open or close a formula** (MTH-01, FIX-28)

- Case: `fw-math-dollars-known`, e.g. `3 M$ … 4k$`, `$5,000 vs 3k$`.
- What happens: four false Word equations in the DOCX and the web page, no warning.
- Where: `crates/docx/src/markdown.rs`, the dollar math of comrak (`math_dollars`).
- Fix: FIX-28 (a `$` right after or before a letter or digit is not math).

**4. HTML tables without merged cells are not reused** (TBL-09, TBL-04)

- Cases: `pf-html-tables`, `pf-html-table-plain`, `pf-html-hostile`.
- What happens: on the way back they come back as pipe tables, and a table without
  `<thead>` gets its first row promoted to a header (TBL-04). The block is not restored by
  source reuse, though nothing was edited.
- Where: `crates/docx/src/html_table.rs` (write) and `crates/docx/src/reuse.rs`: the read
  model of the Word table does not equal the model of the source block.
- Fix: keep the HTML source of a table in the model equality (as for tables with merged
  cells), or mark the table as HTML in the DOCX so the reader writes HTML again.

**5. A multi-line HTML comment is lost on the way back** (HTM-02)

- Case: `cm-html-comment-multiline`.
- What happens: DOCX → MD drops the comment, with two WRD-06 (hidden text) warnings; a
  one-line comment comes back.
- Where: `crates/docx/src/emit.rs:252` writes the comment as hidden text; the reader does
  not join the hidden runs of several paragraphs into one comment.
- Fix: write a multi-line comment in one hidden paragraph with line breaks, or read
  consecutive hidden comment paragraphs as one.

**6. Adjacent nested quotes are not restored** (QUO-01)

- Case: `cm-quotes-adjacent-nested`: `> > B`, a blank line, `> > C`.
- What happens: both come back as one flat quote, with a QUO-01 warning; source reuse
  does not restore the block though it was not edited.
- Where: `crates/docx/src/reuse.rs`, the match of quote blocks.
- Fix: compare the nested quotes' model as written, or keep the source span of the outer
  quote.

**7. A table or a heading in a list item comes back after the list; the warning is wrong**
(LST-04, QUO-05)

- Case: `cm-lists-table-heading`.
- What happens: the table and the heading move after the list. The warning given is
  QUO-05, which speaks of alerts and quotes.
- Where: `crates/docx/src/reuse.rs:76` emits `quo_05_read_apart` for every block read
  apart; `crates/docx/src/write.rs` writes the table outside the list numbering.
- Fix: a LST-04 message for blocks of a list item, and restore them by source reuse when
  unchanged.

**8. Manual heading numbers are removed without a warning** (HDG-04)

- Case: `pf-heading-numbers`, `## 1.2 Scope` with templates that number headings.
- What happens: the conversion strips "1.2" silently; only `formwork check` warns HDG-04.
  The back file shows the numbers gone.
- Where: `crates/docx/src/markdown.rs:196` warns in `lint`, which only `check` runs.
- Fix: emit HDG-04 from the conversion too (principle 8: every change of content warns).

**9. A remote or missing image next to text comes back as its alt text** (IMG-08)

- Case: `cm-images-missing`.
- What happens: the image is warned (IMG-01, IMG-08) and replaced by its alt text, but on
  the way back source reuse does not restore `![alt](url)`, though PITFALLS IMG-08 says it
  does.
- Where: `crates/docx/src/reuse.rs`: the inline alt text does not match the source
  paragraph's model.
- Fix: give the inline placeholder the same model as the source image.

**10. `formwork check` misses most conversion warnings**

- Cases: `cm-footnotes` (FTN-01 nested), `ns-deep` and `ns-very-deep` (LST-03),
  `pf-code-theme` (COD-11), `fm-dates` (FMT-07), `fm-title-math` (MTH-04),
  `cm-images-missing` (IMG-01, IMG-10), `pf-unsafe-links` (IMG-01, LNK-01).
- What happens: `check` reports no warning or fewer than the conversion. HDG-04 goes the
  other way (see 8). FLD-02 in `check` only is by design.
- Where: `crates/docx/src/markdown.rs:111`, `check()` runs the parser and `lint`, not the
  writer, which emits these warnings.
- Fix: run the conversion into a discarded package in `check`, or move these checks to the
  model so both paths share them.

**11. Unsafe and dangling links differ between outputs** (LNK-01, SMP-11)

- Case: `pf-unsafe-links`: `javascript:`, `vbscript:` and `data:` links, and `[top](#top)`
  with no `top` heading.
- What happens: the web page drops the unsafe addresses with SMP-11, but the theme PDF
  (and the DOCX) keep them as live links without a warning. The PDF warns LNK-01 for
  `#top`, the web page does not. On the way back `#top` comes back as text and the
  reference definition moves to the end.
- Where: `crates/typst-writer/src/body.rs` `link()`; the web page link check in
  `crates/html-writer`.
- Fix: one link policy for every output: drop script schemes with SMP-11 (or a new ID) in
  the PDF and the DOCX too, and warn LNK-01 in the web page.

### Low

**12. The items of a list in an HTML table cell are glued together** (HTM-01)

- Case: `pf-html-table-list-cell`, `<td><ul><li>first item</li><li>second item</li></ul>`.
- What happens: the Word cell reads "first itemsecond item".
- Where: `crates/docx/src/html_table.rs`, the cell text.
- Fix: one paragraph per item, or a line break between items.

**13. The front matter is written again canonically** (new ID FMT-11, near FMT-09)

- Case: `fm-all-keys`.
- What happens: DOCX → MD reorders keys (reserved first), changes quotes, flow lists and
  block scalars, though no field changed in Word.
- Where: `crates/core/src/front_matter.rs`, the writer.
- Fix: keep the source front matter when the fields read back equal it, as source reuse
  does for blocks.

**14. YAML nulls come back as strings** (FMT-01)

- Case: `fm-null-values`, `empty:`, `nothing: null`, `tilde: ~`.
- What happens: they come back as the strings `"~"` or `"null"`.
- Where: `crates/core/src/front_matter.rs`, the value writer.
- Fix: write a null as an empty value.

**15. Control characters and noncharacters become U+FFFD silently** (new ID TXT-12)

- Case: `tx-control-chars`.
- What happens: C0 controls (U+0001…U+001F but tab, LF, CR), U+FFFE and U+FFFF are
  replaced by U+FFFD in the DOCX, with no warning. The XML stays valid.
- Where: `crates/docx/src/write/xml.rs:26`.
- Fix: warn once per document with the code points replaced.

**16. CR-only line endings hide the front matter** (ENC-02)

- Case: `tx-cr-only` (classic Mac line endings).
- What happens: the front matter is not found, so the conversion fails with "missing
  required fields: title".
- Where: `crates/core/src/front_matter.rs:91`, `parse`.
- Fix: normalise lone CR to LF on input, or refuse with an ENC-02 message.

**17. Empty headings are dropped on the way back** (HDG-06)

- Case: `cm-headings-empty`, `#` and `## ` alone.
- What happens: they are written as empty heading paragraphs, and the reader leaves them
  out without a warning.
- Where: the DOCX reader, `crates/docx/src/read/`.
- Fix: write them back as `#`, or warn.

**18. Redundant nested emphasis comes back flattened** (INL-01)

- Case: `cm-emphasis-redundant`, `**a **b** c**`, `*a *b* c*`.
- What happens: the block is not restored by source reuse, because the model of the
  flattened runs differs from the source.
- Where: `crates/docx/src/reuse.rs`.
- Fix: normalise redundant emphasis in the model before comparing.

**19. A task in a quote in a list item comes back as a "☐" glyph** (QUO-02, LST-06)

- Cases: `ns-everything`; minimal: `- item` then `  > - [ ] task`.
- What happens: on top of the QUO-02 limitation (the quote comes back after the list), the
  task box becomes a literal "☐" in the text.
- Where: the DOCX reader's task detection, `crates/docx/src/read/`, inside a quote read
  apart.
- Fix: read the checkbox as `[ ]` there too.

**20. DOCX → MD writes a second copy of an image whose case differed** (IMG-10)

- Case: `cm-images-missing`, `![Logo case](Acme-Logo.png)` next to `acme-logo.png`, on
  Linux (found by the first CI run of this corpus).
- What happens: the conversion finds `acme-logo.png` with IMG-10, but the way back writes
  the image to `Acme-Logo.png`, its source path, which is free on a case-sensitive file
  system: the folder now holds two copies, and the next conversion no longer warns IMG-10.
  On macOS and Windows the same name is the same file.
- Where: `crates/docx/src/read/images.rs`, the image placer, which follows
  the image manifest.
- Fix: when the manifest path is free but a file matches it ignoring case with the same
  bytes, reuse that file, as for an unchanged image (IMG-04).

### Documented limitation (not counted)

- QUO-02: a quote or alert in a list item comes back after the list (`cm-lists-quote`,
  `fw-alerts-in-list`, `ns-everything`). A mermaid fence in a quote in a list item comes
  back as an indented code block for the same reason. Nested quotes alone come back intact.

### Documented normalisations (passing, with a back file)

FMT-03 (BOM or blank line before the front matter), ENC-01 (BOM), ENC-02 (mixed line
endings come back CRLF), HDG-05 (`# Title` as the title), FMT-01 (unquoted `version: 1.10`
quoted), FTR-15 (TOC marker), FMT-10 (`pdf_engine: theme`), HTM-01 (HTML blocks without
text). Expected errors: FMT-08 (TOML front matter), SMP-10 (45 nested levels in the theme
PDF).

## PITFALLS coverage

Covered by at least one document: every row with a → or ⇄ direction that a Markdown file
can show, that is INL-01/07/09/10/12, TXT-04/06/07/10, TYP-01/02/03/05, HDG-04/05/06/07/08,
LST-01…04/06, COD-01/04/06/07/08/11/12, TBL-03/04/05/08/09/10/11, QUO-01…05, BRK-01/02,
LNK-01/02/03/04/08, IMG-01/02/04/05/07/08/10, FMT-01/03/04/05/06/07/08/09/10, FLD-01/02,
FTN-01/02, PRF-03, HTM-01/02, ENC-01/02/03, SMP-01/02/05/06/08/10/11/14, MTH-01/02/04,
MER-01/02/03, LAY-01 (page break markers), TPL-01…05/08/10/11/18 (through the torture
template).

Not shown by a Markdown document:

- ← rows, which start from a Word file: INL-02…06/08/11, TXT-01/02/03/05/08/09/11, TYP-04,
  HDG-01/02/03, LST-05/07/08/09/10, COD-02/03/05, TBL-01/02/06, LNK-05/06/07/09,
  IMG-03/06/09, FMT-02, WRD-01…11, MTH-03, MTH-05. Their Markdown side (escaping on the way
  back) is exercised by `cm-escapes` and `tx-xml-lookalikes`, but the trap itself needs a
  DOCX made in Word.
- Layout and rendering: COD-09/10, TBL-07 (pagination), IMG-02 (size), BRK-03, FLD-03,
  TYP-05 (shown, not measured), LAY-02…11, SMP-09/12/13.
- Profiles, templates and the store: PRF-01/02/04…09, TPL-06/07/09/12…17/19/20,
  SMP-03/04/07/15…18.
- PDF engines and the OS: PDF-01…08, ENC-04 (NFD file names), ENC-05.

## Validity checks

- `scripts/schema-check.sh`: 0 of 1269 parts in 270 documents fail (154 torture DOCX).
- `scripts/libreoffice-check.sh`: LibreOffice opened 270 of 270 documents; 0 failures.

## Notes for the coordinator

- `tests/fixtures/README.md` (not owned) says one folder per fixture; a line pointing to
  `torture/README.md` would help.
- Proposed new IDs: FMT-11 (front matter rewritten on the way back) and TXT-12 (characters
  XML cannot hold).
