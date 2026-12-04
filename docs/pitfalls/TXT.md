## TXT · Text and escaping

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| TXT-01 | ← | Word text contains Markdown characters: `` * _ ` [ ] < \ ~ ``. | Escape with `\`, only where they would parse. |
| TXT-02 | ← | Line-start triggers: `#`, `>`, `-`, `+`, `*`, `1.`, `1)`, `===`, `---`, 4-space indent. | Escape the trigger, or strip the leading indent. |
| TXT-03 | ← | `<tag>` or `&amp;` in text would parse as HTML or an entity. | Escape `<` and `&` when needed. |
| TXT-04 | ⇄ | A newline inside a Markdown paragraph is a space. A hard break is not. | Hard break ↔ `w:br`. Emit `\` + newline, never trailing spaces (editors strip them). |
| TXT-05 | ← | Hard-wrapped paragraphs come back as one long line. | One line per changed or new paragraph. Source reuse (V2) gives back unchanged blocks as written, wrapping included. When reused text would change meaning next to an edited block, the whole body is canonical + warning. |
| TXT-06 | ⇄ | Non-breaking spaces (U+00A0, U+202F) in French typography: `« »`, `:`, `?`. | Keep the characters. Never turn them into plain spaces or `&nbsp;`. |
| TXT-07 | ⇄ | Word autocorrect: curly quotes, dashes, ellipsis. Badly typed Markdown: straight quotes, `...`, missing no-break spaces. | Keep the Unicode as is: the Markdown parser and the reader never change punctuation. Typography changes text only through the rules of the profile variant at MD → DOCX (SPEC §7.1, TYP-01…TYP-05), never elsewhere, and never in the Markdown source. |
| TXT-08 | ← | Tab characters in normal paragraphs. | Convert to a space. In code blocks, keep them. |
| TXT-09 | ← | Special Word characters: soft hyphen, non-breaking hyphen, `w:sym` symbols. | Soft hyphen: drop. Non-breaking hyphen: `-`. Symbol: Unicode if known, else warning. |
| TXT-10 | ⇄ | Emoji and `:shortcodes:`. | Keep emoji characters. Shortcodes stay as text (not GFM). |
| TXT-11 | ← | Empty paragraphs used for spacing in Word. | Drop them. Several blank lines in Markdown collapse to one. |
| TXT-12 | → | Characters XML 1.0 cannot hold: C0 controls but tab, LF and CR, and the noncharacters U+FFFE and U+FFFF. | DOCX: each becomes U+FFFD in every part (body, fields, document properties, bound custom XML, relationships such as link targets), so the document stays valid + one warning per document listing the code points, also those a character reference (`&#1;`) or a YAML escape (`"\x01"`) gives. |
