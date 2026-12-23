# Writing Markdown for Formwork

Formwork turns Markdown into a Word document that follows a company template, and back. Write plain CommonMark with GFM extensions. Run `check_markdown` before `convert_markdown`: it lists the problems below without writing anything.

## Workflow

1. `list_profiles` and pick the profile whose template fits; `organization`, `kind` and `lang` narrow the list. A profile has one variant per language, each with its own template and fields. `get_profile` shows them (`required`, `disabled`, `format`, `label`, `options`, `multiple`, `join`). Variant keys are primary language subtags (`fr`); `document_info` gives the language of a Formwork DOCX with its region (`fr-FR`), so compare its primary subtag with the variant keys.
2. Start from `document_starter` with the `profile` and `lang` the user names: it returns `markdown`, a file ready to fill whose front matter lists every field of the variant with a sample value and a comment (its name, required or optional, the accepted date forms, the options, or free text), and a `history` list with two sample entries when the template has a version table. Replace the sample values and the body, keep the keys, and drop the comments if you like. Give `path` (absolute, `.md`) to have it written to a file; an existing file is replaced only with `force`.
3. `check_markdown`, fix the warnings, then `convert_markdown`. Pass `values` for fields you do not want in the file: they are stored in the DOCX and come back with `convert_docx`. With `write_back: true` they are also written into the front matter, unless the file changed meanwhile or cannot be written (an ENC-06 warning); `input_updated` in the result says whether it was. An empty value in `values` means "no value" for a field of the profile (its default applies) and removes a key that no field reads from the front matter; a key that a field of another variant reads is kept, with an FMT-06 warning.
4. `convert_markdown` takes a `.md` file and `convert_docx` a `.docx` file. An existing output stops the conversion unless `on_existing` says `replace` (or `force` is set) or `keep_both`, which adds the first free `_2`, `_3`… to every output of the conversion. Installed profiles are replaced only with `force`. A name built from the profile's `output_name` loses its accents, spaces and symbols; `document_info` reads what a file says about itself (title, profile, language…) without converting it. The variant is `lang`, else the front matter `lang` (or the variant a DOCX records), else the profile's default language; the result names it in `lang`. A language the profile lacks gives its default variant and a PRF-03 warning.
   When the DOCX has comments or tracked changes, `convert_docx` also writes `<name>.review.md` next to the Markdown and returns it as `review`. It lists each comment (number, author, date, the text it is anchored to, replies, `(resolved)` when closed) and each tracked change (insert, delete, move, format) already accepted in the Markdown. Read it to act on the feedback; the comments are not in the Markdown and do not come back in the next `convert_markdown`.
   For a PDF, pass `formats`: `["pdf"]` or `["docx", "pdf"]` to `convert_markdown`, `["pdf"]` or `["md", "pdf"]` to `convert_docx`. The result has `pdf` and `pdf_engine` (the engine that made it); `output` names the document when one is asked for, else the PDF, and its extension must match that format (without `formats`, an `output` in `.pdf` or `.html` asks for that format); the PDF takes the document's name with `.pdf`. `pdf_engine` (`auto`, `word`, `libreoffice`, `onlyoffice`) picks the engine, else the `formwork: pdf_engine` option, else the profile's, else `auto`. A PDF from a Word template needs Word, LibreOffice or ONLYOFFICE on the computer (`auto` tries them in that order and never picks the theme, which only `pdf: theme` or a language without a Word template uses); a theme PDF and a web page (`formats: ["html"]`, `convert_markdown` only, see Themes) need none. ONLYOFFICE exports twice to fill in the table of contents page numbers, and leaves other page references as stored (PDF-15 warning). When the export fails next to a document, the document is still written and the result has `pdf_error` (`key`, `message`, `detail`) instead of `pdf`, and `pdf_engine` names the engine it was asked of (`auto`, `word`, `libreoffice`, `onlyoffice` or `theme`); when only a PDF was asked for, nothing is written and the call fails.
