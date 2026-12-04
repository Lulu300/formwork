## HTM · Raw HTML

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| HTM-01 | → | HTML blocks (`<details>`, `<div>`…). | Text content kept + warning. Supported subset: `br u sub sup kbd`. `kbd` → `Code Char`. A `<table>` becomes a Word table (TBL-09): in it, other attributes and tags and nested tables are dropped + warning, their text kept; the items of a list in a cell are lines of the cell. Source reuse (V2) keeps an unchanged HTML block without text, which Word does not hold. |
| HTM-02 | ⇄ | HTML comments. | Hidden text in Word, restored on return (`<!-- pagebreak -->` and `<!-- toc -->` excepted). A comment over several lines is one hidden run with line breaks, read back as one comment. |
