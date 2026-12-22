# 10. Version history and version table

The version history lives in the front matter key `history`.

## Version bump

`version bump` (app button, CLI, MCP) changes only these lines (§6.2):

- It increments the last part of `version`, keeping the width the user wrote (`1.2` → `1.3`, `1.09` → `1.10`, `1.00` → `1.01`, `1.2.9` → `1.2.10`). `--major` increments the first part and resets the others: a two-part version keeps the width of its last part (`1.2` → `2.0`, `1.09` → `2.00`), a three-part one gets single zeros (`1.2.3` → `2.0.0`, `1.2.10` → `2.0.0`). A version has two or three parts. Without a version, it starts from the field's format (`x.yz` → `1.00`, `x.y.z` → `1.0.0`).
- It appends an entry with date, author and the change note.
- It updates `date`.

## The document's version

It is the higher of `version` and the highest `history` version (FMT-10), compared part by part as numbers (`1.10` > `1.9`), never by row position, so that an update forgotten in one place never shows an old version.

- **MD → DOCX** fills the version field with it. A missing `version` takes the highest history version. When both are set and differ, a warning names both.
- **DOCX → MD** reads the cover back as a field (§8), then gives `version` the higher of the cover and the history, with a WRD-11 warning naming both when they differ. It adds no `version` line when the document had none and the history gives it.
- A version with no history entry only warns: no entry is made up.

## Version table

The table is filled from `history` in the order set by the profile, sorted by the day each date means (§6.2). A date written as the table shows it (`12/2026` for `MM/yyyy`, as read back from Word) shows the same. DOCX → MD reads the table back into `history` (§8).

**Controls in sample cells.** A sample cell holding a content control keeps it in each row, with the value in it and without its title, tag or data binding, so that no field fills or reads a history row. A date picker keeps its look, shows the date in the table format, gets `w:fullDate` (the day the entry's date means; none when it reads as none) and leaves its placeholder state.

**Rows in a repeating section (TPL-37).** When the rows below the header are the items of one Word repeating section, each holding one row, each entry gets a copy of the first item, each control in it with a fresh id. The sample items are removed and the section stays, so that Word's + button adds a row with its own date picker.

- With an empty `history` the section keeps one item, made from the first one with every cell empty: its date picker has no date and shows no placeholder text, so the row prints empty and + still works. It reads back as no entry. Plain sample rows are removed.
- A section without items, with an item that is not one row, or beside plain rows below the header is left as it is + warning, the plain rows being the samples (TPL-08).