5. All paths must be absolute. Images are read relative to the Markdown file; `check_markdown` given a `markdown` string has no file, so it checks only remote images: give `path` to check local ones.
6. To add a company template, `inspect_template` proposes the fields and where the body starts (`marker`, `after-toc`, `first-heading` or `replace-all`), and `save_profile` installs it as a profile with one language variant (`lang`, else the template's language), with an optional `organization` and `kind`. `remove_profile` deletes an installed profile; removing `default` brings back the built-in one. A template with a content control bound to data by an XPath prefix its binding does not declare warns TPL-30 (LibreOffice before 24.2 cannot open its documents); Formwork leaves the binding as it is, so tell the user, who can fix it where the binding was made.
7. To change a profile: `add_variant` adds a language (a copy of a variant, with its own template if you give one) and `remove_variant` removes one. `template_places` lists the texts, controls, properties and checkbox groups of a template that a field can target, with `used_by`; `get_profile` returns `suggestions`, the detected fields no field uses. Edit the mapping and save it with `save_profile` without `template`. `replace_template` gives a variant a new template, reports the fields found, lost (now disabled) and new, and checks the new template (`check`); try `dry_run` first. The previous template is kept until `accept_template` (keep the new one) or `restore_template` (go back); `check_template` checks a variant again. `copy_template` gives a language the Word template of another language of the profile, its fields matched as by a replace and pending the same way; then translate its fixed texts. `template_texts` lists the fixed texts of a variant's template (cover, table of contents title, version table header, headers, footers) with `{…}` tokens for fields, Word fields and checkboxes, and `renames` on a text that also renames a place of the profile; `edit_template_texts` writes new texts by id, keeping each token in place, and a renamed version table header or checkbox label follows in the profile. `export_profiles` and `import_profiles` share profiles as one file; on import, give a `choices` entry (`replace`, `keep_both`, `skip`) for each id already installed; `dry_run` shows the outcome of each profile first. `set_profile` changes a profile's name, organization, kind and output file name pattern without touching the rest; `set_default_language` picks the default language; `template_styles` lists the styles of a variant's template for the `styles` mapping; `remove_all_profiles` (with `confirm: true`) deletes every installed profile; `profile_folder` reads, sets or resets the profile folder, optionally copying or moving the profiles (`copy`, `move`, a `choices` entry per id both folders hold, `on_conflict`). For a theme, `list_themes` lists the built-in ones, `theme_words` the words a theme writes (26), and `export_theme` writes a profile's theme files to a folder for editing; `save_profile` with a `theme` and no template takes several languages in `lang` (`fr,en`).
8. To see what a profile looks like, `render_profile_preview` renders a sample document of one variant through Word or LibreOffice (several seconds) and returns `files`, PNG images of its first pages. They are stored in the profile, so render again only after its template changed. Give `output` (a folder) to also get copies of the images there.

## Layout

A profile variant may hold `layout` rules, which the conversion applies to the Word output. A rule left out leaves the template as it is, except the table width: since Formwork 4.0, tables fit their content.

```yaml
layout:
  tables:
    width: content           # content (default), or page: full width, equal columns
    split_rows: false        # false: a table row never splits across two pages
    align_numbers: true      # columns of numbers or amounts are right-aligned, without ---:
  lists:
    keep_with_intro: true    # a list stays on the page of the paragraph before it
  headings:
    page_break_before: [1]   # these levels start a new page; [] removes the template's breaks
    page_break_after: [1]    # the block after each heading of these levels starts a new page
    keep_with_next: true     # a heading stays on the page of the paragraph after it
  widow_control: true
  toc_levels: 3              # the TOC lists heading levels 1 to 3
  enabled: false             # skips every rule, the table width included
```

- `get_profile` returns `layout_report` for each variant, and `inspect_template` for the proposed profile: what the template already does for each rule (`state` `on`, `off`, `unset` or `mixed`, with its `sources`), its TOC depth, `page_break_after_toc`, and `outside_body`, the template paragraphs (a cover title) in a heading style, which a heading rule reaches too. A heading, widow or TOC rule the template already follows changes nothing; no template breaks after a heading, so `page_break_after` has no report and always applies; nor do `tables.align_numbers` and `lists.keep_with_intro`, which no template can carry. `table_width` and `split_rows` come from the profile's table style alone (100 % wide, `w:cantSplit`): what an unset setting writes (LAY-09), so setting them can still change it. The template's sample tables never count. A variant whose template cannot be prepared has `layout_report` `null` and its error in `layout_errors`.
- To set rules, call `save_profile` without `template`, with `mapping` `{"layout": {…}}`: the record replaces the layout of the variant `lang` and nothing else.
- Page numbers are a variant key of their own, next to `layout`: `page_numbers: { enabled: true, format: page_of_total, position: right }`. `format` is `number` (3), `of_total` (3 / 12) or `page_of_total` (Page 3 of 12, Page 3 sur 12 in French); `position` is `left`, `center` or `right`; each one left out follows the template. `layout_report.page_numbers` tells what the template shows: its `format` (`custom` for another text, shown in `text`), `position` and `alone`. A number that shares its line (`alone: false`) is never changed: a setting that differs from it gives a LAY-06 warning. The cover never gets a number. Set them with `mapping` `{"page_numbers": {…}}`; `layout: false` skips them too.
- `align_proofing: true` is a variant key, next to `layout`: every style of the template that proofs in another language (an English `Heading 2` in a French template) takes the document's language, except code styles and styles that are not proofed. Off by default; `inspect_template`, `save_profile` and `add_variant` with a template, and `check_template` warn (TPL-14) naming those styles. Set it with `mapping` `{"align_proofing": true}`, only with the user's approval: some templates set another language on purpose.
- `bake_template` writes the rules a template can carry into the variant's template (page breaks before headings, keep with next, widow control, TOC depth, page numbers, and the table width, split rows, cell padding and borders into the profile's table style), so Word users of that template get them too; the rules it now follows leave the profile (`removed`), the others stay with a reason (`kept`: `align_numbers`, `keep_with_intro`, `page_break_after` and the picture rules always, the table rules when the template lacks the table style). It also lists the styles whose proofing language differs from the variant's (`languages`); name one in `align_language` to align it, only with the user's approval. Try `dry_run` first; `output` writes a fixed copy of the template and installs nothing.
- `mark_template` marks the fields of an existing profile's variant in its template: each place a field fills gets an invisible Word content control tagged `formwork:<key>` (TPL-28), so the field is found by its tag in any language or version of the template. New profiles, languages and replaced templates are marked by themselves; an older profile only by this tool, with the user's approval. The variant keeps the template as it was as its original. `export_template` writes the template of a variant, `version: marked` (default) or `original`, the file as the user gave it.
- `convert_markdown` with `layout: false` skips every rule for one conversion. The page break after the TOC is the `page_break_after_toc` option.

