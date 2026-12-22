# 7. MD → DOCX: layout rules

How a conversion writes the variant's `layout:` rules, whose values are in [§6.1](profile-layout.md). They apply to the output only. `enabled: false` skips them all and writes tables that span the text width with equal columns. A style or settings rule the template already follows writes nothing (LAY-05). The themes (PDF through Typst, web page) apply none of them.

The table rules apply to the tables Formwork writes in the body, merged ones included, never to the version table or the template's own tables.

## Tables

- **`width`.** `content` writes automatic table and cell widths, which Word fits to the text, and a column grid estimated from the text for LibreOffice, which draws the grid as written (LAY-04). `page` spans the text width with equal columns. Unset, the width follows the profile's table style: `page` when the style is 100 % wide (LAY-09).
- **`split_rows`.** `false` adds `w:cantSplit` to every row, `true` writes it off. Unset, it is added when the table style keeps rows whole (LAY-09).
- **`cell_padding`** writes `w:tblCellMar` in the `w:tblPr` of each table: `w:left` and `w:right` from `horizontal`, `w:top` and `w:bottom` from `vertical`, in twips (`w:type="dxa"`). A pair left unset is not written (LAY-15).
- **`borders`** writes `w:tblBorders` in the `w:tblPr` of each table when the profile's table style draws no border: none in its `w:tblBorders` or in those of its conditional formats (`w:tblStylePr`, also their `w:tcBorders`), along `w:basedOn` (LAY-16). `grid` sets `top`, `left`, `bottom`, `right`, `insideH` and `insideV`; `horizontal` sets `top`, `bottom` and `insideH`, and `nil` for the others; each `w:val="single" w:sz="4" w:space="0" w:color="auto"`. TBL-11 reads these borders as it reads the style's.
- **`align_numbers: true`** (LAY-20). Each column whose non-empty body cells are all numbers or amounts (LAY-20 says which texts count) gets `w:jc right` on every cell paragraph of the column, its header cells included. An empty cell or a lone dash does not count, but the column needs one number. A column with an alignment in any cell (Markdown `:--`, `:-:`, `---:`, HTML `align`) keeps it. A cell spanning columns is never aligned and does not count.
- **← Reading back.** Padding and borders are dropped (TBL-06). The number columns read back as Word shows them (TBL-05): an unchanged table comes back as written through source reuse, an edited one with `---:` on those columns.

## Headings

