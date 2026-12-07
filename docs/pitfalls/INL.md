## INL · Inline formatting

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| INL-01 | ⇄ | Word has no nesting. `**a *b* c**` becomes three flat runs. | → flatten; a formula takes the direct formatting around it (bold, italic…), not a character style. ← merge adjacent runs with the same properties, then rebuild nesting from the longest spans. Source reuse (V2) restores an unchanged block whose nesting Word could not show, such as `**a **b** c**`. |
| INL-02 | ← | Spaces at run edges give `** bold**`, which is not bold. | Move leading and trailing spaces outside the delimiters. |
| INL-03 | ← | `_` does not work inside a word (`foo_bar_baz`). | Always emit `*` and `**`. |
| INL-04 | ← | Flanking rules: `a**"b"**c` does not parse as bold. | Re-parse each emitted inline. If the result differs, fall back to `<strong>` / `<em>`. |
| INL-05 | ← | Bold and italic on the same span. | Emit `***text***`. |
| INL-06 | ← | Word splits one word into several identical runs (spell check, revision IDs). | Normalize runs before emitting. |
| INL-07 | ⇄ | Inline code that contains backticks. | Use a longer backtick fence. Pad with a space if the content starts or ends with a backtick. |
| INL-08 | ← | Word has no "inline code". | Only `Code Char` becomes code. Fallback heuristic: a run fully in a monospace font. |
| INL-09 | ⇄ | Bold or italic inside inline code. | Drop the formatting, keep the text. → Inside `<kbd>`, or `<code>` in an HTML table cell, with a warning. There a formula keeps its `$…$` text; a line break becomes a space, and an image, a footnote or a comment is dropped + warning. |
| INL-10 | ⇄ | Formatting inside link text, and a link inside a link (an HTML `<a>` in another). | Keep it: `[**x**](url)`. → Code in a link keeps the link's colour and underline. Links cannot nest in any output: an inner link closes the outer one and the formatting open in it, then opens them again after itself, so both keep their address. |
| INL-11 | ← | Underline, sub and superscript have no Markdown syntax. | Emit `<u>`, `<sub>`, `<sup>`. Drop colors, highlight, font and size (warning). Marks without text, such as comment and note references, raise no warning. |
| INL-12 | → | GFM accepts `~x~` and `~~x~~`. | Read both. Emit `~~`. |
