## LST · Lists

| ID | Dir | Pitfall | Rule |
|---|---|---|---|
| LST-01 | → | Without a new numbering instance, the second list continues counting from the first. | One `w:num` per Markdown list, with a start override. |
| LST-02 | ⇄ | Ordered list starting at `3.`. | Set the start value. Read it back. |
| LST-03 | ⇄ | Nesting depth. | Indentation ↔ `ilvl`. Word max 9 levels. → A template list that defines fewer levels gets the missing ones from the default numbering, so a deep item keeps its indent and marker. |
| LST-04 | ⇄ | Items with several paragraphs or a code block, a table or a heading. | → continuation paragraphs indented, no number. ← detect by indentation and re-indent. A table or a heading of a list item reads back after its item, the later items as another list: unchanged, source reuse restores the list as written, whichever item held them; else they stay after their item + warning. → An item that starts with another block than a paragraph begins with an empty numbered paragraph. ← With metadata, that paragraph is the item, so a code block or a sublist stays in it, and an item that starts with a heading or a table reads back empty (`-`) before them. In files before 4.4 it was dropped and such a heading or table came back before the list: it comes back once, there, + warning. |
| LST-05 | ⇄ | Loose or tight list. | ← Tight, unless an item holds several blocks. → The theme PDF keeps a list tight when each item is one paragraph, or one paragraph and a sublist. |
| LST-06 | ⇄ | Task lists `- [ ]` / `- [x]`. | Word checkbox content control (`w14:checkbox`) at item start, so it can be clicked; the parts that hold one declare `w14` and list it in `mc:Ignorable`. ← the state comes from `w14:checked`. A plain ☐ / ☑ / ☒ glyph at item start is still read as a task marker, also in a quote of a list item (QUO-02). ← An item that starts with another block than a paragraph is written `- [ ]`, a blank line, then the block. → The web page drops the bullets only of a list whose items are all tasks; the theme PDF splits a mixed list into runs of tasks and of bullets, so each item shows one marker. |
| LST-07 | ← | Fake lists typed by hand ("- ", "• ", "1) " without numbering). | Plain mode only (WRD-09): convert to list items (heuristic, warning). With metadata, Formwork wrote the lists, so such paragraphs stay text. |
| LST-08 | ← | Bullet and number mixed at the same level. | Split into separate lists. |
| LST-09 | ← | An ordered list only interrupts a paragraph if it starts at 1. | Always put a blank line before a list. |
| LST-10 | ← | Two adjacent lists of the same type merge into one. | Put `<!-- -->` between them. |
