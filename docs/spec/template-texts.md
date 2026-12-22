# 10. Templates: fixed texts and copies

## Template texts

TPL-31 to TPL-35. The *fixed texts* of a variant's Word template are the lines it shows as they are in every document: the paragraphs of the cover (before the body start), of the title of the template's TOC, of the header row of the version table, and of every header and footer, that hold text no field fills. They never include the body (from the body start on, the body marker included), the TOC entries, the version table's sample rows, or text inside a content control, except the title paragraphs of a TOC control (Word's `Table of Contents` gallery) before its field.

**One line per paragraph**, listed with its `id`, `part` (`cover`, `toc`, `version_table`, `header`, `footer`), `text`, `original`, `style` (the paragraph style's `w:name`) and, when editing it also renames a place of the profile (TPL-35), `renames`: `version_table.header`, or `choice:<key>` for the label of a checkbox group or the label after a box. The listing finds the group's field as an edit does (the field the group is marked with, else the one whose `choice:` target is its label), so every entry point says the same.

- The text joins the text of the runs (TPL-31), a tab as `\t` and a line break as `\n`. A brace of the text itself is doubled (`{{`).
- A paragraph whose text is only tokens and spaces is not listed. A text box's paragraphs are listed after the paragraph that anchors it (TPL-33). A paragraph with tracked changes is listed with its changes accepted (TPL-34).
- Every item that is not plain text shows as a token (TPL-32):

| Token | Item |
|---|---|
| `{<key>}` | A field place: a mark, a content control, a `text:` target or a displayed property of a field of the variant, disabled ones included |
| `{PAGE}`, `{NUMPAGES}`… | Another Word field, by its type |
| `{control}`, `{checkbox}` | Another content control, a checkbox. In a checkbox group, the boxes are tokens, and the group's label and the label after each box are text |
| `{picture}`, `{equation}` | A picture, a chart or a shape; an equation |
| `{note}` | A footnote or comment reference |
| `{break}`, `{tab}` | A page or column break; an absolute tab (`w:ptab`) |
| `{symbol}` | Any other run item, such as `w:sym` |

**Ids** are `<part>:<n>`: the part is `document`, `header<k>` or `footer<k>` (numbered from 1 as TPL-22 counts them), and `n` the rank of the paragraph among every paragraph of that part in document order, from 0, those in tables, controls and text boxes included (the DrawingML copy of a text box, never its VML fallback). An edit never adds or removes a paragraph, so the ids stay the same across edits, markings and bakes. A replace or a copy gives new ones.

**Original.** The text of the paragraph with the same id in the variant's original, with Word fields and controls as tokens; the template itself when the variant has none; `null` when the original has no such paragraph. The first edit of a variant without an original keeps its template as it is as the original, as the first marking does.

**Edit.** An edit gives new texts by id. An unknown id, or a text that does not keep the tokens of its line, each once and in the same order, is an error naming the id, and nothing is saved (TPL-32).

- Between two tokens, the new text replaces the runs of the old one and takes the look (`w:rPr`) of its first text run, else of the nearest text run before it in the paragraph, else of the paragraph mark (TPL-31). `\t` and `\n` become `w:tab` and `w:br`. A text equal to the current one writes nothing. Fields, controls, marks, bookmarks (moved to the edges of the text they were in), pictures and the paragraph properties stay.
- A new text that holds the text of a `text:` target of the variant is an error, since it would add a place to that field.
- A text that names a place carries the profile with it in the same save (TPL-35): a cell of the version table's header row changes `version_table.header`, the label a `choice:` target names changes the target, and the label after a box renames that option (its default and aliases follow, and the old label becomes an alias).
- The edit writes the variant's template, the marked copy; the original stays. It is not pending (TPL-23), since the fields and the body start cannot change. The previews become stale. A dry run gives the texts as they would be, with the warnings.

`formwork-core` holds the records and the token functions (`template_text`), `formwork-docx` and `formwork-ops` list and edit the texts.

## Copying a template from another language

TPL-36. An existing language with a Word template takes the Word template of another language of the profile (`profile template copy <id> --from <lang> [--lang <lang>]`, MCP `copy_template`, the app): the usual way to translate a template, before editing its texts.

- It is a [replace](template-replace.md) with the source's marked copy, found by its `formwork:` tags, so a field of the same key in both languages is found, and the others matched at the same position (TPL-22) or lost (TPL-20). The replace's report and check follow, and it stays pending until accepted or restored (TPL-23). A dry run saves nothing.
- The target gets the source's original as its own (the source's template when it has none), so the texts show the source language alongside.
- It keeps the target's own settings: its fields (keys, labels, states, defaults, options and their aliases, as the replace leaves them), body start, styles, options, typography, layout, page numbers, `align_proofing` and theme override. The version table follows the copied template.
- The marks then take the target's labels, date formats and list items (TPL-29), so the date pickers and lists of the copy show the target language.
- **Warnings**: one TPL-36 naming how many fixed texts are the same as in the source language, so they read as untranslated; the styles proofed in another language (TPL-14), and the date controls in another language at conversion (TPL-26).
- **Errors**: a source without a Word template, a target without one (it takes its first template by `profile variant add --copy` or a replace), or a source that is the target.
