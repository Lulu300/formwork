## FLD · Fields and TOC

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| FLD-01 | → | A new TOC field stays empty until Word updates it. `w:updateFields` triggers a Word prompt. | Pre-fill TOC entries from the headings. Page numbers are refreshed by the PDF engine or the user (F9). Headings in footnotes are no entries (FTN-03). A `<!-- toc -->` in a quote, an alert or a list item counts as the document's: the theme PDF moves it before its container (Typst puts no contents inside one), the web page shows it in place. |
| FLD-02 | → | Agents write their own TOC (a list of links) and the template also has one. | `check` warns. Profile option to drop a leading link list titled "Table of contents" / "Sommaire". |
| FLD-03 | → | Page numbers and dates in headers and footers. | Template fields, never touched, except the page number paragraph that `page_numbers` adds, rewrites or removes (LAY-06 to LAY-08). |
