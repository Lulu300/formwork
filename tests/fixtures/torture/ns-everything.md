---
title: Orbis nesting stress
---

- A list item that holds a quote:

  > The quote holds a table with a footnote and a formula:
  >
  > | Name | Value |
  > |------|------:|
  > | area | $\pi r^2$[^deep] |
  >
  > And a nested list:
  >
  > 1. ordered in a quote in a list
  >    - bullet below it with **bold *italic `code`***
  >      - [ ] a task three levels down with a [link](#orbis-nesting-target)
  >
  > ```python
  > # code in a quote in a list
  > print("deep")
  > ```
  >
  > > [!TIP]
  > > An alert in a quote in a list, with $x^2$ and a footnote.[^alert]

- A list item with an alert holding a list and code:

  > [!WARNING]
  > - one
  > - two
  >
  > ```
  > code in an alert in a list
  > ```

1. Ordered item
   1. holds an ordered item
      > that holds a quote
      > > that holds a quote
      > > - that holds a list
      > >   ```
      > >   that holds code
      > >   ```

> - [x] task in a quote
>   - [ ] nested task in a quote
>
> > ```mermaid
> > flowchart LR
> >   Q --> L
> > ```

> [!NOTE]
> > [!CAUTION]
> > An alert in a quote in an alert.

- **Bold with a [link holding *italic* and `code`](https://acme.example) and ~~strike with $x$~~**

## Orbis nesting target

[^deep]: A footnote from a table in a quote in a list, with $\frac{1}{2}$ and **bold**.
[^alert]: A footnote from an alert in a quote in a list.
