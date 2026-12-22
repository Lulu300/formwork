# 10. Templates: detecting fields and places

| Topic | Page |
|---|---|
| Detection, keys, places a field can target | This page |
| Filling controls, bound copies, linked properties, `IF` and `STYLEREF` results | [template-fill.md](template-fill.md) |
| Marks in the template, export | [template-marks.md](template-marks.md) |
| Replacing a template, matching fields, the check | [template-replace.md](template-replace.md) |
| Fixed texts of a template, copy from another language | [template-texts.md](template-texts.md) |
| Layout report: what a template already does | [template-layout.md](template-layout.md) |
| Baking the layout rules into the template | [template-bake.md](template-bake.md) |
| Version bump, version table | [version-history.md](version-history.md) |

## Detection

`formwork inspect template.docx`, most reliable first:

1. **Content controls** (tag, title, placeholder text). A tag `formwork:<key>` gives the key `<key>` (TPL-27). Word's settings become the field's: the title (`w:alias`) its `label`, unless it only names a reserved key (`Title` or `Titre` on `title`, which the app names in the user's language); a date picker's format its `format`, mapped from Word to LDML (`M/d/yyyy` stays, `dddd d MMMM yyyy` gives `EEEE d MMMM yyyy`; TPL-26; time letters stay text + FMT-07 warning); the items of a drop-down list or combo box its `options` (TPL-25). A repeating section, or a control holding other controls, is no field + warning (TPL-24). A control around checkboxes marks their group (step 4).
2. **Document properties**, and the fields that display them.
3. **Placeholder text**, in body, headers and footers, outside tagged controls: see below.
4. **Checkbox groups**: `[ ]` / `[X]` or checkbox content controls next to a label. A group marked `formwork:<key>`, by a control around its boxes or on each box, takes the key `<key>` and the mark's title as its label (TPL-27).
5. **Version table**: a header row that looks like version / date / author / changes, in English or French, alone or inside a larger table. Sample rows below it give the row formatting and are removed. They may sit in a Word repeating section, one item per row (TPL-37). The date format comes from a date picker in the first sample row (its `w:dateFormat`, mapped as in step 1), else from the sample date text.
6. **Body start**: a body marker (also a paragraph holding the `formwork:body` control), else the TOC, else the first `Heading 1` paragraph. A template with none of them is proposed `replace-all`.
7. **Style learning**: for each style, the direct formatting of its first sample paragraph with text (replaced body and TOC entries), which `styles_from_samples` moves into the style at conversion. A numbering is kept only if it exists, and never goes to the default paragraph style. `inspect` names those styles in one TPL-16 warning. TOC entries of numbered headings show their numbers when the counters are decimal (or `isLgl`), with a tab to a left tab stop past the number, as Word writes them, unless the TOC style has a hanging indent or a left tab stop of its own, which places the title. A body TOC does the same. Other number formats wait for an F9 update in Word.

Detected fields are proposed as a mapping. In the app, the user confirms or edits it. Agents can write it directly via MCP. Any field can be `required`, optional or `disabled`.

**Placeholders of step 3.** `{{formwork:key}}` (key `key`; `{{key}}` is still read), `[Text in brackets]`, `XXX`, `TITRE`/`TITLE`, `x.yz`, `JJ/MM/AAAA`, `MM/AA`, `YYYY-MM-DD`, `YYYY-MM`, `XX juin AAAA`, `JJ mois AAAA`, `DD Month YYYY` (a date with the month in words, `dd MMMM yyyy`; any case for `mois` and `month`), `Prénom NOM`, `First Name LAST NAME`, `First name Last name`.

- A name placeholder includes a following `et rôle`, `et fonction`, `et titre`, `and role`, `and title` or `and position` (the English word may start with a capital). A name without a label gets the key `name`.
- Each date placeholder is its own field.
- **Label.** The key comes from the label on the same line, else the cell on the left. A placeholder that fills its table cell takes the cell above it in the same grid column instead, when that cell has text, does not span the table, and its row has no placeholder (signature columns). It does not in a label/value block, where the cell on its left is a label (text, no placeholder) and the cell above is in the paragraph style of the placeholder's cell, the value of the row above.
- A field keyed by its label keeps it as its `label`, as written (`Date d’applicabilité`), unless the key is reserved or drops words of it (`est la propriété d’` gives `propriete` and no label).

## Keys

Keys come from the tag, property name or label: lower-case ASCII words joined with `-`, accents removed. Profile ids use the same rules.

- French elided articles are dropped (`d'`, `l'`, `qu'`, `n'`, `s'`, `c'`, `j'`, `m'`, `t'`, straight or curly apostrophe), and a parenthesised plural joins its word (`Approbateur(s)` → `approbateurs`).
- Stop words are trimmed at the start and the end only (`le la les l de du des d un une et est sont the a an of and is are`): `Date d'applicabilité` → `date-applicabilite`, `est la propriété d'` → `propriete`, `Propriétaire du document` stays `proprietaire-du-document`. A label made only of stop words keeps them all.
- Known labels map to reserved keys (`Titre` → `title`). Two fields with the same key become `key`, `key-2`…, both reading `key`.

## Template places

The places a field can target, in the parts detection scans (the cover before the body start, without the version table samples; headers; footers):

- content controls with a tag or title (but those of TPL-24 and those around checkboxes);
- properties shown by a field, and checkbox groups;
- the placeholders of step 3 outside tagged controls (block-level or inline);
- every other non-empty paragraph text of at most 60 characters ("Diffusion restreinte"), except in the TOC and in paragraphs holding a field, a checkbox or a content control.

Each place has its target, kind (`control`, `property`, `choice`, `placeholder`, `text`), part (`cover`, `header`, `footer`), occurrence among identical texts (counted as `text:…#n` counts them, so a repeated text gets `#n`), the label detection gives it (in the header row of the version table, its own cell text), whether detection proposes it, and `drop_down`, written only when true, for a Word drop-down list, which holds one value (TPL-41). For an installed variant, each place also names the fields whose target reaches it (`used_by`): the same target, or a `text:` target without `#n`.

**Suggested fields** are the fields detection proposes for a variant's template that reach no place a field already uses. A suggestion whose key a field of the variant already has takes the next free key (`date-2`, reading `date`).
