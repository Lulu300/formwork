### 6.2 Front matter

The [V3 plan](https://github.com/Lulu300/formwork/blob/v4.14.0/docs/work/archive/V3.md) explains the decision `V3 D8` cited here.

```yaml
---
title: Spécifications fonctionnelles
subtitle: Module facturation
author: Jean Dupont            # string or list
date: 2026-10-20
version: "1.2"                 # always a string
status: Validé
lang: fr-FR                    # Word proofing language
profile: acme-report
toc: true
history:
  - { version: "1.0", date: 2026-09-01, author: Jean Dupont, changes: Création }
  - { version: "1.2", date: 2026-10-20, author: Marie Martin, changes: Ajout sécurité }
client: ACME                   # any custom key can be mapped by a profile
formwork:                       # per-document tool options (override profile options)
  first_h1: keep
---
```

Reserved keys: `title subtitle author date version status lang profile toc history formwork`. All other keys are custom and can be mapped. Unknown keys survive the round trip.

Besides the options, `formwork:` holds two document choices (4.1): `theme`, a built-in theme to convert with instead of a profile (§12), and `pdf`, the part that makes the PDF (`theme` or `word`, §11). Formwork 4.0 drops both with FMT-05 and reads the rest. `pdf_engine: theme` (or `typst`) is ignored + warning (FMT-12), and so is `pdf_engine: onlyoffice` (4.10), which Formwork 4.9 cannot read: that engine is chosen for the conversion. Formwork never rewrites the front matter for them.

**Value resolution order:** explicit value (app form, `--set`, MCP argument) → front matter → profile default → empty. The document's value always wins over a default, whatever its kind: fixed text, conversion day or file day (V3 D8). An empty explicit value of a profile field is no value: the field falls back as above. An empty explicit value of a key that no profile field is keyed by (4.14) removes that key from the front matter, at conversion and in the write-back (the authors cleared in the app's Document group), unless a field of another variant of the same profile reads it: the key stays, with an FMT-06 warning naming it; `history` and `formwork` take no value, empty or not.

**Several values (4.12, TPL-41).** A field with `multiple: true` (§6.1) reads a YAML list (`related: [Spec A, Spec B]`, or one `- item` per line); a scalar is one value. An explicit value holds one value per line (`--set` given once per value, MCP `values`), and so does a fixed default; empty lines are left out. Write-back and DOCX → MD write the values as a YAML list. The reserved keys other than `author` take no list: `title`, `subtitle` and `status` keep several values as one text with one per line (`status: "Alpha\nBravo"`), read back as several by such a field; `date`, `version`, `lang`, `profile` and `toc` hold one value, and several are an error before anything is written. `author` stays a list joined with the author separator (FMT-06) in a field without `multiple`. An explicit `author` of several lines (4.14), with or without a field, is a list too: written back as a YAML list, and shown joined with the author separator by a field without `multiple`; one line stays one name.

**Missing required field:** the app asks for it. CLI and MCP return an error listing the missing keys, unless `--allow-missing` is set.

**Values entered in the app** are written back to the Markdown front matter (toggle, on by default). The form shows for a title field the title the conversion will use: the front matter `title`, else the leading `# Heading` by `first_h1` (HDG-05), one function for both. The form shows for a version field the version the cover shows (FMT-10), and for a choice written in another language the option it checks (TPL-22). The app sends only the values changed in the form: a title, version or choice left as shown is no explicit value, so the title stays in the heading and nothing is written back. A title typed in the form wins. An explicit value given another way (`--set`, MCP `values`) is applied and written back as given, even when it equals what the document shows. A Markdown file that changed meanwhile, or that cannot be written (held by another program, read-only), is left as it is, with the outputs kept and an ENC-06 warning (§12 `--write-back`).

