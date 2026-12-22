# 7. MD → DOCX: formulas

## What is a formula

comrak reads `$…$`, `$$…$$` and `` $`…`$ `` with pandoc's rules: no space after the opening `$`, none before the closing one, no digit after the closing one. No-break spaces count as spaces. A ```` ```math ```` fence is display math.

Formwork adds its own rules, so that amounts stay text (MTH-01). An inline `$…$` is text when:

- its opening `$` comes right after a letter or a digit (`12 M$`, `US$`), or right before `.,;:!?)»/` (`7 $),`, `5 $/mois`);
- its closing `$` comes right before a letter or a digit.

Such a `$` is escaped and the text read again, so the rest of its inline Markdown stays. `\$` forces a dollar sign. On the way back, a `$` that would read as a formula is written `\$`, and a letter or a digit against an equation as a character reference.

**Turned off.** With `math: false`, `$` is text and the fence a code block. The option comes from the conversion (`ConvertRequest::math`, CLI `--math on|off`, MCP `math`), else the front matter `formwork:`, else the profile's variant. The DOCX's embedded front matter records it, so the way back reads `$` as it was made and the returned Markdown shows that `formwork: math` key.

## What is written

- A paragraph holding only `$$…$$`, and a fence, become an `m:oMathPara` in a paragraph of the context's body style. Any other formula is an `m:oMath` among the runs. The `m` namespace is declared on the root of each part that holds an equation.
- `\displaystyle` and `\textstyle` are dropped, and a display formula with a top-level `\\` is wrapped in `gathered`.
- A formula the converter refuses stays a code span or a `latex` code block, with a warning that names it and its line (MTH-02, also from `formwork check`).
- Each formula is recorded in the [metadata](embedded-metadata.md).
- The cached entry of a heading in a TOC holds its equation; Word's TOC update flattens it.
- A formula reaching a field, in a title taken from the first heading or a front matter value, stays LaTeX text, `$` included, with a warning (MTH-04).
- Typography never touches formulas (TYP-01), and slugs keep their LaTeX text (LNK-01).