## Supported syntax

| Markdown | In Word |
|---|---|
| `#` to `######` | Heading 1 to 6 |
| `**bold**`, `*italic*`, `~~strike~~` | Direct run formatting |
| `` `code` `` and fenced code blocks | Code styles; a language tag colors tokens, an unknown one stays monospace |
| Bullet, ordered and nested lists | The template numbering, restarted for each list |
| `- [ ]` and `- [x]` | Clickable checkbox at the start of the item |
| `> quote`, `> [!NOTE]` (also TIP, IMPORTANT, WARNING, CAUTION) | Quote style, or a bordered callout |
| Tables | Word table with a repeating header row; column alignment is kept |
| `[text](url)`, `[text](#heading)` | Hyperlink, or a link to the heading |
| `![alt](image.png)` | Inline picture at its native size, capped to the text width |
| Footnotes `[^1]` | Word footnotes |
| `---` | Horizontal rule (a separator, not a page break) |
| `<u>`, `<sub>`, `<sup>`, `<br>` | Underline, subscript, superscript, line break |

## Markers

- `<!-- pagebreak -->` starts a new page.
- `<!-- toc -->` inserts a table of contents here. `toc: true` in the front matter does the same. The template's own TOC is used when it has one.
- Any other HTML comment becomes hidden text in Word.