**Dates (4.0.4, FMT-07).** A date field, `date` and the `date` of each `history` entry may be written ISO (`2026-12-03`), in the field's own display format (`03/12/2026` for `dd/MM/yyyy`, `3 décembre 2026` for `d MMMM yyyy`; `MM/yyyy` reads as the first of the month), or in a form usual in the document `lang`, else the variant language: in French `03/12/2026`, `3/12/2026`, `03.12.2026`, `3 décembre 2026` and `1er décembre 2026`; in English `3 December 2026`, `December 3, 2026`, `December 3 2026` and `3 Dec 2026`; in German `03.12.2026` and `3. Dezember 2026`; in Spanish `3 de diciembre de 2026`; in every language with month names `d MMMM yyyy`. Month names are read in any of those languages, ignoring case. In French, the first of the month is shown `1er` when the format has a one-letter day and a month name (`1er décembre 2026`), as French Word does; `1` is read as well. A date format may hold literal text between single quotes (`d 'de' MMMM 'de' yyyy`). English reads a numeric date day first (`dd/MM/yyyy`) only when its day is above 12 (`15/01/2026`); when both day and month are 12 or less (`03/12/2026`) it could be either day, so it is kept as written + FMT-07 saying that its day and month could be swapped; one that does not exist (`31/02/2026`) or any other text is kept as written + FMT-07. Both messages list the accepted forms for that field, written with one day (`2026-12-31, 31/12/2026, 31.12.2026, 31 décembre 2026`). `check` does not read dates: FMT-07 comes at conversion. The front matter keeps the date as written; DOCX → MD keeps a date unchanged in Word as written, and reads a field date edited in Word in the same forms and writes it ISO (WRD-11); a date edited in the version table is read the same way and comes back ISO when the table format has a day, else as the table shows it (`12/2026` for `MM/yyyy`), which the next conversion shows the same (§8). The version table sorts `history` by the day each date means, then by version within a day; an entry whose date cannot be read goes before the first entry with a higher version, never where its text would sort. `dcterms:created` reads `date` the same way. A version table whose `date_format` is empty is free text: its dates are shown and read back as written. A **free-text** field (`format: ""`) is shown as written, without date formatting (typography still applies), never read as a date and never warned about, even for `date`, whose `date_format` option it ignores; it takes no date default. A field reading a custom key with no `format` already behaves so. Formwork 4.0.3 and earlier read `format: ""` on a field of `date` as an empty format and show that date empty: every machine that shares such a profile needs 4.0.4.

**Markdown starter (4.0.4).** `formwork new`, MCP `document_starter` and the app's "New Markdown document" give a Markdown file ready to fill for a profile variant (the asked language, else the default one; a language the family lacks gives the default variant + PRF-03). Its front matter has `lang` (the variant key; none for `und`) and `profile`, then every enabled field of the variant in form order (the fields its Word template has a place for; with a theme, every enabled field, as the theme outputs show them all; a language without a Word template always has `title`, `date` and `version`), fields reading one key on one line, each under a YAML comment in the variant language (French, else English): the field's label (else its usual name), required or optional, then the accepted date forms (listed as in FMT-07), the options of a choice, "free text", or for the version that it is the document's current version, shown on the cover, a higher version in `history` being used instead. Values: the field's default; else today, ISO, for a date; the first option of a choice; the version of the newest history entry for the version; else the label, else the usual name of the key (a free-text field included). A field with a date default (`{date: conversion}`, `{date: file}`) gets its line commented out (`# due: 2026-12-03`), with a comment saying which date applies without it. So does an optional document property field (a `prop:` target, 4.10) without a default (`# keywords: Keywords`), with a comment saying the property stays as the template sets it without the line; one with a default, such as the template's `Company` (§6.1, "Property fields"), is written with it. A variant with a version table gets `history` with two entries of today (the first version of the field's format, then the next one), with the keys of the table's columns (`version` and `date` always), under comments that say what the list is, that the highest version, there or in `version`, is the document's, that the document's table shows them newest first when it does, and what each key holds, the date with its accepted forms. Without a version table, the version is the first one (`1.00` for `x.yz`). A `multiple` field (TPL-41) is a YAML list, the lines of its default else one sample, under a comment saying one value per item; the author line says it takes one name or a list (FMT-06). The title comment says that without the line the first `# Heading` is the title (HDG-05), one comment above `lang` and `profile` says what they do, and a line read by several fields says "also fills the document property X" for each other field that fills a property (TPL-40). After the fields and `history`, commented-out lines show `toc: true` and a `formwork:` block with every option (`first_h1`, `math`, `mermaid`, `toc_update_on_open`, ...), `theme` and `pdf`, each with a one-line comment in the variant language; removing the `#` turns one on. The body is a `# Introduction` heading and one paragraph saying where to write. Converting the starter as it is gives no warning from it, `check` none, and DOCX → MD gives back the same values. The starter is written only where asked, to a `.md` path (another extension is refused with a message saying so): `formwork new` and the app refuse an existing file unless forced (the app's save dialog asks first); MCP returns the text and writes it only to an absolute `path`, replacing a file only with `force`.

