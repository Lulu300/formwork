# Release §2: feature round trips

Run them with the CLI on synthetic files, in a temporary `FORMWORK_HOME`. Make the templates by script: the synthetic ones live in the crates' tests.

## Themes and marked fields

- A theme PDF and a web page with each of the seven built-in themes: `formwork convert x.md --theme <id> --to pdf,html`. It needs neither Word nor LibreOffice. A 20-page document takes well under 2 s each.
- The five theme texts (`notice`, `cover_note`, `closing`, header, footer) in each built-in theme, `""` in one language, and a language that inherits the default's texts.
- Changed words and `formwork theme words`. A conversion in a language with no built-in words warns SMP-19 once; `theme words` itself does not warn.
- `profile typography unlink` and `link`. `profile theme export` then `profile theme set --look` gives the same hash. On a theme profile without custom files, the first round adds `custom.typ` and `custom.css`: compare from the second one.
- `profile template bake`, page numbers, `template check`, `accept` and `restore`, `template mark`, `template export --marked` and `--original`, a marked field filled and read back.

## Layout and template texts

- `scripts/convert-fixtures.sh` makes `LAY-19-captions-rules.docx` with every layout rule. `profile save` each `layout` key, then `profile show`.
- `borders` on a template whose table style (and its first-row format) has no border. The same rule is left as it is on `Table Grid`.
- `profile template texts`: edit three lines and `--apply`. A lost `{…}` token is an error naming the id. `--dry-run` saves nothing.
- `profile template copy --from fr --lang en`, `accept`, then a conversion that fills its fields and marks. TPL-26 is expected on the copy.
- `layout.headings.page_break_after: [1]`: a document converted with it and read back has no `<!-- pagebreak -->` added. `profile template bake --dry-run` keeps the rule in the profile with LAY-12. A level 1 heading in a quote warns LAY-12 (exit code 2).

## Fields and version table

- **Drop-down aliases (TPL-22):** `option_aliases: {status: {Brouillon: Draft}}` on a drop-down field, then `status: Brouillon` picks "Draft" with no TPL-25.
- **Bound fields (TPL-38):** a template whose title control is bound to the core title, in the body (tagged) and in the header (untagged). Edit the body control's text in the DOCX: `convert x.docx --to md` returns the edited title with TPL-38 and WRD-11. A DOCX made from Markdown holds the value in the unnamed header copy too.
- **SharePoint part (TPL-39):** a template with a custom XML part that has lost its `p:properties` root. `profile template check` lists it, each conversion repairs it with a warning, and `--pdf-engine libreoffice` opens the result.
- **Header fields (FLD-04):** a header with a nested `IF` over a `TITLE` field gives one label in the LibreOffice PDF (`pdftotext`).
- **Property fields (TPL-40):** a template with `Company` set gives a `company` field with that default. `linked_properties: [Title]` binds the tagged title control to the core title in the output. Open that DOCX in Word with alerts on ([§3](word.md)) and look for a repair prompt.
- **Version table in a repeating section (TPL-37)**, with the template of `repeating_history()` (`crates/docx/tests/all/common/controls.rs`): `inspect` finds the table and its `d MMMM yyyy` format. A 3-entry `history` gives 3 items, each date picker with its `w:fullDate`, and one section. An empty `history` keeps one empty item and reads back as no entry. A row added by hand in the XML as Word's + button adds it reads back with a `WRD-11` warning. A French `d MMMM yyyy` date on the 1st reads `1er septembre 2026` (FMT-07).

## Limits and languages

- A `.docx` with a part over 256 MB unpacked is refused with an error naming the part.
- A heading first in a list item and a table first in a quote come back as written.
- `--to docx --pdf-engine theme` warns PDF-10.
- A template with a style in another proofing language gives TPL-14 at `profile new` and at `variant add --template`. `align_proofing: true` aligns it. `info` of a document made with `--lang en-GB` says `en-GB`.
- A template with an undeclared XPath prefix in a content-control binding warns TPL-30 at `profile new`.
- The "sets nothing" error of `profile save` names `align_proofing`.

## ONLYOFFICE

PDF-13 to PDF-17, with the ONLYOFFICE app opened once. Quit any ONLYOFFICE the check started. Set `{"watch_fonts": false}` in the temporary folder's `config.json` when a check must never start ONLYOFFICE's app.

- `--pdf-engine onlyoffice` on a document of 130 headings (a three-page TOC) gives TOC numbers equal to the pages of the headings in the PDF text (compare with a script over `pdftotext -layout`).
- A DOCX with a stale `STYLEREF` result shows the right text in the PDF.
- `profile save` of `options.pdf_engine: onlyoffice` is refused, and `formwork: pdf_engine: onlyoffice` in a front matter is ignored with FMT-12.
