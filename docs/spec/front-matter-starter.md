# 6.2 Front matter: Markdown starter

`formwork new`, MCP `document_starter` and the app's "New Markdown document" give a Markdown file ready to fill for a profile variant: the asked language, else the default one. A language the family lacks gives the default variant + PRF-03.

Converting the starter as it is gives no warning from it, `check` none, and DOCX → MD gives back the same values.

## Keys

The front matter has `lang` (the variant key; none for `und`) and `profile`, then every enabled field of the variant in form order: the fields its Word template has a place for; with a theme, every enabled field, as the theme outputs show them all. A language without a Word template always has `title`, `date` and `version`. Fields reading one key are on one line.

**Comments.** Each line is under a YAML comment in the variant language (French, else English): the field's label (else its usual name), required or optional, then:

- the accepted [date forms](front-matter-dates.md), listed as in FMT-07, the options of a choice, or "free text";
- for the version, that it is the document's current version, shown on the cover, a higher version in `history` being used instead;
- for a `multiple` field, one value per item (TPL-41); for the author, one name or a list (FMT-06);
- for the title, that without the line the first `# Heading` is the title (HDG-05);
- for a line read by several fields, "also fills the document property X" for each other field that fills a property (TPL-40).

One comment above `lang` and `profile` says what they do.

**Values.** The field's default; else:

- today, ISO, for a date;
- the first option of a choice;
- for the version, that of the newest history entry; without a version table, the first one (`1.00` for `x.yz`);
- the label, else the usual name of the key (a free-text field included).

A `multiple` field is a YAML list, the lines of its default else one sample.

**Commented out:**

- A field with a date default (`{date: conversion}`, `{date: file}`): `# due: 2026-12-03`, with a comment saying which date applies without it.
- An optional document property field (a `prop:` target) without a default: `# keywords: Keywords`, with a comment saying the property stays as the template sets it without the line. One with a default, such as the template's `Company` (§6.1, "Property fields"), is written with it.
- After the fields and `history`: `toc: true` and a `formwork:` block with every option (`first_h1`, `math`, `mermaid`, `toc_update_on_open`, ...), `theme` and `pdf`, each with a one-line comment in the variant language. Removing the `#` turns one on.

## History

A variant with a version table gets `history` with two entries of today (the first version of the field's format, then the next one), with the keys of the table's columns (`version` and `date` always). The comments say what the list is, that the highest version, there or in `version`, is the document's, that the document's table shows them newest first when it does, and what each key holds, the date with its accepted forms.

## Body and file

The body is a `# Introduction` heading and one paragraph saying where to write.

The starter is written only where asked, to a `.md` path; another extension is refused with a message saying so. `formwork new` and the app refuse an existing file unless forced (the app's save dialog asks first). MCP returns the text and writes it only to an absolute `path`, replacing a file only with `force`.