**Write-back, `version bump` and the app's history editor keep the user's layout.** They change only the lines of the keys they set: a changed value replaces its lines (a one-line value keeps its end-of-line comment), a new key goes at the end, and a new `history` entry follows the last one in the same style, flow `- { … }` or block. When the version table read back (§8) changes `history`, entries left unchanged keep their lines, comments included, and the blank and comment lines above an entry go with it. An edited entry (same version, else the same place between unchanged neighbours) has only its changed keys rewritten, each keeping its end-of-line comment; a removed entry leaves its comment lines; a new entry is written in the style of the last one. A new `history` is written in flow style. Key order, other values, comments, blank lines and line endings stay byte for byte. A layout that cannot be patched safely (e.g. `history: [ … ]`) is rewritten whole + warning (FMT-09).

### 6.3 Embedded metadata

Each generated DOCX carries a hidden custom XML part (namespace `urn:formwork:v1`). Word keeps it on save.

| Content | Used for |
|---|---|
| Schema and tool version | Compatibility |
| Profile id + hash, and the variant language (V3) | Pick the right profile and variant on return. The hash covers `profile.yaml` and the templates only, so other package entries (later, preview images) do not change it. Files written by 2.0.0 have no language and still read |
| Full front matter, as resolved: explicit values and a title taken from the first heading included, in the user's layout with these values patched in (FMT-09). Files before 4.0.4 hold it rendered canonical | Restore keys not visible in the document, as written |
| Title source (4.0.4): the title came from the leading `# Heading`, which left the body (`heading`) or stayed in it (`kept-heading`); absent for a title from the front matter or an explicit value | Give the title back as that heading (HDG-05) |
| Version table (4.0.4): its position among the tables of the main document outside the body, its header cells and columns, the date format and language of its dates, the row order, and the cells of each row with the `history` entry it shows | Read rows edited in Word back into `history` (§8, WRD-11), without the profile |
| Source Markdown + per-block hash | Source reuse, change detection |
| Field record (V2): key, target, text written, format, and the template text around each `text:` placeholder | Read back field values edited in Word (§8), without the template |
| Image manifest (hash → original path, alt) | Restore image files (§9) |
| Code block languages | Restore what Word cannot show |
| Mermaid diagrams (V4): each diagram drawn as a picture, in document order, with its source and the SHA-256 of its SVG part. Files from 3.x have none | Give back the fence of a picture left unchanged in Word (MER-01) |
| Equations (V4): each formula of the body in document order, refused ones included, with its LaTeX, the fingerprint of its Word equation and whether it was refused. Files from 3.x have none | Give back the LaTeX of an equation left unchanged in Word (MTH-02) |

If the part is missing (plain Word file, or a file saved by LibreOffice or Google Docs), DOCX → MD runs in **plain mode**: default profile mapping, images to `<name>_assets/`, no source reuse. The title comes back as a `# Heading` at the top of the body, unless the body already starts with it: what the profile's title field shows when its target is a content control or a property, else the `Title` document property. The other fields and the version table are read through the places of the profile (§8, WRD-09). When the profile's body start (marker, TOC) cannot be found, the whole body is read, with a warning (WRD-09).

### 6.4 Review file (V2)

DOCX → MD writes `<name>.review.md` next to the Markdown when the DOCX contains comments or tracked changes, and no review file otherwise. Tracked changes are accepted in the Markdown, and the review file keeps a record of them. Agents can read this file and act on it.

- Comments come with their author, date, the text they are anchored to, and their replies. A resolved comment is marked `(resolved)`.
- The review file follows the output rules of §12: an existing one is replaced only with `--force`.
- The CLI prints its path, the MCP `convert_docx` result returns it as `review`, and the app shows it with the outputs.
- Comments are not written back into the Markdown, and the next MD → DOCX does not recreate them.

```markdown
---
source: rapport.docx
extracted: 2026-10-29T14:03:00
---
## Comments
### C1 · Marie Martin · 2026-10-20
> quoted anchor text

Please add the SLA figures here.
- Reply · Jean Dupont: Done in v1.3.

## Tracked changes (accepted)
| # | Type | Author | Date | Text |
|---|---|---|---|---|
| 1 | insert | Marie Martin | 2026-10-20 | "within 4 hours" |
```
