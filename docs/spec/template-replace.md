# 10. Templates: replacing a template

A variant gets a new template with a report: each field is **found**, **matched** or **lost**, and the **new** fields are the [suggested fields](template-fields.md#template-places) of the new template. A dry run reports and checks without saving, and without the TPL-20 and TPL-22 warnings, which its report holds. The new template gets the styles it lacks (TPL-15).

## Found

A field is found when the new template has its target.

- A `text:…#n` whose occurrence moved is found again by its surroundings, the WRD-11 way: the paragraph text around it, else its label, in the same kind of part. Among the occurrences with those surroundings, it is the one at the same rank when both templates have as many, else the only one.
- A `prop:` target is also found when the new template defines the property.
- Texts count as filling counts them: where `text:` targets overlap (`JJ/MM/AA` within `JJ/MM/AAAA`), the longer target of an enabled field takes the text, so a field whose text the new template has only inside such a longer text is lost.

## Matched at the same position

TPL-22, for a template that is the same document with other texts, such as a translation. A `text:`, `choice:` or drop-down `cc:` target the new template lacks is looked for:

- in the same kind of part (the cover, the n-th header, the n-th footer);
- at the paragraph of the same rank among those outside tables, or in the same table (its rank in the part), row and cell at the same rank among the paragraphs of the cell, with the same paragraph style. Only the paragraphs detection scans count;
- as a text of the same kind (title, version, date, name, `[…]`, `{{…}}`, `XXX`, any other text, the last only in a table cell, since one paragraph more before it would shift it onto a neighbour), or as a checkbox group or drop-down list with as many options, whose first box (or the list) is there, either kind for the other, that no target found so far reaches.

With exactly one such place for each place of the target, the field takes that place (a text found at every occurrence of one new text takes it without `#n`) + warning naming both targets. A place whose target is the field's own is found, not matched. The field keeps its key, label, state and default. A date takes the format detection gives its new text, unless it is shown as free text (an empty format). A checkbox group or drop-down list takes the new options in order, its fixed default the option at the same position, and its old options become [`option_aliases`](profile-fields.md#option-aliases) of the new ones.

## Lost, and the version table

Lost fields become `disabled` and keep their target + warning (TPL-20). The version table follows the new template when detection finds one there with another header: its header, columns and the date format of its sample rows. The row order stays.

## Marks

The new file becomes the variant's original, its copy is [marked](template-marks.md), and the report lists the fields marked (`marked`).

- When the old template is marked and the new one has no marks of its own, the old marks count as the sample texts they show (a text shown by several marks is numbered `#n` in the order of the marks). Those texts are paired with the new template as above, and the new copy gets the same tags at the matched places. A lost field keeps its mark as target and becomes `disabled`.
- When the new file carries `formwork:` tags, it is used as it is and found by tag, the fields it does not reach being matched by position.

## Check

TPL-23. A replace, its dry run included, then checks the new template without Word or LibreOffice. `profile template check` runs the same check at any time. Each problem names its pitfall ID and the fix the app offers, if any:

1. where the body starts (TPL-21; fix: change where the body starts);
2. the place of each field and the fields the replace disabled (TPL-20; fix: place the field again);
3. a test conversion of the sample document a preview draws, which fills every field and the version table, and the result read back to Markdown and compared with it. A field or the version table not written or not read back (TPL-01, TPL-06, TPL-07, WRD-09, WRD-11), a failed conversion and the first line that comes back otherwise (TPL-23) are problems.

A field has one problem at most. The check also says whether the preview can be rendered (the test conversion worked) and lists the matched fields.

The previous state stays [pending](profile-store.md#pending-templates) until the user **accepts** the new template, which deletes it, or **restores** it, which puts back the template, fields, settings and original exactly as they were, byte for byte. A dry run keeps nothing.

## Associating a field by hand

In the app, a suggested field offers to move a disabled field of the variant, or another field of the same kind, to its place instead of adding a new one. The field takes the place as a match would. A checkbox group maps its options by position when both have as many; otherwise it takes the new options and says so.
