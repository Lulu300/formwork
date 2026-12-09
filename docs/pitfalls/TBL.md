## TBL · Tables

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| TBL-01 | ← | Nested tables and lists in cells: not possible in GFM, nor in a cell of the model. | HTML `<table>` (TBL-09) + warning: those cells keep their text, a line per paragraph. A footnote in an HTML table is dropped + warning. |
| TBL-02 | ← | Several paragraphs or a line break in one cell. | Join with `<br>`. |
| TBL-03 | ⇄ | `\|` in a cell, including inside inline code. | Escape as `\|` (GFM requires it even in code spans). |
| TBL-04 | ← | Word table without a header row. | First row becomes the header + warning. An unchanged HTML table without `<thead>` comes back as written by source reuse, without the warning (TBL-09). |
| TBL-05 | ⇄ | Column alignment. | ↔ paragraph alignment (majority of body cells). |
| TBL-06 | ← | Manual column widths. | Dropped. Autofit to text width. |
| TBL-07 | → | Header lost after a page break. | Mark the header row as repeating. |
| TBL-08 | → | A body row has more cells than the header: GFM drops the extra cells. | Keep them. The table gets as many columns as its longest row: the header and shorter rows get empty cells, new columns the default alignment. One warning per table. |
| TBL-09 | ⇄ | Merged cells: GFM has no syntax for them. | HTML `<table>`: `rowspan` ↔ `w:vMerge`, `colspan` ↔ `w:gridSpan`, leading rows in `<thead>` or of `<th>` cells ↔ repeating header rows, `align` or `text-align` ↔ cell alignment, inline tags ↔ formatting. ← A merged table becomes HTML without warning, in one form: a `<tr>` per line, `<th>` header rows, only `rowspan`, `colspan` and `align`, rows filled to the table width with empty cells, whitespace collapsed. → A span that overlaps a cell or passes the last row is shortened + warning (one per table). ← An HTML table without merged cells reads back as a pipe table; unchanged, source reuse gives its HTML back. |
| TBL-10 | ⇄ | Two tables with nothing between them become one table in Word. | → an empty paragraph between them. ← that paragraph is not content. |
| TBL-11 | → | A header of several rows: Word draws the bottom border of the table style's first-row formatting once, under the whole header; LibreOffice draws it under each header row, and not under a cell merged down to the last header row. | When the style has that border and an inside horizontal border (first-row, else table): the cells of the inner header rows get the inside horizontal border as their bottom border, and the last row of a merged header cell gets the rule. Both are written with the body's `w:` prefix. Word draws the same. A one-row header, or a style without both borders, gets no cell border. The default borders of `layout.tables.borders` (LAY-16), written on a table whose style has none, count as the style's: `grid` and `horizontal` both have an inside horizontal border. |
