# 10. Templates: filling fields and controls

## Order at conversion

The output's styles go through, in order: a styles part for a template without one (TPL-15), style learning ([detection](template-fields.md#detection), step 7), the heading numbering rule (LAY-18), the deep headings (HDG-08), the style and settings layout rules (§7) with `Formwork Body` (LAY-17), then the page break after the TOC, which sees them (TPL-18). The body, the fields, the TOC rebuild with its layout depth, the metadata and the hyphenation follow.

## Marked fields and Word controls

TPL-24 to TPL-27. Text inside a control with a tag or title is that control's sample: it is no placeholder and no place of its own. The order of a control's settings never counts, since Word and LibreOffice write them differently.

- **Dates.** Filling a date control writes the value as text and sets its `w:fullDate` to the date it reads as (removed when it reads as none). A date control whose language (`w:lid`) is not the variant's warns (TPL-26).
- **Lists.** A value outside a drop-down list is written + warning (TPL-25), unless it is an option alias (§6.1, TPL-22). A combo box takes any text. A drop-down list holds one item, so it gets the first of several values + warning (TPL-41).
- **Several values** (TPL-41) show one per line, a `w:br` between two of them as Word writes Shift+Enter, or on one line separated by `, `, as the field's `join` says. A plain text control (`w:text`) then gets `w:multiLine="1"`, without which Word does not keep a line break there. DOCX → MD reads a line break (`w:br`, `w:cr`, not a page or column break) inside a field value as a new line, and so is a line ending Word saves in a document property (`\r\n`, or a lone `\r`). The values come back as a YAML list (§8).
- **Repeating sections** and controls holding other controls or checkboxes are left as they are + warning (TPL-24): text there would make a document Word cannot open.
- **Checkbox groups** are filled and read back by their `formwork:<key>` mark first, then by their label. A group marked for another field is never taken by label.
- Controls of other tools (SharePoint) keep their tag and their `cc:<tag>` target.

## Bound copies out of sync

TPL-38. A content control bound to data (`w:dataBinding`) shows the value of a node in its store: a custom XML part (a cover page property is one), or the core or extended properties. The controls bound to one node are its copies, the body's first, then those of the headers and footers (TPL-04 order). LibreOffice and ONLYOFFICE let copies and store drift apart. So when Formwork reads a DOCX (§8) or hands one to a PDF engine (§11), it compares each copy's text, trimmed, with the stored value. A node whose copies and store disagree gets one value, written into every copy and into the store of Formwork's own copy; the user's file is never changed.

