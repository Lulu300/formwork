---
title: Orbis tables
---

| Left | Center | Right | Default |
|:-----|:------:|------:|---------|
| a    | b      | c     | d       |
| long cell text | 2 | 3,50 € | x |

Inline content:

| Markdown | Example |
|----------|---------|
| bold | **strong** |
| italic | *emphasis* |
| code | `x = 1` |
| link | [Acme](https://acme.example) |
| strike | ~~old~~ |
| image | ![dot](acme-logo.png) |
| break | one<br>two |
| html | <u>under</u> H<sub>2</sub>O x<sup>2</sup> |

Escaped pipes:

| Expression | Meaning |
|------------|---------|
| `a \| b` | pipe in code |
| a \| b | pipe in text |
| `\|\|` | two pipes |

Empty cells:

| A | B | C |
|---|---|---|
|   | 2 |   |
| 1 |   | 3 |
|   |   |   |

More cells than the header:

| A | B |
|---|---|
| 1 | 2 | 3 | 4 |

Fewer cells than the header:

| A | B | C |
|---|---|---|
| 1 |

A wide table:

| C1 | C2 | C3 | C4 | C5 | C6 | C7 | C8 | C9 | C10 | C11 | C12 | C13 | C14 | C15 |
|----|----|----|----|----|----|----|----|----|-----|-----|-----|-----|-----|-----|
| 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 |

A cell with a very long word:

| Word | Note |
|------|------|
| Anticonstitutionnellementanticonstitutionnellementanticonstitutionnellement | long |
| https://acme.example/a/very/long/path/that/never/breaks/because/it/has/no/spaces/at/all | URL |

Single column:

| Only |
|------|
| one  |

Header only:

| H1 | H2 |
|----|----|

No leading and trailing pipes:

A | B
--|--
1 | 2

Two tables in a row:

| T1 |
|----|
| a  |

| T2 |
|----|
| b  |

A table right after a paragraph:
| X | Y |
|---|---|
| 1 | 2 |

French numbers in cells:

| Montant | TVA |
|--------:|----:|
| 1 234,56 € | 20 % |
| 12,5 % | 3,14 |
