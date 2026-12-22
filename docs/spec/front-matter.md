# 6.2 Front matter

| Topic | Page |
|---|---|
| Keys, order of values, several values, write-back | This page |
| Dates: accepted forms, free text | [front-matter-dates.md](front-matter-dates.md) |
| Markdown starter (`formwork new`) | [front-matter-starter.md](front-matter-starter.md) |
| Metadata embedded in the DOCX (§6.3) | [embedded-metadata.md](embedded-metadata.md) |
| Review file (§6.4) | [review-file.md](review-file.md) |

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

Reserved keys: `title subtitle author date version status lang profile toc history formwork`. All other keys are custom and can be mapped by a profile. Unknown keys survive the round trip.

Besides the options, `formwork:` holds two document choices: `theme`, a built-in theme to convert with instead of a profile (§12), and `pdf`, the part that makes the PDF (`theme` or `word`, §11). Formwork 4.0 drops both with FMT-05 and reads the rest. `pdf_engine: theme` (or `typst`) is ignored + warning (FMT-12), and so is `pdf_engine: onlyoffice`, which Formwork 4.9 cannot read: that engine is chosen for the conversion. Formwork never rewrites the front matter for them.

## Which value wins

Explicit value (app form, `--set`, MCP argument) → front matter → profile default → empty. The document's value always wins over a default, whatever its kind: fixed text, conversion day or file day (V3 D8).

- **Empty explicit value.** For a profile field it is no value: the field falls back as above. For a key that no profile field is keyed by, it removes that key from the front matter, at conversion and in the write-back (the authors cleared in the app's Document group), unless a field of another variant of the same profile reads it: the key stays, with an FMT-06 warning naming it. `history` and `formwork` take no value, empty or not.
- **Missing required field.** The app asks for it. CLI and MCP return an error listing the missing keys, unless `--allow-missing` is set.

## Several values (TPL-41)

A field with `multiple: true` (§6.1) reads a YAML list (`related: [Spec A, Spec B]`, or one `- item` per line). A scalar is one value. An explicit value holds one value per line (`--set` given once per value, MCP `values`), and so does a fixed default; empty lines are left out. Write-back and DOCX → MD write the values as a YAML list.

The reserved keys other than `author` take no list:

- `title`, `subtitle` and `status` keep several values as one text with one per line (`status: "Alpha\nBravo"`), read back as several by such a field.
- `date`, `version`, `lang`, `profile` and `toc` hold one value, and several are an error before anything is written.

`author` stays a list joined with the author separator (FMT-06) in a field without `multiple`. An explicit `author` of several lines, with or without a field, is a list too: written back as a YAML list, and shown joined with the author separator by a field without `multiple`. One line stays one name.

## Values entered in the app

They are written back to the Markdown front matter (toggle, on by default).

- The form shows what the conversion will use: for a title field the front matter `title`, else the leading `# Heading` by `first_h1` (HDG-05), one function for both; for a version field the version the cover shows (FMT-10); for a choice written in another language the option it checks (TPL-22).
- The app sends only the values changed in the form. A title, version or choice left as shown is no explicit value, so the title stays in the heading and nothing is written back. A title typed in the form wins.
- An explicit value given another way (`--set`, MCP `values`) is applied and written back as given, even when it equals what the document shows.
- A Markdown file that changed meanwhile, or that cannot be written, is left as it is, with the outputs kept and an ENC-06 warning ([§12](cli-files.md#write-back)).

## Write-back

Write-back, `version bump` and the app's history editor keep the user's layout. They change only the lines of the keys they set: a changed value replaces its lines (a one-line value keeps its end-of-line comment), a new key goes at the end, and a new `history` entry follows the last one in the same style, flow `- { … }` or block. Key order, other values, comments, blank lines and line endings stay byte for byte.

When the version table read back ([§8](docx-to-md.md)) changes `history`:

- entries left unchanged keep their lines, comments included, and the blank and comment lines above an entry go with it;
- an edited entry (same version, else the same place between unchanged neighbours) has only its changed keys rewritten, each keeping its end-of-line comment;
- a removed entry leaves its comment lines;
- a new entry is written in the style of the last one, and a new `history` in flow style.

A layout that cannot be patched safely (e.g. `history: [ … ]`) is rewritten whole + warning (FMT-09).
