# Formwork guide

Reference for Formwork 4.15. For installation and a first conversion, start with the [README](../README.md#install); the 4.15.1 installers are `Formwork-4.15.1-macos-universal.pkg` (macOS), `Formwork-4.15.1-windows-x64-setup.exe` (Windows), `formwork_4.15.1_amd64.deb` and `formwork-4.15.1-linux-x64.tar.gz` (Linux), and `Formwork-4.15.1-linux-x86_64.AppImage` (Linux, see the [README](../README.md#install) for its CLI). Coming from 3.0? Read [Upgrading from 3.0](../README.md#upgrading-from-30).

Contents: [Front matter](#front-matter) · [Markdown features](#markdown-features) · [Formulas](#formulas) · [Mermaid diagrams](#mermaid-diagrams) · [Commands](#commands) · [Desktop app](#desktop-app) · [Version history](#version-history) · [Profiles](#profiles) · [Typography](#typography) · [Layout](#layout) · [Warnings](#warnings) · [Known limitations](#known-limitations)

## Front matter

The front matter is a YAML block at the very top of the Markdown file. It fills the cover page, the fields and the version table of the template.

```yaml
---
title: Billing module
subtitle: Functional specification
author: Jean Dupont
date: 2026-10-20
version: "1.2"
status: Draft
lang: en-GB
profile: corp
toc: true
history:
  - { version: "1.0", date: 2026-09-01, author: Jean Dupont, changes: First draft }
client: ACME
formwork:
  first_h1: keep
---
```

### Dates

Write a date as you usually do. ISO (`2026-12-03`) always works, and so does the display format of the field (`03/12/2026` for a field shown `dd/MM/yyyy`). In a French document (the document's `lang`, else the variant's language), `03/12/2026`, `3/12/2026`, `03.12.2026`, `3 décembre 2026` and `1er décembre 2026` work too (Formwork writes the first of the month as `1er` in French when the format has a one-letter day and a month name, so that Word keeps the picked date of a date picker); in English, `3 December 2026`, `December 3, 2026`, `December 3 2026` and `3 Dec 2026`; in German, `03.12.2026` and `3. Dezember 2026`; in Spanish, `3 de diciembre de 2026`; and in every language with month names (also Italian, Dutch and Portuguese), the day, the month name and the year (`3 Dezember 2026`). English takes `15/01/2026`, day first, but no `03/12/2026`, since it could be the 3rd of December or March 12. This applies to `date`, to every date field and to the dates of `history`, and the version table puts `history` in the order of the days, versions of one day by version; an entry whose date cannot be read goes by its version.

A date in no accepted form, or one that does not exist (`31/02/2026`), is kept as written with an FMT-07 warning, at conversion (`check` does not read dates), that lists the forms that work for that field. Converting back from Word keeps a date you did not change in Word as you wrote it; a date edited in Word comes back ISO.

A field whose date format is "Free text" (`format: ""` in `profile.yaml`) shows its value as written, such as `fin 2026, à confirmer`, without date formatting and without a warning; the document's typography (quotes, spaces) still applies. Formwork 4.0.3 and earlier show such a field of `date` empty: update Formwork on every machine that shares the profile.

### Start a document

`formwork new report.md --profile corp --lang fr` writes a Markdown file ready to fill for that profile and language: the front matter lists every field with a sample value and a comment that says what it is, whether it is required, and the dates or options it takes; a template with a version table gets a `history` list with two sample entries. A field whose default is the conversion or file date has its line commented out, so that the default applies; remove the `#` to give a date. The app does the same with "New Markdown document" (see [Desktop app](#desktop-app)), and the MCP server with `document_starter`.

```yaml
---
lang: fr
profile: corp
# Titre du document (obligatoire)
title: Titre du document
# Date d’applicabilité (obligatoire). Dates : 2026-12-31, 31/12/2026, 31.12.2026, 31 décembre 2026
applicable: 2026-12-03
# Accessibilité (facultatif). Au choix : Libre, Groupe, Limitée
access: Limitée
---
```

Replace the values and the body, keep the keys. The starter converts as it is, without a warning.

### Fields of the default profile

| Key | Example | Notes |
|---|---|---|
| `title` | `title: Billing module` | Required. Also shown in the page header. |
| `subtitle` | `subtitle: Functional specification` | |
| `author` | `author: Jean Dupont` | A name or a list. A list is joined with `, ` (option `author_separator`). |
| `date` | `date: 2026-10-20` | ISO format. Shown as `dd/MM/yyyy` by the default profile. |
| `version` | `version: "1.2"` | Always quote it, or YAML reads `1.10` as the number 1.1. |
| `status` | `status: Approved` | |

Other keys:

| Key | Example | Notes |
|---|---|---|
| `lang` | `lang: fr-FR` | Word proofing language. It also picks the profile's [language variant](#language-variants) and the language of month and day names. |
| `profile` | `profile: corp` | The profile to use. `--profile` wins over it. Without either, `default` is used. |
| `toc` | `toc: true` | Adds a table of contents. Same as `<!-- toc -->` in the body. |
| `history` | see [Version history](#version-history) | Fills the version table. |
| any other | `client: ACME` | A custom key. A profile can map it to a place in its template. It is kept when you convert back. |

A field with no value takes the profile's [default](#editing-profileyaml) for it, if it has one: a fixed text, or for a date the day of the conversion or of the file. A required field with no value stops the conversion and the error names the missing keys. Give the value in the front matter or with `--set key=value`. With `--allow-missing` the conversion goes on and the template text stays in place, with a warning. An optional field without a value is left empty in Word.

### Fields with several values

A field of a profile can take several values (4.12, `multiple`). In the front matter it is a list; on the command line, repeat the key:

```yaml
scope:
  - Billing
  - Invoices
```

```sh
formwork convert report.md --set scope=Billing --set scope=Invoices
```

A key that holds one value (the title, a date, the version, a field without several values) refuses a repeat, with an error that names the key, instead of keeping the last value. Word shows the values one per line or, when the field says `join: comma`, on one line separated by commas; a group of check boxes checks one box per value. A field can also offer values to pick from (`options`) in any kind of place, not only check boxes; a value outside the list is written with a TPL-41 warning, except in a group of check boxes, which leaves its boxes as they are. In a marked profile, such a field keeps a text control in Word, not a drop-down list, since a drop-down list holds one item (TPL-41).

Coming back from Word, the values return as a list. A date edited in Word comes back as an ISO date, a decimal comma (`1,5`) stays one value, and an edit that cannot be read (an invalid date, extra values for a key that holds one) keeps the earlier values with a WRD-11 warning. With `join: comma`, a value that holds a comma and a space (`Paris, France`) comes back as two values after an edit in Word when it was newly typed there, in most cases with a WRD-11 warning. A value the document already held, or one the field offers (`options`, their other names, the default), stays whole. Use one value per line for other such texts.

### Fields edited in Word

When someone changes a field directly in Word (the title on the cover page, the version next to its label, a date in the header, a checkbox, a document property), converting the DOCX back to Markdown puts the new value into the front matter, with a `WRD-11` warning that names the key, the old value and the new one:

```
WRD-11: field version was changed in Word: version goes from "1.2" to "1.3"
```

- A date is read like a date you write: in the format of its field or a usual form of the document's language, so `12 juin 2026` or `12/06/2026` gives `2026-06-12`.
- An author list is split again with the separator it was joined with.
- A field emptied in Word removes its key from the front matter.
- When a field shows in several places and the places were edited differently, the first place that differs wins, with a `WRD-11` warning that names both values. The same edit in every place gives no warning.
- The title goes back where you wrote it: to the `title:` key, or, when the title came from the leading `# Heading`, to that heading at the top of the body, with no `title:` key added. A DOCX without Formwork data gives its title as a `# Heading` at the top of the body.

A field is not read back when Formwork cannot find it again: a content control was deleted, the table of contents was deleted (`toc: true` is then removed from the front matter, with a `WRD-11` warning), the label around a placeholder (`Version : `) was changed too, several boxes of a choice are checked. A warning gives the reason, and the front matter keeps the value it had. Disabled fields are not read back.

The version table is read back too: rows added, edited or removed in Word change `history`, with one `WRD-11` warning that lists them. Only the changed entries are rewritten, in the style of your `history` (`- { … }` or block). See [Version history](#version-history).

Fields are read back with the field record Formwork stores in the DOCX. A DOCX made by Formwork 1.0, a plain Word file, or a file saved by a program that drops the data Formwork stores in the file (Google Docs does; LibreOffice 26.8 keeps it, older versions may not) is read in plain mode. The fields of the profile (the one chosen, else the default) are read through their places: content controls (the `formwork:<key>` marks of a marked template included), document properties and check-box groups, and the version table when the profile describes it. A value equal to its profile default is not written, also when typography changed how Word shows it, or when the default of a check-box group or a drop-down list names its option in another case or by its name in another language, so a round trip normally adds nothing to the front matter. A combo box, a text or a property holds free text, so changing only the case of a default there is an edit, and it is written. The typography compared is that of the document language: when it is not the language of the profile variant that made the file, a changed default can still be written. A field that is only text around a value (`text:`) cannot be found without the recorded text: one warning lists those fields. A value that cannot be read (a date that does not parse, several boxes checked for one value) or that is guessed (a list split at `, `) warns with WRD-09. Without the record, the Markdown has no source to reuse: blocks come back in canonical form.

### Options

Options go under `formwork:` in the front matter. They override the options of the profile.

| Option | Values | What it does | Example |
|---|---|---|---|
| `first_h1` | `title` (default), `heading`, `keep` | What to do with a leading `# Heading`. `title` makes it the title when there is none, and drops it when it repeats the title. `keep` changes nothing. A title taken from the heading comes back as the heading, and the app's form shows it. | `first_h1: keep` |
| `strip_heading_numbers` | `true`, `false` | Removes hand-written numbers like `1.2` from headings when the template numbers them. On by default in that case. | `strip_heading_numbers: false` |
| `page_break_after_toc` | `true` (default), `false` | The body starts on a new page after the table of contents. | `page_break_after_toc: false` |
| `toc_update_on_open` | `true`, `false` (default) | Word asks, when it opens the file, whether to update the fields, and may then ask how to update the table of contents; after that it fills the page numbers. | `toc_update_on_open: true` |
| `thematic_break` | `rule` (default), `hidden` | How `---` shows in Word: a line, or nothing. | `thematic_break: hidden` |
| `date_format` | a pattern | Date format when a field has none. | `date_format: "dd/MM/yyyy"` |
| `code_theme` | a theme name | Colors of code blocks. | `code_theme: InspiredGitHub` |
| `author_separator` | text | Joins several authors. | `author_separator: " and "` |
| `styles_from_samples` | `true` (default), `false` | Styles take the look of the sample text in the template. | `styles_from_samples: false` |
| `pdf_engine` | `auto` (default), `word`, `libreoffice` | The PDF engine, when `--pdf-engine` does not name one. `onlyoffice` is not accepted here: a profile or front matter that names it is refused with a message that says to choose it in the CLI, MCP or Settings. | `pdf_engine: libreoffice` |
| `clean_file_names` | `true` (default), `false` | `false` keeps spaces and accents in a name built from the profile's `output_name` (see [Output names](#convert)). | `clean_file_names: false` |
| `math` | `true` (default), `false` | `false` keeps `$` as text, as in Formwork 3.0: no formulas (see [Formulas](#formulas)). | `math: false` |
| `mermaid` | `true` (default), `false` | `false` keeps ```` ```mermaid ```` blocks as code, as in Formwork 3.0 (see [Mermaid diagrams](#mermaid-diagrams)). | `mermaid: false` |

## Markdown features

Formwork reads CommonMark and GitHub-flavored Markdown. Run `formwork check file.md` before converting: it lists, without writing a file, what Word cannot express. See [Warnings](#warnings).

**Alerts.** Five kinds: `NOTE`, `TIP`, `IMPORTANT`, `WARNING`, `CAUTION`. They become bordered, shaded paragraphs.

```markdown
> [!WARNING]
> Back up the data first.
```

**Code blocks.** A language tag colors the tokens. An unknown tag stays monospace.

````markdown
```python
print("hello")
```
````

**Tables.** Header row, column alignment and a repeated header on each page are kept.

```markdown
| Item | Qty |
|------|----:|
| Pens | 3   |
```

Pipe tables cannot merge cells. For merged cells, write an HTML table: `rowspan` and `colspan` become merged cells in Word, and a Word table with merged cells comes back as such a table (TBL-09). The leading rows in `<thead>` or made of `<th>` cells are the header rows, repeated on each page. `align` (or `style="text-align: …"`) aligns a cell. Inside a cell, use HTML for formatting (`<strong>`, `<em>`, `<code>`, `<a href>`, `<br>`…), not Markdown. Keep the table free of blank lines: a blank line ends the HTML block. Other attributes, other tags and nested tables are dropped with a warning; their text is kept (HTM-01).

```markdown
<table>
<tr><th rowspan="2">Item</th><th colspan="2">Price</th></tr>
<tr><th>Net</th><th>Gross</th></tr>
<tr><td>Pen</td><td align="right">1.00</td><td align="right">1.20</td></tr>
</table>
```

Formwork writes the table back in one form: one row per line, `<th>` for header rows, `rowspan`, `colspan` and `align` as the only attributes. A Word table with a nested table or a list in a cell also comes back as an HTML table, those cells keeping their text only, with a warning (TBL-01).

**Images.** Local files only, relative to the Markdown file. Remote URLs are never fetched: the alt text is kept, with a warning (IMG-08). A missing file gives the alt text and a warning (IMG-01). Always write an alt text.

```markdown
![Architecture](images/architecture.png)
```

**Page breaks.** Use a comment. `---` is a separator, not a page break.

```markdown
<!-- pagebreak -->
```

**Task lists.** They become clickable checkboxes in Word.

```markdown
- [x] Write the draft
- [ ] Get it reviewed
```

Also supported: headings 1 to 6, bold, italic, strikethrough, inline code, bullet, ordered and nested lists, quotes, links and `#heading` links, footnotes, and the tags `<u>`, `<sub>`, `<sup>` and `<br>`. Any other HTML comment becomes hidden text in Word and comes back as a comment. Do not number headings by hand (HDG-04), and do not write your own table of contents: use `<!-- toc -->` or `toc: true`.

## Formulas

Formulas written in LaTeX become Word equations, which you can edit in Word.

```markdown
The area is $\pi r^2$.

$$
x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}
$$
```

**Syntax.** `$…$` is a formula inside the text. `$$…$$` alone in its paragraph, or a code block tagged `math`, is a formula on its own line. There is no space after the opening `$` and none before the closing one.

**Prices are not formulas.** `It costs $5 and $10.` stays text, and so do amounts with the currency after the number: `Montants en M$. Le total est de 12 217 M$.`, `5$/mois`, `US$5`, `(7 $), soit 5 k$`. A `$` right after a letter or a digit, or right before `.`, `,`, `;`, `:`, `!`, `?`, `)`, `»` or `/`, never opens a formula, and a `$` right before a letter or a digit never closes one: write `the $n$-th row`, not `the $n$th row`. Some cases still read as a formula: `from $10 to 20$`, and a spaced `$` before an amount with the currency after the number, as in `$5, or 3 M$`, `5 $US, soit 12 M$` or `$5–$10 ou 10 k$`. Write `\$` to force a dollar sign: `from \$10 to 20$`, `5 \$US`.

**What works.** Fractions, roots, sub- and superscripts, Greek letters, operators and relations, sums, products, integrals, limits, function names (`\sin`, `\log`, `\operatorname`), brackets that grow (`\left( … \right)`), matrices (`pmatrix`, `bmatrix`, `vmatrix`), `cases`, `aligned` and `gathered`, `\binom`, `\text`, accents (`\hat`, `\vec`, `\overline`, `\underbrace`), `\mathbf`, `\mathbb`, `\mathcal`, `\mathrm` and `\boxed`. `\displaystyle` is ignored, and `\\` in a formula on its own line starts a new line.

**What is refused.** Unknown commands, `\tag`, `\color`, macros (`\newcommand`, `\def`) and `\lVert`. Formwork never converts half a formula: a refused one stays as code, its LaTeX shown in monospace, with an MTH-02 warning that names it and its line. `formwork check` lists them before you convert.

**Back to Markdown.** An equation left unchanged in Word gives back its LaTeX exactly as written, and a refused formula its code. An equation edited or made in Word is converted to LaTeX, then that LaTeX is converted to an equation again and compared with Word's: when they differ, the LaTeX is kept anyway, with an MTH-05 warning that shows both. An equation Formwork cannot read as LaTeX without loss stays plain text, in a code span or a `math` code block, with one MTH-03 warning per document. A DOCX made by Formwork 3.x, which wrote no equations, reads back as before.

**Titles and fields.** A field cannot hold an equation. A formula in a front matter value, or in a leading `# Title` that becomes the title, stays LaTeX text, `$` included, with an MTH-04 warning: a page header that shows the title reads `Energy $E = mc^2$`.

**Turning it off.** `math: false` in a variant's options, or under `formwork:` in the front matter, keeps every `$` as text, as in Formwork 3.0. In the app, it is the "Formulas" switch of the Typography tab. `formwork check` follows the same switch.

**What Word and LibreOffice do with them.**
- When Word updates the table of contents, a heading's formula becomes flat text, and some symbols are lost, such as the integral sign and the root sign. The table of contents Formwork writes shows the equation until Word updates it.
- Word centers a formula that is alone in a table cell, as it does a formula on its own line. LibreOffice keeps it on the left.
- Word draws a function name with no space after it: `\sin x` shows as "sinx". Write `\sin(x)` when it matters.
- LibreOffice draws the equations with its own fonts instead of Cambria Math, puts the limits of an integral above and below it, and spaces them more loosely: readable, not identical.
- In a PDF made by Word, the text of a formula cannot be searched or copied as written.

## Mermaid diagrams

A code block tagged `mermaid` becomes a picture of the diagram in Word. Every Mermaid diagram type works: flowcharts, sequence, class, state and entity-relationship diagrams, Gantt charts, pie charts, mind maps and the others of Mermaid 12.3. No network is used.

````markdown
```mermaid
flowchart LR
  accTitle: Order flow
  A[Order] --> B{Paid?}
  B -->|yes| C[Ship]
```
````

**Font.** The text of a diagram uses the body font of the template, when that font is installed on the computer that converts (on a Mac, the fonts that come with Word count). The text then stays text in Word. When the template names no font, the font is not installed, it has no regular face Formwork can use (an italic-only family, or a font file whose first style is bold), or its licence forbids embedding, the text is drawn as outlines of Liberation Sans, which look like Arial but cannot be searched, with an MER-03 warning that says which.

**Size.** A diagram has its natural size, made smaller to fit the width of the text and the height of the page. When that makes its text smaller than about 7 pt, an MER-02 warning says so: split the diagram, or draw it top to bottom (`flowchart TD`) instead of left to right. The warning assumes Mermaid's usual text size: Gantt charts draw smaller labels at a fixed width, so on an A4 portrait page their labels come out at about 6 pt with no warning.

**Alt text.** The picture's alt text is the diagram's `accDescr`, else its `accTitle`, else "Mermaid diagram (flowchart)" (in French for a French variant). Add `accTitle` and `accDescr` lines for readers who use a screen reader.

**What fails.** A diagram with a syntax error, of an unknown type, too large or too slow to draw stays a code block, with an MER-02 warning naming the diagram (its number and first line) and the reason. `formwork check` draws the diagrams and lists the same warnings before you convert. The desktop app draws them through the CLI installed with it (never a `formwork` found on `PATH`), so a diagram comes out the same in the app, the CLI and the MCP server.

**Back to Markdown.** A picture left unchanged in Word gives back its code block exactly as written. So does a resized or cropped one, with a warning that the size or the crop is lost (MER-01). A picture changed in Word (Change Picture, an edited SVG) comes back as an image in `<name>_assets/`, and so does a picture that shares its paragraph with text or sits in a heading or a table cell; one converted to shapes is dropped, with an IMG-09 warning. Either way, and for a picture deleted in Word, an MER-01 warning names the diagram by its first line: its Mermaid source is not kept. A DOCX without Formwork's hidden data gives images.

**Turning it off.** `mermaid: false` in a variant's options, or under `formwork:` in the front matter, keeps every `mermaid` block as code, as in Formwork 3.0. In the app, it is the "Mermaid diagrams" switch of the Typography tab. `formwork check` follows the same switch.

## Themes

A theme makes a PDF and a web page from your Markdown without Word or LibreOffice, in a look of its own rather than your company template. Pick a built-in one with `--theme` (or `formwork: theme:` in the front matter), or give a profile a theme part (`profile theme set`):

```sh
formwork convert plan.md --theme report --to pdf,html
```

| Theme | For | Look |
|---|---|---|
| `paper` (default) | READMEs, notes, release notes | GitHub's look; light and dark web page |
| `article` | papers, essays, course work | a LaTeX article in Computer Modern, with the abstract and numbered sections |
| `report` | business and technical reports | a cover with an accent band, the revision history and the contents, a header and "Page x of y" |
| `memo` | short notes and decisions | a MEMO header with To, From, Date and Subject; no contents |
| `spec` | specifications, procedures | a document control table, the history, numbered headings, a DRAFT watermark while `status` is a draft |
| `docs` | manuals, how-tos | online docs: a top bar, the contents in a sidebar (web page) or a card (PDF), dark code |
| `handout` | handouts, briefs | in the spirit of Tufte: footnotes become notes in the margin |

**Front matter the themes read.** Besides the fields (title, subtitle, author, date, version, status), some themes show more keys: `organization` (report, memo, spec, docs; without it, the profile's organization), `abstract` (article, report, handout; a list gives one paragraph per item), `history` (report, spec) and `to` and `from` (memo; a list of names is joined with commas). A theme ignores the keys it does not show; a mapping it cannot show gives an SMP-14 warning. In a handout PDF, margin notes that no longer fit beside their text continue in the margin of the next page; any that fit nowhere are printed after the body, with an SMP-13 warning. Words such as "Contents", "Revision history" or "Page 3 of 4" follow the document's `lang`: built in for `en`, `fr`, `de`, `es`, `it`, `nl` and `pt`, else English with an SMP-19 warning; a profile can change any of them (see below). `formwork theme words` lists them. A date written `2026-11-20` shows as "20 November 2026" ("20 novembre 2026" in French).

**Settings.** A theme part (`theme:` in `profile.yaml`) can change the `accent` colour, the `fonts` of the text, headings and code, the `cover`, the contents (`toc: { show: auto | always | never, depth: 1–6 }`), heading `numbering`, the `header` and `footer` text (with field tokens such as `{title}` or `{date}`; an unknown token gives an SMP-15 warning), three texts that every theme shows (4.2: the `notice`, one line in capitals above the title; the `cover_note`, under the title block; the `closing` text, after the body; with a cover, the notice and the cover note go on it), which take field tokens and inline Markdown (emphasis, strong, code, links) but no picture, raw HTML or block (SMP-20), the `page` size (`a4`, `letter`), the web page's `html: { color_scheme, fonts }`, a `logo` and `custom` files (below). A setting the theme cannot use is ignored with an SMP-12 warning: dark colours for `report` and `article`, which are light only.

**One look, texts per language.** The theme's look is the same for every language of the profile. What a language can set for itself (in its settings, `profile save --lang en`):

- its texts: `header`, `footer`, `notice`, `cover_note` and `closing`, each replacing the profile's in that language (`""` shows nothing there);
- its theme words: `words`, only the ones it changes (`formwork theme words --profile <id> --lang en` lists them);
- its own typography rules for the theme: `typography`, absent while the theme follows the Word rules (`formwork profile typography unlink|link`).

**Logo and theme files.** The logo is an SVG, PNG or JPEG file kept in the profile, under `theme/`. It shows at the top of the title block or cover of every theme, and in the running header of `report`, `spec`, `docs` and `handout` (the top bar of the `docs` web page). The easiest way to add one is to export the theme, put the file beside it and read it back:

```sh
formwork profile theme export acme -o look      # look/theme.yaml, look/theme/custom.typ, look/theme/custom.css
cp ~/Pictures/acme.svg look/theme/logo.svg      # then add `logo: theme/logo.svg` to look/theme.yaml
formwork profile theme set acme --look look/theme.yaml
```

`--look` reads every file the record names (`logo`, `custom`) from the folder of the YAML file; a file that is not there keeps the one the profile has. A file the theme names that the profile lacks gives an SMP-16 warning and has no effect, and so does a logo that is not a picture. An SVG logo is drawn self-contained: a picture it links to is left out (IMG-04). The `theme/` files travel in the exported profile and count in its hash, so a new logo makes the previews stale. Formwork 4.0 keeps them as they are.

**Previews.** `formwork profile preview acme --part theme [--lang en]` draws the first pages of a sample document in the theme, as PNG images, in a fraction of a second, with no Word or LibreOffice. They are kept in the Formwork folder's cache (`cache/previews/<id>/theme/<lang>/`), never in the profile, and drawn again when the profile changes.

**Commands.**

```sh
formwork theme list                                        # the built-in themes: id, name, purpose
formwork profile new --theme report --id acme --organization Acme --lang fr,en
formwork profile theme set corp memo                       # add a theme to a Word profile, or change its base
formwork profile theme set corp --look look/theme.yaml     # replace the whole theme record, with its files
formwork profile theme export corp -o look                 # theme.yaml, theme/ files and starters
formwork profile theme remove corp                         # refused while a language has no Word template
formwork profile variant add acme --lang es --no-template  # a language the theme alone serves
formwork profile template replace acme acme-fr.docx --lang fr   # its first Word template
formwork profile list --part theme                         # the profiles that hold a theme
formwork profile preview acme --part theme -o shots/       # acme-fr-theme-1.png…
```

`profile new --theme` makes a profile without a Word template, with the fields title, subtitle, author, date, version and status, in each `--lang` (default `en`). A language without a Word template makes PDFs and web pages from the theme only; `template replace` gives it its first Word template: the fields the template has a place for take it, the others are disabled with a TPL-20 warning. In the MCP server, `save_profile` takes the same `theme` (a built-in id, a record, or the absolute path of an exported `theme.yaml`) and `render_profile_preview` takes `part: "theme"`.

### Theme API 1

For what the settings cannot do, a theme part can carry its own Typst for the PDF and its own CSS for the web page, `custom: { typst: theme/custom.typ, css: theme/custom.css }`. `profile theme export` writes commented starters of both. Custom Typst and CSS can change or hide what a document shows, so use them only from profiles you trust: `profile import` marks such profiles `custom-theme`. Formwork never shows a notice that custom Typst raises. When a profile has custom Typst, every Typst warning or error of its PDF says it comes "with the profile's custom Typst", and its text holds nothing shaped like a Formwork warning ID (SMP-18).

- **Typst.** Formwork imports `custom.typ` after the theme, so what it defines replaces the theme's. It starts with `#import "theme.typ": *`. It may redefine the functions the document calls: `fw-document(doc, body)` (the whole page set-up and title block), `fw-toc()`, `fw-alert(kind, body)`, `fw-quote(body)`, `fw-code(lang, code)`, `fw-rule()`, `fw-task(done)`, `fw-tasks(..items)`, `fw-image(path, width:, height:, alt:)`, `fw-figure(…)`, `fw-diagram(…)`, `fw-note(body)`, `fw-table(columns, header-rows, header, ..cells)` and `fw-closing(body)` (4.2: the closing text, after the body). Helpers it may call: `fw-setup`, `fw-logo(doc, height:)`, `fw-string(key)`, `fw-settings`, `fw-muted`, `fw-joined`, `fw-meta-line`, `fw-info-grid`, `fw-history-table`, `fw-page-of`, `fw-page-slash` and, 4.2, `fw-notice(doc)`, `fw-cover-note(doc)`, `fw-cover-foot(doc)` (the cover note at the foot of a cover) and `fw-front(doc, front)` (a title block with the notice above it and the cover note under it, or both on the cover). The tokens are the keys of the `doc` dictionary `fw-document` receives: `lang`, `title`, `subtitle`, `organization`, `kind`, `info`, `authors`, `date`, `version`, `summary`, `status`, `history`, `draft`, `accent`, `paper`, `size`, `numbering`, `cover`, `toc-depth`, `header`, `footer`, `notice` and `cover-note` (4.2: the texts as content, or `none`), `logo`, `strings`, `alert-colors`, `code-colors` and `fonts`. `strings` holds every theme word in the document's language, keyed as `fw-string` reads them (`contents`, `page`, `note`…), the profile's own words included: a custom Typst that shows a word reads it there rather than writing its own. To change a token for the whole document, wrap the theme's `fw-document`:

  ```typst
  #import "theme.typ": *
  #import "theme.typ": fw-document as fw-theme-document
  #let fw-document(doc, body) = fw-theme-document((..doc, accent: rgb("#5E3A8C")), body)
  ```

  The Typst sees only the files of the conversion: the theme, the files the theme names (`"theme/logo.svg"`, the custom Typst and CSS) and the document's pictures. A package import (`@preview/…`) or a file outside them fails the PDF with Typst's message (SMP-17).
- **CSS.** Formwork adds `custom.css` after the theme's CSS, so a rule as specific as the theme's wins: theme rules start with `.fw-theme-<id>` (`.fw-theme-report blockquote`), so prefix yours the same way to override them. The tokens are CSS variables on `:root`: `--fw-accent`, `--fw-ink`, `--fw-muted`, `--fw-rule`, `--fw-canvas`, `--fw-bg`, `--fw-link`, `--fw-size`, `--fw-measure` and `--fw-font-text`, `--fw-font-headings`, `--fw-font-code`, `--fw-font-math`. The page's classes: `.fw-doc`, `.fw-theme-<id>`, `.fw-title`, `.fw-logo`, `.fw-band` (cover), `.fw-topbar`, `.fw-sidebar`, `.fw-header`, `.fw-footer`, `.fw-body`, `.fw-toc`, `.fw-history`, `.alert`, `.footnotes` and, 4.2, `.fw-notice`, `.fw-cover-note` (both in `.fw-title`) and `.fw-closing` (at the end of `.fw-body`, before `.footnotes`). The theme words are in the page's text, in the document's language. The page loads nothing from outside: an `@import` or a `url()` to a web or local address is refused by the reader's browser, so use `data:` URIs. A `<` in the CSS is escaped, so it can never close the style element (SMP-17).
- **Stability.** Theme API 1 is these names and arguments. Within Formwork 4.x they keep working: a later version may add functions, `doc` keys and CSS variables, never remove or rename one, nor change what an argument means. The look of the built-in themes may change; a custom file that redefines a function keeps its own look. A change that breaks this list comes with "theme API 2" and a note in the version history.

**Fonts.** The themes' fonts ship with Formwork (SIL Open Font License). A font you name that Formwork does not ship is looked for among your installed fonts, else the theme's own font is used, with an SMP-03 warning. Characters no shipped font covers (Chinese, Japanese, Korean, Arabic, emoji…) are drawn with an installed font: for Chinese, Japanese and Korean, the face of the document's `lang` comes first (`zh-TW` gives traditional Chinese). Characters no font covers give one SMP-08 warning that shows a few of them.

## Commands

Every command takes `--json` to print `{"value": …, "warnings": […]}` (or `{"error": …}`) on stdout. Without it, warnings go to stderr as `ID: message`.

Exit codes: `0` ok, `1` error, `2` ok with warnings.

### convert

Markdown to DOCX, or DOCX to Markdown, and either to PDF. Without `--to`, the extension of `-o` chooses the format, else the input file does.

```sh
formwork convert report.md
formwork convert report.md --profile corp -o out/report.docx
formwork convert report.md --set status=Approved --set version=2.0 --write-back
formwork convert report.docx -o report.md
formwork convert report.md --to pdf
formwork convert report.md --to docx,pdf --pdf-engine libreoffice
formwork convert report.md --lang en
formwork convert report.md --on-existing keep-both
formwork convert report.md --typography off
formwork convert report.md --layout off
```

| Option | Meaning |
|---|---|
| `-o, --output <file>` | Output file. By default it goes next to the input. A DOCX is named by the `output_name` pattern of the profile, if it has one. It names the document (the DOCX from Markdown, the Markdown from Word) when one is asked for, and the PDF otherwise; the PDF next to a document takes its name with `.pdf`. Without `--to`, an extension `.docx`, `.md`, `.markdown`, `.pdf`, `.html` or `.htm` chooses the format (`-o report.pdf` makes a PDF). The extension must match the file it names, and `.docm` is refused for a DOCX. Only a DOCX or a Markdown written alone may have no extension or another one (`notes.txt`): not a PDF or a web page, nor a document written with one. |
| `--to <formats>` | Comma-separated: `docx`, `md`, `pdf`, `html`. A Markdown file gives `docx`, `pdf`, `html` (a web page, from a [theme](#themes)) or any of them together; a Word file gives `md`, `pdf` or both. Default: the format the extension of `-o` names, else `docx` from Markdown (`pdf` for a language without a Word template), `md` from Word. A format equal to the input type is an error. |
| `--pdf-engine <engine>` | `auto`, `word`, `libreoffice`, `onlyoffice` or `theme` (the PDF made from the theme, with no Word or LibreOffice). `onlyoffice` uses an installed ONLYOFFICE Desktop Editors or Euro-Office (see [ONLYOFFICE and Euro-Office](#onlyoffice-and-euro-office)); it is chosen here, in MCP `pdf_engine` or in Settings, never in a profile or a front matter, and `auto` tries it after Word and LibreOffice. Default: the document's choice (`formwork: pdf: theme`, else its `pdf_engine`), else the language's theme default, else the profile option, else `auto`. A named engine that is not installed is an error. Given with no PDF output (`--to docx`), it has no effect and warns PDF-10. |
| `--profile <id>` | Profile to use. Default: the `profile` of the front matter, else the profile stored in the DOCX, else `default`. |
| `--lang <lang>` | The language variant of the profile, e.g. `fr` or `fr-FR`. Default: the document's language, else the profile's default language. See [Language variants](#language-variants). |
| `--theme <id>` | Convert with a built-in theme instead of a profile (`paper`, `article`, `report`, `memo`, `spec`, `docs` or `handout`), with the field values of the front matter. See [Themes](#themes). |
| `--set key=value` | A field value that wins over the front matter. Repeat it for several fields. Repeat the same key to give a [field with several values](#fields-with-several-values) one value per `--set`; a key that holds one value refuses a repeat. An empty value of a profile field means no value (its default applies); an empty value of a key no field reads removes that key from the front matter (also with `--write-back`). |
| `--allow-missing` | Convert even if required fields are empty. |
| `--write-back` | Write the `--set` values into the Markdown front matter. The body is not touched. The file is replaced only if it still holds what the conversion read, compared once when the new file is ready and again just before the replacement: edited or removed meanwhile, it is left alone, the outputs stay, and the conversion warns ENC-06 (exit code 2, `input_updated: false` with `--json`). On macOS and Linux a program that writes into the file after the last comparison is seen and warned as overwritten (`ENC-06.source-overwritten`); a save in that last instant, through a rename, is not seen (on Windows any save in that instant is not): turn write-back off while another editor is saving the file. |
| `--on-existing <rule>` | What to do when an output file exists: `fail` (the default: the command stops and names the file), `replace`, or `keep-both`, which adds the first `_2`, `_3`… under which every output of the conversion is free, so they keep one base name (`report_2.docx`, `report_2.pdf`). The input file is never overwritten. While a conversion runs, its output names are held with empty files, so two conversions at once never take the same name (under `fail` the later one stops, under `keep-both` it takes the next suffix). A conversion that was killed can leave such an empty file; check that it belongs to a failed job and delete it, or the next `fail` conversion stops on "exists". |
| `--force` | The same as `--on-existing replace`. |
| `--typography <on\|off>` | `off` skips the [typography](#typography) rules of the profile for this conversion, hyphenation included. Default: `on`. |
| `--layout <on\|off>` | `off` skips the [layout](#layout) rules of the profile for this conversion, the table width included: tables span the page with equal columns, as in Formwork 3. Default: `on`. |

The command prints the path of each file it wrote; the PDF line ends with the engine that made it, e.g. `report.pdf (libreoffice)`. With `--json`, the result has `output` (the DOCX or Markdown, or the PDF when only a PDF is asked for), `profile`, `lang` (the variant used) and, for a PDF, `pdf` and `pdf_engine`. When the PDF fails beside a written document, `pdf_error` replaces `pdf`, and `pdf_engine` names the engine it was asked of (`word`, `libreoffice`, `auto` or `theme`).

**Output names.** A name built from the profile's `output_name` is cleaned: accents are removed, runs of spaces become one `_`, and characters other than letters, digits, `-`, `_` and `.` are dropped. `Évaluation : coût-V1.2` gives `Evaluation_cout-V1.2.docx`. The option `clean_file_names: false`, in the profile or in the document's `formwork:` block, keeps the 2.0 rule: only the characters not allowed in file names become `_`. A name that comes out empty, or a pattern key without a value, gives the input name instead, with a PRF-02 warning. A name taken from the input file is never changed.

**PDF.** A Markdown file goes through a DOCX first. That DOCX is kept only with `--to docx,pdf`; otherwise it lives in a temporary folder and is removed. A Word file converts directly. The existing-file rule applies to every output and is checked before the conversion starts. The PDF is named like the document it comes from, with `.pdf`: from Markdown after the DOCX name (the profile `output_name`), from Word after the input. Images found in a DOCX go to a `<name>_assets/` folder next to the Markdown file, or back to their original path when Formwork knows it.

**When the PDF fails.** With `--to docx,pdf` (or `md,pdf`), the document is written first. When the PDF export then fails (no engine, a timeout, the engine's own error), the document stays: the command prints its path, then the PDF error, and exits with `1`. With `--json`, the value has both `output` and `pdf_error` (`key`, `args`, `message` and the engine's `detail`). When only a PDF was asked for, a failure leaves nothing behind.

**Round trip.** A DOCX made by Formwork gives back your Markdown. Each block left unchanged in Word (a heading, a paragraph, or a whole list, table or quote) comes back exactly as you wrote it: line wrapping, `*` bullets, nested quotes and remote images included. Typography added at conversion does not count as a change. Moving a block, or adding or deleting others, does not count as a change either. A block you changed or added in Word is written in canonical Markdown (`-` bullets, `**bold**`, one line per paragraph), as Word wrote it. A Word file not made by Formwork gives canonical Markdown throughout.

**Review file.** When the DOCX has comments or tracked changes, the command also writes `<name>.review.md` next to the Markdown and prints its path. It lists each comment with its author, date, the text it is anchored to and its replies (`(resolved)` when closed), then each tracked change (insert, delete, move, format). The changes are already accepted in the Markdown; the comments are not written into it, and the next Markdown to DOCX conversion does not recreate them. An existing review file follows `--on-existing` like the other outputs. A DOCX with neither gives no review file, and an older one is left alone.

### info

Prints what a Markdown or Word file says about itself, without converting it: title, author, date, version, profile, language and every front matter field with a value.

```sh
formwork info report.md
formwork info report.docx --json
```

It reads the front matter of a Markdown file, the data Formwork stores in its DOCX, or the title and author of a plain Word file. The language line names where the language comes from: the front matter (`front_matter`), the variant a Formwork DOCX was made with (`variant`, with the region of the document's proofing language: `fr-FR`, or `en-GB` after `--lang en-GB`), the proofing language of a plain Word file (`proofing`, without its region: `en`), or a guess from the text (`guess`). Formwork guesses only for a text of 20 words or more, among English, French, German, Spanish, Italian, Dutch and Portuguese, offline.

### ONLYOFFICE and Euro-Office

Formwork can make the PDF through the `x2t` converter of an installed ONLYOFFICE Desktop Editors or Euro-Office, on macOS, Windows and Linux. Choose it with `--pdf-engine onlyoffice`, MCP `pdf_engine: onlyoffice` or Settings → Advanced; it is never part of a profile or of a front matter, so that Formwork 4.9 still reads everything 4.10 writes. `auto` tries it last, after Word and LibreOffice.

- **Open the app once first.** `x2t` needs the font list the desktop app writes at its start; without it the export stops with an error that names the suite (PDF-13).
- **Page numbers of the table of contents.** `x2t` updates no field, so Formwork exports twice (a third time when the numbers moved pages): first with placeholders as wide as the numbers, then with the page each TOC link of that PDF points to, Roman front matter and restarts included. A PDF whose numbers still disagree, a TOC whose entries are not links, page references in the text and tables of figures keep their stored numbers, with a warning (PDF-15, PDF-17).
- **New fonts.** ONLYOFFICE knows only the fonts its app listed at its last start. When a font file in a font folder is missing from that list, Formwork starts the app hidden to list the fonts again, then quits it (PDF-16); a folder that merely changed starts nothing, and the switch in Settings turns this off. The CLI and the MCP server share these two settings (the switch and the added font folders) with the app through `config.json`, in the Formwork folder, and read them at start. On Linux this needs `Xvfb` (package `xvfb`), which gives the app a private display; without it the PDF uses the old list and warns. A font installed only as a variable font prints its bold as regular, with a warning (PDF-14).

### check

Lints a Markdown file against the known conversion traps. Nothing is written. It reads formulas and draws Mermaid diagrams as `convert` would: off when the front matter, or else the variant of the document's profile, sets `math: false` or `mermaid: false`. Diagrams are drawn with outlined text, without looking for the template font: `check` reports the diagrams that cannot be drawn, at the line of their block, but not font warnings.

```sh
formwork check report.md
```

### inspect

Detects the fields of a Word template (`.docx` or `.dotx`) and prints the proposed `profile.yaml`, followed by what the template already does for each [layout](#layout) rule, as comments. With `--json`, the report is `layout_report`.

```sh
formwork inspect template.docx
```

### new

Writes a Markdown file ready to fill for a profile: see [Start a document](#start-a-document). `--lang` picks the variant, else the profile's default language. An existing file is replaced only with `--force`. It prints the path.

```sh
formwork new report.md --profile corp --lang fr
```

### version bump

See [Version history](#version-history).

```sh
formwork version bump report.md -m "Added the security chapter"
```

### profile

Profiles are described under [Profiles](#profiles). Every `profile` command works on the installed profiles of the [profile folder](#where-profiles-live).

**List and show.**

```sh
formwork profile list                          # one line per profile
formwork profile list --organization ACME --kind Report --lang fr
formwork profile show corp                     # the profile and its variants, as YAML
formwork profile show corp --suggestions       # plus the fields each template suggests
formwork profile show corp --layout-report     # plus what each template does for the layout rules
formwork profile places corp --lang fr         # the places of the fr template a field can target
```

`profile list` prints, tab separated, the id, name, organization, kind (`-` when unset) and the languages of each profile's variants. `--organization` and `--kind` ignore case; `--lang` keeps the profiles with a variant in that language. With `--json`, each profile comes with its variants and fields.

`profile show --suggestions` adds `suggestions`: for each variant, the fields its template suggests (detected by `inspect`) that no field uses yet. `profile show --layout-report` adds, for each variant, what its template already does for each [layout](#layout) rule, as comments after the YAML, so the output can still be saved back; with `--json` it is `layout_report`. A variant whose template cannot be prepared shows its error instead (`layout_errors` in JSON), so you can still read and fix the profile. `profile places` prints one line per place of the template, tab separated: the target, its kind (`control`, `property`, `text`, `choice`), its part (`cover`, `header`, `footer`), its label and the fields using it (`-` when none). Without `--lang`, both use the default variant.

**Create.**

```sh
formwork profile new --from template.docx --id corp --name "Corporate report" --organization ACME --kind Report
formwork profile new --from template-en.docx --id corp-en --lang en
```

`profile new` makes a profile of one variant from a template, with the fields `inspect` detects. Without `--id`, the id comes from the template file name; without `--name`, the name does too. Without `--lang`, the language is the template's proofing language (the one of its `Normal` style). An installed profile with the same id is replaced only with `--force`. Replacing `default` with `profile new --id default` and no `--name` keeps the name `Default`.

**Edit.**

```sh
formwork profile variant add corp --lang en --template template-en.docx
formwork profile variant add corp --lang de --copy en
formwork profile variant default corp --lang en
formwork profile variant remove corp --lang de
formwork profile template replace corp new-template.docx --lang fr --dry-run
formwork profile template replace corp new-template.docx --lang fr
formwork profile template accept corp --lang fr     # or: restore
formwork profile template bake corp --lang fr --dry-run
formwork profile save corp --mapping corp.yaml
formwork profile save corp --mapping fr-fields.yaml --lang fr
```

- `variant add` adds a language: a copy of another variant (`--copy`, else the default one), its fields, body start, version table, styles, options and typography included. `--template` gives it its own template at once, and its fields follow it as in `template replace`: matched at the same position (TPL-22) or disabled (TPL-20), and its version table takes the template's header; without it, the new variant uses a copy of the copied one's template, to replace later.
- `variant default` makes a variant the one used when no language is asked for.
- `variant remove` removes a variant. The last one cannot be removed. When the default variant goes, the first remaining one becomes the default, with a PRF-04 warning.
- `template replace` gives a variant (`--lang`, else the default one) a new template and prints a report as YAML: the fields `found` in the new template, the fields `matched` at the same position in a template that is the same document translated (each with its old target as `moved_from`, see [Language variants](#language-variants)), the fields `lost` (they are disabled and keep their target, so you can fix them) and the `new` places, which become suggestions. Then it prints the check of the new template, made without Word or LibreOffice: whether it still has the place where the body starts (TPL-21), a place for each field (TPL-20), and whether a test document with every field and the version table converts and reads back as written (TPL-23). Each problem says how to fix it. `--dry-run` prints the report and the check, and saves nothing. The variant's preview images are removed, since they show the old template.
- After a replace, Formwork keeps the previous template, fields and settings of that variant until you choose: `template accept` keeps the new template and deletes the previous one; `template restore` puts the previous one back exactly as it was (only that variant, if you changed the profile otherwise since). `template check` checks a variant's template again, for example after a fix. The previous template is never exported, and Formwork versions before 4.1 do not see it. Removing that language, importing or forcing a new profile over it, or changing its template again (a bake, for example) ends the wait: the template in place is kept.
- `template bake` writes the variant's layout rules into its template (see [Layout](#layout)). Since 4.7 it also puts the body rules into a `Formwork Body` style, the heading numbering into the heading styles and the default borders into the table style; since 4.12 it also puts the table width, the rows kept whole and the cell padding into the table style of the profile (LAY-09); the picture rules and the captions stay in the profile. The table style also draws the template's own tables that use it, so baking changes them too.
- `template texts` and `template copy` edit the Word template's fixed texts and give a language another language's template (see "Template texts and translation" below).
- `template mark` marks the fields of a variant in its template (see [Marked fields](#marked-fields)); `template export --marked|--original -o <file>` writes the marked copy the profile works with, or your file as you gave it.
- `save` saves an edited `profile.yaml` over an installed profile and keeps its templates. The file is either a whole profile, as `profile show` prints it (a variant it leaves out stays as it is), or the settings of one variant (`body`, `fields`, `version_table`, `styles`, `options`, `typography`, `layout`), saved to `--lang`, else to the default variant. Settings of one variant need only the parts that change: a part left out keeps its installed value, so `typography:` with its rules alone changes only the typography, and `layout:` alone only the layout. A part is saved whole: `layout:` with one rule leaves the variant with that rule only. `version_table: null` removes the version table; any other part set to null or left empty (`fields:`) keeps its installed value, while an empty map (`fields: {}`) clears it. A file that sets no part is an error. Settings of one variant need no `id`, `name` or `template`, so a 2.0 `profile.yaml` can be saved as it is.

The `variant` commands print the profile as `profile list` does, `save` prints its id, and `template replace` its report and check.

**Template texts and translation** (4.7).

```sh
formwork profile template texts corp --lang fr                 # list the fixed texts as YAML
formwork profile template texts corp --lang fr --apply fr.yaml --dry-run
formwork profile template texts corp --lang fr --apply fr.yaml # write the texts that differ
formwork profile template copy corp --from fr --lang en --dry-run
formwork profile template copy corp --from fr --lang en        # then accept or restore
```

The fixed texts of a Word template are the lines it shows in every document: the cover, the title of the table of contents, the header row of the version table, and the headers and footers. `texts` prints one `<id>: <text>` line per text, with the original above it when it differs (`# original: …`). A field, a Word field (page number…), a check box or a picture shows as a `{…}` token that must stay in the text. Edit the lines you want and give the file to `--apply`, whole or with only the changed lines; an unknown id or a lost token is an error and nothing is saved, and `--dry-run` only checks. A renamed version table header or check box label follows in the profile.

`template copy` gives the language `--lang` (else the default one) the Word template of the language `--from`, the quick way to start a translation: its fields are found again by their marks, or at the same position, and the others are listed as lost, as after a `template replace`. The language keeps its own fields, labels, defaults, layout, typography and page numbers. Then `accept` or `restore` decides, as after a replace, and `texts` shows the source language next to each text to translate. A warning (TPL-36) says how many texts are still the same as in the source language, so they read as untranslated. MCP: `template_texts`, `edit_template_texts` and `copy_template`.

**Previews.**

```sh
formwork profile preview corp --lang fr
formwork profile preview corp --pdf-engine libreoffice -o previews/
```

`profile preview` renders a sample document of a variant (`--lang`, else the default one) to PDF through Word or LibreOffice, and stores PNG images of its first 4 pages in the profile. This takes a few seconds. The engine is `--pdf-engine`, else the variant's `pdf_engine` option, else `auto`. The command prints the image files: the copies the app shows, or with `-o` copies in that folder named `<id>-<lang>-<n>.png`. With `-o`, an existing image file stops the command before anything is rendered, unless you add `--force`. A failed render keeps the template and the earlier images.

**Share.**

```sh
formwork profile export corp -o corp.formwork-profile
formwork profile export corp memo -o team.formwork-profiles
formwork profile export --all -o all.formwork-profiles
formwork profile import corp.formwork-profile
formwork profile import team.formwork-profiles --keep-both
```

`export` writes one profile to a `.formwork-profile` package, and several (or `--all`, every installed profile) to a `.formwork-profiles` bundle. Without `-o`, the file is `<id>.formwork-profile`, or `profiles.formwork-profiles` for several, in the current folder. An existing file is replaced only with `--force`.

`import` installs a package or a bundle and prints the ids it installed. Each profile keeps the modification date it had. When a profile with the same id is already installed, nothing is imported and the error names those ids, unless a flag decides for all of them:

| Flag | For an installed id |
|---|---|
| `--force` | Replace the installed profile. |
| `--keep-both` | Import the new one as `<id>-2` (`-3`…), named `<name> (2)`. |
| `--skip-existing` | Keep the installed profile and skip that one. |

The profiles of the file that are not installed yet are always imported.

**Remove.**

```sh
formwork profile remove corp
formwork profile remove --all --yes
```

`profile remove` deletes an installed profile. Removing `default` brings back the built-in one; the built-in itself cannot be removed, and an unknown id is an error. `--all --yes` deletes every installed profile; the built-in `default` stays. Export them first if you may want them back.

**Profile folder.**

```sh
formwork profile dir                           # the folder in use
formwork profile dir --set ~/Shared/formwork-profiles
formwork profile dir --reset                   # back to the default folder
```

See [Where profiles live](#where-profiles-live).

### mcp

```sh
formwork mcp
```

Starts the MCP server on stdin and stdout, for AI agents. You do not run it by hand; see the [README](../README.md#use-with-an-ai-agent). Its tools call the same code as the commands above:

| Tool | Same as |
|---|---|
| `convert_markdown` | `convert` of a `.md` file. Takes `values` (embedded in the DOCX, not written to the Markdown), `lang`, `formats` (`docx`, `pdf`, `html`, alone or together), `pdf_engine` (`auto`, `word`, `libreoffice` or `onlyoffice`, never `theme`), `pdf` (`theme` or `word`: the PDF's source; `theme` makes the PDF with no Word or LibreOffice), `theme` (a built-in theme, which makes the PDF; add `"html"` to `formats` for its web page too), `profile`, `on_existing`, `force`, `typography`, `layout`, `math` and `mermaid` (`false` skips those rules), and `write_back` (also writes `values` into the front matter). |
| `convert_docx` | `convert` of a `.docx` file. Takes `lang`, `formats` (`["md"]`, `["pdf"]` or both; `html` is an error), `pdf_engine`, `on_existing` and `force`; returns the `images` and the `review` file too. |
| `document_info` | `info` |
| `check_markdown` | `check`, on a file or a Markdown string (a string has no folder: its local images are not checked) |
| `bump_version` | `version bump` |
| `document_starter` | `new`; returns the text, and with an absolute `path` also writes it |
| `inspect_template` | `inspect`, with `layout_report` |
| `list_profiles` | `profile list --json`, with the same filters, and `dir`, the profile folder in use |
| `get_profile` | `profile show --suggestions --layout-report` |
| `template_places` | `profile places`, for an installed variant or a template file |
| `save_profile` | `profile new` with a `template` or a `theme`; `profile save` without one |
| `add_variant`, `remove_variant` | `profile variant add` (with `no_template` for a language the theme alone serves), `profile variant remove` |
| `replace_template` | `profile template replace`, with `dry_run`; returns the report and its `check` |
| `check_template`, `accept_template`, `restore_template` | `profile template check`, `accept`, `restore` |
| `bake_template` | `profile template bake`, with `dry_run`, `output`, `force` and `align_language` |
| `mark_template`, `export_template` | `profile template mark`, with `dry_run`; `profile template export`, with `version` (`marked` or `original`), `output` and `force` |
| `render_profile_preview` | `profile preview` without `-o`, with `part` (`theme` draws the theme's pages) |
| `export_profiles` | `profile export`; without `ids`, every installed profile |
| `import_profiles` | `profile import`, with a `choices` entry (`replace`, `keep_both` or `skip`) for each installed id; `dry_run` lists the profiles of the file, new or installed, with both modification dates |
| `remove_profile` | `profile remove` |
| `template_texts`, `edit_template_texts` | `profile template texts`, and `profile template texts --apply` with `dry_run` |
| `copy_template` | `profile template copy`, with `dry_run` |
| `set_profile`, `set_default_language` | `profile set` (name, organization, kind, output file name); `profile variant default` |
| `template_styles` | `profile template styles` |
| `remove_all_profiles` | `profile remove --all --yes`, only with `confirm: true` |
| `profile_folder` | `profile dir`: reads, sets or resets the profile folder, and copies or moves the profiles |
| `export_theme`, `list_themes`, `theme_words` | `profile theme export`, `theme list`, `theme words` |

The convert tools return `lang`, the variant used, and `pdf_error` when the document is written but its PDF fails. A tool replaces an existing output or profile only when the agent passes `force` (or `on_existing` for outputs). All paths must be absolute.

Since 4.13 the server answers `ping`, resource reads and a cancel while a conversion or an export runs (two tool calls at once, a third waits), and a cancel ends the call at once. Since 4.14 a cancel also stops the PDF export: the LibreOffice, Word or ONLYOFFICE process and everything it started are ended at once, and no PDF is written (a document already written stays). Since 4.15 it also stops the render of a Word preview and the drawing of Mermaid diagrams; a document with diagrams that is not written yet is then not written.

Since 4.15 each call that reads a document, a template or a whole profile runs in a helper process, whose memory goes back to the system when the call ends.

## Desktop app

The app does what the CLI does, in three tabs, in English or French. It shares the profiles and the [profile folder](#where-profiles-live) with the CLI and the MCP server; its own settings are not shared.

### Convert

The Convert tab opens on a **home page**:

- a drop zone: drop a `.md` or `.docx` file on it, or choose one;
- the **recent files**: the last conversion of each file, newest first, with its profile, language, state (up to date, modified since the conversion, not found), a button per output that still exists, and "Convert again", which converts at once with the same profile, language, formats and output folder (for a built-in theme, the language you picked). A file that was moved or deleted can be removed from the list or located again;
- the **pinned folders**, in a column on the side: "Pin a folder…" adds one, with its own profile (and language) and its own output folder (next to the file, the general output folder of the Settings, or a folder of its own). A pinned folder shows its Markdown and Word files as a tree, with their last conversion, and the detail of the file you pick: its profile's cover, its title, author and date, and its outputs. A badge counts the files modified since their conversion. The column button of the top bar hides the column.

Only conversions made in the app show here, not those of the CLI or MCP.

An opened file goes to the **profile picker**: the profile the file names comes first, else the pinned folder's, else the default one of the Settings. Enter or a click confirms it. The others follow, with "Most used" first, grouped by organization or by kind, with a search. The file's language shows at the top, with its source (a guess from the text says so). A click on a cover picks the variant in the file's language, else the profile's default one; a language pill picks another.

Then the **work screen**, in four cards:

1. **File**, with "Change…". Under it, the file's language with where it comes from and the profile it names, "Info", which shows everything `formwork info` prints, and for a Markdown file "Check", which lists what `formwork check` finds, each warning with its line.
2. **Profile**, with its cover (click it to see the template pages large), "Change", and the language switch, which reloads the fields and keeps what you typed.
3. **Document fields**, under their labels, prefilled from the front matter, with how many are filled, and the box that writes the values back to the front matter. The title field shows the title the conversion will use: the front matter `title`, else the leading `# Heading`. The version field shows the version the cover will show, and a choice written in another language shows as the option it checks. Left as shown, these are not written back, and the title stays in the heading; a value you type wins. A field with a profile default shows it as its value, marked "par défaut" until you edit it, and writes it to the Markdown only if you change it. A field with values to pick from is a list (a multiple-choice list when it takes several values), a field with several values and no list is a box with one value per line, and a date field has a calendar that writes the day in the field's format. A **Document** group follows: the version history with "New version…" and a small button that opens the whole history (see [Version history](#version-history)), the authors, one per line, when no field of the profile fills them, the table of contents (yes or no) and the document's language, shown only. The authors and the table of contents you change are written back with the other values: several authors become a list, clearing them removes `author`, and "No" writes `toc: false`.
4. **Output**: the formats (Word and PDF for a Markdown file, Markdown and PDF for a Word file), the folder with "Modify…", and the exact names of the files the conversion will write.

Convert stays off while a required field is empty; "Convert anyway" converts with the template text left in place. The **result** lists each file written, with "Open" and "Show in folder", what else happened and the warnings by ID. When the document is written but its PDF fails, the result says so, shows the engine's message, and offers "Retry the PDF". When an output exists, the app asks whether to keep both (it shows the name the new file gets) or replace it; "Don't ask again" saves the answer in the Settings.

The **organization** pill of the top bar narrows the profile lists of the picker, the Profiles tab and the Settings to one organization, or to the profiles without one. The built-in `default` and the profile a file names stay listed. The choice is kept across restarts.

### Profiles

The profiles, as cards with their cover, grouped by organization or by kind, with a search and a language filter. Each card offers Preview (the pages in large, per language), Edit, Export and Delete (after a confirmation, without opening the editor). Drop a `.formwork-profile` or `.formwork-profiles` file on the tab to import it: each profile of the file shows as new or already installed, with both modification dates, and an installed one is replaced, kept both (under `<id>-2`) or skipped.

**New Markdown document**, on the Convert home page (then pick a profile), under the languages of the editor's General section, and in the Profile card of the Convert work screen, writes a [starter](#start-a-document) for the profile and a language: choose where to save it, then "Show in folder".

**New profile** starts from a Word template you drop or choose (its language is detected and can be changed) or from the blank template.

**The editor** has six sections (the Appearance one shows for a profile with a theme), and the preview of the language shown on the side, with "Open in Word":

- **General**: name, organization and kind (suggested from the values in use), the outputs the profile makes (Word, theme or both) in the header, a "Commencez ici" start area while the profile is empty, and one card per language with a Word line and a Theme line, each with its buttons and a "⋯" menu: add a language (a copy of the one shown, with a choice to open its theme words afterwards), replace its template (the app shows the fields found, lost and new before it applies), make it the default, or remove it; the Word line's "⋯" menu also holds "Template texts…" (4.7: the template's fixed texts, one line each, with the original text beside it, fields and page numbers as chips that stay in place; "Changed only" lists the lines you edited, and "Back to the original" resets one) and "Copy the XX template" (the language takes another language's template, then the check of a replace shows, with the texts left untranslated); where the body starts (at the body marker, after the table of contents, at the first Heading 1, or in place of the whole template) is in the Word line's menu. The Theme line's menu resets the language's texts or copies them from another language.
- **Fields**: the fields in the order of the conversion form and of new Markdown documents (move one with its arrows, or Alt+↑ and Alt+↓ on its row); each field's label and Markdown key, the Markdown key it reads (its own, the same value as another field, picked by its name, or another key you type: the YAML `source`), its place picked among the template's places (input boxes, document properties, template texts, check boxes) or typed (a new custom property, a text, `Name#2` for its second occurrence), its state (required, optional, disabled), its kind of value (text, date or version, for any field), a date format (presets, or a custom one typed with French letters `JJ`, `MM`, `AAAA`…) or the format of the first version, the default value used when the document has none (for a date: the conversion day, the file's day, a fixed value or none) and the values to pick from, for any field (add, rename, reorder or remove them; renaming a value keeps its old text as an alias; a Word drop-down list keeps its items here), with the other names each value accepts, such as its label in another language (`option_aliases`). A "Several values" switch, offered only where the key the field reads accepts several, sets how they are written, one per line or on one line separated by commas, and the editor shows the YAML example that matches. The conversion day is the first choice of a date default. The "Linked document properties" list shows each property the profile writes or links; a switch is on only when the link can work, and says why when it cannot. Suggested fields, found in the template but not used, can be added in one click, or take the place of a field with "Associate with…" (“Associer à…”): pick a disabled field, or another field of the same kind, and it moves there instead of a new field being added.
- **Typography**: the rules of the language shown, each at its language default until you change it, with a sample sentence as the conversion writes it, an "Apply the typography rules" switch that turns every rule off and on again without losing the individual rules (`typography: { enabled: false }`; with a theme, it acts on the rules shown), and the "Formulas" and "Mermaid diagrams" switches (`math: false`, `mermaid: false` when off). For a profile with a theme, a "Word ⛓ Theme" control links the theme outputs to these rules (the default); unlinking gives the theme its own copy, edited per language, and linking again asks first (`formwork profile typography unlink|link`).
- **Layout** ("Mise en page" in French; in the rail of a narrow window, "Layout" in English and "Pages" in French): "Apply these rules", then the [layout](#layout) rules of the language shown in groups (tables, headings, body text, pictures, document), including cell padding, default borders, numbers right-aligned, lists kept with their introduction, the table of contents page numbers ("Word asks, then fills them on open", off by default), heading numbering, the body text rules, picture width and alignment, captions and the page break after the table of contents. Every row offers "Comme le modèle" ("as the template"), and reads "Comme le modèle (rien n'est changé)" where no template can carry the setting. Each row says what the template already does, marks a choice that changes nothing ("no effect"), and warns when a heading page break also reaches a paragraph outside the body, such as the cover title.
- **Advanced** ("Avancé"): the settings of the language shown that had no other screen, each with a one-line explanation and a "Default" choice that removes the key, so nothing is written until you choose. Options: first heading (`first_h1`), removal of heading numbers (`strip_heading_numbers`), date format (`date_format`), code colors (`code_theme`, the themes shipped with Formwork), thematic breaks (`thematic_break`), learning from the template's sample paragraphs (`styles_from_samples`), author separator (`author_separator`) and the PDF engine (`pdf_engine`: automatic, Word or LibreOffice; never the theme, which is set in Appearance, and never ONLYOFFICE). For a language with a Word template: the version table (the key each column shows, the date format, the row order, or "Remove the table", which can be undone before Save; the header texts are renamed in "Template texts…") and the style each role uses (`styles`: headings, body text, code, lists, quotes, callouts, tables, links, footnotes, thematic breaks), typed by name, empty for the default.
- **Appearance** ("Apparence"; for a profile with a theme): what is the same for every language (base theme, accent, fonts, logo, cover, contents, numbering, custom files), then "Textes de la langue" behind the language selector: header, footer, notice ("Mention"), cover note ("Note de garde") and closing text ("Texte de fin"). A language that sets none shows the default's, written as a "Comme FR : …" hint; clearing a text stores `""`, which shows nothing. For a language with a Word template, a "PDF from the theme" switch sets `theme: { pdf: default }`: its PDF then comes from the theme unless the conversion asks for another engine. "Mots du thème" opens the 26 words the theme writes (Contents, Page, alert titles…): search, "modified only", reset, and the note about a language with no built-in words (SMP-19). "Retirer le thème…" is at the bottom.

Name, organization, kind, output names, fields, typography, layout and appearance are a draft until you click Save; leaving with changes lists them and asks. Adding or removing a language and replacing a template change the installed profile at once, and the editor says so. After a replace, a panel shows the check of the new template: each problem with a button to its fix ("Place it again" opens the field, "Change where the body starts" the General section), the fields matched at the same position with Undo, then "Keep the new template" and "Go back to the previous template" ("Garder le nouveau modèle", "Revenir au modèle précédent"). You can leave the editor first: the panel comes back on your next visit until you choose. Previews are made in the background, through the PDF engine of the Settings, when a profile is created or imported without images, a language is added or a template replaced; a failed preview keeps the template and offers Retry. A preview made before a later change of the profile (layout, typography, template) says it is out of date and offers "Update the preview".

### Settings

Six sections. Each change is saved and applies at once.

- **Appearance**: the theme (Automatic, Light, Dark or OLED, and which dark theme the automatic one uses), the interface size (90 to 120 %, also with ⌘+, ⌘− and ⌘0, or Ctrl on Windows and Linux) and the interface language (system, English or French).
- **Home**: the start view (with or without the folder column), the side of the folder column, the number of recent files shown, "Clear history…", and the pinned folders table.
- **Conversion**: the default profile, the formats checked at first, where the outputs go (next to the original file, or a folder you choose), what to do when an output exists (ask, add a number, replace) and after a conversion (show the result, open the file, show it in its folder, or nothing).
- **Advanced**: the PDF engine (Automatic, Word, LibreOffice or ONLYOFFICE, with what was found on this computer and its version), and for ONLYOFFICE a switch that refreshes its font list when a font file is missing from it, and extra font folders; the profile folder, with "Open" and "Change…", which uses the new folder as it is or copies or moves your profiles there; export, import or delete all profiles; the version of Formwork, with "Check" and "Check for updates at start" (see [Updates](#updates)); and export, import or reset the settings.
- **CLI et IA**: what the CLI and the [MCP server](#mcp) are for, the path of the CLI installed with the app (and whether it answers; the app runs its conversions, checks and previews through that CLI, so without it they stop with an error), the basic commands, and the setup of Claude Code, Claude Desktop and Codex with that path filled in, each ready to copy, with "Copy instructions for my AI agent". Each command or setup is one card, with its code box and a Copy button; a command wraps only between arguments, and a path or a JSON block scrolls instead of wrapping.
- **Champs** ("Profiles and fields"): what a field is; what Formwork does by itself (it marks the fields in its own copy of the template, keeps your file as you gave it, and marks again after a replace); how to mark a field in Word (a content control tagged `formwork:<key>`) or in LibreOffice (`{{formwork:<key>}}`, or a content control with that tag); where the body starts; and how keys are written. The Fields tab, the place picker and the check after a replace link to it.

The app follows changes made outside it, with no polling and no restart: profiles and their previews saved by the CLI, the MCP server or another window, the profile open in the editor, the Markdown file of the work screen and the pinned folders. An editor with unsaved changes says "This profile was changed elsewhere" and offers Reload instead of overwriting your edits, and saving over a newer profile asks first. On Windows, while the app window is shown, a folder it watches (the profile folder, a pinned folder, the folder of the open file) may block renaming or deleting its parent folder; minimize the window first, which stops the watch until it shows again. A drive can be ejected at any time: the app lets go of it.

The settings live in `settings.json` in the Formwork folder, next to `history.json` (the conversions) and `pinned.json` (the pinned folders). Only the app reads them. The profile folder setting and the ONLYOFFICE font watch settings (the switch and the added font folders) live in `config.json`, which the CLI and the MCP server read too (the app keeps the font settings in `settings.json` as well, so that an older app keeps them).

What the app adds to the CLI: French warnings and errors (the CLI and MCP stay in English), the home page, the forms, the profile editor, and the settings above.

### Updates

From 4.6, the app looks for a new version of Formwork a few seconds after it starts, and when you click "Check" in Settings → Advanced → Formwork. This is the only connection Formwork makes: one request to the [releases page](https://github.com/Lulu300/formwork/releases) on GitHub, which sends nothing about you or your files. Turn off "Check for updates at start" and the app makes no request at all; the CLI and the MCP server never make one.

When a new version is out, a banner shows it with "What's new" (the release notes in your browser), "Later" and "Install and restart". Nothing installs until you click. The app then downloads the update, checks its signature, installs it and opens again:

- **macOS:** the new app replaces `/Applications/Formwork.app`, with the `formwork` command inside it, so the command keeps working. When the app was installed by the `.pkg`, macOS asks for an administrator password; without it nothing changes, and the banner says so.
- **Windows:** the setup file runs on its own, with a progress window, and the app opens again.
- **Linux** (from 4.8): the app updates from the format you installed. The `.deb` app installs the new `.deb` after an administrator password prompt; without the password nothing changes, and the banner says the update failed. The AppImage downloads the new AppImage, replaces its own file (same path and name, so a `formwork` link to it keeps working) and opens again, without a password; it needs write access to the folder it is in. Any other Linux build says to download the new version and links to the release page, as 4.7 and earlier do.

From 4.8, a progress bar in the banner follows the download, then the install. Once the new version opens, it comes to the front and a short window says "Formwork has been updated to <version>", with what changed for you in the app's language; "Full changelog" opens the release notes on GitHub, in English.

Offline, the check at start says nothing; "Check" says it could not reach GitHub.

## Version history

`formwork version bump` keeps the version table of the document up to date. Each call:

- raises the last part of `version`, keeping the width you wrote (`1.2` becomes `1.3`, `1.09` becomes `1.10`, `1.2.9` becomes `1.2.10`);
- adds an entry to `history` with the date, the author and your note;
- sets `date` to today.

```sh
formwork version bump report.md -m "Added the security chapter"
formwork version bump report.md -m "New structure" --major --author "Marie Martin"
```

`--major` raises the first part and resets the others: `1.2` becomes `2.0`, `1.2.3` becomes `2.0.0`. Without `--author`, the first author of the front matter is used. A document without a version gets the first version of its profile's format: `1.0` (`x.y`), `1.00` (`x.yz`) or `1.0.0` (`x.y.z`). The command prints the new version. Only the lines it changes are edited; the rest of the front matter, comments included, stays as you wrote it.

The resulting front matter:

```yaml
version: "2.0"
history:
  - { version: "1.1", date: 2026-11-04, author: Jean Dupont, changes: Added the security chapter }
  - { version: "2.0", date: 2026-11-04, author: Marie Martin, changes: New structure }
```

The version table of the template is filled from `history`, oldest first by default.

**In the app.** On the work screen of a Markdown file, "New version…" asks for the note, the author (the newest history entry's, else the first author of the document) and a minor or major change, then does what `formwork version bump` does; the form shows the new version. The small button beside it opens the whole history as a table: add, edit, move and remove rows, with a calendar for the dates. It shows the columns of the profile's version table (every key when it has none) and keeps the keys it does not show as they were. Saving writes `history` only, the rest of the front matter as you wrote it. If the file was saved elsewhere while the table was open, nothing is written: the window says so (ENC-06) and shows the file's new history, so you can make your change again.

A version table made for Word's + button, whose sample rows sit in a repeating section (one item per row), is filled the same way: one item per `history` entry, each date picker showing its date, and the section stays, so that + still adds a row with a working picker. With an empty `history`, one empty row stays. Rows added in Word, with a picked date, read back into `history`. `inspect` reports such a table, taking the date format from the picker. A section Formwork cannot use (no items, items that are not one row each) is left as it is, with a TPL-37 warning.

The table also works the other way. When someone adds, edits or removes a row in Word, converting the DOCX back to Markdown updates `history`, with a warning for each kind of change that lists the versions:

```
WRD-11: rows were added to the version table in Word, and history gets them: "1.3"
WRD-11: rows of the version table were edited in Word, and history follows them: "1.1"
```

- Entries Word left unchanged keep their lines, comments included. An edited entry has only its changed values rewritten and keeps its comments, even when its version was changed. A new entry is written in the style of the last one, flow `- { … }` or block, where the table puts it. `history` keeps your order, oldest or newest first, whatever the table's order.
- An entry removed in Word goes, its comment lines stay. When it had values the table does not show (an author without an author column), a warning says they go too.
- A date is read like any date you write: in the table's date format or a usual form of the language (`3 décembre 2026`). With a day (`dd/MM/yyyy`) it comes back as `2026-12-03`; without one (`MM/yyyy`) it comes back as the table shows it, `12/2026`, which the next conversion shows the same. A table whose date format is free text (`date_format: ""`) shows and gives back its dates as written.
- `version` follows the version rule below.
- A table that cannot be read (merged cells, a row that does not fit the columns, a date that does not match the format) or that was deleted leaves `history` as it was, with a warning that names the row.

**The version shown is always the higher one.** The document's version is the higher of `version` and the highest version in `history`, compared as numbers (`1.10` is higher than `1.9`). If you add a `history` entry but forget `version`, or the other way round, the cover never shows the old version: it shows the higher one, with an `FMT-10` warning that names both. Without `version`, the cover shows the highest history version. On the way back, `version` gets the higher of the cover, as edited in Word, and the history, with a `WRD-11` warning when they differ. A version with no history entry only gives a warning: Formwork never makes up a history entry.

## Profiles

A profile is a Word template plus its settings, with one **variant** per language. The profile holds its id, name, organization, kind, output name pattern and default language. Each variant holds its own Word template, fields, body start, version table, styles, options and typography: the texts of a template differ between languages (`Version :` in French, `Version:` in English).

A profile is one file, `<id>.formwork-profile`, a zip:

```
corp.formwork-profile
├── profile.yaml
├── templates/
│   ├── fr.docx          (one per variant, .docx or .dotx)
│   └── en.docx
└── previews/            (optional: images of a sample document, per variant)
    └── fr/
        ├── previews.yaml
        ├── 1.png
        └── 2.png
```

Several profiles travel together in a `.formwork-profiles` file (see [`profile export`](#profile)).

### Where profiles live

Formwork keeps its files in the Formwork folder:

| System | Formwork folder |
|---|---|
| macOS | `~/Library/Application Support/Formwork` |
| Linux | `~/.config/formwork` |
| Windows | `%APPDATA%\Formwork\config` |

Installed profiles are in its `profiles` folder, unless you chose another one: `formwork profile dir --set <path>` (or Settings → Advanced in the app) uses that folder from now on, as it is, and creates it when missing. The choice is saved as `profiles_dir` in `config.json` in the Formwork folder, and the CLI, the MCP server and the app all follow it. `formwork profile dir` prints the folder in use, and `--reset` goes back to the default. A chosen folder that cannot be reached is an error that names it: Formwork never falls back to the default folder on its own.

Set `FORMWORK_HOME` to move the whole Formwork folder, `config.json` included. This is handy to try things in a temporary folder:

```sh
FORMWORK_HOME=/tmp/fw-test formwork profile list
```

A package is found by its file name. If the file name differs from the `id` inside, the package is skipped with a PRF-01 warning. Each save writes a temporary file, then renames it over the package, so a reader never sees half a file.

### The default profile

`default` is built into Formwork: a blank A4 template, in English, with a cover page, a version table, a table of contents and numbered headings. It ships with its previews, so the app shows its pages at once. To replace it with your own template, install a profile with the id `default`; removing it brings the built-in one back:

```sh
formwork profile new --from template.docx --id default --force
```

### Profiles made with Formwork 2.0

A 2.0 profile is read as it is: a profile with one variant, in the language of its template's `Normal` style. Formwork rewrites it in the new format (`format_version: 2`) only when it is saved, edited or imported, and Formwork 2.0 cannot read that format. Documents made with 2.0 convert back as before.

### Profiles made with Formwork 3.0, or with a later Formwork

A 3.0 profile is read as it is: it has no `layout:` part, so it converts as before, except that tables now fit their content (unless the template's table style is 100 % wide) and that formulas and Mermaid diagrams are drawn (see [Upgrading from 3.0](../README.md#upgrading-from-30)). Formwork 3.0.x reads a 4.0 profile and converts without its layout rules, but drops them when it imports or saves the profile.

A profile may also hold what a later Formwork adds, such as the themes of 4.1: keys and package files Formwork 4.0 does not know are kept through every edit, save, export, import and template replace. A profile in format 3, which only Formwork 4.1 reads, is skipped by `profile list` and by a bundle import with a PRF-06 warning; importing it alone is an error. An unknown package file with an unsafe name, or past 64 MB in all, is left out with a PRF-07 warning.

### Language variants

The variant used for a conversion is, in order:

1. the language asked for: `convert --lang`, MCP `lang`, or the language picked in the app;
2. the document's language: the front matter `lang` of a Markdown file, or the variant a Formwork DOCX was made with;
3. the profile's default language (`default_lang`).

Languages match by their first part: `fr-FR` finds `fr`. A language the profile lacks gives its default variant, with a PRF-03 warning naming both languages. A profile of one variant has nothing to choose: a document `lang` alone gives it no warning, a language asked for explicitly does.

A language added with its own template, or a language whose template is replaced, keeps its fields when the new template is the same document translated: a field whose text is not there (`TITLE` where the French template says `TITRE`) takes the place at the same position, with a TPL-22 warning that names both places. A date takes the format of its new placeholder (`YYYY-MM-DD` → `yyyy-MM-dd`), and a group of check boxes its new options in order, with the default at the same position; the options of the other languages stay accepted, by position, so one Markdown file converts in every language: `accessibilite: Limitée` checks “Restricted” in the English document. The version table takes the header and date format of the new template. A field with no such place is disabled, with a TPL-20 warning. After adding a language or replacing a template, the app lists the fields matched by position, each with “Undo” (back to disabled), and the fields still disabled.

### Marked fields

A profile does not only look for the text of its fields (`TITRE`, `JJ/MM/AAAA`): in its own copy of your template, Formwork marks each place a field fills with an invisible Word content control tagged `formwork:<key>`. A marked field survives a translation, a new version of the template and other tools, since it is found by its tag, not by its text. A checkbox group is marked too and still shown as `choice:<label>` in the mapping.

- **Your file is never changed.** The profile keeps it as you gave it (`originals/` in the `.formwork-profile`) and works with a marked copy. `profile template export <id> --original -o file.docx` writes your file back, `--marked` the copy.
- **Marked by itself:** `profile new` with a template, `variant add --template` and `template replace` mark the new copy; a template that already holds `formwork:` tags is used as it is. Replacing a marked template with a plain one pairs the old marks with the new template by text, then by position, and marks the new copy at the same places. A field marked in several places is paired only when they all show the same text; it then fills all of them in the new copy. Placing a lost field again (`profile save`, the app's "Replacer le champ") keeps the replace waiting, so `template restore` still works.
- **Existing profiles are not touched.** `profile template mark <id> [--lang] [--dry-run]` marks one; the template as it is becomes its original. If a Formwork 4.0.x replace swapped the template of a marked variant, so that its original is stale, `mark` takes the template as it is for the new original (PRF-11) and lists the fields whose marks are gone (TPL-20, disabled). Once a profile is marked, editing its fields (a renamed key, a date format, the options, a place split into its own field) rewrites the marks in the same save.
- Marks do not change how the template or the documents look (previews stay current). A LibreOffice save of a marked template writes `w15:appearance hidden` on every content control, including another tool's, which does not change its binding. A profile keeps the original in the same 64 MB as its theme files: a warning (PRF-10) comes at 80 %, since Formwork 4.0 leaves files out past 64 MB.

### Document property fields

A new profile gets one optional field for each standard document property: title, subject, author, keywords, description, category, status, company, manager, abstract, publish date, company address, phone, fax and email. A value the template already holds, such as `Company`, is the field's default, so that every Markdown file made for the profile starts with it (`formwork new`, MCP `document_starter` and the app's button write it into the front matter). `prop:` writes and reads the core, extended (`Company`, `Manager`) and cover page properties (`Abstract`, `PublishDate`...). The app's conversion form groups these fields under "Document properties". A property field that reads the same front matter key as another field (`source`, for example `title-2` reading `title`) shows that field's value as you type, greyed and read-only, with "Takes its value from the field Title", and the field it copies says "Also fills: Document title" under itself. Two ordinary fields reading one key (`issued` reading `date`) work the same way: only the first can be typed in. Linking a property to the field that shows it is the variant's `linked_properties` key, see [Editing profile.yaml](#editing-profileyaml). Formwork also works out the `IF`, `STYLEREF`, `REF` and `DOCPROPERTY` fields of a template and stores their results in each DOCX it makes, so that ONLYOFFICE shows them and the LibreOffice PDF shows an `IF` over another field as Word does (FLD-04).

### Editing profile.yaml

The app's profile editor changes every setting. From the command line, print the profile, edit it and save it back; the templates stay:

```sh
formwork profile show corp > corp.yaml
# edit corp.yaml, then:
formwork profile save corp --mapping corp.yaml
```

Example, with two variants, field labels, date defaults and typography:

```yaml
format_version: 2
id: corp
name: Corporate report
organization: ACME
kind: Report
output_name: "{title}-V{version}"
default_lang: fr
variants:
  fr:
    template: templates/fr.docx
    body:
      start: marker
    fields:
      title:
        label: Titre
        target: text:TITRE
        required: true
      version:
        label: Version
        target: text:x.yz
        format: x.yz
      issued:
        label: Date de diffusion
        source: date
        target: text:JJ/MM/AAAA
        format: d MMMM yyyy
        default:
          date: conversion
      applicable:
        label: Date d'application
        target: text:XX/XX/XXXX
        format: dd/MM/yyyy
        default:
          date: file
      access:
        label: Accessibilité
        target: choice:Accessibilité
        options: [Libre, Groupe, Limitée]
        default: Limitée
      status:
        disabled: true
    options:
      strip_heading_numbers: false
    typography:
      em_dash: parentheses
      hyphenation: true
  en:
    template: templates/en.docx
    body:
      start: marker
    fields:
      title:
        label: Title
        target: text:TITLE
        required: true
      version:
        target: text:x.yz
        format: x.yz
      issued:
        label: Issue date
        source: date
        target: text:DD/MM/YYYY
        format: MMMM d, yyyy
        default:
          date: conversion
```

The profile keys:

- **`id`**, **`name`**: the id used in `profile: corp` and on the command line, and the name shown in the app.
- **`organization`**, **`kind`**: optional; the app groups and filters profiles by them, and `profile list` can too.
- **`output_name`** names the DOCX. `{key}` is filled from the front matter and `--set`. The name is cleaned (see [Output names](#convert)). A key without a value falls back to the input name, with a PRF-02 warning.
- **`default_lang`**: the variant used when no language is asked for.
- **`modified`**: when the profile was last saved, in UTC. Formwork sets it; leave it out.

The keys of each variant:

- **`template`**: the template's path inside the package.
- **`fields`** maps a front matter key (the name of the field) to a place in the template.
- **`label`** is the name the app shows in its forms and the Markdown starter shows in its comments. A field detected with its key taken from a label keeps that label, accents included. Without one, the app shows its usual name for a reserved key (Title, Author…), else the key.
- **`target`** says where the value goes:

  | Target | Meaning |
  |---|---|
  | `cc:<tag>` | A Word content control with this tag or title. Tag a control `formwork:<key>` to mark it for the field `<key>`. |
  | `prop:<name>` | A document property (see "Document property fields" below). |
  | `text:<placeholder>` | The placeholder text, found in the body, headers and footers. `#2` after it picks the second occurrence. A label next to it, like `Version :`, stays. |
  | `choice:<label>` | A group of checkboxes next to a label. The option that matches the value is checked. A group marked `formwork:<key>` (a control around its boxes, or each box tagged) is found by its mark first. |

  `formwork profile places corp` lists the places of a template, with the fields using each one.

  To mark a field in the template yourself, put it in a Word content control tagged `formwork:<key>` (Developer tab), or type `{{formwork:<key>}}` where the value goes (`Version : {{formwork:version}}`), in LibreOffice too. `inspect` then gives the field the key `<key>`, and takes the control's settings: its title as the `label` (a title that only names a built-in field, such as `Title` or `Titre` on `title`, is left out, so that the app shows that field's name in your language), a date picker's format as the `format`, the choices of a drop-down list as the `options`. A drop-down list also takes a value that is not one of its choices, with a TPL-25 warning, and a date picker set to another language than the variant's warns (TPL-26). Repeating sections and controls that hold other controls are not fields (TPL-24).
- **`source`** reads another front matter key. Without it, the field reads the key of the same name.
- **`format`** sets the date format (see [Date formats](#date-formats)). A version is shown exactly as written; its format (`x.y`, `x.yz` or `x.y.z`) only shapes the first version of a document (`1.0`, `1.00`, `1.0.0`).
- **`default`** is the value used when the document has none: a fixed text (`default: Limitée`), or for a date field the day of the conversion (`default: {date: conversion}`) or the day the input file was last changed (`default: {date: file}`). A value in the document, in `--set` or in the app's form always wins.
- **`options`** (in a field) lists the allowed values of a `choice:` field.
- **`option_aliases`** (at the variant level, by field key), for checkbox groups and drop-down lists alike, maps the option labels of other languages to the options of the variant, by position: `option_aliases: {access: {Limitée: Restricted}}` lets `access: Limitée` check “Restricted”. Formwork writes it when it matches a group in a new template (TPL-22) or when you associate a field by hand; the options of the other variants need no alias, they are accepted by position when converting. A variant's own option wins over an alias. Formwork 4.0.x keeps it; 3.x ignores it.
- **`linked_properties`** (at the variant level) lists the standard document properties that Formwork binds to the content controls of the field showing them, as Word's Insert > Quick Parts > Document Property does: `linked_properties: [Title, Company]`. Word then keeps the property and every place that shows it in sync while you type; LibreOffice shows the property when it opens the file. A property is linked through its `prop:` field, to the enabled fields that read the same front matter key. A link Formwork cannot make (a custom property, or a value shown in no content control) warns TPL-40 and fills as before. In the app, the profile editor links a property field with a switch, or says why it cannot. A key unknown to Formwork 4.9 and older, which keep it and convert without the link.
- **`required: true`** stops the conversion when the value is missing. **`disabled: true`** turns a field off.
- **`body.start`** says where the text goes: `marker` (a content control tagged `formwork:body`, or a paragraph `{{body}}`), `after-toc` (after the template table of contents), `first-heading` (at the first `Heading 1` paragraph, found by its built-in name or by the profile's `styles` mapping; the sample content from there on is removed) or `replace-all` (the whole template body is replaced, headers and footers stay).
- **`version_table`** says how the version table is filled from `history`.
- **`options`** (at the variant level) are the options of the [front matter](#options), as defaults for the profile, plus `clean_file_names`.
- **`typography`**: the [typography](#typography) rules of the variant.
- **`layout`**: the [layout](#layout) rules of the variant.

Everything outside the body (cover page, signatures, headers, the table of contents) is kept as it is in the template.

### Date formats

A date `format` uses these letters; other characters are copied as they are.

| Letters | Gives | Example (French) |
|---|---|---|
| `d` | day | `5` |
| `dd` | day, two digits | `05` |
| `M` | month | `3` |
| `MM` | month, two digits | `11` |
| `MMM` | short month name | `nov.` |
| `MMMM` | month name | `novembre` |
| `yy` | year, two digits | `26` |
| `yyyy` | year | `2026` |
| `EEE` | short day name | `jeu.` |
| `EEEE` | day name | `jeudi` |

Word's date picker letters work too: `ddd` and `dddd` are the short and full day names. Formwork writes no times: a Word date format with hours or minutes (`HH:mm`) gives an FMT-07 warning, and its time letters stay as text. Month and day names exist in English, French, German, Spanish, Italian, Dutch and Portuguese. They follow the document's `lang`, else the language of the variant. A language without names gives English, with an FMT-07 warning when the document asked for it. The app shows these formats with French letters (`JJ`, `MM`, `AAAA`…) and stores them as above. An empty format (`format: ""`, "Free text" in the app) shows the value as written: see [Dates](#dates).

### Previews

A variant can carry PNG images of the first 4 pages of a sample document made from it, and the page count: the app shows them as the profile's cover and in its preview window. `formwork profile preview` (or the app, in the background) makes them through Word or LibreOffice. The sample fills every field with a sample value and has two heading levels, so the cover, the version table and the table of contents show. The images travel with the profile when you export it. Nothing renders on its own from the command line: `profile new` and `profile import` never start an engine. Replacing a template removes its variant's images.

## Typography

Each variant can make the Word output follow its language's typography, rule by rule. The rules run at Markdown to DOCX only: the Markdown source never changes, and a document converted back gives your Markdown byte for byte.

```yaml
typography:              # in a variant; every key is optional
  space_before: thin     # before ; : ! ?   thin | nbsp | none | keep
  quotes: french         # straight "…"     french | english | german | keep
  apostrophe: true       # ' → ’ (l’été)
  ellipsis: true         # ... → …
  em_dash: semicolon     # spaced —         keep | semicolon | comma | colon | en_dash | parentheses
  dates: "d MMMM yyyy"   # keep | a date format
  numbers: french        # keep | french | german | english | plain
  hyphenation: false     # Word's automatic hyphenation
```

| Rule | What it does |
|---|---|
| `space_before` | `thin`: a thin no-break space before `; ! ?` and a no-break space before `:` · `nbsp`: a no-break space before all four · `none`: spaces there are removed · `keep` |
| `quotes` | Straight quotes that pair up become `« … »` with thin no-break spaces (`french`), `“ … ”` (`english`) or `„ … “` (`german`); nested quotes take the second level (`“ … ”`, `‘ … ’`, `‚ … ‘`) |
| `apostrophe` | A straight `'` that is not a quote mark becomes `’` |
| `ellipsis` | `...` becomes `…` |
| `em_dash` | An em dash with a space on each side, between two words, becomes `;`, `,`, `:`, a spaced en dash `–`, or parentheses around the remark |
| `dates` | ISO dates (`2026-11-12`) and dates with a month name of the variant language are written in this format |
| `numbers` | `french` `1 234,56` · `german` `1.234,56` · `english` `1,234.56` · `plain` `1234,56` |
| `hyphenation` | Turns on Word's automatic hyphenation for the whole document |

**Defaults by language.** A rule the variant leaves unset takes the default of the variant's language. Existing profiles get these defaults too.

| | `fr` | `en` | `de` | Other languages |
|---|---|---|---|---|
| `space_before` | `thin` | `none` | `none` | `keep` |
| `quotes` | `french` | `english` | `german` | `keep` |
| `apostrophe`, `ellipsis` | on | on | on | off |
| `em_dash` | `semicolon` | `keep` | `keep` | `keep` |
| `dates` | `d MMMM yyyy` | `keep` | `keep` | `keep` |
| `numbers` | `french` | `keep` | `keep` | `keep` |
| `hyphenation` | off | off | off | off |

Hyphenation is off in every language: Word hyphenates the whole document, the template's cover included, and would break its labels in narrow cells. Turn it on with `hyphenation: true`.

**Where the rules apply:** the text of the body (paragraphs, headings, lists, tables, quotes, callouts, footnotes, link text) and the field values. **Where they never apply:** code spans and blocks, URLs and e-mail addresses, link targets, times such as `14:30`, HTML tags, comments, front matter keys, Word field codes and the template's own text (TYP-01). When a value can be read two ways, it is left as written (TYP-03): `03/04/2026`, `1,234` and `1.2` stay, and so do quotes that do not pair up.

**Turning it off.** `formwork convert --typography off` (MCP `typography: false`) skips every rule for one conversion, hyphenation included. `enabled: false` in a variant's `typography` turns it off for that variant. In the app, each rule can be set to "Leave as written".

## Layout

Each variant can set layout rules, which the conversion applies to the Word output; the template itself never changes. A rule left out leaves the template as it is, with one exception: **since Formwork 4.0, tables fit their content** unless the template says otherwise: since 4.12, a table with no width rule spans the page when the template's table style is 100 % wide, and its rows stay whole when that style keeps them whole (LAY-09). Set `width: page` to get the 3.0 tables back, which span the page with equal columns, or `width: content` to fit the text whatever the style says.

```yaml
layout:                    # in a variant; every key is optional
  tables:
    width: content         # content or page; unset follows the table style
    split_rows: false      # false: a table row never splits across two pages
    cell_padding:          # 4.7: space between a cell's border and its text, 0 to 2 cm
      horizontal: 0.2cm    # left and right
      vertical: 0.05cm     # top and bottom
    borders: grid          # 4.7: grid or horizontal, for a table style that draws no border
    align_numbers: true    # 4.12: columns of numbers and amounts right-aligned
  images:                  # 4.7: pictures alone in their paragraph, diagrams included
    max_width: 80          # percent of the text width, 10 to 100
    align: center          # left, center or right
    captions: true         # a numbered caption under each picture that has a title
  body:                    # 4.7: the body paragraphs, on a style of their own
    first_line_indent: 1cm # 0 to 5 cm; 0 removes the template's indent
    justify: true          # false aligns left
    line_spacing: 1.15     # 1 to 3 times single spacing
  headings:
    page_break_before: [1] # these levels start a new page; [] removes the template's breaks
    page_break_after: [1]  # the content after each heading of these levels starts a new page
    keep_with_next: true   # a heading stays on the page of the paragraph after it
    numbering: false       # 4.7: true numbers the headings, false removes the template's numbers
  lists:                   # 4.12
    keep_with_intro: true  # a list stays on the page of the paragraph that introduces it
  widow_control: true      # widow and orphan control
  toc_levels: 3            # the table of contents lists heading levels 1 to 3
```

The rules on and off are both real choices: `keep_with_next: false` removes what the template does. A heading, widow or TOC rule the template already follows changes nothing. Heading rules reach every paragraph in that heading style, a cover title included.

**Page break after a heading** (4.5). `page_break_after: [1]` makes what follows each level 1 heading start a new page, for instance a heading alone above a cover note. OOXML has no "break after" setting, so Formwork writes a page break paragraph of its own after the heading, which leaves the heading and its table of contents entry clean. No break is added when the next block already starts a page (a page break, a heading with `page_break_before`, or the end of the document), so no page is left blank. A heading in a quote, an alert or a list gets none, with a LAY-12 warning, since a break would split its container. No template can do it, so the report shows `never` and the rule always applies; `profile template bake` keeps it in the profile. Back in Markdown, such a break is not shown, so the text is unchanged. Set it with `profile save` (`layout.headings.page_break_after`), the MCP `save_profile`, or in the app's Layout tab, row "Page break after headings" ("Saut de page après les titres"), with one box per level.

**Tables** (4.7). `cell_padding` sets the space between the border of a cell and its text, `horizontal` for left and right and `vertical` for top and bottom, each from 0 to 2 cm (`0.2cm`, `3mm`); a side left out follows the table style. `borders` draws `grid` (every line) or `horizontal` (lines between rows and above and below) on the tables you write, but only when the template's table style draws none: a style that already has borders keeps them, and `profile template bake` puts the borders into that style. Both rules apply to the tables of the body, never to the version table or to the template's own tables.

**Numbers and lists** (4.12). `align_numbers: true` right-aligns each column of a body table whose cells hold only numbers or amounts (`1 234,50 €`, `1,234.50`, `-12 %`), header included, even when the Markdown has no `---:`; a column the Markdown aligns keeps its alignment (LAY-20). `keep_with_intro: true` keeps the paragraph before a list on the page of its first item, and moves a list of up to 8 items to the next page whole with it (LAY-21). Both apply to the Word output and its PDF only, never to themes, and no template can hold them, so they are never baked.

**Body text** (4.7). `body` sets the first-line indent (`0` removes the template's), justification and line spacing (`1.15` is 15 % more than single) of the body paragraphs: those of the text itself, not the cover, the tables, the lists, the quotes, the alerts or the footnotes, and not a paragraph that holds only a picture or a formula. Formwork puts the rules on a paragraph style of its own, `Formwork Body`, based on the template's body style, so the cover and the tables keep their look. A paragraph you add after one in Word takes the same style, and the way back reads it as a paragraph.

**Heading numbering** (4.7). `numbering: false` removes the numbers a template puts on its headings, in the document and in the table of contents; `true` numbers the headings (`1`, `1.1`, `1.1.1`…) of a template that does not. Unset, the headings are numbered as the template numbers them. Numbers typed in the text are removed as before (`strip_heading_numbers`).

**Pictures and captions** (4.7). `max_width` shrinks pictures to a share of the text width (a picture is never enlarged) and `align` places a picture that stands alone in its paragraph. With `captions: true`, each picture that has a title (`![alt](chart.png "Sales by quarter")`, or a diagram's `accTitle`) gets a caption under it: `Figure 1: Sales by quarter`, with the word of the profile language (`Figure` in English and French, `Abbildung`, `Figura`, `Figuur`; other languages get `Figure` and a warning). The number is a Word `SEQ` field, so Word renumbers it when you insert a figure and update fields (F9), and the picture is kept on the same page as its caption. Edit the caption text in Word and the new text comes back as the picture's title; deleting the picture or moving the caption away makes the caption a plain paragraph, with a warning. A caption changed only in spaces or punctuation (French writes `Figure 1 : Titre`) does not change the title. A picture without a title gets no caption and no number.

**What the template already does.** `formwork inspect template.docx` and `formwork profile show corp --layout-report` print, after the YAML, what the template does for each rule and where it says so (a style, the document defaults, the TOC field):

```yaml
# Layout: what the template of the fr variant already does (unset: it does not say)
#   tables.width: unset
#   tables.split_rows: unset
#   headings.page_break_before: level 1 on (style "heading 1"); other levels unset
#   headings.page_break_after: never: no style can break after a paragraph (LAY-12)
#   headings.keep_with_next: on (style "heading 1", style "heading 2")
#   widow_control: off (document defaults)
#   toc_levels: 3
#   options.page_break_after_toc: on (page break)
#   page_numbers: page_of_total in the footer, center: "Page 3 sur 12"
#   outside the body, a level 1 heading rule also reaches "Annual report" (style "heading 1")
```

The table width and split rows lines say what an unset setting writes, from the template's table style alone (100 % wide, rows that cannot split): Formwork writes its own tables, so the sample tables of the template do not count. The page break after the table of contents is the `page_break_after_toc` [option](#options). MCP agents get the same report as `layout_report` from `get_profile` and `inspect_template`.

**Turning it off.** `formwork convert --layout off` (MCP `layout: false`) skips every rule for one conversion, the table width included. `enabled: false` in a variant's `layout` turns it off for that variant.

**Page numbers** (4.1). A variant can also set the page number in the footer, under a key of its own next to `layout:`. Each setting left out follows the template:

```yaml
page_numbers:              # in a variant, next to layout
  enabled: true            # false removes the template's number
  format: page_of_total    # number (3), of_total (3 / 12) or page_of_total (Page 3 of 12)
  position: right          # left, center or right
```

`page_of_total` reads "Page 3 sur 12" in a French variant. A template without a number gets one at the end of the footer of the body pages, as "Page 3 of 12" on the right unless you choose otherwise. A number alone on its line is rewritten in the format and position you choose, or removed. The cover never gets a number: Formwork keeps the template's different first page, numbers only the body's section when the cover has its own, and gives a cover in the body's section a first page without the number. The pages after the cover still count it, so the first numbered page shows 2.

The report says what the template shows (`page_numbers` line). When its number has its own text, such as "Pg. 3 – Acme", a format you choose replaces that text, with a LAY-08 warning. When the number shares its line with other content, such as "Acme confidential ⇥ Page 3", Formwork leaves the line as it is and warns (LAY-06). `--layout off` and `enabled: false` in `layout` skip the page numbers too. Formwork 4.0 keeps `page_numbers:` when it saves the profile, and converts without it.

**Baking the rules into the template** (4.1). The rules live in the profile, so only Formwork's outputs follow them. To give them to everyone who writes with the template in Word, bake them into it:

```sh
formwork profile template bake corp --lang fr --dry-run    # print the changes
formwork profile template bake corp --lang fr              # install the baked template
formwork profile template bake corp -o corp-fixed.docx     # a fixed copy for the template's owner
```

The heading page breaks, keep with next and widow control go into the template's styles, the TOC depth into its table of contents, and the page numbers into its footers. The table width, rows kept whole, cell padding and default borders go into the profile's table style, which also draws the template's own tables that use it (cover, header, version table), so they change in every later output. The rules the template then follows leave the profile, since the report now sees them in the template, and the documents you convert stay the same. Some rules stay in the profile, and the command says why: the number columns, the lists kept with their introduction and the table rules when the template has no table style of the profile (LAY-09), a TOC depth when the template has no TOC, page numbers when whether the first page is a cover depends on the document, and a rule the template still contradicts as a conversion sees it, for example through the look learned from its sample paragraphs or a heading style it lacks. Without `-o`, the template is replaced as `template replace` does it, and the previews are made again. `-o` writes the fixed template and changes nothing else; it never overwrites a file without `--force`.

A bake changes the template and not the original: `profile template export --original` still writes your file without the baked rules.

The command also lists the styles whose spell-check language differs from the variant's, such as English headings in a French template. Formwork never changes them on its own: some templates set another language on purpose. Add `--align-language "heading 1"` for each style to align. Code styles and styles that turn spell-checking off are never listed (LAY-10).

In the app, "Intégrer au modèle…" in the Layout tab shows the same lists with a box for each, says for each rule whether it leaves the profile and why "Bake" is disabled when it is, and offers to save first when other changes are not saved, saves a copy of the current template first unless you untick it, and can export the fixed template. The result is a draft until you click Save.

### One proofing language

Word checks the spelling of each style in the language set on that style, and the style's own language wins over the document's. A French template whose `Heading 2` or `Quote` style says English (US) therefore has those headings proofed as English. Formwork never changes this on its own, since some templates do it on purpose (a bilingual abstract, code). It warns instead, at `formwork inspect`, `profile new`, `profile template check`, a template replace and `variant add --template`, and in the app's template check: `TPL-14: styles of the template proof their text in another language than fr-FR: Heading 2; the variant option align_proofing proofs them in the document's language`.

To have every style proofed in the document's language, set `align_proofing: true` on the variant, next to `layout`:

```yaml
variants:
  fr:
    template: templates/fr.docx
    align_proofing: true
```

Edit it with `formwork profile show` and `profile save`, with the MCP `save_profile` (`mapping` `{"align_proofing": true}`), or with the "One proofing language" switch of the app's Layout tab (the language shown; the template check offers "Check every style in <language>", "Tout vérifier en <language>" in French). Code styles and styles that turn spell-checking off keep theirs. It is off by default and not an `options:` key, so Formwork 4.3 and older keep it as an unknown key and convert without it. The warning is given when you add or check a template, not at each conversion. To change only some styles, or to write the language into the template file itself, use [`profile template bake`](#layout) instead.

## Warnings

Formwork never drops or changes content silently. When it does, it prints a warning: `ID: message`. The ID is the code of a conversion trap, for instance `IMG-01` or `HDG-04`. [The pitfall list](pitfalls/README.md) explains each ID: what goes wrong between Markdown and Word, and what Formwork does about it.

```
HDG-04: Heading starts with a manual number; the template numbers headings itself (line 14)
IMG-01: Image `missing.png` not found; its alt text is kept
```

A warning does not stop the conversion. The exit code is `2` so scripts can notice it. The app lists the warnings under the result.

The warnings of the 4.0 features:

| ID | When |
|---|---|
| MTH-02 | A formula Word equations cannot hold stays code (a code span or a `latex` block), named with its line. `formwork check` reports it too. |
| MTH-03 | DOCX → Markdown: a Word equation that cannot be read as LaTeX without loss stays text, in a code span or a `math` block. |
| MTH-04 | A formula in a front matter value, or in a leading `# Title` that becomes the title, stays LaTeX text: a field cannot hold an equation. |
| MTH-05 | DOCX → Markdown: the LaTeX read from an equation edited or made in Word does not give the same equation again, so it may have lost something; it is kept, and the warning shows both. |
| MER-01 | DOCX → Markdown: a diagram picture was cropped in Word (its whole source comes back, the crop is lost), or changed, deleted, set beside text or converted to shapes (its Mermaid source is not given back). |
| MER-02 | A diagram stays code (syntax error, unknown type, too large or too slow, no diagram helper, a helper from another Formwork version, or another drawing error; in the app, a missing or broken CLI stops the conversion with an error instead), or is shrunk until its text is under about 7 pt. |
| MER-03 | A diagram's text is drawn as outlines of Liberation Sans: the template's body font is not named, not installed, has no usable regular face, or forbids embedding. A note per diagram also says when something was not drawn as asked, such as a bold font file left out. |
| PRF-06 | A profile needs a later Formwork (format 3, written by Formwork 4.1 or later): `profile list` and a bundle import skip it; importing it alone is an error. |
| PRF-07 | A file of a profile package that this version does not know has an unsafe name, or would take those files past 64 MB in all: it is left out. |

The warnings of 4.15:

| ID | When |
|---|---|
| TBL-06 | DOCX → Markdown: column widths set in Word are dropped (`widths`), once per document, with the number of tables. |
| IMG-02 | DOCX → Markdown: the size (`size`) or the crop (`crop`) that pictures have in Word is dropped, each once per document, with the number of pictures. |
| MER-01 | DOCX → Markdown: a diagram was resized in Word (`resized`): its size is lost, its whole source comes back. |
| TBL-09 | A table asks for far more cells than it holds. Its merged cells are split, and their neighbours may change column (`unmerged`). If it is still far too wide, only its first 63 columns are kept, and the text of the others is dropped (`columns`). A row of a Word table that skips more than 1,000 columns starts at the first one (`skipped`). |
| LST-03 | Lists nested more than 64 levels deep in Markdown are flattened, and their text is kept (`flattened`). |
| ENC-06 | The version of the Markdown before a write-back or a `version bump` could not be removed: it stays in the `.formwork-*.tmp` file that the warning names (`replaced-left`, macOS and Linux). |

The warnings of 4.14:

| ID | When |
|---|---|
| WRD-11 | Two places of one field were edited differently in Word: the first place that differs wins, and the warning names both values. The table of contents was deleted in Word: `toc: true` is removed. A list joined by punctuation comes back with more values than were stored. |
| WRD-09 | Plain mode (a DOCX without Formwork's data) leaves out or guesses a value: a `text:` field that cannot be found, a date that does not parse, several boxes checked for one value, a list split at `, `, places showing different values, a version table row that cannot be read. |
| ENC-06 | A program wrote into the Markdown after the last comparison (`source-overwritten`, macOS and Linux); a history or document edit made from an older reading is refused (`edit-refused`, nothing is written); a file system that cannot confirm a full flush to disk, such as an SMB share on macOS, got a plain flush (`flush-weakened`). |
| FMT-06 | An empty value (`--set key=`, MCP `values`) for a key no field of the profile reads removes that key from the front matter, with no warning; when a field of another variant of the profile reads it, the key is kept and the warning says so. |
| PDF-10 | `--math`, `--mermaid`, layout off or typography off given for a Word document: they have no effect (`options-unused`). |
| PRF-02 | An `output_name` with an unclosed `{` or an empty `{}` is saved with a warning; `profile set` refuses it. |
| PRF-13 | A stored Word template is damaged (an error, not a warning): the message names the profile, the language and the template. |

The warnings of 4.12:

| ID | When |
|---|---|
| TPL-41 | A field with several values or a list of choices meets a place that holds one text: a value outside the list of a text place is written as given, a drop-down list gets the first value only, a value that no check box matches leaves the boxes as they are. A repeated `--set` for a key that holds one value is an error. |
| ENC-06 | The Markdown was edited or removed while a conversion wrote its outputs: `--write-back` and `version bump` leave it as it is now, the outputs stay, `input_updated` is `false` in JSON and the exit code is 2. The same code when a guarded write could not copy a file's extended attributes (Finder tags) to its new file, or the file is held or read-only (the warning gives the reason). |
| WRD-11 | A field edited in Word cannot be read as a whole: an invalid date or extra values for a key that holds one keep the earlier values. |

The layout rules `tables.align_numbers` (LAY-20) and `lists.keep_with_intro` (LAY-21) give no warning of their own.

The warnings of 4.4:

| ID | When |
|---|---|
| TPL-14 | A template style proofs its text in another language than the variant's, listed at `inspect`, `profile new`, `profile template check`, a template replace, `variant add --template` and in the app's template check. `align_proofing: true` on the variant aligns them (see [One proofing language](#one-proofing-language)). |
| PDF-10 | `--pdf-engine` (MCP `pdf_engine`) given when no PDF is made, for instance `--to docx --pdf-engine theme`: the engine has no effect. The app sends its Settings engine only when a PDF is asked, so it never triggers this warning. |

The warnings of 4.3, for nested or looping Markdown (the text is always kept):

| ID | When |
|---|---|
| HTM-01 | HTML tags and formatting nested more than 64 deep are flattened, once per document. |
| FTN-01 | A footnote that refers to itself, or footnotes nested more than 16 deep or past the budget, are cut at the repeat. |
| FTN-02 | A footnote that nothing refers to, or that a later one of the same label replaces, is dropped. |
| INL-09 | In `<kbd>` or in `<code>` of an HTML table cell, an image, a footnote or a comment is dropped. |

The warnings of the 4.1 and 4.2 features:

| ID | When |
|---|---|
| SMP-01 to SMP-21 | The theme PDF and the web page: an HTML comment dropped (01), a remote image left out (02), a font that is not shipped (03), an unknown key in a `theme` record, kept (04), a built-in theme asked for next to a profile (05), a missing or failing helper (07), a script the fonts do not cover (08), a link that could run code (11), something the base theme cannot use (12), a theme file the package lacks (16), and custom Typst or CSS that tries to leave its sandbox (17, 18). Since 4.2: a theme word shown in English because the language has no built-in word for it and the profile sets none (19, once per conversion, naming the language and the words), and a theme text (`notice`, `cover_note`, `closing`) that holds a picture, raw HTML or a block, shown as plain text (20). Since 4.13, in the app: a tile of the theme gallery that cannot be drawn is left out and drawn again at the next open, with a line on standard error (21). [SMP.md](pitfalls/SMP.md) lists each. |
| PRF-08 to PRF-11 | A language with no Word template asked for a Word document (08); a profile package near the 64 MB limit that Formwork 4.0 would cut (10); an original template that is missing or belongs to another language (11). PRF-09 reads a 4.0 `pdf_engine: typst` option as unset. |
| TPL-23 | A replaced template is checked: a document that does not convert with it, a field that writes nowhere, a version table or body start that is gone. Each problem comes with its fix (`profile template check`). |
| TPL-24 to TPL-26 | A repeating section left as it is (24), a value that is not a choice of a drop-down list (25), a date control in another language than the variant's (26). |
| TPL-27 to TPL-29 | Marked fields: a mark that Word or LibreOffice moved or flattened (27), a template that cannot take the marks (28), and a field that no longer matches its mark after an edit (29). |
| TPL-30 | A content control is bound to data by an XPath prefix that its binding does not declare (`w:prefixMappings`). Formwork names the control and the prefix at `inspect`, `profile new`, `profile template check`, a template replace and `variant add --template`, and leaves the binding unchanged. LibreOffice before 24.2 cannot open such a document. |
| LAY-06 to LAY-11 | Page numbers and baking: a number that shares its line with other content is left as it is (06), a number that also reaches the cover (07), a number with its own text replaced (08), the table rules that stay in the profile when the template has no table style (09), a style in another proofing language (10), a rule the template still contradicts after baking (11). |
| LAY-12 | A heading of a level set in `page_break_after` sits in a quote, an alert or a list: it gets no page break after it, since the break would split its container. |
| LNK-10 | A link that runs code (`javascript:`, `vbscript:`, `data:`) keeps its text only, in every output. |
| TXT-12 | Characters a Word document cannot hold become U+FFFD, with one warning that lists them. |
| FMT-12 | `formwork: pdf_engine: theme` in the front matter, which 4.0 cannot read: ignored; write `pdf: theme`. |

The layout rules give no warning of their own: `inspect` and `profile show --layout-report` say beforehand what each rule changes. The LAY entries ([01 to 12](pitfalls/LAY.md), [13 to 21](pitfalls/LAY-13.md)) explain how the rules are written into the Word file.

## Known limitations

- **Saving the Markdown at the same moment as a conversion.** Write-back and `version bump` write the new file in full beside the old one, then compare the file with what was read, once before and again just before the replacement, and replace it atomically, so an edit made earlier is kept (ENC-06). On macOS and Linux, on a disk that can swap two files in one step (not exFAT or a network share, nor FAT and HFS+ on macOS), a save made in the instant before the replacement is put back too; if it cannot be, both versions stay on disk and the error names them. If the computer stops at that very moment, look for a hidden `.formwork-*.tmp` file next to the Markdown: it may hold the last save of the other program. A program that writes into the file later is seen once it is replaced, and warned as overwritten. Not seen are, without that swap, a save through a rename in the instant between the last comparison and the replacement (on Windows, any save in that instant) and a late write that keeps the file's size and modification time. Coordinate shared work and turn write-back off while another editor is saving. The new file gets the permissions and the extended attributes (Finder tags on macOS) of the old one, and a symbolic link to it is kept; an attribute that cannot be copied is named in an ENC-06 warning. The same holds for an existing output replaced with `--force` or `replace`, PDF included. A file with other hard links (macOS, Linux and Windows) is written in place instead, so the other names see the new content: that one case is not atomic. The new bytes are complete and on disk beside the file before they are copied over it, so a crash in the middle leaves the file half written with the whole new content in a `.formwork-*.tmp` file next to it. On a file system that cannot confirm a full flush to disk (an SMB share on macOS) Formwork uses a plain flush and says so in one ENC-06 warning per replaced file.
- **Empty files left by a killed conversion.** The output names are held with empty files while a conversion runs. The next conversion that targets such a name removes it, unless a live job holds it or the file was written or replaced since, so a killed job rarely leaves one behind. Check that an empty file you find belongs to a failed job before deleting it.
- **Commas in a value.** With `join: comma`, a value that holds a comma and a space ("Paris, France") stays whole after an edit in Word when the document already held it or the field offers it (`options`, their other names, the default), so changing a neighbour keeps it. Any other value you type in Word with a comma and a space inside still comes back as two values, because it cannot be told from two values. Formwork warns (WRD-11), except when one of the two is a value it knows and the list has no more values than before: `Paris, Texas` typed where `Paris` is known looks like an edit of one value. Write it again as one value in the Markdown, or use one value per line (see [Fields with several values](#fields-with-several-values)).
- **Watched folders on Windows.** While the app window is shown, a folder it watches (the profile folder, a pinned folder, the folder of the open file) may block renaming or deleting its parent folder. A minimized window holds no folder.
- **ONLYOFFICE's font refresh needs `Xvfb` on Linux** (package `xvfb`), and the app must have been opened once for its font list. Without them the PDF uses the old list, with a warning (PDF-13, PDF-16).
- **Field values edited in Word are not read back from a DOCX made by Formwork 1.0.** The version table of a DOCX made before 4.0.4 is found by its header and read back against the history embedded in it. See [Fields edited in Word](#fields-edited-in-word).
- **Templates with no body marker, no table of contents and no `Heading 1` paragraph** are proposed `replace-all`: the whole template body is replaced. Add a `{{body}}` paragraph to the template, or set `body.start` yourself.
- **A content control bound to data** (SharePoint columns, custom XML) keeps its binding, and Formwork writes the value into the bound node too. If it cannot find that node, the binding is removed with a TPL-19 warning, and the control no longer updates itself. Bindings that use a full XPath (attributes, `//`, predicates other than a position) are not understood.
- **After a table of contents, an explicit `<!-- pagebreak -->`** comes back from Word as the page break Formwork added. The Word output is the same.
- **A block changed in Word comes back as canonical Markdown, whole.** Change one item and the whole list is rewritten in one style. When kept text would read differently next to an edited block (for example, a footnote label used both by a kept block and by an edited one), the whole body is canonical, with a TXT-05 warning. A DOCX made by Formwork 1.0.0 keeps the text of unchanged blocks, but not nested quotes or remote images.
- **Colors, fonts and layout edited in Word are dropped** on the way back, with a warning. So are column widths (TBL-06) and picture sizes and crops (IMG-02), which Markdown cannot hold.
- **A caption edited only in its punctuation or spaces** in Word does not change the picture's title (French writes `Figure 1 : Titre`, so punctuation is not compared). A caption made in Word, or one separated from its picture, reads as a paragraph of its text.
- **PDF needs Word, LibreOffice or ONLYOFFICE.** Formwork drives an installed engine; it has no PDF engine of its own yet. On Windows, Word exports only in a user session (not from a service); otherwise use LibreOffice or a theme, which needs neither.
- **Formulas in Word and LibreOffice** have the limits listed under [Formulas](#formulas): a heading's formula becomes flat text when Word updates the table of contents, and LibreOffice draws equations with its own fonts and spacing.
- **Gantt charts** draw their labels at about 6 pt on an A4 portrait page, with no warning (see [Mermaid diagrams](#mermaid-diagrams)).
- **Formwork 3.x and 4.0 files.** A 3.x Formwork opens a DOCX made by 4.0 and reads it as before, without the round trip of formulas and diagrams: 3.0.4 gives each equation back as plain text and each diagram as an image. It drops the `layout:` record of a profile it imports or saves.
- **The installers are unsigned** (macOS, Windows and Linux). See the [README](../README.md#install) for the first opening on each system.
