---
title: Orbis quarterly report
subtitle: A synthetic document for the theme PDF
author: [Ada Martin, Globex Team]
date: 2026-11-30
version: "1.2"
status: Draft
lang: en
toc: true
---

# Overview

Acme ships *emphasis*, **strong**, ***both***, ~~strike~~, <u>underline</u>, H<sub>2</sub>O and E = mc<sup>2</sup>, with `inline code`, a [link to Globex](https://globex.example/docs "Globex docs"), a [link to the details](#details), and a footnote.[^note]
A second line follows a hard break.\
Here it is, then a formula $E = mc^2$ inline.

[^note]: The footnote holds **bold** text and a [link](https://orbis.example).

<!-- A comment the PDF drops. -->

Injection attempts stay text: #read("/etc/passwd"), #import "@preview/cetz:0.3.0", `#raw`, $#sys.inputs$, <label>, @ref, // not a comment, /* nor this */, ``` raw ```, \ backslash, [brackets] and {braces}.

## Lists

- First bullet
- Second bullet, with a nested list:
  - nested one
  - nested two
- Third bullet

3. Third step
4. Fourth step

- [x] Done task
- [ ] Open task

## Quotes and alerts

> A quote from Orbis.
>
> > A nested quote.

> [!NOTE]
> A note.

> [!TIP]
> A tip.

> [!IMPORTANT]
> Something important.

> [!WARNING]
> A warning.

> [!CAUTION]
> A caution.

## Details

| Region | Units | Share |
|:-------|------:|:-----:|
| North  | 1,204 | 41 %  |
| South  |   982 | 33 %  |
| East   |   760 | 26 %  |

<table>
<tr><th rowspan="2">Team</th><th colspan="2">Quarter</th></tr>
<tr><th>Q3</th><th>Q4</th></tr>
<tr><td>Acme</td><td align="right">12</td><td align="right">15</td></tr>
<tr><td>Globex</td><td colspan="2" align="center">merged</td></tr>
</table>

```rust
fn main() {
    println!("Hello, Orbis!");
}
```

$$
\sum_{k=1}^{n} k = \frac{n(n+1)}{2}
$$

```mermaid
flowchart LR
  A[Acme] --> B{Review}
  B -->|yes| C[Globex]
  B -->|no| A
```

![Acme logo](logo.svg "The logo")
![Pixel](data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==)
![Remote chart](https://orbis.example/chart.png)

---

<!-- pagebreak -->

## Annex

<div>Raw HTML block text.</div>

Last paragraph.