## Math

Formulas in LaTeX become Word equations.

- **Syntax.** `$…$` inline. `$$…$$` alone in its paragraph, or a ```` ```math ```` fence, is a display block. No space after the opening `$` and none before the closing one.
- **Prices are not math.** `$5 and $10`, `12 217 M$`, `5 $/mois` and `(7 $),` stay text: a `$` right after a letter or a digit, or before closing punctuation or `/`, opens no formula, and one right before a letter or a digit closes none (write `$n$-th`, not `$n$th`). Traps: `from $10 to 20$`, `$5, or 3 M$` and `5 $US, soit 12 M$` read as math; write `\$` to force a dollar sign (`\$10`, `5 \$US`).
- **Supported:** fractions, roots, sub- and superscripts, Greek letters, operators and relations, sums, products, integrals, limits, `\sin`, `\log`, `\operatorname`, `\left( … \right)`, `pmatrix`, `bmatrix`, `vmatrix`, `cases`, `aligned`, `gathered`, `\binom`, `\text`, accents (`\hat`, `\vec`, `\overline`, `\underbrace`), `\mathbf`, `\mathbb`, `\mathcal`, `\mathrm`, `\boxed`. `\displaystyle` is dropped, and `\\` in a display block starts a new line.
- **Refused:** unknown commands, `\tag`, `\color`, macros (`\newcommand`, `\def`), `\lVert`. A refused formula stays as code (a code span or a `latex` block) with an MTH-02 warning naming it; `check_markdown` lists them. Rewrite it with supported commands.
- **Titles and fields.** A field cannot hold an equation: math in a front matter value or in a leading `# Title` stays LaTeX text, `$` included (MTH-04). Keep formulas out of them.
- **Off switch.** `math: false` under `formwork:`, or in the profile variant, keeps `$` as text, as in 3.0. `check_markdown` follows it. `convert_markdown` with `math: false` (or `true`) decides for one conversion, over both; `convert_docx` then gives the file back with that `formwork: math` key.
- **The way back.** `convert_docx` gives an unchanged equation back as its LaTeX, as written. One edited or made in Word is converted to LaTeX and checked, with an MTH-05 warning when the check fails; one that cannot be converted stays text, with an MTH-03 warning.

## Mermaid diagrams

