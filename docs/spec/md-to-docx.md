## 7. MD → DOCX

**Steps:** parse Markdown → resolve metadata → open the template → fill fields and version table → write the body at the marker → embed metadata → set document properties → save.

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
| HTML `<table>` with `rowspan` / `colspan` (V2) | Table with merged cells | template table style |
| Link / `#anchor` | Hyperlink / internal bookmark | `Hyperlink` |
| Image | Inline picture | — |
| Footnote | Word footnote | `Footnote Text` |
| `---` | Bordered empty paragraph; hidden (no space in Word) with `thematic_break: hidden` | `Horizontal Rule` |
| `<!-- pagebreak -->` | Page break | — |
| `<!-- toc -->` or `toc: true` | TOC field (template TOC used if present) | `TOC 1`… |
| Other HTML comment | Hidden text, restored on return | — |
| `<u>` `<sub>` `<sup>` `<br>` | Underline, subscript, superscript, line break | — |
| Math `$…$`, `$$…$$`, ```` ```math ```` (V4) | Native Word equation: inline, or in a paragraph of its own for display math | body style |
| ```` ```mermaid ```` (V4) | Picture of the diagram (SVG with a PNG fallback) in a paragraph of its own | body style |

Styles missing from the template are added from Formwork defaults. Callout styles are paragraph styles, so a template can restyle them like any other.

**Headings and numbering.** When the template numbers `Heading 1`…`k` from one list (the numbered heading chain; V2 also follows the heading styles a profile maps), deeper headings take the look of `Heading k`, the next levels of its list and an extrapolated indent (HDG-08), and manual numbers are stripped unless `strip_heading_numbers` is `false` (HDG-04), from headings in quotes, alerts, list items and footnotes too.

**Body TOC.** A `<!-- toc -->` marker anywhere in the body, nested in a quote, an alert or a list included, is the body's TOC: `toc: true` adds no other one. When the template has a TOC, every marker is dropped and the template TOC is used.

**Page numbers of the TOC.** The TOC entries are pre-filled; the page numbers are the stored ones until a refresh. With `toc_update_on_open: true` the TOC field (a template TOC too) carries `w:dirty="true"`: Word then asks "update the fields?" on opening, may ask how to update the table of contents, and fills the numbers (FLD-01). Unset or `false`, the field is written as before. PDFs get their numbers from the engine either way.

**Page break after the TOC.** Unless `page_break_after_toc` is `false`, the body starts on a new page after the template TOC or a body TOC, without doubling a break already there; a continuous section break is no break (TPL-18).

