# FIX-48: the body first-line indent works in Word over a hanging indent (Sonnet)

Goal: `layout.body.first_line_indent` indents the first line in Word and LibreOffice when the template's body style has a hanging indent.

Read:
- AGENTS.md; `docs/work/STATUS.md` (phase 4.7.0);
- SPEC §7 "Body paragraphs" (`docs/spec/md-to-docx.md`), pitfall LAY-17;
- `crates/docx/src/template/body_style.rs` (`properties`, `first_line`).

Owns: `crates/docx/src/template/body_style.rs`, `crates/docx/tests/`, SPEC §7 "Body paragraphs" and LAY-17 lines on `w:hanging`.

Found by WP-123 in Word LTSC 2024 (2026-12-09): take the default template, add `<w:ind w:left="567" w:hanging="567"/>` to `Normal`, set `layout.body.first_line_indent: 1cm`, convert: `Formwork Body` has `FirstLineIndent` 0 in Word. Formwork writes `<w:ind w:firstLine="567" w:hanging="0"/>`; in ECMA-376 `w:hanging` wins over `w:firstLine`, so Word reads no indent. Tested in Word: `<w:ind w:firstLine="567"/>` alone gives `FirstLineIndent` 28.35 pt and cancels the inherited hanging.

## Deliver

1. Write `w:firstLine` alone, never `w:hanging="0"`, so the style's own first-line value replaces the inherited hanging one.
2. Check LibreOffice does the same: convert the repro document with `soffice --headless` to ODT or PDF in a `formwork-` temp folder and read the first-line indent of a body paragraph (ODT `fo:text-indent`, or the PDF text position). If LibreOffice keeps the hanging indent, stop and report it before changing anything else.
3. SPEC §7 and LAY-17 say what is written and why (one clause).
4. A test: a template whose body style has a hanging indent gets `Formwork Body` with `w:firstLine` and no `w:hanging`.

## Acceptance

- "Done means" passes; `scripts/schema-check.sh` passes.
- Branch `fix/48-first-line` in `../md2docx-fix48`. Report in at most 10 lines to the file the coordinator names. Clean up per Disk hygiene.