A ```` ```mermaid ```` fence becomes a picture of its diagram, in a paragraph of its own.

- **Families.** All 37 diagram families of Mermaid 12.3 are drawn (flowchart, sequence, class, state, ER, Gantt, pie, mindmap, timeline…), with Mermaid's `default` theme; `%%{init}%%` picks another theme for one diagram. Nothing is fetched from the network.
- **Text.** The labels use the template's body font when it is installed and may be embedded; otherwise they are outlines of Liberation Sans, with an MER-03 warning that says why.
- **Alt text.** Add `accTitle: …` and `accDescr: …` lines: `accDescr`, else `accTitle`, is the picture's alt text, and `accTitle` its title. Without them the alt text is "Mermaid diagram (<type>)".
- **What stays code.** A syntax error, an unknown diagram type, a diagram over the renderer's size budget or its 2 s limit, or a missing or mismatched diagram helper keeps the fence as a code block with an MER-02 warning naming the diagram and the reason. `check_markdown` draws the diagrams too and lists them; fix the source and check again. A diagram shrunk to fit the page with text under about 7 pt also gets an MER-02 warning: split it or make it narrower.
- **Off switch.** `mermaid: false` under `formwork:`, or in the profile variant, keeps the fences as code blocks, as in 3.x. `convert_markdown` with `mermaid: false` (or `true`) decides for one conversion, over both, and is recorded like `math`.
- **The way back.** `convert_docx` gives an unchanged picture back as its fence, written as before. A picture changed in Word comes back as an image, with an MER-01 warning that its source is dropped.

## Themes

A theme makes a PDF (`formats: ["pdf"]`) and a web page (`formats: ["html"]`) without Word or LibreOffice, in a look of its own: pass `theme` to `convert_markdown` (`paper`, `article`, `report`, `memo`, `spec`, `docs` or `handout`), or use a profile that holds a theme.

- **Keys the themes read**, besides the fields `title`, `subtitle`, `author`, `date` and `version`:
  - `status`: shown with the other values; `spec` adds a DRAFT watermark while it starts with the word "draft" or "brouillon".
  - `organization`: above the title in `report`, `memo` and `spec`, in the top bar of `docs`; without it, the profile's organization.
  - `abstract`: a short summary under the title in `article`, `report` and `handout`; a list gives one paragraph per item.
  - `history`: the revision history table of `report` and `spec`.
  - `to` and `from`: the To and From lines of `memo` (From falls back on `author`); a list of names is joined with commas. A mapping is left out with an SMP-14 warning.
- A theme ignores the keys it does not show. Its words ("Contents", "Revision history", "Page 3 of 4") follow the document's `lang` (see Theme words).
- A theme setting the theme cannot use is ignored with an SMP-12 warning.
- A profile's theme may show its logo, add its own Typst and CSS, and give each language its own header, footer, notice, cover note and closing text: nothing to write in the Markdown for them. `render_profile_preview` with `part: "theme"` shows its pages.

## Theme words

A theme writes 26 words of its own: the alert titles, "Contents", "On this page", "Footnotes", "Abstract", "Revision history", the labels of the title block and of a memo, "Draft", "Figure", and "Page" and "of" in "Page 3 of 4".

- **Built-in languages**: en, fr, de, es, it, nl and pt. The document's `lang` picks the words.
- **A profile changes any of them** per language, in the variant's `theme.words`, keyed by word key (`contents`, `on-this-page`, `history`, `page`, `of`…). `get_profile` returns `theme_words` for each variant, each key with its `text` and `source`: `profile`, `built-in` or `english`. `formwork theme words [--lang] [--profile] [--json]` lists the same in the CLI.
- **Any other language** (`pl`, `ja`…) shows English for each word the profile does not set, with one SMP-19 warning per conversion naming the language and the words shown. Set them in the profile's theme words to avoid it.
- **Saving a language's `theme` override replaces the installed one**, except its keys Formwork does not know. To change one key (say `words`), read the override with `get_profile` and send it back whole: `{theme: {typography: null}}` alone would drop the language's texts and words.
- A word key Formwork does not know is kept and has no effect, with an SMP-04 warning.

## Front matter

Put one YAML block at the very top of the file.

```yaml
---
title: Functional specification
subtitle: Billing module
author: Jean Dupont          # a string or a list
date: 2026-10-20             # shown with the field or profile date format
version: "1.2"               # always quote it
status: Approved
lang: en-GB                  # Word proofing language; picks the profile variant
profile: corp                # profile id
toc: true
history:
  - { version: "1.0", date: 2026-09-01, author: Jean Dupont, changes: Created }
client: ACME                 # any other key is custom; a profile may map it
formwork:                    # options for this document only
  first_h1: keep