**Layout rules (V4).** The variant's `layout:` rules (§6.1) apply to the output only; `enabled: false` skips them all and writes tables as in 3.0.
- Tables: `width: content` writes automatic table and cell widths, which Word fits to the text, and a column grid estimated from the text for LibreOffice, which draws the grid as written (LAY-04). `page` spans the text width with equal columns. Unset, the width follows the profile's table style: `page` when the style is 100 % wide (4.12, LAY-09). `split_rows: false` adds `w:cantSplit` to every row of the body tables, `true` writes it off; unset, it is added when the table style keeps rows whole (4.12, LAY-09). The version table and the template's own tables are never touched.
- Headings: the heading styles of the output get `w:pageBreakBefore` for the levels listed in `page_break_before` and `w:val="0"` for the others; `keep_with_next` sets `w:keepNext`, with `w:keepLines` when on. Both go on styles, never on paragraphs (LAY-01), and handle `w:basedOn` (LAY-03). `page_break_after` (4.5) writes a page break paragraph after each body heading of the levels listed, unless the next block starts a page itself or the body ends there; reading takes it out again (LAY-12).
- `widow_control` sets `w:widowControl` in the document defaults, and in the body style when it sets the other value, itself or through `w:basedOn`; when the template lacks the body style, in the style it is added on (`Normal`).
- A style or settings rule the template already follows writes nothing (LAY-05).
- **Pictures (4.7, WP-118).** A *picture paragraph* holds one picture and nothing else but spaces: a Markdown paragraph made of one image, or a Mermaid diagram. `images.max_width` caps every picture of the body, inline ones included, at that share of the width IMG-02 caps it to (the text width, or the cell's), keeping its proportions; a narrower picture keeps its size (LAY-13). `images.align` writes `w:jc` (`left`, `center`, `right`) on each picture paragraph outside tables; in a table cell the column alignment stays (TBL-05). It goes on the paragraphs, since no style holds only pictures; a value equal to the alignment the paragraph already gets from its style writes nothing (LAY-14). The way back reads neither: Markdown has no picture size or alignment (IMG-02).
- **Table cells and borders (4.7, WP-118).** `tables.cell_padding` writes `w:tblCellMar` in the `w:tblPr` of each body table: `w:left` and `w:right` from `horizontal`, `w:top` and `w:bottom` from `vertical`, in twips (`w:type="dxa"`); a pair left unset is not written (LAY-15). `tables.borders` writes `w:tblBorders` in the `w:tblPr` of each body table when the profile's table style draws no border: none in its `w:tblBorders` or in those of its conditional formats (`w:tblStylePr`, also their `w:tcBorders`), along `w:basedOn` (LAY-16). `grid` sets `top`, `left`, `bottom`, `right`, `insideH` and `insideV`; `horizontal` sets `top`, `bottom` and `insideH`, and `nil` for the others; each `w:val="single" w:sz="4" w:space="0" w:color="auto"`. TBL-11 reads these borders as it reads the style's. Like the other table rules, both apply to the tables Formwork writes in the body, merged ones included, never to the version table or the template's tables, and are dropped on the way back (TBL-06).
- **Body paragraphs (4.7, WP-119, LAY-17).** When a `body` rule is set, or the template already has a paragraph style named `Formwork Body` (a template baked with these rules, §10), the body paragraphs take `Formwork Body` instead of the body style. Formwork adds it when the template lacks it: `w:basedOn` the profile's body style (`styles.body`, `Normal` when unset; the style TPL-15 adds when the template lacks that one), `w:next` itself, holding only the rules set: `w:ind w:firstLine` (alone, never with `w:hanging="0"`: Word reads `w:hanging` before `w:firstLine`, so the first-line value alone replaces a hanging indent of the base), `w:jc` `both` for `justify: true` and `left` for `false`, and `w:spacing` with `w:line` (240 × the spacing, rounded up) and `w:lineRule="auto"`. A rule the base already gives is not written (LAY-05), but the style is added all the same. The body paragraphs are the paragraphs of the body style: top-level paragraphs, not those of lists, quotes, alerts, tables or footnotes, which have roles of their own. Picture paragraphs and display formulas keep the body style, so that an indent never shifts them. `widow_control` stays on the body style, which `Formwork Body` inherits. The way back reads a `Formwork Body` paragraph as a paragraph, as one in the body style: every place that looks for the body style (the reader, source reuse, the Mermaid font, MER-03) takes either. A paragraph a Word user adds after it takes it too (`w:next`) and reads the same. A variant without `body` rules, with a template without `Formwork Body`, writes its body exactly as before.
- **Heading numbering (4.7, WP-119, LAY-18).** `headings.numbering` acts on the heading styles of levels 1–6 (the profile's `styles:` mapping, else `heading N`), after style learning (TPL-16) and before the deep headings (HDG-08). `false`: each heading style numbered itself or through `w:basedOn` gets `<w:numPr><w:numId w:val="0"/></w:numPr>`; HDG-08 then finds no numbered chain, so no deeper level is numbered, `strip_heading_numbers` unset keeps manual numbers (HDG-04), and the TOC entries show none (TPL-16). `true`: a template with a numbered heading chain changes nothing (LAY-05); otherwise Formwork adds the heading list of the built-in default template (decimal, `1.`, `1.1.`…, a hanging indent per level) to `numbering.xml` and links `Heading 1`…`6` to it (`w:numPr` on each style, `w:pStyle` in each level), replacing the numbering of a heading style numbered outside a chain; HDG-08 then sees a chain of six levels, and manual numbers are stripped when `strip_heading_numbers` is unset. Both reach the template paragraphs in those styles outside the body, such as a numbered cover title (LAY-02); numbering written on a paragraph itself is never changed.
- **Figure captions (4.7, WP-120, LAY-19).** With `images.captions: true`, each picture paragraph whose picture has a title (IMG-05: `![alt](file.png "Title")`, a diagram's `accTitle`) is followed by a caption paragraph in the `Caption` style (`w:name` `caption`, added from the Formwork defaults when the template lacks it, TPL-15): the label, a space, a `SEQ <label> \* ARABIC` complex field with its number as cached result (1, 2… in document order), `: ` and the title, typography included (`Figure 1 : Titre` in French). The label is the variant language's: `Figure` (en, fr), `Abbildung` (de), `Figura` (es, it, pt), `Figuur` (nl); another language gets `Figure` + one warning per document (LAY-19). The picture paragraph gets `w:keepNext`, so the caption stays on its page; the caption takes the `images.align` alignment when set. A caption in a table cell stays in that cell; a picture among text or without a title gets none and is not counted. A hidden `_FormworkCaption<n>` bookmark spans each caption. ← A paragraph in such a bookmark right after a picture paragraph is no block: its text after the label, the number and `: ` is the picture's title, so a caption edited in Word changes the title, and Markdown → DOCX → Markdown gives the same text. A caption text that differs from the stored title only in spaces and punctuation keeps the stored title, since typography changes them on the way out (`Figure 1 : Titre`): an edit of punctuation alone is not read back (known limit, LAY-19). A bookmarked caption no longer right after its picture (the picture deleted or moved in Word) reads as a paragraph of its text + warning (LAY-19). A caption made in Word (`Caption` style, `SEQ` field, no bookmark) reads as a paragraph of its text, as before 4.7: it is not guessed.
- **Number columns (4.12, WP-151, LAY-20).** With `tables.align_numbers: true`, each column of a body table whose non-empty body cells are all numbers or amounts (LAY-20 says which texts count) gets `w:jc right` on every cell paragraph of the column, its header cells included. An empty cell or a lone dash does not count, but the column needs one number; a column with an alignment in any cell (Markdown `:--`, `:-:`, `---:`, HTML `align`) keeps it; a cell spanning columns is never aligned and does not count. The version table and the template's own tables are never touched. ← The table reads back as Word shows it (TBL-05): an unchanged table comes back as written through source reuse, an edited one with `---:` on those columns.
- **Lists kept with their introduction (4.12, WP-151, LAY-21).** With `lists.keep_with_intro: true`, in the main part, a paragraph right before a list in the same block sequence gets `w:keepNext` on the paragraph, after its style. A list outside any list item with at most 8 items, nested items counted, gets `w:keepNext` and `w:keepLines` on each item paragraph but the last, so Word moves the intro and the list to the next page together; a longer list only keeps the intro with its first item. Continuation blocks of an item get nothing. These go on the paragraphs, not on a style: no style can tell a list's introduction. ← Not read: paragraph `w:keepNext` and `w:keepLines` never reach the Markdown.
- **Themes.** The layout rules are Word rules: the themes (PDF through Typst, web page) apply none of them.

**Page numbers (4.1).** The variant's `page_numbers` settings (§6.1) change the footer of the output's body section (the section the generated body goes into), before the fields are filled; the template never changes. The pages it numbers show the section's `default` footer, and its `even` footer too when the settings part has `w:evenAndOddHeaders`; a section without its own reference shows the one of the nearest section before it.
- **No number in the template, `enabled: true`:** one paragraph is added at the end of each of those footers, in the template's `footer` style, aligned by `w:jc`, with the format and position chosen, else `page_of_total` on the `right`. Nothing is replaced. A section without a footer gets one. Without `enabled: true`, a template without a number keeps none.
- **A number alone in its paragraph:** another format replaces the paragraph's content and keeps its run properties and its tabs; another position sets `w:jc` and drops the tabs before the number; `enabled: false` removes the paragraph, or leaves it empty when its container would hold no block without it. A custom text replaced by a format warns with both texts (LAY-08). The rewrite is made in the footer part itself, so it reaches every section that shows that footer, a cover section whose footer the template already numbers included. The format and position asked are compared with the first number found (footer before header, default before even pages): mirrored odd and even numbers both take the position asked only when it differs from the odd pages' one.
- **A number that shares its line** is never changed: a setting that differs from it warns and is not applied (LAY-06). A number in a content control (`w:sdt` within the paragraph) shares its line; one in a text box has its own wording.
- **A template without section properties** gets no change, with a LAY-07 warning: Formwork cannot tell which footer the body pages show. `enabled: false` gives none: such a template has no footer, so no number.
- **The cover never gets a number (LAY-07).** A different first page of the body section (`w:titlePg`) is respected: only the other pages get it. A footer that another section shows too, through its own reference or by inheritance, is copied with its relationships first, and only the body section references the copy. The section after the body's, when it has no footer reference of its own and so would show the body's footer, gets a reference to the footer it showed before (an empty one when it showed none). When the body section is the first one and a cover comes before the body without `w:titlePg`, the section gets `w:titlePg` and a first-page header and footer that copy its default ones, without the number. When the next section has its own first page (`w:titlePg`) and no first-page header or footer of its own, it gets references to the ones it showed before (empty ones when it showed none), so it never shows those copies. A cover is content before the body followed by a page break: in the template (`w:br w:type="page"`, or a paragraph's own `w:pageBreakBefore`), or at the start of the generated body (the page break after the template's TOC, TPL-18, or a first block whose style starts a page, the layout rule `page_break_before` included); a title on the body's first page is no cover. Numbering still starts at 1, so the first numbered page after a one-page cover shows 2, unless the template restarts it.
- **Fields.** The number is real complex fields, `PAGE` and `NUMPAGES`, with a cached result, which Word and LibreOffice update as they lay out the pages.
- Settings the template already follows change nothing (LAY-05).
- `toc_levels` sets the `\o "1-N"` range of a body TOC and of the template TOC, and the entries pre-filled down to N, with the `TOC n` styles the template lacks added from the defaults; unset, the template TOC keeps its depth (TPL-10) and a body TOC lists 3 levels.

**Formulas (V4).** comrak reads `$…$`, `$$…$$` and `` $`…`$ `` with pandoc's rules (no space after the opening `$`, none before the closing one, no digit after the closing one; no-break spaces count as spaces). Formwork adds its own, so that amounts stay text (MTH-01): an inline `$…$` is text when its opening `$` comes right after a letter or a digit (`12 M$`, `US$`) or right before `.,;:!?)»/` (`7 $),`, `5 $/mois`), or when its closing `$` comes right before a letter or a digit. Such a `$` is escaped and the text read again, so the rest of its inline Markdown stays; `\$` forces a dollar sign. On the way back, a `$` that would read as a formula is written `\$`, and a letter or a digit against an equation as a character reference. A ```` ```math ```` fence is display math. `math: false` (variant option or `formwork:`) turns this off: `$` is text and the fence a code block, as in 3.0. A paragraph holding only `$$…$$`, and a fence, become an `m:oMathPara` in a paragraph of the context's body style; any other formula is an `m:oMath` among the runs. `\displaystyle` and `\textstyle` are dropped, and a display formula with a top-level `\\` is wrapped in `gathered`. The `m` namespace is declared on the root of each part that holds an equation. A formula the converter refuses stays a code span or a `latex` code block, with a warning that names it and its line (MTH-02, also from `formwork check`). Each formula is recorded in the metadata (§6.3). The cached entry of a heading in a TOC holds its equation; Word's TOC update flattens it. A formula reaching a field, in a title taken from the first heading or a front matter value, stays LaTeX text, `$` included, with a warning (MTH-04). Typography never touches formulas (TYP-01), and slugs keep their LaTeX text (LNK-01).

**Default code look.** `Code Char` is monospace in a muted color, without shading. `Code Block` lines form one shaded box, padded, with space around it.

**Mermaid diagrams (V4).** A ```` ```mermaid ```` fence becomes a picture of its diagram (MER-01); `mermaid: false` (variant option or `formwork:`) keeps it a code block, as in 3.x.
- *Rendering.* `formwork-mermaid` draws the diagrams with merman 0.11.0, which follows Mermaid 12.3.0: every family, Mermaid's `default` theme (a `%%{init}%%` may pick another), strict security, SVG text labels, a 2 s deadline and merman's size budgets per diagram, no network. It always runs in a helper process: the CLI and the MCP server run their own executable with the hidden `render-diagrams` command, so that a renderer crash, which aborts a release build, never takes the conversion with it. All the diagrams of a document go to the helper in one request; identical sources are drawn once.
- *Text.* The diagrams use the template's body font (MER-03): the body style's font along `basedOn`, then the document defaults, then the theme minor font. When its regular file is among the system fonts (on macOS also Word's own) and its licence allows embedding, the SVG holds real text in that family, so it can be searched and the readers' Word draws it with their copy of the font; the bold file is used for bold labels. Otherwise the text is drawn as outlines of the bundled Liberation Sans (Arial's metrics, OFL), with a warning that says whether the template names no font, the font is not installed, or it has no usable regular face. Either way the SVG has no CSS, no filter and no external reference: Word ignores CSS and drops filtered groups (WP-50).
- *Picture.* The SVG goes in through the image path (§9, IMG-04), with a PNG fallback drawn from it at ×2, at its native size at 96 DPI, capped to the text width (IMG-02) and to the text height of the page; text that falls below about 7 pt gets a warning (MER-02). Alt text: `accDescr`, else `accTitle`, else "Mermaid diagram (<type>)" in the variant's language; `accTitle` is also the picture title. Typography never touches a diagram (TYP-01).
- *Failures.* A syntax error, an unknown type, a size over budget, the deadline, a missing helper or one of another version keeps the fence as a code block with one warning naming the diagram and the reason (MER-02); `formwork check` and MCP `check_markdown` draw the diagrams too, with outlined text, and report the same refusals at the line of each fence. Each drawn diagram is recorded in the metadata (§6.3).

### 7.1 Typography (V3)

Each variant can make the text of the Word output follow its language's typography, rule by rule. The rules run at MD → DOCX only; the Markdown source is never changed (PITFALLS TXT-07, TYP-01…TYP-05).

```yaml
typography:              # in a variant; every key is optional
  space_before: thin     # before ; : ! ?   thin | nbsp | none | keep
  quotes: french         # straight "…"     french | english | german | keep
  apostrophe: true       # ' that marks no quote → ’ (l’été, ’90s)
  ellipsis: true         # ... → …
  em_dash: semicolon     # spaced —         keep | semicolon | comma | colon | en_dash | parentheses
  dates: "d MMMM yyyy"   # keep | a date format
  numbers: french        # keep | french | german | english | plain
  hyphenation: true      # Word's automatic hyphenation (off unless set)
```

| Rule | Choices |
|---|---|
| `space_before` | `thin`: U+202F before `; ! ?` and U+00A0 before `:` · `nbsp`: U+00A0 before all four · `none`: spaces there are removed · `keep` |
| `quotes` | Straight quotes that pair up. First level, then second level for nested double quotes and for single quotes: `french` `« … »` with U+202F inside (guillemets typed by hand get them too), then `“ … ”` · `english` `“ … ”`, then `‘ … ’` · `german` `„ … “`, then `‚ … ‘` · `keep` |
| `em_dash` | An em dash with a space on each side, between two words, becomes `;`, `,`, `:`, a spaced en dash `–`, or parentheses: two dashes of one sentence enclose the remark, a lone dash opens one that closes at the end of its sentence (else it stays); dashes never pair across sentences. A dash in a range or a compound (`1990—2000`) stays |
| `dates` | Rewrites ISO dates (`2026-11-12`) and dates with a month name of the variant language (`12 novembre 2026`, `November 12, 2026`) with the format (tokens: §6.1) |
| `numbers` | `french` `1 234,56` (U+202F) · `german` `1.234,56` · `english` `1,234.56` · `plain` `1234,56` |
| `hyphenation` | On adds `w:autoHyphenation` to `settings.xml`, off removes it |

**Defaults.** A variant without a record, or a rule the record leaves unset, takes the default of the variant language (its primary subtag). Existing profiles get them too. Hyphenation is off in every language and a profile turns it on explicitly: Word hyphenates the whole document, the template's cover included, and would break its labels in narrow cells.

| | `fr` | `en` | `de` | Other languages, `und` |
|---|---|---|---|---|
| `space_before` | `thin` | `none` | `none` | `keep` |
| `quotes` | `french` | `english` | `german` | `keep` |
| `apostrophe`, `ellipsis` | on | on | on | off |
| `em_dash` | `semicolon` | `keep` | `keep` | `keep` |
| `dates` | `d MMMM yyyy` | `keep` | `keep` | `keep` |
| `numbers` | `french` | `keep` | `keep` | `keep` |
| `hyphenation` | off | off | off | off |

**Where the rules apply:** the text of the body (paragraphs, headings, lists, tables, quotes, callouts, footnotes, link text) and the field values a profile fills. A rule sees the whole paragraph across its formatting runs (`**Note** :`). In a field value, the dates and numbers rules skip a value shaped by the field `format` and the version; `choice:` values are left. Heading slugs come from the Markdown text, so `#anchor` links keep their target.

**HTML.** Text that Formwork writes into Word as text is typeset like any text: the text of inline tags such as `<span>`, of HTML blocks rendered as text (HTM-01) and of merged-cell tables. The text inside code-like tags (`code`, `kbd`, `samp`, `var`, `pre`) is never typeset, nor, since Word only gets the text, the same text elsewhere in the body. Tags and attributes are never touched.

**Where they never apply** (TYP-01): code spans and blocks, code-like HTML tags, HTML tags and attributes, link targets and titles, autolinks, URLs and e-mail addresses written in the text, times and other digit:digit forms (`14:30`, `1:1000`), comments, math, front matter keys, Word field codes, and template text that Formwork does not write.

**When in doubt, leave as is** (TYP-03). The dates rule leaves numeric dates (`03/04/2026`, `12.11.2026`), dates glued to other text (`REF-2026-11-12`, `2026-11-12T10:00`), impossible dates, and ordinals (`1er novembre`). Straight quotes that do not pair up (an inch mark `12"`, a quote left open) leave every double quote of the paragraph as written. A single quote is an apostrophe when in doubt: always between two letters (`l'été`), never a quote mark next to a digit (`'90s` → `’90s`; a foot mark `5'` stays). Single quotes pair only when all the others of the paragraph form clean pairs within one sentence, an opener at a word start and a closer at a word end with at least two letters between (`'oui'`); otherwise none pairs, and each goes through the apostrophe rule (`rock 'n' roll` → `rock ’n’ roll`, `students'` → `students’`). The numbers rule rewrites a number only when its separators can be read one way: a lone decimal comma (`3,14`) with French numbers, or next to a currency or percent sign (`3,14 %`) with the other styles, since `(3,4)` may be a pair of numbers; a lone decimal point next to a currency or percent sign (`12.5 %`); both marks (`1.234,56`, `1,234.56`), or thousands repeated or grouped by no-break spaces (`1,234,567`, `1 234`). It leaves `1,234` and `1.234`, integers without separators (years, codes, postal codes), versions and section numbers (`1.2`, `v2.0.1`), IP addresses, phone numbers, numbers glued to letters or signs (`A4`, `12kg`, `#12`, `-12,5`), and numbers next to a plain space and another number.

**Way back.** Source reuse sees a block that differs from its source only by typography as unchanged (§8). A field value is recorded as the document shows it, typography included (WRD-11). An edited block comes back as Word wrote it.

**Bypass.** `convert --typography off` (MCP `typography: false`) skips every rule for one conversion, hyphenation included: `settings.xml` stays as in the template. A profile can set `enabled: false` in the record for the same effect.

**Date format errors.** A `dates` format that cannot be written in the variant language (e.g. month names Formwork lacks) turns the dates rule off, with an FMT-07 warning.

## 9. Images

**MD → DOCX**
- Relative paths resolve from the Markdown file's folder. Absolute paths and `data:` URIs are accepted.
- Remote URLs are not fetched (offline). The alt text is inserted with a warning.
- Size: native, capped to the text width (IMG-02), or to the share of it `layout.images.max_width` sets (4.7, LAY-13). A picture alone in its paragraph takes `layout.images.align` (LAY-14) and, with a title, a caption under it when `layout.images.captions` is on (LAY-19, §7).
- Missing file: placeholder with alt text + warning.
- SVG is embedded with a PNG fallback. WebP and TIFF are converted to PNG. AVIF is refused with a warning (no pure-Rust decoder).
- Each image's original path is recorded in the image manifest.

**DOCX → MD** (output folder = folder of the output `.md`)

| Case | Image written to |
|---|---|
| In the manifest, original path inside the Markdown folder | Same relative path as before |
| In the manifest, original path outside (absolute or `../`) | `<name>_assets/<original file name>` |
| Not in the manifest (new image, replaced image, plain mode) | `<name>_assets/image-001.png`… |

- An image unchanged since generation (its hash is in the manifest) whose original file is still on disk, inside the Markdown folder, keeps its path, and nothing is written, even when the embedded bytes were converted (WebP → PNG). `data:` URIs and paths outside the folder go to `<name>_assets/`.
- A file that already exists with the same content is reused. A different file with the same name is never overwritten: the new image gets a `-2` suffix.
- A written file gets the extension of its real format.
- Images are never written as base64.
- Images from the template (logo, cover page, headers) are never extracted.
