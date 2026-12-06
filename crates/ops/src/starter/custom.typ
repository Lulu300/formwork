// Custom Typst for the theme of profile {id}: Formwork theme API 1 (see the GUIDE,
// "Themes"). Formwork imports this file after the theme, so what it defines replaces
// the theme's own. It sees only the files of the conversion: the theme ("theme.typ",
// "formwork.typ"), the profile's theme/ files ("theme/logo.svg") and the document's
// pictures. Packages (#import "@preview/…") and other files are refused.
#import "theme.typ": *

// Every line below is an example: remove the "//" to use it.

// A function the document calls, restyled: here, block quotes.
// #let fw-quote(body) = block(inset: (left: 12pt), stroke: (left: 2pt + rgb("#5E3A8C")), emph(body))

// A token changed for the whole document, by wrapping fw-document: the `doc` dictionary
// holds accent, size, fonts, paper, numbering, cover, toc-depth, header, footer, notice,
// cover-note, logo, strings (the theme words)…
// #import "theme.typ": fw-document as fw-theme-document
// #let fw-document(doc, body) = fw-theme-document((..doc, accent: rgb("#5E3A8C"), size: 11pt), body)