---
```

- Reserved keys: `title`, `subtitle`, `author`, `date`, `version`, `status`, `lang`, `profile`, `toc`, `history`, `formwork`. Every other key is custom and is kept.
- `history` rows: `version`, `date`, `author`, `changes`, oldest first. `version` is the document's current version, shown on the cover; when `history` holds a higher version, that one is used. Use `bump_version` to add one instead of editing by hand.
- Dates (`date`, date fields, `history` dates): ISO `2026-12-03` always works, and so does the field's own format (`03/12/2026` for `dd/MM/yyyy`). In French documents `03/12/2026`, `3/12/2026`, `03.12.2026`, `3 décembre 2026` and `1er décembre 2026` work too; in English `3 December 2026`, `December 3, 2026`, `3 Dec 2026` and a numeric date whose day is above 12 (`15/01/2026`, day first), never `03/12/2026`, which could be either day; in German `03.12.2026` and `3. Dezember 2026`; in Spanish `3 de diciembre de 2026`. Any other text is kept as written with an FMT-07 warning listing the forms that work. A free-text field (`format: ""`) takes any text. A starter line commented out (`# due: …`) is a date default: leave it so, or remove the `#` to give a date.
- `formwork:` options: `first_h1` (`title` by default, `heading`, `keep`), `strip_heading_numbers`, `date_format`, `code_theme`, `pdf_engine`, `author_separator`, `styles_from_samples`, `thematic_break` (`rule`, `hidden`), `page_break_after_toc`, `toc_update_on_open` (`true` makes Word ask, on opening, to fill the TOC page numbers), `clean_file_names` (`false` keeps spaces and accents in a name built from the profile's `output_name`), `math` (`false` keeps `$` as text, as in 3.0), `mermaid` (`false` keeps ```` ```mermaid ```` fences as code blocks, as in 3.x), `theme` (a built-in theme to convert with instead of a profile) and `pdf` (`theme` makes the PDF from the theme, `word` from the Word template; never `pdf_engine: theme`); with either, the PDF comes from the theme, through Typst, and `formats: ["html"]` makes a web page (see Themes).
- A field the document leaves empty takes its profile `default` (a text, or for a date the conversion day or the file's day); a value in the document always wins. Dates show month and day names in the document's `lang`, else in the language of the profile variant.
- A field with `multiple: true` in the profile takes several values: a YAML list in the front matter, or a list in `values` (one string with one value per line works too). A list for a field with one value is refused. Word shows them one per line, or on one line separated by commas when its `join` is `comma`; a checkbox group checks a box for each, and a drop-down list keeps the first with a TPL-41 warning. `convert_docx` gives them back as a list. A DOCX without Formwork's data (saved by Google Docs, say) is read through the profile's places: its fields come back, and what cannot be read warns (WRD-09). A field's `options` list the values to pick from; another value is written with a warning.
- A required field with no value stops the conversion and the error lists the missing keys. Give them in the front matter or in `values`. An optional field with no value is left empty in Word.

## What to avoid

- **Do not number headings by hand** (`## 1.2 Scope`). The template numbers them (HDG-04).
- **Do not repeat the title.** With `first_h1: title` (the default), a leading `# Title` becomes the title when the front matter has none, and is removed when it repeats `title`; a different heading stays (HDG-05). Either give `title` and start the body at `##`, or leave `title` out and start with `# Title`.
- **Do not write your own table of contents.** Use `<!-- toc -->` (FLD-02).
- **Do not use raw HTML** beyond the tags above. Other blocks keep only their text, with a warning (HTM-01).
- **Do not nest deeply.** Word allows 9 list levels, and quotes only gain indentation (LST-03, QUO-01). Stop at three levels.
- **Do not use `---` as a page break.** Use `<!-- pagebreak -->` (BRK-01, BRK-02).
- **Leave a blank line before every list**, and put `<!-- -->` between two adjacent lists of the same type (LST-09, LST-10).
- **Do not merge cells or put lists in table cells.** GFM cannot express them (TBL-01).
- **Use only local images**, with paths that exist. Remote URLs are never fetched (IMG-08). Give every image an alt text.
- **Quote `version`** (`"1.10"`), or YAML reads it as the number 1.1 (FMT-01).
- **Write plain punctuation.** The profile variant applies its language's typography to the Word output (French: thin no-break spaces before `; ! ?`, « » quotes, curly apostrophes), and the Markdown stays as written. Non-breaking spaces and curly quotes you type are kept, so do not "fix" them (TXT-06, TXT-07). `convert_markdown` with `typography: false` skips the rules for one conversion.
- **Use UTF-8 only.**
