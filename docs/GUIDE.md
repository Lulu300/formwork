# Formwork guide

Reference for Formwork 2.0. For installation and a first conversion, start with the [README](../README.md).

Contents: [Front matter](#front-matter) · [Markdown features](#markdown-features) · [Commands](#commands) · [Desktop app](#desktop-app) · [Version history](#version-history) · [Profiles](#profiles) · [Warnings](#warnings) · [Known limitations](#known-limitations)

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
| `lang` | `lang: fr-FR` | Word proofing language. |
| `profile` | `profile: corp` | The profile to use. `--profile` wins over it. Without either, `default` is used. |
| `toc` | `toc: true` | Adds a table of contents. Same as `<!-- toc -->` in the body. |
| `history` | see [Version history](#version-history) | Fills the version table. |
| any other | `client: ACME` | A custom key. A profile can map it to a place in its template. It is kept when you convert back. |

A required field with no value stops the conversion and the error names the missing keys. Give the value in the front matter or with `--set key=value`. With `--allow-missing` the conversion goes on and the template text stays in place, with a warning. An optional field without a value is left empty in Word.

### Fields edited in Word

When someone changes a field directly in Word (the title on the cover page, the version next to its label, a date in the header, a checkbox, a document property), converting the DOCX back to Markdown puts the new value into the front matter, with a `WRD-11` warning that names the key, the old value and the new one:

```
WRD-11: field version was changed in Word: version goes from "1.2" to "1.3"
```

- A date is read with the format of its field and the `lang` of the document, so `12 juin 2026` gives `2026-06-12`.
- An author list is split again with the separator it was joined with.
- A field emptied in Word removes its key from the front matter.
- When a field shows in several places, the first place that differs wins.

A field is not read back when Formwork cannot find it again: a content control was deleted, the label around a placeholder (`Version : `) was changed too, several boxes of a choice are checked. A warning gives the reason, and the front matter keeps the value it had. The version table is never read back: `history` stays as it is in the front matter. Disabled fields are not read back either.

Fields are read back only from a DOCX that holds the field record Formwork now stores in it. A DOCX made by Formwork 1.0, a plain Word file, or a file saved by LibreOffice or Google Docs (which drop the data Formwork stores in the file) gives the front matter it had, without a warning.

### Options

Options go under `formwork:` in the front matter. They override the options of the profile.

| Option | Values | What it does | Example |
|---|---|---|---|
| `first_h1` | `title` (default), `heading`, `keep` | What to do with a leading `# Heading`. `title` makes it the title when there is none, and drops it when it repeats the title. `keep` changes nothing. | `first_h1: keep` |
| `strip_heading_numbers` | `true`, `false` | Removes hand-written numbers like `1.2` from headings when the template numbers them. On by default in that case. | `strip_heading_numbers: false` |
| `page_break_after_toc` | `true` (default), `false` | The body starts on a new page after the table of contents. | `page_break_after_toc: false` |
| `thematic_break` | `rule` (default), `hidden` | How `---` shows in Word: a line, or nothing. | `thematic_break: hidden` |
| `date_format` | a pattern | Date format when a field has none. | `date_format: "dd/MM/yyyy"` |
| `code_theme` | a theme name | Colors of code blocks. | `code_theme: InspiredGitHub` |
| `author_separator` | text | Joins several authors. | `author_separator: " and "` |
| `styles_from_samples` | `true` (default), `false` | Styles take the look of the sample text in the template. | `styles_from_samples: false` |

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

## Commands

Every command takes `--json` to print `{"value": …, "warnings": […]}` (or `{"error": …}`) on stdout. Without it, warnings go to stderr as `ID: message`.

Exit codes: `0` ok, `1` error, `2` ok with warnings.

### convert

Markdown to DOCX, or DOCX to Markdown, and either to PDF. Without `--to`, the direction comes from the input file.

```sh
formwork convert report.md
formwork convert report.md --profile corp -o out/report.docx
formwork convert report.md --set status=Approved --set version=2.0 --write-back
formwork convert report.docx -o report.md
formwork convert report.md --to pdf
formwork convert report.md --to docx,pdf --pdf-engine libreoffice
```

| Option | Meaning |
|---|---|
| `-o, --output <file>` | Output file. By default it goes next to the input. A DOCX is named by the `output_name` pattern of the profile, if it has one. It names the document (the DOCX from Markdown, the Markdown from Word) when one is asked for, and the PDF otherwise; the PDF next to a document takes its name with `.pdf`. With a PDF, its extension must match the file it names (`.docx`, `.md` or `.pdf`). |
| `--to <formats>` | Comma-separated: `docx`, `md`, `pdf`. A Markdown file gives `docx`, `pdf` or both; a Word file gives `md`, `pdf` or both. Default: `docx` from Markdown, `md` from Word. A format equal to the input type is an error. |
| `--pdf-engine <engine>` | `auto`, `word` or `libreoffice`. Default: the `formwork: pdf_engine` option of the document, else the profile option, else `auto`. A named engine that is not installed is an error. |
| `--profile <id>` | Profile to use. Default: the `profile` of the front matter, else the profile stored in the DOCX, else `default`. |
| `--set key=value` | A field value that wins over the front matter. Repeat it for several fields. |
| `--allow-missing` | Convert even if required fields are empty. |
| `--write-back` | Write the `--set` values into the Markdown front matter. The body is not touched. |
| `--force` | Overwrite existing output files. The input file is never overwritten. |

The command prints the path of each file it wrote; the PDF line ends with the engine that made it, e.g. `report.pdf (libreoffice)`. With `--json`, the result has `output` (the DOCX or Markdown, or the PDF when only a PDF is asked for) and, for a PDF, `pdf` and `pdf_engine`.

**PDF.** A Markdown file goes through a DOCX first. That DOCX is kept only with `--to docx,pdf`; otherwise it lives in a temporary folder and is removed. A Word file converts directly. The PDF is exported before anything is written, so a failed export (no engine, a timeout, the engine's own error) leaves no DOCX, Markdown, image or review file behind. `--force` and the existing-file check apply to every output, and are checked before the conversion starts. The PDF is named like the document it comes from, with `.pdf`: from Markdown after the DOCX name (the profile `output_name`), from Word after the input. Images found in a DOCX go to a `<name>_assets/` folder next to the Markdown file, or back to their original path when Formwork knows it.

**Round trip.** A DOCX made by Formwork gives back your Markdown. Each block left unchanged in Word (a heading, a paragraph, or a whole list, table or quote) comes back exactly as you wrote it: line wrapping, `*` bullets, nested quotes and remote images included. Moving a block, or adding or deleting others, does not count as a change. A block you changed or added in Word is written in canonical Markdown (`-` bullets, `**bold**`, one line per paragraph). A Word file not made by Formwork gives canonical Markdown throughout.

**Review file.** When the DOCX has comments or tracked changes, the command also writes `<name>.review.md` next to the Markdown and prints its path. It lists each comment with its author, date, the text it is anchored to and its replies (`(resolved)` when closed), then each tracked change (insert, delete, move, format). The changes are already accepted in the Markdown; the comments are not written into it, and the next Markdown to DOCX conversion does not recreate them. An existing review file is replaced only with `--force`. A DOCX with neither gives no review file, and an older one is left alone.

### check

Lints a Markdown file against the known conversion traps. Nothing is written.

```sh
formwork check report.md
```

### inspect

Detects the fields of a Word template (`.docx` or `.dotx`) and prints the proposed `profile.yaml`.

```sh
formwork inspect template.docx
```

### version bump

See [Version history](#version-history).

```sh
formwork version bump report.md -m "Added the security chapter"
```

### profile

```sh
formwork profile list                                    # id and name of each profile
formwork profile show corp                               # its profile.yaml
formwork profile new --from template.docx --id corp --name "Corporate report"
formwork profile export corp -o corp.formwork-profile
formwork profile import corp.formwork-profile
formwork profile remove corp                             # delete an installed profile
```

`profile remove` deletes an installed profile. Removing `default` brings back the built-in one; the built-in itself cannot be removed, and an unknown id is an error. Replacing `default` with `profile new --id default` and no `--name` keeps the name `Default`.

`profile new` and `profile import` refuse to replace an installed profile with the same id unless you add `--force`. Without `--id`, `new` takes the id from the template file name. `export` writes `<id>.formwork-profile` in the current folder when `-o` is missing.

### mcp

```sh
formwork mcp
```

Starts the MCP server on stdin and stdout, for AI agents. You do not run it by hand; see the [README](../README.md#use-with-an-ai-agent). `convert_markdown` and `convert_docx` take `formats` (`["docx"]` or `["pdf"]` or both, `["md"]` or `["pdf"]` or both) and `pdf_engine`. Its tools are `convert_markdown`, `convert_docx`, `check_markdown`, `list_profiles`, `get_profile`, `inspect_template`, `save_profile`, `remove_profile` and `bump_version`. `convert_docx` also returns the path of the review file in `review`. They do what the commands above do. A tool replaces an existing output or profile only when the agent passes `force`.

## Desktop app

The app does what the CLI does, in three tabs. Settings and profiles are shared with the CLI; the Settings are not.

- **Convert.** Drop a `.md` or `.docx` file on the window. For Markdown, pick the profile, check the fields (prefilled from the front matter, required ones highlighted) and tick DOCX, PDF or both. For Word, tick Markdown, PDF or both. The result lists every file written, the review file included, with "Open" and "Show in folder", and the warnings under it. An existing output is replaced only after you confirm.
- **Profiles.** The installed profiles and the built-in `default`, with their field counts. Create one from the blank template or from a company template, edit its fields on the mapping screen (key, target, required, optional or disabled, format, default), open its template in Word, export it, import one, or remove it after a confirmation.
- **Settings.** The default profile (used when the document names none), the PDF engine (`auto`, Word or LibreOffice, with the engines found on this computer), the default output folder (next to the input, or a chosen folder) and the language (system, English or French). They are saved in `settings.json` in the Formwork configuration folder (the folder that holds `profiles`, see [Where profiles live](#where-profiles-live)). Only the app reads this file; the CLI and the MCP server ignore it.

What the app adds to the CLI: French warnings and errors (the CLI and MCP stay in English), a form for the fields, a mapping screen for profiles, and the output folder setting.

## Version history

`formwork version bump` keeps the version table of the document up to date. Each call:

- raises the last part of `version`, keeping the width you wrote (`1.2` becomes `1.3`, `1.09` becomes `1.10`);
- adds an entry to `history` with the date, the author and your note;
- sets `date` to today.

```sh
formwork version bump report.md -m "Added the security chapter"
formwork version bump report.md -m "New structure" --major --author "Marie Martin"
```

`--major` raises the first part and resets the last one: `1.2` becomes `2.0`. Without `--author`, the first author of the front matter is used. The command prints the new version. Only the lines it changes are edited; the rest of the front matter, comments included, stays as you wrote it.

The resulting front matter:

```yaml
version: "2.0"
history:
  - { version: "1.1", date: 2026-11-04, author: Jean Dupont, changes: Added the security chapter }
  - { version: "2.0", date: 2026-11-04, author: Marie Martin, changes: New structure }
```

The version table of the template is filled from `history`, oldest first by default.

## Profiles

A profile is a Word template plus its settings. It is one file, `<id>.formwork-profile`, which is a zip with two files: `profile.yaml` and `template.docx`.

### Where profiles live

Installed profiles are in the `profiles` folder of the Formwork configuration folder:

| System | Folder |
|---|---|
| macOS | `~/Library/Application Support/Formwork/profiles` |
| Linux | `~/.config/formwork/profiles` |
| Windows | `%APPDATA%\Formwork\config\profiles` |

Set `FORMWORK_HOME` to use another folder: profiles are then read from `$FORMWORK_HOME/profiles`. This is handy to try things in a temporary folder.

```sh
FORMWORK_HOME=/tmp/fw-test formwork profile list
```

A package is found by its file name. If the file name differs from the `id` inside, the package is skipped with a PRF-01 warning.

### The default profile

`default` is built into Formwork: a blank A4 template with a cover page, a version table, a table of contents and numbered headings. To replace it with your own template, install a profile with the id `default`:

```sh
formwork profile new --from template.docx --id default --force
```

### Editing profile.yaml

`profile new` proposes the fields it detects. To change them, export the profile, edit `profile.yaml` in the package, and import it again:

```sh
formwork profile export corp -o corp.formwork-profile
mkdir corp && cd corp && unzip ../corp.formwork-profile
# edit profile.yaml, then:
zip ../corp-new.formwork-profile profile.yaml template.docx
cd .. && formwork profile import corp-new.formwork-profile --force
```

Example:

```yaml
id: corp
name: Corporate report
template: template.docx
output_name: "{title}-V{version}"
body:
  start: marker
fields:
  title:
    target: text:TITRE
    required: true
  version:
    target: text:x.yz
    format: x.yz
  issued:
    source: date
    target: text:JJ/MM/AAAA
    format: dd/MM/yyyy
  access:
    target: choice:Accessibility
    options: [Free, Group, Restricted]
    default: Restricted
  status:
    disabled: true
options:
  strip_heading_numbers: false
```

How the file works:

- **`fields`** maps a front matter key (the name of the field) to a place in the template.
- **`target`** says where the value goes:

  | Target | Meaning |
  |---|---|
  | `cc:<tag>` | A Word content control with this tag or title. |
  | `prop:<name>` | A document property. |
  | `text:<placeholder>` | The placeholder text, found in the body, headers and footers. `#2` after it picks the second occurrence. A label next to it, like `Version :`, stays. |
  | `choice:<label>` | A group of checkboxes next to a label. The option that matches the value is checked. |

- **`source`** reads another front matter key. Without it, the field reads the key of the same name.
- **`format`** sets the date format (`dd/MM/yyyy`, `dd MMMM yyyy`). A version is shown exactly as written; its format only shapes the first version of a document (`x.yz` gives `1.00`).
- **`required: true`** stops the conversion when the value is missing. **`disabled: true`** turns a field off.
- **`output_name`** names the DOCX. `{key}` is filled from the front matter and `--set`. Characters not allowed in file names become `_`. A key without a value falls back to the input name, with a PRF-02 warning.
- **`body.start`** says where the text goes: `marker` (a content control tagged `formwork:body`, or a paragraph `{{body}}`), `after-toc` (after the template table of contents), `first-heading` (at the first `Heading 1` paragraph, found by its built-in name or by the profile's `styles` mapping; the sample content from there on is removed) or `replace-all` (the whole template body is replaced, headers and footers stay).
- **`version_table`** says how the version table is filled from `history`.
- **`options`** are the options of the [front matter](#options), as defaults for the profile.

Everything outside the body (cover page, signatures, headers, the table of contents) is kept as it is in the template.

## Warnings

Formwork never drops or changes content silently. When it does, it prints a warning: `ID: message`. The ID is the code of a conversion trap, for instance `IMG-01` or `HDG-04`. [PITFALLS.md](PITFALLS.md) explains each ID: what goes wrong between Markdown and Word, and what Formwork does about it.

```
HDG-04: Heading starts with a manual number; the template numbers headings itself (line 14)
IMG-01: Image `missing.png` not found; its alt text is kept
```

A warning does not stop the conversion. The exit code is `2` so scripts can notice it. The app lists the warnings under the result.

## Known limitations

- **Field values edited in Word are not read back from a DOCX made by Formwork 1.0**, nor from the version table. See [Fields edited in Word](#fields-edited-in-word).
- **Templates with no body marker, no table of contents and no `Heading 1` paragraph** are proposed `replace-all`: the whole template body is replaced. Add a `{{body}}` paragraph to the template, or set `body.start` yourself.
- **A content control bound to data** (SharePoint columns, custom XML) keeps its binding, and Formwork writes the value into the bound node too. If it cannot find that node, the binding is removed with a TPL-19 warning, and the control no longer updates itself. Bindings that use a full XPath (attributes, `//`, predicates other than a position) are not understood.
- **After a table of contents, an explicit `<!-- pagebreak -->`** comes back from Word as the page break Formwork added. The Word output is the same.
- **A block changed in Word comes back as canonical Markdown, whole.** Change one item and the whole list is rewritten in one style. When kept text would read differently next to an edited block (for example, a footnote label used both by a kept block and by an edited one), the whole body is canonical, with a TXT-05 warning. A DOCX made by Formwork 1.0.0 keeps the text of unchanged blocks, but not nested quotes or remote images.
- **Colors, fonts and layout edited in Word are dropped** on the way back, with a warning.
- **The app window can stay empty for a few seconds at launch**, mostly the first time, while macOS checks the unsigned app and the interface loads.
- **PDF needs Word or LibreOffice.** Formwork drives an installed engine; it has no PDF engine of its own yet. The PDF through Word on Windows is not verified yet; use LibreOffice there.
- **The installers are unsigned** (macOS, Windows and Linux). See the [README](../README.md#install) for the first opening on each system.
