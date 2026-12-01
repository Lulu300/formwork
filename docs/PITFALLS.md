# Markdown ⇄ Word pitfalls

Each pitfall has an ID. Tests in `tests/fixtures/` use the same ID, and `formwork check` reports it.
Direction: `→` MD to DOCX · `←` DOCX to MD · `⇄` both.

## INL · Inline formatting

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| INL-01 | ⇄ | Word has no nesting. `**a *b* c**` becomes three flat runs. | → flatten. ← merge adjacent runs with the same properties, then rebuild nesting from the longest spans. |
| INL-02 | ← | Spaces at run edges give `** bold**`, which is not bold. | Move leading and trailing spaces outside the delimiters. |
| INL-03 | ← | `_` does not work inside a word (`foo_bar_baz`). | Always emit `*` and `**`. |
| INL-04 | ← | Flanking rules: `a**"b"**c` does not parse as bold. | Re-parse each emitted inline. If the result differs, fall back to `<strong>` / `<em>`. |
| INL-05 | ← | Bold and italic on the same span. | Emit `***text***`. |
| INL-06 | ← | Word splits one word into several identical runs (spell check, revision IDs). | Normalize runs before emitting. |
| INL-07 | ⇄ | Inline code that contains backticks. | Use a longer backtick fence. Pad with a space if the content starts or ends with a backtick. |
| INL-08 | ← | Word has no "inline code". | Only `Code Char` becomes code. Fallback heuristic: a run fully in a monospace font. |
| INL-09 | ⇄ | Bold or italic inside inline code. | Drop the formatting, keep the text. → Inside `<kbd>`, or `<code>` in an HTML table cell, with a warning. |
| INL-10 | ⇄ | Formatting inside link text. | Keep it: `[**x**](url)`. |
| INL-11 | ← | Underline, sub and superscript have no Markdown syntax. | Emit `<u>`, `<sub>`, `<sup>`. Drop colors, highlight, font and size (warning). Marks without text, such as comment and note references, raise no warning. |
| INL-12 | → | GFM accepts `~x~` and `~~x~~`. | Read both. Emit `~~`. |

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

## TYP · Typography (V3)

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| TYP-01 | → | Typography rules would break text that is not prose: code, URLs, `14:30`, field codes. | Rules apply to body text and field values only. Text Formwork writes into Word as text is typeset like any text: inline tags such as `<span>`, HTML blocks rendered as text (HTM-01), merged-cell table cells. Never typeset: code spans and blocks, the text of code-like tags (`code`, `kbd`, `samp`, `var`, `pre`, wherever that text shows in the body), HTML tags and attributes, link targets, titles and autolinks, URLs and e-mail addresses in the text, times and other digit:digit forms, comments, math, front matter keys, Word field codes, or template text Formwork does not write. A rule sees the paragraph across its formatting runs; an excluded inline counts as a word next to it. Heading slugs come from the Markdown text, so `#anchor` links keep their target. |
| TYP-02 | → | An em dash is punctuation in `rain — again`, but part of a range or a compound in `1990—2000`. | Only a dash with a space on each side, between two words, is replaced. With `parentheses`, dashes pair up within one sentence, never across sentences; a lone one closes at the end of its sentence, else stays. |
| TYP-03 | → | `03/04/2026`, `1,234`, `(3,4)`, `1.2` and `12"` can each be read two ways. | When in doubt, leave as is. Quotes: nested double quotes and paired single quotes take the language's second-level marks; when the double quotes of a paragraph do not all pair up, they all stay. A single quote is an apostrophe when in doubt: between two letters always, next to a digit never a quote mark (`'90s` → `’90s`, a foot mark `5'` stays). Single quotes pair only when all the others of the paragraph form clean pairs in one sentence (opener at a word start, closer at a word end, two letters or more between); otherwise none pairs, and each goes through the apostrophe rule (`rock ’n’ roll`, `’tis`, `students’`). Dates: ISO dates and dates with a month name of the variant language only, standing alone (not glued to letters, digits, `-`, `/`, `_`, `:`). Numbers: a lone decimal comma with French numbers, or next to a currency or percent sign with the other styles; a lone decimal point next to a currency or percent sign; both marks; or thousands that repeat or use no-break spaces. Never `1,234` or `1.234`, integers without separators (years, codes, postal codes), versions and section numbers, IP addresses, phone numbers, numbers glued to letters or signs, a number a plain space away from another. A field value shaped by its own `format`, and the version, skip both rules. |
| TYP-04 | ← | DOCX → MD reads the typeset text: every changed block would look edited, and every field changed in Word. | Block hashes pair each source block with its typeset form (SPEC §6.3), so an unchanged block comes back as its Markdown source, byte for byte. Field values are recorded as the document shows them (WRD-11). An edited block or field comes back as Word wrote it, typography included. |
| TYP-05 | → | Hyphenation is a document setting, not text, and Word applies it to the whole document, template cover included. | Off by default in every language; a profile turns it on. On: `w:autoHyphenation` in `settings.xml`, in schema order (a settings part is added when the template has none). Off: removed. The bypass (`--typography off`, MCP `typography: false`, `enabled: false`) skips every rule and leaves `settings.xml` as in the template. A `dates` format the variant language cannot write turns the dates rule off with FMT-07. |

## HDG · Headings

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| HDG-01 | ← | Word has 9 heading levels, Markdown has 6. | Heading 7–9 → `######` + warning. |
| HDG-02 | ← | Style IDs are localized (French Word: `Titre1`). | Match styles by built-in `w:name` (`heading 1`) or profile mapping, never by style ID alone. |
| HDG-03 | ← | "Fake" headings: bold, bigger Normal text. | Stays a paragraph (bold kept). Not guessed. |
| HDG-04 | → | Manual numbers ("1.2 Scope") plus template auto-numbering give "1.2 1.2 Scope". | Profile option `strip_heading_numbers`. Unset, it is on when the output has a numbered heading chain (HDG-08), off otherwise. |
| HDG-05 | → | Agents start with `# Title` while front matter also has `title`. | Option `first_h1`, `title` when unset. `title`: a leading `# Heading` leaves the body when it is not redundant to keep it: without a front matter title it becomes the title; with the same text as the title it is a duplicate. A different heading stays, silently. `heading`: the heading stays, and is the title when there is none. `keep`: no change. |
| HDG-06 | ⇄ | Setext headings. A paragraph followed by `---` is an H2, not a rule. | Read setext. Emit ATX only. Always put a blank line before `---`. |
| HDG-07 | ← | A heading that ends with `#`. | Escape the trailing `#`. |
| HDG-08 | → | The template numbers `Heading 1`…`k` only. Deeper headings keep Word's leftover look, unnumbered. | Numbered heading chain: the heading styles `Heading 1`…`k` (by built-in name, or the style the profile maps to that level, HDG-02) numbered from one `numId` at levels 0…k−1, after style learning. A body heading N > k gets in the output the base style, paragraph and run properties of `Heading k`, `outlineLvl` N−1, level N−1 of the list when it exists and is not `none` (else `numId` 0), and the left indent of `Heading k` plus its step from `Heading k−1` per extra level. Missing styles are added. One warning per level, at conversion and in `inspect`. |

