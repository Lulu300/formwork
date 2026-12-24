# Release §3: check the output in Word

SPEC §15 asks for a manual check in Word before each release, on macOS and on Windows. [Machines](../machines.md#word-on-the-windows-vm) says how to run Word on the Windows VM.

## Documents

Convert:

- a few fixtures from `tests/fixtures/` with the default profile and with a synthetic template;
- a document with `lang: fr` through a French variant, so that the typography rules show (`tests/fixtures/typ/`);
- the layout, formula and diagram fixtures: `tests/fixtures/lay/`, `tests/fixtures/mth/` and `tests/fixtures/mer/MER-01-families/`;
- a document with layout rules set in its profile (heading page breaks, `toc_levels`, `split_rows: false`), and one with `page_break_after: [1]`;
- a DOCX with a marked field (content control tagged `formwork:<key>`), a baked template, and a page number added by Formwork.

On the Mac, Word may open only the file name that Formwork uses in `word-export`, `input.docx`. Another name there makes Word ask for access, and every Word export fails until a person closes that dialog. So does the `word-export` of a temporary `FORMWORK_HOME`: make the documents with a temporary one, copy each to `input.docx` in `~/Library/Application Support/Formwork/word-export`, where Word has access already, and empty that folder at the end.

## What to look for

- No repair prompt, and no broken numbering.
- The table of contents, fields, images, and the no-break spaces and quotes of the French text.
- Tables that fit their content, equations that Word can edit, diagrams drawn in the template's font.
- With `page_break_after: [1]`: no blank page, and no break in the table of contents entries.
- **Edit and convert back.** An edited equation comes back as LaTeX. A resized or a cropped diagram picture comes back as its Mermaid block, unchanged, with one MER-01 warning that the size or the crop is lost. A resized ordinary picture gives one IMG-02 warning, a cropped one another, and a column widened in Word one TBL-06; a file saved without these changes gives none. A picture put in its place comes back as an image with an MER-01 warning.
- **PDF.** `formwork convert report.md --to pdf --pdf-engine word`, and on Windows an app conversion with the PDF engine set to Word. Compare the PDFs with the Word page layout.

## Layout settings on Windows

In Word through COM, convert one synthetic document per group (headings of three levels, long paragraphs, a table, three pictures of 1200 × 600 px, two with a title) and check each by property. Compare page and layout counts with the LibreOffice PDF of the same file, and Word's PDF when a user is logged on. Open every file with `DisplayAlerts` on and a timeout: a prompt hangs.

- **Pictures and tables.** With `images.max_width: 40` and `align: center`, `InlineShapes.Width` is 40 % of the text width and the paragraph is centered. With `cell_padding` 0.5 cm and 0.2 cm, `Table.LeftPadding` and `TopPadding` are 14.2 and 5.7 pt, and the version table keeps its own. On a template whose table style has no border (also none in its first-row format), `borders: grid` gives every `Borders` line style 1, and `horizontal` gives the top, bottom and inside horizontal lines (the vertical ones read as undefined, which is no line).
- **Body text.** With `first_line_indent: 1.5cm`, `justify` and `line_spacing: 1.5`, the body paragraphs are in `Formwork Body` with `FirstLineIndent` 42.5, `Alignment` 3 and `LineSpacingRule` 1. Table cells and the cover keep their look. On a template whose body style has a hanging indent (`w:ind w:left="567" w:hanging="567"`), `first_line_indent: 1cm` gives `FirstLineIndent` 28.35.
- **Heading numbering.** `numbering: false` on a numbered template gives an empty `ListString` and a TOC without numbers (also after `TablesOfContents.Update`). `true` on a template without numbers gives `1.`, `1.1.`, `1.1.1.` and the TOC numbers.
- **Captions**, in English and in French. After `Fields.Update`, each `SEQ` field reads 1, 2…, the picture paragraph has `KeepWithNext`, and the caption is in the `Caption` style (`Légende` in a French Word). A title edited in the caption in Word, `Save`, and a conversion back change the picture's title and nothing else.
- **Template texts and a copied template.** A template whose fixed texts were edited, and a language that took another language's template, open with no repair prompt and convert with their content controls and marks filled.

## Fields edited in Word, on Windows

- Convert a synthetic document with a field of two values joined by commas, a repeated status, a version with a decimal comma and a date. Edit the date and the version in Word, `Save`, convert back and again: the date comes back in ISO form, the decimal comma stays, and so do the lines of the status.
- With `options.toc_update_on_open`, Word asks one question ("update the fields") when it opens the file. After yes, the TOC page numbers are filled. `Documents.Open` waits for that answer: run Word from the visible session.
