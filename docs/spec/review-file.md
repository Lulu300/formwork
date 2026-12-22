# 6.4 Review file

DOCX → MD writes `<name>.review.md` next to the Markdown when the DOCX contains comments or tracked changes, and no review file otherwise. Tracked changes are accepted in the Markdown, and the review file keeps a record of them. Agents can read this file and act on it.

- Comments come with their author, date, the text they are anchored to, and their replies. A resolved comment is marked `(resolved)`.
- The review file follows the [output rules](cli-files.md#existing-files) of §12: an existing one is replaced only with `--force`.
- The CLI prints its path, the MCP `convert_docx` result returns it as `review`, and the app shows it with the outputs.
- Comments are not written back into the Markdown, and the next MD → DOCX does not recreate them.

## Example

```markdown
---
source: rapport.docx
extracted: 2026-10-29T14:03:00
---
## Comments
### C1 · Marie Martin · 2026-10-20
> quoted anchor text

Please add the SLA figures here.
- Reply · Jean Dupont: Done in v1.3.

## Tracked changes (accepted)
| # | Type | Author | Date | Text |
|---|---|---|---|---|
| 1 | insert | Marie Martin | 2026-10-20 | "within 4 hours" |
```