## LST · Lists

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| LST-01 | → | Without a new numbering instance, the second list continues counting from the first. | One `w:num` per Markdown list, with a start override. |
| LST-02 | ⇄ | Ordered list starting at `3.`. | Set the start value. Read it back. |
| LST-03 | ⇄ | Nesting depth. | Indentation ↔ `ilvl`. Word max 9 levels. |
| LST-04 | ⇄ | Items with several paragraphs or a code block. | → continuation paragraphs indented, no number. ← detect by indentation and re-indent. |
| LST-05 | ← | Loose or tight list. | Tight, unless an item holds several blocks. |
| LST-06 | ⇄ | Task lists `- [ ]` / `- [x]`. | Word checkbox content control (`w14:checkbox`) at item start, so it can be clicked; the parts that hold one declare `w14` and list it in `mc:Ignorable`. ← the state comes from `w14:checked`. A plain ☐ / ☑ / ☒ glyph at item start is still read as a task marker. |
| LST-07 | ← | Fake lists typed by hand ("- ", "• ", "1) " without numbering). | Plain mode only (WRD-09): convert to list items (heuristic, warning). With metadata, Formwork wrote the lists, so such paragraphs stay text. |
| LST-08 | ← | Bullet and number mixed at the same level. | Split into separate lists. |
| LST-09 | ← | An ordered list only interrupts a paragraph if it starts at 1. | Always put a blank line before a list. |
| LST-10 | ← | Two adjacent lists of the same type merge into one. | Put `<!-- -->` between them. |

