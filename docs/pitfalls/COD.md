## COD · Code blocks

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| COD-01 | → | Leading spaces, tabs and blank lines get lost. | `xml:space="preserve"`, `w:tab`, keep empty lines. |
| COD-02 | ⇄ | Word users press Enter inside code. | One paragraph per line, wrapped in a hidden `_FormworkCode<n>` bookmark (`n` = index in the metadata languages). ← a bookmark start begins a new block; consecutive `Code Block` paragraphs without one are merged. A block without a bookmark in a document that has them was added in Word: no language. |
| COD-03 | ← | Content contains ` ``` `. | Use a longer fence or `~~~`. |
| COD-04 | ⇄ | The language tag is invisible in Word. | Stored in embedded metadata. Without metadata: no language. |
| COD-05 | ← | Syntax colors are direct formatting. | Ignore them silently inside code blocks: the template sets the colors. |
| COD-06 | → | Unknown language. | Monospace without colors, no error. |
| COD-07 | → | Long lines. | Wrap in Word. Never add breaks to the source. |
| COD-08 | → | Indented code blocks (4 spaces). | Read them. Emit fenced. |
| COD-09 | → | A short block split across two pages. | "Keep with next" under N lines (option). |
| COD-10 | → | The monospace font is missing on the reader's machine. | Profile font with fallback: Consolas, Menlo, DejaVu Sans Mono. |
| COD-11 | → | Unknown `code_theme` in the profile. | Default theme + warning. |
| COD-12 | ⇄ | Two code blocks in a row: Word and LibreOffice join paragraphs with the same borders and shading into one box. | → an empty paragraph between them, with no spacing and a 1 pt line, so the gap is the code style's own spacing. Hidden paragraphs between them (HTML comments) do not count: the paragraph goes after them. ← that paragraph is not content, and it starts a new block, also without the bookmarks (COD-02). |
