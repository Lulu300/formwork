# 7. MD → DOCX: page numbers

The variant's `page_numbers` settings ([§6.1](profile-layout.md#page-numbers)) change the footer of the output's body section (the section the generated body goes into), before the fields are filled. The template never changes. The pages it numbers show the section's `default` footer, and its `even` footer too when the settings part has `w:evenAndOddHeaders`. A section without its own reference shows the one of the nearest section before it.

The number is real complex fields, `PAGE` and `NUMPAGES`, with a cached result, which Word and LibreOffice update as they lay out the pages. Settings the template already follows change nothing (LAY-05).

## What the template has

- **No number, `enabled: true`:** one paragraph is added at the end of each of those footers, in the template's `footer` style, aligned by `w:jc`, with the format and position chosen, else `page_of_total` on the `right`. Nothing is replaced. A section without a footer gets one. Without `enabled: true`, a template without a number keeps none.
- **A number alone in its paragraph:** another format replaces the paragraph's content and keeps its run properties and its tabs. Another position sets `w:jc` and drops the tabs before the number. `enabled: false` removes the paragraph, or leaves it empty when its container would hold no block without it. A custom text replaced by a format warns with both texts (LAY-08).
  - The rewrite is made in the footer part itself, so it reaches every section that shows that footer, a cover section whose footer the template already numbers included.
  - The format and position asked are compared with the first number found (footer before header, default before even pages): mirrored odd and even numbers both take the position asked only when it differs from the odd pages' one.
- **A number that shares its line** is never changed: a setting that differs from it warns and is not applied (LAY-06). A number in a content control (`w:sdt` within the paragraph) shares its line; one in a text box has its own wording.
- **No section properties:** no change, with a LAY-07 warning, since Formwork cannot tell which footer the body pages show. `enabled: false` gives none: such a template has no footer, so no number.

## The cover never gets a number (LAY-07)

- **Different first page.** One the body section already has (`w:titlePg`) is respected: only the other pages get the number.
- **Shared footer.** A footer that another section shows too, through its own reference or by inheritance, is copied with its relationships first, and only the body section references the copy. The section after the body's, when it has no footer reference of its own and so would show the body's footer, gets a reference to the footer it showed before (an empty one when it showed none).
- **Cover in the body section.** When the body section is the first one and a cover comes before the body without `w:titlePg`, the section gets `w:titlePg` and a first-page header and footer that copy its default ones, without the number. When the next section has its own first page (`w:titlePg`) and no first-page header or footer of its own, it gets references to the ones it showed before (empty ones when it showed none), so it never shows those copies.
- **What a cover is.** Content before the body followed by a page break: in the template (`w:br w:type="page"`, or a paragraph's own `w:pageBreakBefore`), or at the start of the generated body (the page break after the template's TOC, TPL-18, or a first block whose style starts a page, the layout rule `page_break_before` included). A title on the body's first page is no cover.
- **Count.** Numbering still starts at 1, so the first numbered page after a one-page cover shows 2, unless the template restarts it.