## COD · Code blocks

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| COD-01 | → | Leading spaces, tabs and blank lines get lost. | `xml:space="preserve"`, `w:tab`, keep empty lines. |
| COD-02 | ⇄ | Word users press Enter inside code. | One paragraph per line, wrapped in a hidden `_FormworkCode<n>` bookmark (`n` = index in the metadata languages). ← a bookmark start begins a new block; consecutive `Code Block` paragraphs without one are merged. A block without a bookmark in a document that has them was added in Word: no language. |
| COD-03 | ← | Content contains ` ``` `. | Use a longer fence or `~~~`. |
| COD-04 | ⇄ | The language tag is invisible in Word. | Stored in embedded metadata. Without metadata: no language. |
| COD-05 | ← | Syntax colors are direct formatting. | Ignore them silently inside code blocks. |
| COD-06 | → | Unknown language. | Monospace without colors, no error. |
| COD-07 | → | Long lines. | Wrap in Word. Never add breaks to the source. |
| COD-08 | → | Indented code blocks (4 spaces). | Read them. Emit fenced. |
| COD-09 | → | A short block split across two pages. | "Keep with next" under N lines (option). |
| COD-10 | → | The monospace font is missing on the reader's machine. | Profile font with fallback: Consolas, Menlo, DejaVu Sans Mono. |
| COD-11 | → | Unknown `code_theme` in the profile. | Default theme + warning. |
| COD-12 | ⇄ | Two code blocks in a row: Word and LibreOffice join paragraphs with the same borders and shading into one box. | → an empty paragraph between them, with no spacing and a 1 pt line, so the gap is the code style's own spacing. Hidden paragraphs between them (HTML comments) do not count: the paragraph goes after them. ← that paragraph is not content, and it starts a new block, also without the bookmarks (COD-02). |

## TBL · Tables

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| TBL-01 | ← | Nested tables and lists in cells: not possible in GFM, nor in a cell of the model. | HTML `<table>` (TBL-09) + warning: those cells keep their text, a line per paragraph. A footnote in an HTML table is dropped + warning. |
| TBL-02 | ← | Several paragraphs or a line break in one cell. | Join with `<br>`. |
| TBL-03 | ⇄ | `\|` in a cell, including inside inline code. | Escape as `\|` (GFM requires it even in code spans). |
| TBL-04 | ← | Word table without a header row. | First row becomes the header + warning. |
| TBL-05 | ⇄ | Column alignment. | ↔ paragraph alignment (majority of body cells). |
| TBL-06 | ← | Manual column widths. | Dropped. Autofit to text width. |
| TBL-07 | → | Header lost after a page break. | Mark the header row as repeating. |
| TBL-08 | → | A body row has more cells than the header: GFM drops the extra cells. | Keep them. The table gets as many columns as its longest row: the header and shorter rows get empty cells, new columns the default alignment. One warning per table. |
| TBL-09 | ⇄ | Merged cells: GFM has no syntax for them. | HTML `<table>`: `rowspan` ↔ `w:vMerge`, `colspan` ↔ `w:gridSpan`, leading rows in `<thead>` or of `<th>` cells ↔ repeating header rows, `align` or `text-align` ↔ cell alignment, inline tags ↔ formatting. ← A merged table becomes HTML without warning, in one form: a `<tr>` per line, `<th>` header rows, only `rowspan`, `colspan` and `align`, rows filled to the table width with empty cells, whitespace collapsed. → A span that overlaps a cell or passes the last row is shortened + warning (one per table). |
| TBL-10 | ⇄ | Two tables with nothing between them become one table in Word. | → an empty paragraph between them. ← that paragraph is not content. |
| TBL-11 | → | A header of several rows: Word draws the bottom border of the table style's first-row formatting once, under the whole header; LibreOffice draws it under each header row, and not under a cell merged down to the last header row. | When the style has that border and an inside horizontal border (first-row, else table): the cells of the inner header rows get the inside horizontal border as their bottom border, and the last row of a merged header cell gets the rule. Both are written with the body's `w:` prefix. Word draws the same. A one-row header, or a style without both borders, gets no cell border. |

## QUO · Quotes and callouts

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| QUO-01 | ⇄ | Word has no nested quotes. | Nesting level → indentation. ← flattened + warning. Source reuse (V2) restores an unchanged quote, without the warning. |
| QUO-02 | ⇄ | Lists or code inside a quote. | Code keeps its style and gets the quote indentation. List paragraphs use the `Quote` style with the list numbering and the quote indentation. ← inside a quote range, a `Quote` paragraph with `w:numPr` is a list item. Nested quotes (depth > 1) are written half an indent step deeper, so they never share a list continuation's indent. Each top-level quote is wrapped in a hidden `_FormworkQuote<n>` bookmark. ← the bookmark range is the quote. A quote (or alert, QUO-05) inside a list item gets a `_FormworkListQuote<n>` bookmark instead. ← it is not restored yet: read by its styles + warning. |
| QUO-03 | ⇄ | GitHub alerts `> [!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]`, `[!CAUTION]` (V2). | Paragraphs in a callout style per type (border + shading), first line is the label. Read back as an alert. |
| QUO-04 | → | Non-GitHub variants: `> **Note**`, Obsidian `[!info]-`. | `> **Note**` stays a quote. Unknown alert types → `NOTE` + warning. |
| QUO-05 | ⇄ | Code, lists and tables in an alert keep their own styles, so they read back after the alert. Reusing the alert's source text then gave them twice, one more copy per round trip. | → a hidden `_FormworkAlert<n>` bookmark spans each alert, also inside a quote; in a list item it gets a `_FormworkListQuote<n>` bookmark, read as for a quote there (QUO-02, warning). ← the blocks in an alert range go back into the alert; only its first callout run starts with the label, so a later paragraph that reads like the label stays text. Without a range, a callout run right after a code block, a list or a table starts a new alert only with a bold label. ← an alert, a quote or a list is not reused, whatever the stored hashes, when the text it lost comes back whole and in order as the first read blocks matching no source right after it, exactly as whole blocks (a paragraph typed there that only starts with that text, such as the URL of a remote image, does not count) (files from Formwork 3.0.1 and before, alerts and quotes in a list item): that text comes back once, after its container, + warning. |

## BRK · Breaks and structure

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| BRK-01 | ⇄ | `---` is a separator, not a page break. | Bordered empty paragraph, `Horizontal Rule` style. With `options.thematic_break: hidden` its paragraph mark is hidden (`w:vanish`) so it takes no space. ← `Horizontal Rule` is `---` either way. |
| BRK-02 | ⇄ | Page breaks have no Markdown syntax. | `<!-- pagebreak -->` ↔ page break. `\newpage` also accepted on input. |
| BRK-03 | ⇄ | Section breaks, orientation changes, columns, in Word content or in template sample content replaced by the body. | Dropped (the template defines sections) + warning. |

## LNK · Links and anchors

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| LNK-01 | ⇄ | `[x](#section)` needs a Word bookmark. Bookmark names: max 40 characters, letters, digits and `_`, starting with a letter. | GitHub slug → sanitized bookmark name, mapping stored in metadata. |
| LNK-02 | → | Accented headings: GitHub keeps Unicode letters (`#sécurité`). | Use the exact GitHub slug algorithm. |
| LNK-03 | → | Duplicate headings. | Slugs `-1`, `-2`, as on GitHub. |
| LNK-04 | ⇄ | Reference links, `<url>` autolinks, bare URLs. | Read all of them. Emit inline links; bare URL when the text equals the URL. |
| LNK-05 | ← | URLs with spaces or parentheses. | Emit `<…>` form. |
| LNK-06 | ← | Word cross-references (`REF` fields). | Internal link if the target is a heading, else plain text. |
| LNK-07 | ← | Old documents use `HYPERLINK` fields instead of `w:hyperlink`. | Read both. |
| LNK-08 | → | Relative links to other `.md` files. | Keep as a relative hyperlink + warning. |
| LNK-09 | ← | A web or e-mail address typed as plain text in Word. Markdown readers turn a bare address into a link. | Emit it as is, readable, without escaping. It becomes a link in Markdown and in the next DOCX. |

## IMG · Images

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| IMG-01 | → | Paths with spaces, accents, `%20`, Windows `\`. | Percent-decode, normalize separators, Unicode NFC. Emit `<path with spaces.png>`. |
| IMG-02 | ⇄ | Markdown has no image size. | Native size, capped to text width. Size changes made in Word are dropped. |
| IMG-03 | ← | Floating or wrapped images. | Become inline images. |
| IMG-04 | ⇄ | SVG, WebP, AVIF, TIFF. | SVG + PNG fallback. WebP, TIFF → PNG. AVIF → alt text + warning. Theme PDF: the SVG is redrawn self-contained (its linked pictures embedded, its text as outlines), since the PDF engine reads no file. A linked picture is read only from a relative path to a file inside the SVG's own folder: an absolute path, a URL, or a path or symbolic link that leads out of the folder is never read, so an SVG cannot pull another file of the disk into the PDF. A picture left out, and a nested SVG, which is drawn without its own links, give a warning. ← read the SVG, not its fallback. An image unchanged since generation (hash in the manifest) whose original file is still on disk, inside the Markdown folder, keeps its path and nothing is written, even when the embedded bytes were converted. `data:` URIs and paths outside the folder go to `<name>_assets/`. A written file gets the extension of its real format (converted bytes → `.png`). |
| IMG-05 | ⇄ | Alt text and title. | ↔ `docPr` `descr` and `title`. |
| IMG-06 | ← | Template images (logo, cover, headers). | Never extracted. |
| IMG-07 | → | Same image used twice. | Embed once (by hash). |
| IMG-08 | → | Remote URLs. | Not fetched (offline). Alt text + warning. ← source reuse (V2) restores the Markdown image of an unchanged block. |
| IMG-09 | ← | Charts, SmartArt, shapes. | Fallback image if the file has one, else dropped + warning. |
| IMG-10 | → | Path case differs from the file on disk (`Logo.png` vs `logo.png`). | Works on macOS/Windows, fails on Linux: resolve case-insensitively + warning. |

## FMT · Front matter

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| FMT-01 | ⇄ | YAML 1.1 coercions: `version: 1.10` → `1.1`, `no` → `false`. | YAML 1.2 parser. Text keys stay strings. Always emit `version` quoted. |
| FMT-02 | ← | Values with `:`, `#`, leading `@`, `*` or quotes. | Quote when needed. |
| FMT-03 | → | A BOM or blank line before the opening `---`. | Strip the BOM. Tolerate leading blank lines + warning. |
| FMT-04 | → | A `---` later in the body. | Only the first block at the top is front matter. |
| FMT-05 | ⇄ | Unknown keys. | Kept through the round trip (metadata). |
| FMT-06 | → | `author` as a string or a list. | Accept both. A list is joined with `, ` (profile separator). |
| FMT-07 | → | Dates in ISO format. | Displayed with the field format, else the profile `date_format`, with `d`, `dd`, `MM`, `MMM`, `MMMM`, `yy`, `yyyy` and `EEEE`. Month and day names in English, French, German, Spanish, Italian, Dutch and Portuguese follow the document `lang`, else the variant language. A document language without names gives English + warning; a date that does not exist is kept as written + warning. |
| FMT-08 | → | TOML front matter (`+++`). | Not supported + warning. |
| FMT-09 | → | Write-back or `version bump` rewrites the whole front matter: keys move, `history` style and comments are lost. | Patch only the changed keys' lines. A layout that cannot be patched safely (e.g. `history: [ … ]`) is rewritten whole + warning. |
| FMT-10 | → | `formwork: pdf_engine: theme` (or `typst`) in the front matter. Formwork 4.0 cannot read `theme` there, so a DOCX that embeds it would be unreadable in 4.0. | Ignored + warning; the document asks for the theme PDF with `formwork: pdf: theme` (`word` for the Word template), which 4.0 drops with FMT-05. The Markdown file is never rewritten; the DOCX and the Markdown made from it leave the key out. |

## WRD · Content created in Word

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| WRD-01 | ← | Tracked changes. | Insertions accepted, deletions removed, moves resolved. Logged in the review file, which lists the text of each change by type (insert, delete, move, format; table, row, cell and section property changes count as format, a section change without text). No warning, since nothing is lost. |
| WRD-02 | ← | Comments. | Removed from the body. Logged in the review file with author, date, anchor text, replies and resolved state. No warning, since nothing is lost. |
| WRD-03 | ← | Text boxes and shapes with text. | Text becomes paragraphs at the anchor position + warning. |
| WRD-04 | ← | Content controls in the body. | Unwrapped, content kept. |
| WRD-05 | ← | Fields (date, page ref, `SEQ`). | Replaced by their displayed result. |
| WRD-06 | ← | Hidden text. | Formwork markers (HTML comments) restored. Other hidden text dropped + warning. |
| WRD-07 | ← | Pasted content with foreign styles ("Normal (Web)", styles from other documents). | Treated as a normal paragraph. |
| WRD-08 | ← | Embedded objects (Excel, OLE). | Fallback image, else dropped + warning. |
| WRD-09 | ← | Files saved by LibreOffice or Google Docs lose the custom XML part. Plain Word files never had it. | Plain mode (SPEC §6.3). A body start (marker, TOC) that cannot be found means the whole body is read, with a warning. A profile id embedded in the file that is not installed means the default profile, with a warning. |
| WRD-10 | ← | `.doc`, `.docm`, `.dotx`. | `.doc`: not supported. `.docm`: read, macros ignored. `.dotx`: accepted as a template. |
| WRD-11 | ← | A field value (title, version, date, checkbox) is changed on the cover page, in a header or in a property in Word, while the front matter keeps the old one. | MD → DOCX records each filled field in the embedded metadata: its key, `source`, target, format, and what the generated document shows for it. DOCX → MD reads each field again, without the profile: a `cc:` control by tag or title (a control showing its placeholder is empty, a bound control is read from its text), a `prop:` property, the checked option of a `choice:` group. A `text:` value is found by the text around it. **Surrounding text:** the paragraph text before and after the value, as generated (`Version : ` before `1.2`); a candidate paragraph starts with the text before and ends with the text after, and the value is what sits between, trimmed. When the value fills its paragraph, the label `inspect` gives it stands instead: the cell above in the same grid column when the placeholder filled its cell and the row above held no placeholder, else the nearest non-empty cell on its left, else none; a candidate has the same label from the same side. Paragraphs of the generated body and of the TOC are never candidates. The record keeps the position of the value among the candidates of its part and their number: the same number means the same position; otherwise the only candidate is read, or a candidate that still shows the recorded text means no change. Anything else is not read back. A reading that differs from the recorded text wins: a date is parsed with the field format and `lang`, then the other languages Formwork writes, month and day names included, and every format it can write reads back (one without a day, such as `MM/yy`, as the first of the month); a weekday must be the weekday of the date it sits in, else the date does not parse; an author list is split with the separator it was joined with (FMT-06), as written when it holds letters (` and `), else without its spaces (`, ` also splits on `,`); a version is kept as written; an emptied value removes the key. For several occurrences, or several fields of one key, the first that differs wins. Each change warns with the key and both values; a field not read back (surroundings not found or ambiguous, control missing, none or several options checked, a date that does not parse) warns with the reason and keeps the embedded value. Disabled fields, the version table (`history`) and files without a record (1.0.0, plain mode) are not read back. A filled `text:` value that cannot be found again by its surroundings (e.g. a placeholder in the TOC) is left out of the record, with a warning at MD → DOCX. |

## FLD · Fields and TOC

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| FLD-01 | → | A new TOC field stays empty until Word updates it. `w:updateFields` triggers a Word prompt. | Pre-fill TOC entries from the headings. Page numbers are refreshed by the PDF engine or the user (F9). |
| FLD-02 | → | Agents write their own TOC (a list of links) and the template also has one. | `check` warns. Profile option to drop a leading link list titled "Table of contents" / "Sommaire". |
| FLD-03 | → | Page numbers and dates in headers and footers. | Template fields, never touched, except the page number paragraph that `page_numbers` adds, rewrites or removes (LAY-06 to LAY-08). |

## FTN · Footnotes

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| FTN-01 | → | A footnote that references itself, directly or through another footnote. | Cut the cycle at the repeated reference + warning. |
| FTN-02 | → | A footnote definition that is never referenced. | Dropped + warning. |

## PRF · Profiles

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| PRF-01 | — | A corrupt or unreadable file in the profile store. | Skip it + warning. The other profiles stay available. A package whose file name differs from its `id` is a corrupt entry too: `load` finds files by id, so `list` skips it. |
| PRF-02 | → | The profile's `output_name` uses a key with no value in the document (e.g. `{version}` without a version). | Name the output after the input file, unchanged, + warning. A name the pattern gives is cleaned unless `clean_file_names` is `false` (SPEC §12); one that comes out empty, or whose name or one of its values has no letter or digit once cleaned (`-V`), also gives the input name + warning. |
| PRF-03 | ⇄ | The language asked for (`--lang`, MCP `lang`, or the document's language for a family with several variants) has no variant in the profile family. | Use the family's `default_lang` variant + warning naming both languages. A family with one variant has no choice to make: the document's language alone does not warn. |
| PRF-04 | — | The default variant of a family is removed. | The first remaining variant becomes the default + warning naming both languages. The last variant cannot be removed. |
| PRF-05 | — | The preview images of a variant in a package cannot be read: a broken `previews.yaml`, a missing image, or a file that is not a PNG. | Leave that variant's previews out + warning; the profile stays usable, and a new render replaces them. At most 4 images per variant are read. |
| PRF-06 | — | A profile written by a later Formwork. With a later `format_version` than 3 it needs that Formwork. In format 2 or 3 it may hold keys or package files this version does not know, as Formwork 4.0 met the `theme:` keys and `theme/` files of 4.1. | Later format: `profile list` skips it + warning, a bundle import skips that package + warning and imports the others, and loading it fails with "needs a later Formwork". Format 2 or 3: unknown family and variant keys and unknown package files are kept through load, edit, save, import, export and template replace (SPEC §6.1); unknown keys inside a `theme` record are SMP-04. |
| PRF-07 | — | A package file this version does not know has an unsafe path (absolute, with a colon, `..`, `.`, an empty part or a backslash, or a name that cannot be decoded), or would take those files past 64 MB in all, e.g. a small entry that unpacks to gigabytes. | Leave it out + warning naming it; the size is checked before reading. The rest of the package loads. |
| PRF-08 | → | A language of the profile has no Word template: only the theme serves it (format 3, V4-D12). | A Word document from it is an error naming the profile and the language. Its PDF comes from the theme: when the conversion, the document or the variant asks for Word or LibreOffice, the PDF is still made from the theme + warning naming the engine. `auto`, or no engine, uses the theme silently. |
| PRF-09 | — | A variant option `pdf_engine: typst` (or `theme`), which Formwork 3.x and 4.0 saved from an edited mapping. A profile option cannot choose the theme PDF, and 4.0 refuses `theme` there. | On load: read as unset + warning naming the key and `theme: { pdf: default }`; the next save drops it. A new mapping (`profile save`, MCP `save_profile`) that sets it is an error. |

## TPL · Templates

Found in a real company template (`samples/`).

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| TPL-01 | → | Fields are plain placeholder text, not content controls (`TITRE`, `x.yz`, `JJ/MM/AAAA`). | `text:` targets. Match across runs, since Word may split a placeholder into several runs. An optional field without a value removes its placeholder (a label stays), silently. |
| TPL-02 | → | The same placeholder appears twice (`Prénom NOM et rôle` for owner and approver). | Occurrence index: `text:…#1`, `#2`. |
| TPL-03 | → | Placeholder inside a label (`Version : x.yz`). | Replace only the placeholder, keep the label and its formatting. |
| TPL-04 | → | Placeholders in headers and footers (`XX juin 2026`). | Search headers and footers too. |
| TPL-05 | → | Each placeholder uses its own date format (`JJ/MM/AAAA`, `MM/AA`, `XX juin 2026`). | Date format per field, guessed from the placeholder. Only a date-like placeholder is a date: digits or `JJ`, `MM`, `AAAA` with separators, or a day, a month name and a year; `[Nom du vérificateur]` is text. Month and day names follow the document `lang`, else the variant language (FMT-07). |
| TPL-06 | → | Legacy checkboxes: `AUTOTEXTLIST` fields showing `[ ]` / `[X]`. | `choice:` target. Change the displayed text, keep the field. |
| TPL-07 | → | The version history is a section of a larger table (signatures + history). | Find the header row anywhere in any table. Rows below it, up to the table end, are history rows. |
| TPL-08 | → | Sample rows in the version table (`1.00`, `1.01`). | Clone the first sample row's formatting, then remove all sample rows. |
| TPL-09 | → | Sample body content after the TOC (`Titre 1`, `Texte normal`), or a template with no TOC where the sample starts at the first heading. | `body.start: after-toc` removes the content after the TOC. `first-heading` keeps what is before the first `Heading 1` paragraph (built-in name or profile mapping) and removes the rest. `inspect` proposes it for a template with a `Heading 1` but no marker and no TOC. |
| TPL-10 | → | TOC with sample entries, inside a TOC content control. | Keep the control and field code, regenerate the entries. Keep the TOC depth (`\o "1-3"`), unless the layout's `toc_levels` sets one: it replaces the `\o` range, or is added to a field without one (a TOC built from `\t` styles then lists the outline levels too), and the `TOC n` styles of that depth the template lacks are added from the defaults. |
| TPL-11 | → | Headings are auto-numbered by the template. | See HDG-04. |
| TPL-12 | → | Core properties keep the template author's name, revision count and dates. | Reset `creator`, `lastModifiedBy`, `revision`, dates from front matter and current time. |
| TPL-13 | ⇄ | Custom XML parts from SharePoint (content type schema). | Keep them untouched. Add ours next to them. |
| TPL-14 | → | Template proofing language differs from the content (`en-US` vs French text). Word users set it on `Normal`, whose `w:lang` wins over the document defaults, so setting only the defaults leaves an English document French for the spell checker. | The document `lang`, else the language asked for the conversion (`--lang`, MCP `lang`), else the variant language when the template proofs in another one, goes in the document defaults and replaces the template's proofing language (the `w:lang` of `Normal`, else of the defaults) in every style that holds it, `Normal` first. A style in another language sets it on purpose and keeps it (code in English in a French template), and the code styles always keep theirs. A bare subtag takes the template's tag for that language (`en` → `en-GB`), else its usual region (`de` → `de-DE`; the EU languages, `nb`, `ja`, `zh` and `ar` have one): Word proofs no text in a bare `de`. A bare subtag with no known region leaves the template's language as it is + warning. |
| TPL-15 | → | Template tables use direct formatting, no table style. Lists have no `List Bullet` / `List Number` styles. | Profile `styles` picks the table style and list numbering. Missing styles come from Formwork defaults. Default code styles: `Code Char` has no shading (run shading fills the whole line height), `Code Block` lines share one box padded by borders in its fill color. A template with no `styles.xml` part gets one made of these defaults, with a warning: at `profile new`, when a profile is saved with a mapping (MCP `save_profile`, the app) and at conversion. |
| TPL-16 | → | The template's look comes from direct formatting on its sample paragraphs (fonts, colors, heading numbers), not from its styles. Generated headings come out unnumbered, in the wrong font. | Option `styles_from_samples` (default on): in the output, the first sample paragraph with text of each style, in the replaced body or the TOC entries, gives its direct paragraph and run properties to that style. A numbering is kept only if its `numId` exists, and never goes to the default paragraph style. TOC entries, of the template TOC and of a body TOC, show the heading numbers when their counters are decimal (or `isLgl`). Other formats wait for an F9 update in Word. A number is followed by a tab to a left tab stop past it, as Word writes it: the first-line start of the TOC style plus room for the number (440 twips for `1.`, 880 for `1.2.3.`). Without it the tab jumps to the right dot-leader stop, and the dots run between the number and the title until the TOC is updated. Exception, as in Word: no stop is added when the TOC style (along its `w:basedOn` chain) has a hanging indent or a left tab stop of its own, since that places the title; an added stop would put it elsewhere until the update. `inspect` names the styles it changes. |
| TPL-17 | → | Field and version rows have an `exact` height: a value on two lines touches the border. | Rows where Formwork writes a field value or a version row change from `exact` to `atLeast`, same value. Other rows keep their height. |
| TPL-18 | ⇄ | `after-toc` removes the template page break after the TOC with the sample content: the first heading shares the TOC page. | Option `page_break_after_toc` (default on): a page break starts the body when it comes right after the template TOC (only empty paragraphs between), and follows a body TOC. None is added when a page break, a section break or the style of the first body paragraph (`w:pageBreakBefore`) already starts a new page. A continuous section break starts none: its type is in the `w:sectPr` that ends the section after it. ← That break is not read back as `<!-- pagebreak -->`. A break before a paragraph whose style starts a new page is, since Formwork never adds it. |
| TPL-19 | → | A content control is bound to data (`w:dataBinding`: SharePoint column, custom XML part). Word shows the bound node, so a value written only into the control is replaced by the old node text on open. | Keep the binding and write the value into the bound node of its custom XML part (or the core properties) as well. Paths are absolute element paths with an optional position; nodes match by local name. When the store or node is not found, the binding is removed, with a warning. |
| TPL-20 | — | A variant gets a new template that lacks the place a field targets (a control, property, checkbox group or text gone). | The field becomes `disabled` and keeps its target + warning, so nothing is written to a wrong place and the mapping can be fixed. A `text:…#n` whose occurrence moved is found again by its surrounding text, as WRD-11 reads values back. Occurrences count as filling counts them: a text found only inside the longer `text:` target of an enabled field is lost. |

## LAY · Layout rules (V4)

Rules of a variant's `layout:` record and its `page_numbers:` settings, applied to the output at conversion (SPEC §6.1, §7).

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| LAY-01 | ⇄ | A page break written on each heading paragraph comes back as `<!-- pagebreak -->`: the reader turns a paragraph's `w:pageBreakBefore` into a page break. | → Heading page breaks and keep with next go on the heading styles of the output's `styles.xml`, never on the paragraphs Formwork writes. ← A style-level break is no block, and TPL-18 reads it from the styles. |
| LAY-02 | → | A style rule reaches template content in that style (a cover title in `Heading 1`), and the styles based on it. | Allowed (V4-D3): detection and `inspect` report those paragraphs; no warning at conversion. |
| LAY-03 | → | `w:basedOn` spreads a rule to derived styles (`Heading 2` based on `Heading 1`), and HDG-08 copies `Heading k` to the deeper levels. | Applied after style learning and the deep headings, base styles first: a heading style whose inherited value differs from the one its own rule asks for gets it explicitly (`w:val="0"` for off). A heading style the body uses but the template lacks is added first (TPL-15), so the rules reach it. |
| LAY-04 | → | LibreOffice ignores autofit on DOCX import and draws `w:gridCol` as written, so `w:tcW auto` alone leaves it equal columns. | `width: content`: `w:tblW` and every `w:tcW` are `auto` with `w:tblLayout autofit`, which Word fits itself, and the grid is estimated from the text for LibreOffice, at 150 twips a character plus 300, a picture at its own width. Each column has four widths: its longest body word, then with its longest header word, then with its whole header lines, then its longest line. The table takes the widest level that fits the text width and shares the rest towards the next one, the widest columns giving up room first. When even the body words do not fit (a URL, a long word, many columns), each column first keeps its words up to an equal share of the width, which 3.0 gave it, and the over-wide ones share what is left: no column is narrower than in 3.0 for words 3.0 kept whole. A span spreads what its columns lack evenly. Approximate without font metrics. An indented table keeps its `w:tblInd`. `page` writes the 3.0 table. |
| LAY-05 | → | A rule the template already follows. | No-op: when a style or the document defaults already give the value, itself or through `w:basedOn`, no element is written. Widow control is written unless the document defaults state it, since Word and the specification disagree on a missing value. Table rules always apply: the template's sample tables never reach the body. Page numbers: a setting equal to what the template's number already shows (on, format, position), or `enabled: false` without a number, writes nothing. |
| LAY-06 | → | The template's page number shares its paragraph with other content (`Acme ⇥ Page 3`, another field, a picture, a content control), or sits in a text box: rewriting or removing the paragraph would change or lose that content. | Never edited. A `page_numbers` setting that differs from it is not applied + warning naming the line's text (its own wording for a text box). Detection reports it as not `alone`, and the app explains it before conversion. |
| LAY-07 | → | A page number added to the footer also shows on the cover: the cover shares the body's section, or the body's section inherits or shares the cover section's footer. | Only the body section's numbered pages get it. Its different first page (`w:titlePg`) is respected. A footer another section also shows is copied, with its relationships, for the body section alone. The section after the body's, which would show the body's footer by inheritance, gets a reference to the footer it showed before. A cover in the body's first section (content, then a page break in the template or at the start of the body, such as a first heading that starts a page) gets `w:titlePg` and first-page copies of the default header and footer, without the number; a next section with its own first page keeps the first-page header and footer it showed. With even and odd footers, both get it. Numbering is not restarted: the first numbered page after a one-page cover shows 2. A template without section properties gets no change + warning, unless `enabled: false`. |
| LAY-08 | → | A template number with its own text (`Pg. 3 – Acme`) matches no format: a new format drops that text. | Replaced as asked + warning naming the old and the new text. A position change alone keeps the text. Detection reports it as `custom`, with its text. |

## HTM · Raw HTML

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| HTM-01 | → | HTML blocks (`<details>`, `<div>`…). | Text content kept + warning. Supported subset: `br u sub sup kbd`. `kbd` → `Code Char`. A `<table>` becomes a Word table (TBL-09): in it, other attributes and tags and nested tables are dropped + warning, their text kept. |
| HTM-02 | ⇄ | HTML comments. | Hidden text in Word, restored on return (`<!-- pagebreak -->` and `<!-- toc -->` excepted). |

## ENC · Encoding and platform

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| ENC-01 | ⇄ | BOM, encodings. | UTF-8 only. Strip the BOM on input. |
| ENC-02 | ⇄ | Line endings. | → CRLF lines read as LF lines: code blocks hold no CR, so a CRLF file gives the same document and its unchanged blocks come back byte for byte. ← Keep the original line endings when the source is known (CRLF when the embedded source has one), else LF. |
| ENC-03 | → | Tabs in list indentation. | A tab counts as 4 columns (CommonMark). |
| ENC-04 | ⇄ | macOS stores file names in Unicode NFD (`é` = `e` + accent). | Compare paths in NFC. |
| ENC-05 | → | Word for Mac is sandboxed. | Moved to PDF-01. |

## PDF · PDF export

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| PDF-01 | → | Word for Mac is sandboxed. Other apps cannot write in its container, and Word asks before it opens or writes a file elsewhere. | Copy the DOCX into `word-export` in the Formwork folder, the same folder for every export (Word accepts a grant for that exact folder only, not for a parent); Word opens it from a file reference and saves the PDF next to it, then Formwork moves the PDF out and empties the folder. Word shows its "Grant File Access" dialog for `word-export` on the first export only. A refused grant is Apple event error -1708: the error says to grant the access when Word asks again, then gives Word's own text. |
| PDF-02 | → | The first Word export on macOS shows the Automation prompt. A refusal is Apple event error -1743. | Error that names System Settings › Privacy & Security › Automation. |
| PDF-03 | → | Opening a DOCX does not update its fields: the pre-filled TOC (FLD-01) has no page numbers in the PDF. | Word: repaginate, update every field and TOC, repaginate again, then update the TOC page numbers before export. LibreOffice: a Basic macro in the private profile updates every index twice (the second pass sees the pages of the updated TOC), then exports. |
| PDF-04 | → | Two LibreOffice runs on one user profile clash: the second hands its work to the first, or fails. A run killed midway leaves its files. | Each run has its own profile (`-env:UserInstallation`) in a `formwork-pdf-<engine>-` temp folder, removed afterwards. One export at a time per engine, across processes: lock file `formwork-pdf-<engine>.lock` in the temp folder. Once it holds the lock, a run removes the folders a killed run of the same engine left. Word on macOS uses the fixed `word-export` folder instead (PDF-01): it is emptied at the start and the end of each export. |
| PDF-05 | → | An engine can hang on a broken file or a dialog, such as Word's first "Grant File Access". An export can also fail while Word is still starting, or before Word opens a document in a folder it has no access to yet. | Word alerts are off. Each export stops after 120 s: the engine and the processes it started are killed. The engine stays in Formwork's process group, so Ctrl-C stops it too. Word, after a timeout or a failure: Formwork's document is closed, and Word is quit if Formwork started it and no other document is open; a document Formwork did not open is never closed. A Word timeout says that Word may be waiting for access to the work folder; a document Word did not open says to grant that access. |
| PDF-06 | → | No PDF renderer comes with all three OSes. LibreOffice's PNG export draws its own layout, not the PDF Word made, and only page 1 from the command line. | Profile previews draw the exported PDF with `hayro`, a PDF renderer in pure Rust: the same images on every OS, nothing to install. |
| PDF-07 | → | Word for Mac writes some internal PDF links without a destination: a TOC entry or a link to a heading points to an object missing from the PDF, so clicking it does nothing and some readers (poppler) report a broken cross-reference. A document made in Word alone, exported the same way, shows it too. | Known Word defect: nothing to fix in Formwork. The PDF opens and prints normally. LibreOffice PDFs are not affected. |
| PDF-08 | → | Word for Mac reports a document's path without the `/private` of a resolved path: `/var/…` for `/private/var/…`, where the temp folder lies. A Formwork folder there, or behind a symlink that leads there, did not match: the export failed and Word kept the document open. | Formwork resolves the `word-export` path, and its scripts drop a leading `/private` from both paths before they compare them. |

## SMP · Theme output (V4)

The PDF made from a theme (through Typst) and the web page (`.html`) of a profile's theme part or of a built-in theme (`--theme`). Both are made from Markdown only.

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| SMP-01 | → | An HTML comment `<!-- … -->` in the Markdown (other than the markers `<!-- pagebreak -->` and `<!-- toc -->`). | PDF: dropped + one warning per document. Web page: kept as an HTML comment, no warning. |
| SMP-02 | → | A remote image (`http://`, `https://`): the file must work offline, and Formwork makes no network call (principle 9). | Not fetched, in both outputs: its alt text and a link to its address stand in its place + warning naming it. |
| SMP-03 | → | A font the theme names (`fonts`, or a base theme's) is neither shipped with Formwork nor, when allowed, installed. | The system fonts are read only when the theme names a family Formwork does not ship, and then only that family's faces. Still missing: the base theme's font of that role is used instead + warning naming both fonts, once per font and conversion. Web page that embeds its fonts: the page names the font first, then embeds the base theme's shipped font of that role, + the same warning; a role the page does not show (no code, no formula) gives none. |
| SMP-04 | — | A key of a `theme` record (the family's, or a variant's override) this version does not know: a later Formwork's setting, or a typo. | Kept as it is through load, edit and save, with no effect + warning naming it and the profile, each time the package is read. |
| SMP-05 | → | The document names a profile (front matter `profile:`) and a built-in theme is asked for: `--theme`, MCP `theme`, or the front matter `formwork: theme` when the request names no profile. | The built-in theme wins: the conversion uses no profile, its fields come from the front matter only + warning naming both. |
| SMP-06 | → | Text the user wrote looks like Typst code: `#read(…)`, `#import "@preview/…"`, `$…$`, a raw block, `<label>`, `@ref`, `//`, `--`, `...`, a URL. Typst would run it, download a package or change the text. | Every ASCII punctuation character of a text is escaped with `\`, and the line and paragraph separators U+2028 and U+2029 become spaces, so a text is always shown as written; a formula comes from the math converter, which escapes its text (MTH-02); code, links, picture paths and alt texts go into Typst strings. The compiler sees only the job's files, refuses every package and has no file access: a slip in the writer fails the PDF, it never reads the disk. |
| SMP-07 | → | The theme PDF is compiled in the CLI's `render-theme` helper, and the fonts of a web page are embedded by its `render-page` helper; either can be missing, of another Formwork version, crash or hang. | The client checks the protocol and version in the helper's first line; a missing, other-version, crashed or stopped helper fails the PDF with the reason; after 60 s the helper is killed. The failure follows D18: next to a written DOCX it is `pdf_error`, alone it is the conversion's error and nothing is written. Web page: the page is written whole, naming its fonts without carrying them, + warning with the reason. |
| SMP-08 | → | Text in a script the shipped fonts do not cover (CJK, Arabic, Devanagari, emoji…) would show as empty boxes. | The installed fonts are read for those characters only. Faces are tried in a fixed order, so that machines with the same fonts make the same PDF: broad families first (Noto, PingFang, Hiragino, Microsoft YaHei, Segoe UI, Apple Color Emoji…), then regular upright faces, then by family, file and face index; macOS's Last Resort font is never used. Still uncovered: one warning naming the scripts, and a few of the other characters as they are (symbols, emoji) or as `U+…` codes. |
| SMP-09 | → | Typst warns about something while laying out the theme PDF (other than a missing named font, SMP-03). | Its message is passed on as a warning; the PDF is written. |
| SMP-10 | → | Lists or quotes nested about 40 levels deep exceed Typst's show-rule depth (300 levels its parser depth). The DOCX handles them. | The theme PDF fails with Typst's message (D18). Thirty levels work. |
| SMP-11 | → | A link whose address could run code in the web page: a scheme other than `http`, `https`, `mailto`, `tel`, `ftp` and `file`, such as `javascript:` or `data:`. The page holds no script. | Web page: the link text is kept without the link + warning naming the scheme. Other links, relative ones and `#slug` included, are kept with their address escaped. |

## MTH · Math (V3)

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| MTH-01 | → | `$5 and $10` is not math. | Strict rules (pandoc's): no space after the opening `$`, none before the closing one, no digit after the closing one; `` $`…`$ `` is math too. On by default; the variant option `math: false` (or `formwork: math: false`) keeps `$` as text, as in 3.0. Known false positive: `from $10 to 20$`. |
| MTH-02 | ⇄ | LaTeX → Word equations covers only part of LaTeX. | `$…$` → `m:oMath`; `$$…$$` alone in its paragraph, or a ```` ```math ```` fence → `m:oMathPara` in its own body-style paragraph; `xmlns:m` on the part root. `\displaystyle` and `\textstyle` are dropped, and a display block with a top-level `\\` is wrapped in `gathered`, before conversion. `\genfrac` with a zero rule gives a fraction without bar, and `\limits` / `\nolimits` after an n-ary operator set its `m:limLoc`. Unsupported → the whole formula kept as a code span or a `latex` code block + warning naming it (first 40 characters) and its line; a hidden bookmark marks that code (`_FormworkMath<n>` around the span, or the code block's own `_FormworkCode<n>`), recorded with the formula. The metadata keeps every formula in document order, refused ones too: its LaTeX, whether it was refused, and the fingerprint of its equation, a canonical form that a Word save keeps (properties dropped, defaults filled in, the limits of an n-ary operator without `m:limLoc` beside an integral and above and below any other one, on/off values unified, runs merged, a function `m:func` as its name and argument side by side, math letters as letter + script, upright letters (`m:nor`, or `m:sty p` without an alphabet) tagged, other `m:sty` values ignored, `−` as `-`, an empty `m:sepChr` as the default, tracked deletions left out (also a structure whose `m:ctrlPr` Word marks deleted) and the content of any other element outside the `m` namespace kept, `w:t` and `w:sym` as text). Back from Word, the equations outside the TOC and code lines are aligned with the stored formulas by a common subsequence of their fingerprints, a pair with equal letter styles weighing 3 and one with other styles 1 (the fingerprint ignores bold: `\mathbf{F}` and `F` share one, so a bold swap does not cross them), and among equal weights the pairs nearest in relative position (the copy in the formula's place keeps it). Limit: above 4 million table cells (about 2,000 equations), the pairing is one forward walk, and a paste ahead unpairs what follows (no loss, the unpaired are converted). An aligned equation gives back its stored LaTeX, so that its block's source comes back byte for byte (SPEC §8), also after a copy and paste, a swap or an edit that matches a later equation. An equation with tracked changes counts as edited, and reads as accepted: a structure Word marks deleted is left out whole. Unpaired (edited or added in Word, or a 3.x file): converted to LaTeX, then checked (MTH-05). In a heading, the bold Word gives every equation of a bold paragraph is left out of the LaTeX. A display equation outside a heading or a table cell reads as a math block; in a heading or a cell, as inline math. A refused formula's code, unchanged and still inside its mark, reads back as the formula; other code with the same text stays code. In files written before the marks, a refused formula's code is found again by its text, in document order. The cached TOC entry of a heading holds its equation; Word's own TOC update flattens it (`E=mc2`), a Word limit. Theme PDF: the same formulas become Typst equations through the same converter, and a refused one stays code with the MTH-02 warning in the theme's wording. |
| MTH-03 | ← | Some Word equations cannot be read as LaTeX without loss (the converter refuses an element it does not know, an unknown accent or delimiter, text out of place). Word also copies heading equations into its TOC, and keeps some glyphs outside the runs' text, leaving out the defaults: brackets of `m:d` (`(`, `)`, `\|`), the operator of `m:nary` (`∫`), the sign of `m:rad`, the accent of `m:acc` (U+0302), the character of `m:groupChr` (`⏟`), the line of `m:bar` (below). | Those equations, and any equation in a code line (which holds text only), are kept as plain text: the text of their runs in order, with brackets, operators, `√`, accents, group characters and bars written back (defaults included; accents and bars as combining characters), `/` between the parts of a fraction, a space between matrix cells and `; ` between matrix and equation-array rows. An inline equation as a code span, display equations as a `math` code block with one line per equation, or a code span where only inlines fit (heading, table cell). One warning per document, with the count and the first equation. TOC copies are skipped. |
| MTH-04 | → | A field cannot hold a Word equation: the title taken from a `# H1` (HDG-05), or a front matter value with math in it. | The formula stays LaTeX text, `$` included, + warning naming the field or the title. |
| MTH-05 | ← | An equation edited or made in Word has no stored LaTeX, and reading OMML back as LaTeX can lose or change content (an operator, a script, the place of limits). | Its LaTeX is converted to an equation again and the two fingerprints compared (MTH-02). Equal: the LaTeX is used silently. Different: it is used anyway, with a warning that names the equation's Word text and the LaTeX, so that nothing changes silently. Reader rules that keep the check equal: upright runs as `\sin`, `\mathrm{…}` or `\text{…}`, a space in a math run as `\text{ }`, an equation array as `gathered` (`aligned` with Word's `&` marks), a fraction without bar as `\genfrac{}{}{0pt}{}{…}{…}` (in parentheses `\binom`), limits an n-ary operator has away from its default place as `\limits` or `\nolimits`, a `w:sym` as its character (a symbol-font one is refused), an n-ary base of more than one atom braced, a limit under a base that is no limit function as `\underset`. |

## MER · Mermaid (V4)

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| MER-01 | ⇄ | Word only shows the picture of a diagram. | → A ```` ```mermaid ```` fence becomes a picture in its own body-style paragraph: the SVG (IMG-04) with a PNG fallback drawn from it at ×2, native size at 96 DPI, capped to the text width (IMG-02) and to the text height of the page. Alt text: the diagram's `accDescr`, else its `accTitle`, else "Mermaid diagram (<type>)" in the variant's language (English or French); `accTitle` is also the picture's title. Identical diagrams embed one part (IMG-07). The source is never typeset (TYP). The metadata records each drawn diagram in document order: its source, as written between the fences, and the SHA-256 of its SVG part, which Word and LibreOffice saves keep byte for byte (never the PNG, the part name or the rId, which they change). Off with the variant option `mermaid: false` (or `formwork: mermaid: false`): the fence stays a code block, as in 3.x, with no warning. ← A picture whose SVG part has the hash of an unused entry reads back as that fence, entries taken in order, so duplicates pair in order; source reuse then gives its text back byte for byte (SPEC §8). Resized in Word: the same bytes, so unchanged; the size is dropped (IMG-02). Cropped: unchanged, with a warning that names the diagram by its first line and says the crop is lost. Changed Picture or edited SVG: a new hash, so an image in `<name>_assets/` (IMG-04). Converted to shapes: IMG-09. Each entry no picture matched (changed or removed in Word) gets one warning with the diagram's first line: its source is dropped. Plain mode: an image. A picture next to text in its paragraph, or in a table cell or heading: an image, with a warning that its source is dropped. |
| MER-02 | → | A diagram can fail to draw: a syntax error, an unknown type, a size over the renderer's budget, a 2 s deadline, a missing helper or one of another Formwork version. A drawn diagram can also be too large for the page. | Each failure keeps the fence as a code block with its `mermaid` language + one warning naming the diagram (its number in the document and its first line) and the reason; the renderer's own error picture is never embedded. All the diagrams of a document are drawn in one call to the helper. A budget is told by its words before a syntax error, as merman reports some budgets (`maxEdges`) as parse errors and others as `resource limit … exceeded`. `formwork check` and MCP `check_markdown` draw them too, with outlined text, and report the same failures at the line of each fence, writing nothing. A diagram scaled down to fit the page whose text falls below about 7 pt (Mermaid's 16 px text at the scale used) gets a warning with the size. Known gap: a Gantt chart draws its labels smaller than 16 px and at a fixed 800 px width, so on A4 portrait its labels come out at about 6 pt with no warning. |
| MER-03 | → | The diagram text should use the template's body font, which the readers have; a font file can be missing, unreadable or forbid embedding. | The body font is the profile's body style font along its `basedOn` chain, then the document defaults, then the theme minor font. Its regular and bold files are looked up among the system fonts (and, on macOS, the fonts bundled with Word): single-font files or the first face of a collection. Found and embeddable: real SVG text in that family. Otherwise the text is drawn as outlines of the bundled Liberation Sans, with one warning per conversion that says why: the template names no body font, the font is not installed, or it is installed with no usable regular face (an italic-only family, or a collection whose first face is bold); and one warning per diagram for each note of the renderer (a file it could not use, a bold file left out). |
