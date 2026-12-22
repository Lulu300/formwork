# 7. MD → DOCX

| Topic | Page |
|---|---|
| Steps, elements and styles, headings, TOC, code | This page |
| How each layout rule is written | [md-to-docx-layout.md](md-to-docx-layout.md) |
| Page numbers | [md-to-docx-page-numbers.md](md-to-docx-page-numbers.md) |
| Formulas | [md-to-docx-formulas.md](md-to-docx-formulas.md) |
| Mermaid diagrams | [md-to-docx-diagrams.md](md-to-docx-diagrams.md) |
| Typography (§7.1) | [typography.md](typography.md) |
| Images (§9) | [images.md](images.md) |

**Steps:** parse Markdown → resolve metadata → open the template → fill fields and version table → write the body at the marker → embed metadata → set document properties → save.

## Elements

| Markdown | Word | Default style |
|---|---|---|
| `#` … `######` | Headings 1–6 | `Heading 1`…`6` |
| Paragraph | Paragraph | `Normal` / `Body Text` |
| `**` `*` `~~` | Bold, italic, strike | direct run formatting |
| `` `code` `` | Inline code | `Code Char` |
| Fenced code | One paragraph per line, colored tokens | `Code Block` |
| Bullet / ordered / nested lists | Template numbering, one instance per list | `List Bullet`, `List Number` |
| Task list | Clickable checkbox content control at item start | list styles |
| Blockquote | Quote | `Quote` |
| Alert `> [!NOTE]` | Paragraphs with border and shading, first line is the type label | `Callout Note`… |
| Table | Table, repeated header row, alignment | template table style |
| HTML `<table>` with `rowspan` / `colspan` | Table with merged cells | template table style |
| Link / `#anchor` | Hyperlink / internal bookmark | `Hyperlink` |
| Image | Inline picture | — |
| Footnote | Word footnote | `Footnote Text` |
| `---` | Bordered empty paragraph; hidden (no space in Word) with `thematic_break: hidden` | `Horizontal Rule` |
| `<!-- pagebreak -->` | Page break | — |
| `<!-- toc -->` or `toc: true` | TOC field (template TOC used if present) | `TOC 1`… |
| Other HTML comment | Hidden text, restored on return | — |
| `<u>` `<sub>` `<sup>` `<br>` | Underline, subscript, superscript, line break | — |
| Math `$…$`, `$$…$$`, ```` ```math ```` | Native Word equation: inline, or in a paragraph of its own for display math | body style |
| ```` ```mermaid ```` | Picture of the diagram (SVG with a PNG fallback) in a paragraph of its own | body style |

Styles missing from the template are added from Formwork defaults (TPL-15). Callout styles are paragraph styles, so a template can restyle them like any other.

**Default code look.** `Code Char` is monospace in a muted color, without shading. `Code Block` lines form one shaded box, padded, with space around it.

## Headings and numbering

When the template numbers `Heading 1`…`k` from one list (the numbered heading chain, which follows the heading styles a profile maps), deeper headings take the look of `Heading k`, the next levels of its list and an extrapolated indent (HDG-08). Manual numbers are then stripped unless `strip_heading_numbers` is `false` (HDG-04), from headings in quotes, alerts, list items and footnotes too.

## Table of contents

- **Body TOC.** A `<!-- toc -->` marker anywhere in the body, nested in a quote, an alert or a list included, is the body's TOC: `toc: true` adds no other one. When the template has a TOC, every marker is dropped and the template TOC is used.
- **Depth.** `toc_levels` sets the `\o "1-N"` range of a body TOC and of the template TOC, and the entries pre-filled down to N. The `TOC n` styles the template lacks are added from the defaults. Unset, the template TOC keeps its depth (TPL-10) and a body TOC lists 3 levels.
- **Page numbers.** The entries are pre-filled; the page numbers are the stored ones until a refresh. With `toc_update_on_open: true` the TOC field (a template TOC too) carries `w:dirty="true"`: Word then asks "update the fields?" on opening, may ask how to update the table of contents, and fills the numbers (FLD-01). Unset or `false`, the field carries no such mark. PDFs get their numbers from the engine either way.
- **Page break after it.** Unless `page_break_after_toc` is `false`, the body starts on a new page after the template TOC or a body TOC, without doubling a break already there. A continuous section break is no break (TPL-18).
