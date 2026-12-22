# 14. Desktop app: document fields and document tools

The parts of the [work screen](app-convert.md#work-screen) that read and write the front matter of the open file.

## Fields

A Markdown input shows the profile's fields under their labels, prefilled from the front matter, with "Taken from … · n of m filled" and the write-back box. The values are written back to the front matter while that box is on, the default.

- **Defaults.** A field with a profile default and no value in the file shows the default, marked "default" until edited. An unedited default is not written back: the engine applies it. `{date: conversion}` shows today.
- **Property fields.** The fields whose place is a document property (`prop:`) are in a closed group, "Document properties", with how many are filled and the template's values as defaults. It opens while a required one is empty. The title and subtitle stay above it.
- **Copies.** A field that reads the Markdown key another field reads (`source`, [§6.1](profile-fields.md#target-and-keys)) is a copy: greyed, read-only (`readonly`, announced by screen readers and described by its note), with the live value of the typed field under "Takes its value from the field {label}". The typed field is the one named like the key, else the first that is not a document property. It says "Also fills: {labels}" for its property copies. A copy is neither required, counted as filled nor sent in the request. It is a three-line box when the source field has `multiple`, whatever its own flag (TPL-40).

| Field | Widget |
|---|---|
| With `options` | A list (`Select`). Without a default it keeps an empty choice |
| `multiple` with `options` | Check boxes, shown as chips |
| `multiple` without options | A multi-line box, one value per line |
| A date (a `format` with `d` or `M`, and `date`) | Text, with a calendar button that writes the day in the field's format, as the engine writes it (FMT-07). Typing keeps the user's form (FMT-09) |

The values of a `multiple` field go to the engine one per line (TPL-41).

## Document tools

What the CLI and MCP do on one document.

- **Under 01 File**: the language of the file with its source and the profile it names, as `formwork info` reads them (`document_summary`). "Info" lists the whole summary (title, author, date, version, profile, language and source, then every front matter key with a text). For a Markdown file, "Check" lists the warnings of `formwork check` (`check_file`, the CLI drawing the diagrams), each `ID: message (line n)` in the interface language, or "No problem found", with "Check again".
- **Under 03 Document fields**, a "Document" group: the version history ("Latest 1.10 · 3 entries", the highest version, FMT-10) with "New version…" and a small button that opens the history editor; the authors, one per line, only when no profile field is keyed `author` or reads it (FMT-06); the table of contents (`toc`: yes, no, or as the document has it while it has none); and the document's `lang`, shown only.

**New version…** asks for the change note (required), the author (prefilled with the newest history entry's, by version, else the first front matter author; there is no default-author setting) and Minor or Major. It runs `bump_version` as `formwork version bump` does (ENC-06).

**History editor** (`edit_document`). It lists every entry in the file's order with the keys the profile's version table shows (version and date always; every key without a version table), each date with the calendar (an ISO day). Rows can be added, edited, moved and removed. A row needs a version. A key the table does not show stays as it is (TPL-37).

Saving writes `history` alone and leaves the rest of the front matter as written (FMT-09). It saves only while the file still holds the text the window was opened from (`Form.hash`, SHA-256 of the text, passed as `expected`). A file saved meanwhile is left as it is: the window shows the ENC-06 message and the file's new history in place of the rows.

Both windows write the file themselves, so the form and the summary are read again after them, with a message naming any warning. The authors and `toc` are sent and written back with the other values: several authors become a YAML list, cleared authors go as an empty value, which removes `author` (§6.2), and "No" writes `toc: false`.

## New Markdown document

"New Markdown document" writes the Markdown starter (§6.2) of an installed profile. It is in three places:

- on the home page, next to "Choose a file", through the profile picker ("starter" mode: a card picks its default language, a language under it that one);
- in the editor's General section, for a chosen language of the saved profile, not the draft;
- in the Profile card of the work screen, for the profile and language in use.

A save dialog asks where: `<id>-<lang>.md`, in the pinned folder shown or the open file's folder when there is one. A message names the file and offers "Show in folder".
