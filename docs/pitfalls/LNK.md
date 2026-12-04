## LNK · Links and anchors

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| LNK-01 | ⇄ | `[x](#section)` needs a Word bookmark. Bookmark names: max 40 characters, letters, digits and `_`, starting with a letter. | GitHub slug → sanitized bookmark name, mapping stored in metadata. A `#slug` that names no heading warns in every output: the DOCX and the web page keep the link, the theme PDF keeps its text. |
| LNK-02 | → | Accented headings: GitHub keeps Unicode letters (`#sécurité`). | Use the exact GitHub slug algorithm. |
| LNK-03 | → | Duplicate headings. | Slugs `-1`, `-2`, as on GitHub. |
| LNK-04 | ⇄ | Reference links, `<url>` autolinks, bare URLs. | Read all of them. Emit inline links; bare URL when the text equals the URL. A link with an empty URL (`[x]()`) gives its text only, in every output. |
| LNK-05 | ← | URLs with spaces or parentheses. | Emit `<…>` form. |
| LNK-06 | ← | Word cross-references (`REF` fields). | Internal link if the target is a heading, else plain text. |
| LNK-07 | ← | Old documents use `HYPERLINK` fields instead of `w:hyperlink`. | Read both. |
| LNK-08 | → | Relative links to other `.md` files. | Keep as a relative hyperlink + warning. |
| LNK-09 | ← | A web or e-mail address typed as plain text in Word. Markdown readers turn a bare address into a link. | Emit it as is, readable, without escaping. It becomes a link in Markdown and in the next DOCX. |
| LNK-10 | → | A link whose address runs code: `javascript:`, `vbscript:` or `data:`, read as a browser reads it (any case, entities, the tabs and leading spaces it ignores), in Markdown or in an HTML `<a href>`. | Every output (DOCX, theme PDF, web page): the link text is kept without the link + warning naming the scheme. The web page also drops the other unsafe schemes (SMP-11). |