- **From Markdown**, the output holds the filled value in every bound copy, named or not, and in the store, without a warning: the fill is not an edit.
- **Witnesses** are the store and the copies that do not show their placeholder (Word shows the stored value there). In a file Formwork wrote, a node whose copies include the controls of a recorded `cc:` field has as witnesses the store and those controls: Formwork filled them, while other copies may still show the template's text. A core property node that no record names has the store alone as witness, since Formwork resets those properties at conversion (TPL-12).
- **They agree**: they win, silently, and the other copies follow.
- **They differ**: the edited values are the witness values that differ from the value last written (the field's recorded text, else the stored value). One edited value wins, with a warning naming the field and both values. Several are never picked from silently: the warning names each, and the first one wins, the copies in document order before the store.
- **Without a Formwork record**, the stored value is the value last written: copies that agree with each other but not with the store win, as an edit of the store alone cannot be told apart.
- **Left as they are**: a node with a copy that is a date picker (Word stores the date in its own form), a checkbox, a picture, a gallery, a control holding other controls, several paragraphs or a table; a binding without a store id or with a path that is not a plain element path (`/ns0:a[1]/ns0:b[1]`); a store or node the file lacks.

## Linked properties

TPL-40. A variant's `linked_properties` ([§6.1](profile-fields.md#linked-properties)) names standard document properties whose field shows in content controls. At each conversion, before filling, the content controls (`cc:` targets, by tag or title, checkboxes aside) of every enabled field that reads the same front matter key as the property's `prop:` field get a `w:dataBinding` to the property, as Word writes it.

- **Store ids**: core `{6C3C8BC8-F283-45AE-878A-BAB7291924A1}`, extended `{6668398D-A668-4E3E-A5EB-62B293D839F1}`, cover page `{55AF091B-3C7A-41E3-B477-F2FDAA23CFDA}`. The XPath is like `/ns1:coreProperties[1]/ns0:title[1]`, with prefix mappings that declare every prefix it uses (TPL-30). The binding goes after the control's title, tag, id and placeholder settings, before its type.
- The property gets its element, empty, when it has none, and the cover page properties their custom XML part. The fill then writes the value into the property and every control (TPL-19). A control already bound to that node is left as it is.
- **A link Formwork cannot make** leaves its places filled, without a binding, + warning: a custom property (only `DOCPROPERTY` fields show one), no enabled field targeting the property, a value that shows in no content control (a `text:` place is no control: [marking](template-marks.md) the template makes it one), or a control bound to other data or holding no plain text (a date picker, a checkbox, other controls).
- LibreOffice shows the property in the controls when it opens a file but never writes it back, and ONLYOFFICE ignores the binding. DOCX → MD then reads the edited copy or property by the rules of the section above.

## SharePoint properties part

TPL-39. A custom XML part whose first element is `documentManagement` and that no longer reads (an unbound prefix such as `xsi:`, or several top-level elements) is SharePoint's `p:properties` part after an ONLYOFFICE save. Each DOCX Formwork makes from a template that holds it, and the copy of a DOCX handed to a PDF engine, get it wrapped back in `p:properties` with its namespaces, + one warning naming the part. The user's file is never changed, and a part that still reads is left alone.

The template check lists such a part as a problem. The app offers "Repair", which writes the repaired part into the variant's stored template (every other part byte for byte; a replace that waits stays pending). The CLI and MCP only list it.

## Field results

FLD-04. Word computes `IF`, `STYLEREF`, `REF` and `DOCPROPERTY` fields as it lays out the pages. ONLYOFFICE shows the result a file stores, and LibreOffice gets some of them wrong. So once every field is filled, Formwork works out these fields in the main document, headers and footers, nested fields from the inside out, and writes each result as the field's stored result. A result already shown is left as it is. The copy of a DOCX handed to ONLYOFFICE for a PDF gets the same results (§11).

- `IF left operator right true-text [false-text]`: operands quoted or not; a nested field's result is one operand, whatever it holds. Two numbers compare as numbers with `=`, `<>`, `<`, `>`, `<=`, `>=`. Texts compare as they are, case included, with `=` and `<>` only, `?` and `*` in `right` standing for one character and any characters, as in Word.
- `STYLEREF "style" [\l]`: the style by its name, else its id. Word takes the text of that style on the current page, so Formwork works it out only when the style occurs once in the document, body included, as on a cover. The result is that paragraph's text (paragraph style) or that stretch of runs (character style). A style found more than once keeps its field and its stored result, without a warning: Formwork never shows a value that depends on the page as if it were fixed.
- `REF bookmark [\h]`: the text of the bookmark, when it lies inside one paragraph.
- `DOCPROPERTY name` and `TITLE`, `SUBJECT`, `AUTHOR`, `KEYWORDS`, `COMMENTS`: the value the property ends with after filling: a core property or `Company`, `Manager`, empty when not set, else a custom property. A cover page property (`Abstract`, `PublishDate`…) is not worked out: a `DOCPROPERTY` of that name is an error in Word.
- The text of a paragraph or bookmark is its text, tabs and the glyph of each checkbox control (☒, ☐). The format switches `\* MERGEFORMAT`, `CHARFORMAT`, `Upper`, `Lower`, `Caps` and `FirstCap` apply.
- A field of these kinds that Formwork cannot work out stays as it is, with an FLD-04 warning naming its code once per conversion: an unknown nested field, a missing style, bookmark or custom property, another switch (a date or number picture, paragraph numbers), or an order between texts. Fields of other kinds (page numbers, TOC, dates…) are left to the app that shows them, silently.
