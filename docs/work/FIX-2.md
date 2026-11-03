# FIX-2 — Clickable task boxes, lists in quotes, thematic break option

Goal: task list boxes can be clicked in Word, a list inside a quote looks like the quote, and a profile can hide thematic breaks without losing them.

Read: SPEC §6.1, §7, §8 · PITFALLS LST-06, QUO-02, BRK-01 · `crates/docx/src/write.rs`, `write/`, `read/`, `crates/core/src/profile.rs` (`Options`)
Owns: `crates/docx/src/write.rs` (except `toc_entries_xml` and `toc_paragraphs`), `crates/docx/src/write/**`, `crates/docx/src/read/**`, `Options::thematic_break` in `crates/core/src/profile.rs`, `crates/docx/tests/**` (new tests only), `tests/fixtures/**` (new fixtures only), SPEC §6.1 (option line), §7 and §8, PITFALLS LST-06, QUO-02, BRK-01

## Deliver

- **Task boxes (LST-06).**
  - A task item starts with a Word checkbox content control (`w:sdt` with `w14:checkbox`), checked or not, followed by a space. The user can click it.
  - The reader takes the task state from the control's `w14:checked`. A plain ☐ / ☑ / ☒ glyph at item start is still read as a task marker, for documents written before this change.
  - Every part that holds such a control declares the `w14` namespace and lists it in `mc:Ignorable`, including a minimal template that lacks them.
- **Lists inside a quote (QUO-02).**
  - The list paragraphs of a quote use the quote's style (`StyleRole::Quote`), its numbering (`w:numPr`) and the quote indentation step, so they look like the rest of the quote.
  - Inside a quote range, the reader reads a quote-style paragraph with `w:numPr` as a list item of that quote.
  - Code blocks and tables inside a quote are unchanged.
- **Thematic break option (BRK-01).** Option `options.thematic_break: rule | hidden`, default `rule`. The coordinator adds the field before you start.
  - `rule` is the current behavior.
  - `hidden` writes the same `Horizontal Rule` paragraph, with its paragraph mark and content hidden (`w:vanish`), so it takes no space in Word.
  - The reader returns `---` for a `Horizontal Rule` paragraph in both cases.

## Acceptance

- The "Done means" checks in AGENTS.md pass.
- **Tests:**
  - **Task boxes.** A checked and an unchecked task give two controls with the right state. The round trip gives back `- [x]` and `- [ ]`. A glyph-only item still reads as a task.
  - **Lists in quotes.** `> text\n>\n> - a\n> - b` writes the list paragraphs with the quote style and numbering, and the round trip gives back the same model.
  - **Hidden breaks.** With `hidden`, the paragraph is vanished, and the round trip gives back `---`.
- The MD → DOCX → MD round trip test still passes, with no new lossy fixture.
- The SPEC §7 table rows for task lists and `---`, and the PITFALLS rows, describe the new behavior.

## Out of scope

- Checkbox content controls elsewhere than at the start of a list item.
- Alerts (V2).
