## BRK · Breaks and structure

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| BRK-01 | ⇄ | `---` is a separator, not a page break. | Bordered empty paragraph, `Horizontal Rule` style. With `options.thematic_break: hidden` its paragraph mark is hidden (`w:vanish`) so it takes no space. ← `Horizontal Rule` is `---` either way. |
| BRK-02 | ⇄ | Page breaks have no Markdown syntax. | `<!-- pagebreak -->` ↔ page break. `\newpage` also accepted on input. |
| BRK-03 | ⇄ | Section breaks, orientation changes, columns, in Word content or in template sample content replaced by the body. | Dropped (the template defines sections) + warning. |