- **`page_break_before`, `keep_with_next`.** The heading styles of the output get `w:pageBreakBefore` for the levels listed and `w:val="0"` for the others; `keep_with_next` sets `w:keepNext`, with `w:keepLines` when on. Both go on styles, never on paragraphs (LAY-01), and handle `w:basedOn` (LAY-03).
- **`page_break_after`** writes a page break paragraph after each body heading of the levels listed, unless the next block starts a page itself or the body ends there. Reading takes it out again (LAY-12).
- **`numbering`** (LAY-18) acts on the heading styles of levels 1–6 (the profile's `styles:` mapping, else `heading N`), after style learning (TPL-16) and before the deep headings (HDG-08).
  - `false`: each heading style numbered itself or through `w:basedOn` gets `<w:numPr><w:numId w:val="0"/></w:numPr>`. HDG-08 then finds no numbered chain, so no deeper level is numbered, `strip_heading_numbers` unset keeps manual numbers (HDG-04), and the TOC entries show none (TPL-16).
  - `true`: a template with a numbered heading chain changes nothing (LAY-05). Otherwise Formwork adds the heading list of the built-in default template (decimal, `1.`, `1.1.`…, a hanging indent per level) to `numbering.xml` and links `Heading 1`…`6` to it (`w:numPr` on each style, `w:pStyle` in each level), replacing the numbering of a heading style numbered outside a chain. HDG-08 then sees a chain of six levels, and manual numbers are stripped when `strip_heading_numbers` is unset.
  - Both reach the template paragraphs in those styles outside the body, such as a numbered cover title (LAY-02). Numbering written on a paragraph itself is never changed.

## Pictures

A *picture paragraph* holds one picture and nothing else but spaces: a Markdown paragraph made of one image, or a Mermaid diagram.

- **`max_width`** caps every picture of the body, inline ones included, at that share of the width IMG-02 caps it to (the text width, or the cell's), keeping its proportions. A narrower picture keeps its size (LAY-13).
- **`align`** writes `w:jc` (`left`, `center`, `right`) on each picture paragraph outside tables; in a table cell the column alignment stays (TBL-05). It goes on the paragraphs, since no style holds only pictures. A value equal to the alignment the paragraph already gets from its style writes nothing (LAY-14).
- **← Reading back** takes neither: Markdown has no picture size or alignment (IMG-02).

## Figure captions

With `images.captions: true` (LAY-19), each picture paragraph whose picture has a title (IMG-05: `![alt](file.png "Title")`, a diagram's `accTitle`) is followed by a caption paragraph in the `Caption` style (`w:name` `caption`, added from the Formwork defaults when the template lacks it, TPL-15).

- **Text.** The label, a space, a `SEQ <label> \* ARABIC` complex field with its number as cached result (1, 2… in document order), `: ` and the title, typography included (`Figure 1 : Titre` in French).
- **Label**, in the variant language: `Figure` (en, fr), `Abbildung` (de), `Figura` (es, it, pt), `Figuur` (nl). Another language gets `Figure` + one warning per document.
- **Place.** The picture paragraph gets `w:keepNext`, so the caption stays on its page. The caption takes the `images.align` alignment when set. A caption in a table cell stays in that cell. A picture among text or without a title gets none and is not counted. A hidden `_FormworkCaption<n>` bookmark spans each caption.
- **← Reading back.** A paragraph in such a bookmark right after a picture paragraph is no block: its text after the label, the number and `: ` is the picture's title, so a caption edited in Word changes the title, and Markdown → DOCX → Markdown gives the same text.
  - A caption text that differs from the stored title only in spaces and punctuation keeps the stored title, since typography changes them on the way out: an edit of punctuation alone is not read back (known limit).
  - A bookmarked caption no longer right after its picture (the picture deleted or moved in Word) reads as a paragraph of its text + warning.
  - A caption made in Word (`Caption` style, `SEQ` field, no bookmark) reads as a paragraph of its text: it is not guessed.

## Body paragraphs

When a `body` rule is set, or the template already has a paragraph style named `Formwork Body` (a template [baked](template-bake.md) with these rules), the body paragraphs take `Formwork Body` instead of the body style (LAY-17).

- **The style.** Formwork adds it when the template lacks it: `w:basedOn` the profile's body style (`styles.body`, `Normal` when unset; the style TPL-15 adds when the template lacks that one), `w:next` itself, holding only the rules set:
  - `w:ind w:firstLine` alone, never with `w:hanging="0"`: Word reads `w:hanging` before `w:firstLine`, so the first-line value alone replaces a hanging indent of the base;
  - `w:jc` `both` for `justify: true` and `left` for `false`;
  - `w:spacing` with `w:line` (240 × the spacing, rounded up) and `w:lineRule="auto"`.
- A rule the base already gives is not written (LAY-05), but the style is added all the same.
- **Which paragraphs.** The top-level paragraphs of the body style, not those of lists, quotes, alerts, tables or footnotes, which have roles of their own. Picture paragraphs and display formulas keep the body style, so that an indent never shifts them.
- **← Reading back.** Every place that looks for the body style (the reader, source reuse, the Mermaid font, MER-03) takes either style. A paragraph a Word user adds after a `Formwork Body` one takes it too (`w:next`) and reads the same.
- A variant without `body` rules, with a template without `Formwork Body`, writes its body in the body style.

**`widow_control`** sets `w:widowControl` in the document defaults, and in the body style when it sets the other value, itself or through `w:basedOn`; when the template lacks the body style, in the style it is added on (`Normal`). `Formwork Body` inherits it.

## Lists kept with their introduction

With `lists.keep_with_intro: true` (LAY-21), in the main part, a paragraph right before a list in the same block sequence gets `w:keepNext` on the paragraph, after its style. A list outside any list item with at most 8 items, nested items counted, gets `w:keepNext` and `w:keepLines` on each item paragraph but the last, so Word moves the intro and the list to the next page together. A longer list only keeps the intro with its first item. Continuation blocks of an item get nothing. These go on the paragraphs, since no style can tell a list's introduction. ← They are never read back.
