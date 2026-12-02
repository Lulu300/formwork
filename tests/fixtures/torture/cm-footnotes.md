---
title: Acme footnotes
---

A simple note.[^1] A named note.[^acme] A note used twice.[^1]

A note with several paragraphs.[^long]

A note that holds a list and code.[^blocks]

A note that cites another note.[^outer]

A note with a formula.[^math]

A note in a list:

- item with a note[^inlist]
  - nested item with a note[^nested]

A note in a table:

| Item | Note |
|------|------|
| pen  | cheap[^table] |

A note in a quote:

> Quoted text with a note.[^quote]

A note in a heading is below.

## Heading with a note[^heading]

A note label with accents and symbols.[^été-2026]

[^1]: The first note.
[^acme]: Acme makes everything.
[^long]: First paragraph of the note.

    Second paragraph of the note.
[^blocks]: The note has a list:

    - one
    - two

    ```
    code in a note
    ```
[^outer]: Outer note, citing the inner one.[^inner]
[^inner]: Inner note.
[^math]: Area $A = \pi r^2$ in a note.
[^inlist]: Note from a list item.
[^nested]: Note from a nested item.
[^table]: Note from a table cell.
[^quote]: Note from a quote.
[^heading]: Note from a heading.
[^été-2026]: Note with an accented label.
