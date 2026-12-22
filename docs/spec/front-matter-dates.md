# 6.2 Front matter: dates

The rules of FMT-07, for a date field, `date` and the `date` of each `history` entry.

## Accepted forms

- ISO: `2026-12-03`.
- The field's own display format: `03/12/2026` for `dd/MM/yyyy`, `3 décembre 2026` for `d MMMM yyyy`; `MM/yyyy` reads as the first of the month.
- A form usual in the document `lang`, else the variant language. Month names are read in any of these languages, ignoring case.

| Language | Forms |
|---|---|
| French | `03/12/2026`, `3/12/2026`, `03.12.2026`, `3 décembre 2026`, `1er décembre 2026` (`1` too) |
| English | `3 December 2026`, `December 3, 2026`, `December 3 2026`, `3 Dec 2026`; a numeric date day first (`dd/MM/yyyy`) only when its day is above 12 (`15/01/2026`) |
| German | `03.12.2026`, `3. Dezember 2026` |
| Spanish | `3 de diciembre de 2026` |
| Every language with month names | `d MMMM yyyy` |

**Kept as written + FMT-07:** an English numeric date whose day and month are both 12 or less (`03/12/2026`), with a message saying that they could be swapped; a date that does not exist (`31/02/2026`); any other text. Both messages list the accepted forms for that field, written with one day (`2026-12-31, 31/12/2026, 31.12.2026, 31 décembre 2026`). `check` does not read dates: FMT-07 comes at conversion.

## How dates show

- In French, the first of the month is shown `1er` when the format has a one-letter day and a month name (`1er décembre 2026`), as French Word does.
- A date format may hold literal text between single quotes (`d 'de' MMMM 'de' yyyy`).
- The version table sorts `history` by the day each date means, then by version within a day. An entry whose date cannot be read goes before the first entry with a higher version, never where its text would sort.
- `dcterms:created` reads `date` the same way.

## Round trip

The front matter keeps the date as written. DOCX → MD keeps a date unchanged in Word as written, reads a field date edited in Word in the same forms and writes it ISO (WRD-11). A date edited in the version table is read the same way and comes back ISO when the table format has a day, else as the table shows it (`12/2026` for `MM/yyyy`), which the next conversion shows the same ([§8](docx-to-md.md)).

## Free text

- A version table whose `date_format` is empty is free text: its dates are shown and read back as written.
- A free-text field (`format: ""`) is shown as written, without date formatting (typography still applies), never read as a date and never warned about, even for `date`, whose `date_format` option it ignores. It takes no date default. A field reading a custom key with no `format` behaves the same.
- Formwork 4.0.3 and earlier show a `date` field with `format: ""` empty: every machine that shares such a profile needs 4.0.4.
