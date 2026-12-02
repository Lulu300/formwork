---
title: Acme Typst lookalikes
---

#read("/etc/passwd") and #import "@preview/cetz:0.2.0": * and #set page(fill: red).

#let x = 1; #x and #{ 1 + 2 } and #[content].

A label <intro> and a reference @intro and an email-like @acme.

// not a comment, /* not a block comment */

Dashes -- and --- and ellipsis ... and a backslash \ alone.

Typst math markers $ and raw `#eval("1+1")` and ```typ #panic("x")```.

Escapes: \# \* \_ \` \< \> \@ \$ \\.

Strings: "quoted #text" and 'single #text'.

```typst
#import "@preview/foo:1.0.0": *
#read("/etc/hosts")
```

- #list-like item
- = heading-like item

= Typst heading syntax at the start of a line

+ Typst numbered list syntax

/ Term: Typst term list syntax

<label-at-start>

#pagebreak()
