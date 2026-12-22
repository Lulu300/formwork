## HTM · Raw HTML

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| HTM-01 | → | HTML blocks (`<details>`, `<div>`…). | Text content kept + warning. Supported subset: `br u sub sup kbd`. `kbd` → `Code Char`. A `<table>` becomes a Word table (TBL-09): in it, other attributes and tags and nested tables are dropped + warning, their text kept; the items of a list in a cell are lines of the cell. An empty element (`<u/>`, `<td/>`, `<table/>`) holds nothing. A tag may cross Markdown formatting or a link (`*a <u>b* c</u>`): both keep their text and formatting, without warning. Formatting and tags nested more than 64 deep are flattened + one warning, their text kept. ← So are fields, links and quote ranges nested more than 64 deep in a Word file. Source reuse (V2) keeps an unchanged HTML block without text, which Word does not hold. |
| HTM-02 | ⇄ | HTML comments. | Hidden text in Word, restored on return (`<!-- pagebreak -->` and `<!-- toc -->` excepted). A comment over several lines is one hidden run with line breaks, read back as one comment. |
