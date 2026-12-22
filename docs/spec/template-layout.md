# 10. Templates: layout report

For a variant, detection reports what its template already does for each [layout rule](profile-layout.md), on the template as a conversion sees it: after style learning ([detection](template-fields.md#detection), step 7), with every heading level past the numbered chain extended (HDG-08). `template_layout` in `formwork-ops` gives it for an installed variant, `template_file_layout` for a template file with a profile (`inspect`).

Each rule has a **rule report**: a state, `on`, `off`, `mixed` (some of its places on, others off) or `unset` (the template does not say, so Word's and LibreOffice's defaults apply), and the sources that set it. A **value report** is `{value, sources}`, `value` `null` when the template does not say. Lengths are in centimetres, in the profile's form (`0.19cm`). A source is a style as the template stores it (`w:name`, the form of the `styles:` map), which the app shows localised, or the document defaults or a page break (`toc_field` is reserved).

## Rules

- **Heading page breaks** (one per level) and **keep with next**: `w:pageBreakBefore` and `w:keepNext` of the heading style of each level (the profile's `styles:` mapping, else `heading N`), from the nearest style along its `basedOn` chain that sets it, else the document defaults. Keep with next combines the heading styles the template has: a style that sets nothing counts as `unset`, so it gives `mixed` next to one that keeps with next. As the rule writes `w:keepLines` with `w:keepNext`, a style is `on` only when both resolve to on; `w:keepNext` off is `off`, and `w:keepNext` without `w:keepLines` is `mixed`.
- **Widow control**: `w:widowControl` of the body style along its chain (when the template lacks the body style, the chain of the style named `Normal`, which the conversion bases the added style on), else of `w:pPrDefault`. Without one it is `unset`: Word and the OOXML spec disagree on a missing value.
- **Table width and split rows**: what an unset rule writes, from the profile's table style alone (LAY-09), as a hint. The width is `off` (page) when the style is 100 % wide along `w:basedOn` (`w:tblW` `pct` 5000), else `on` (content). Rows are `off` when the style has `w:cantSplit`, else `on`. The source is the style, or none when the template has no table style.
- **TOC levels**: the depth a conversion keeps for the template TOC, the upper bound of `\o`, else 3 (TPL-10); none without a TOC. It has no source.
- **Page break after the TOC**: `on` when a page break, or a section break that starts a new page, comes between the template TOC and the body (TPL-18); else `unset`, also when only text or a continuous section break comes between them.
- `image_align` (value report): the alignment a picture paragraph gets without the rule, the `w:jc` of the body style along its chain (`left`, `center`, `right`, `both`). The picture width has no report: a template has no pictures in the body.
- `cell_padding` (value report, `{horizontal, vertical}`): the `w:tblCellMar` of the profile's table style along `w:basedOn`, else of the template's default table style, else Word's (0.19 cm and 0). A hint that never makes the rule a no-op.
- `table_borders` (rule report): `on` when the profile's table style draws borders (§7), its source that style, so the rule does nothing; else `unset`.
- `first_line_indent`, `line_spacing` (value reports) and `justify` (rule report): what the body paragraphs get without the rules, from `Formwork Body` when the template has it, else the body style's chain, else the document defaults. A hanging indent reads as a negative length (`-0.63cm`). A fixed line spacing has the value `exact 12pt` or `at least 12pt`. `justify` is `on` for `both` or `distribute`, `off` for another `w:jc`, `unset` without one.
- `heading_numbering` (rule report): `on` when the template has a numbered heading chain (HDG-08), its source the style of level 1; else `unset`.
- `caption_style` (boolean): whether the template has the `caption` style that captions take. Without it, Formwork adds its own (TPL-15).
- `images.captions`, `tables.align_numbers` and `lists.keep_with_intro` have no report, since no template can do them. The CLI text names each of the last two `never` (LAY-20, LAY-21).

A new entry of the report takes `#[serde(default)]`, so that an older report still reads.

## Outside the body

The report lists the paragraphs the output keeps from the template (cover, TOC heading, version table) whose style is the heading style of a level (as the profile maps it), or is based on one, with the level, their own style and their text. A heading rule reaches them too (LAY-02).

## Page numbers

The `PAGE` field the body section's numbered pages show (§7), in their footers, else their headers; none gives `null`. The report holds:

- `part` (`footer`, `header`);
- `format` of the text around the field: `number`, `of_total`, `page_of_total` in English or French, whatever the case and spaces, with `NUMPAGES` or `SECTIONPAGES` as the total; else `custom`;
- `position`: from the tab stop the number follows (a positional tab's own alignment, else the matching stop of the paragraph and its style), else the paragraph's `w:jc`;
- `text`, with 3 as the page and 12 as the total ("Pg. 3 – Acme");
- `alone`: whether its paragraph holds only the number and its label. A paragraph with another field, a picture, a content control, a break, text in another tab-separated piece, or in a text box, is not alone.
