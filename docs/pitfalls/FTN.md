## FTN · Footnotes

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| FTN-01 | → | A footnote that references itself, directly or through another footnote. | Cut the cycle at the repeated reference + warning. Footnotes inside footnotes more than 16 deep, or past a budget of the document's node count + 10 000 expanded nodes (a label referenced over and over), are cut + one warning. ← Word refers to each note once: the further references of a crafted file to the same note are read within 10 000 elements, then cut + one warning. |
| FTN-02 | → | A footnote definition that is never referenced, or that a later one of the same label replaces. | Dropped + warning. |
| FTN-03 | → | A footnote that starts with a table, a code block, a comment or a formula: its number would land in a cell, in the code or in hidden text. | The number gets its own footnote-text paragraph before the first block. A heading in a footnote gets no bookmark and no TOC entry (FLD-01), but keeps its slug so the body's slugs stay as on GitHub (LNK-03). A link around the reference does not take in the note's text. |
