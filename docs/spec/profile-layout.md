# 6.1 Profile: layout rules and page numbers

The `layout` record (V4-D3) holds the layout rules of a variant, applied to the output at conversion. The profile's template never changes, unless the rules are [baked](template-bake.md) into it. [§7](md-to-docx-layout.md) says how each rule is written, [layout report](template-layout.md) what a template already does.

## How rules work

- **Unset means "as the template".** The boolean rules and the heading levels have three states: as the template, on, off. Off exists so that a profile can remove what the template does. The table width has no "off". Rules that no template can carry have two states only, unset being the same as off.
- **Tables.** Formwork writes the body tables itself and never copies the template's sample tables, so what those samples do never reaches the output. What reaches it is the profile's table style: its borders, cell padding, full width and whole rows. Detection reports the table style alone, as a hint; a table rule is never marked a no-op.
- **Word only.** The rules shape the Word output and the PDF made from it. The themes do not apply them.
- **Bypass.** `enabled: false` skips every rule, the table width included: the output is laid out as in Formwork 3.0. A conversion request can set it for that conversion only (`--layout off`, MCP `layout: false`).
- **Lengths** are a number with at most two decimals and a unit, `cm`, `mm`, `pt` or `in` (`1.25cm`, `6pt`, `0.5in`); a bare `0` needs none. They are written back in the unit given, without trailing zeros.
- **Errors.** A level, a TOC depth, a width, a length or a line spacing out of range, a level listed twice, a length that is not one (`1,5cm`, `2`), or an unknown value (`width: wide`) is an error naming the key. Unknown keys are ignored.
- The record counts in the profile hash, so previews rendered before a layout change count as stale.

## Rules

| Key | Values | Effect |
|---|---|---|
| `tables.width` | `content`, `page` | The columns fit their content, or the table spans the text width with equal columns. Unset: `page` when the table style's `w:tblW` (along `w:basedOn`) is 100 % wide, else `content` (LAY-09) |
| `tables.split_rows` | `false`, `true` | `false`: a row never splits across pages. `true` lets rows split. Unset: rows may split unless the table style keeps them whole (`w:cantSplit` in its `w:trPr`); `w:cantSplit` then goes on each row, since LibreOffice ignores it in a style (LAY-09) |
| `tables.cell_padding` | `horizontal`, `vertical`, each 0 to 2 cm | Space between a cell's border and its text. A side pair left unset follows the table style (LAY-15) |
| `tables.borders` | `grid`, `horizontal` | Borders of a table whose style draws none: around and between every row and column, or above, below and between rows. A table style with borders keeps its own (LAY-16) |
| `tables.align_numbers` | `true` | Right-aligns each column whose non-empty body cells are all numbers or amounts (`1 234,50 €`, `1,234.50`, `-12 %`), its header cells too. A column the Markdown aligns keeps its alignment. Two states (LAY-20) |
| `images.max_width` | 10 to 100 | Widest a picture may be, in percent of the text width. Unset is 100, the cap of IMG-02 (LAY-13) |
| `images.align` | `left`, `center`, `right` | Where a picture alone in its paragraph goes. Unset, it follows the body style (LAY-14) |
| `images.captions` | `true` | A numbered caption under each picture that has a title (`![alt](file.png "Title")`, a diagram's `accTitle`): `Figure 1: Title`, with the label of the variant's language. Two states (LAY-19) |
| `body.first_line_indent` | 0 to 5 cm | `0` removes the template's indent |
| `body.justify` | `true`, `false` | Justified, or aligned left |
| `body.line_spacing` | 1 to 3 | Times single spacing, at most two decimals |
| `lists.keep_with_intro` | `true` | Keeps the paragraph right before a list on the page of its first item, and a list of at most 8 items, nested items counted, on one page with it. Two states (LAY-21) |
| `headings.page_break_before` | Levels 1 to 6, each once | Headings of these levels start a new page. The levels left out never do, so `[]` removes the breaks of the template's heading styles |
| `headings.page_break_after` | Levels 1 to 6, each once | The block after a heading of these levels starts a new page. Two states: unset or `[]` breaks after none (LAY-12) |
| `headings.keep_with_next` | `true`, `false` | A heading stays on the page of the paragraph after it |
| `headings.numbering` | `true`, `false` | Numbers the heading styles of a template that does not (`1`, `1.1`, `1.1.1`…), or removes the template's numbers (LAY-18) |
| `widow_control` | `true`, `false` | Widow and orphan control for the whole document |
| `toc_levels` | 1 to 9 | How many heading levels the TOC lists. Unset, a template TOC keeps its own depth (TPL-10), and a TOC Formwork writes lists 3 levels |

The `body` rules go on a paragraph style of their own, `Formwork Body`, which the body paragraphs take, never on `Normal` or another style of the template, which the cover, the tables and the other roles inherit (§7, LAY-17).

## Page numbers

`page_numbers` sets the page number in the footer of the body section's pages, applied to the output at conversion (§7).

- `enabled` (`true`, `false`); `format`, `number` ("3"), `of_total` ("3 / 12") or `page_of_total` ("Page 3 of 12", "Page 3 sur 12" in a French variant); `position`, `left`, `center` or `right`. Each is optional, unset meaning "as the template". An unknown value is an error naming the key.
- It is a variant key of its own, not inside `layout:`: Formwork 4.0 keeps the variant keys it does not know (PRF-06) but drops unknown keys inside `layout:`.
- `layout.enabled: false`, `--layout off` and MCP `layout: false` skip it too. The record counts in the profile hash.

## Older versions

An older Formwork reads a profile with layout keys it does not know, converts without those rules, and drops the keys when it saves the profile. Formwork 3.0.x drops the whole record. A template baked with the body rules holds `Formwork Body`, which 4.6 does not use: its body paragraphs stay in the body style.
