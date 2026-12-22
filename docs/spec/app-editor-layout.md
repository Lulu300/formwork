# 14. Desktop app: editor, Layout and bake

The layout rules of the language shown ([§6.1](profile-layout.md)), each "As the template" until set. To turn the layout off for one conversion, use the [work screen](app-convert.md#options-for-this-conversion).

## Rows

- **What the template does.** Each row shows it, from the [layout report](template-layout.md), with the style named as Word shows it in the interface language (`heading 1` is "Titre 1" in French). The table width and split rows read the table style alone, so "Template: …" is what "As the template" writes (LAY-09).
- **No effect.** A choice equal to the template's setting is marked "no effect" and stays usable. The table rules never are, since Formwork writes its own tables.
- **Apply these rules** maps `enabled`. Off, the rows keep their values but are disabled under a note, and none is marked "no effect". The page break after the TOC, the filling of page numbers and the proofing language are options and stay usable.
- **Outside the body.** A heading page break rule that reaches a paragraph outside the body, such as a cover title, warns under its row (LAY-02): a level "Yes" checks, or a template break that "Yes" or "No" removes.
- **Lengths** show and are typed in centimetres, with the decimal sign of the interface language, step 0.05. A length stored in another unit shows converted and is stored in `cm` only once changed.

| Row | Choices besides "As the template" |
|---|---|
| Table width | Fit to content, Full width. A note says that LibreOffice follows an estimate |
| Rows split across pages | Yes, No |
| Cell padding | Horizontal and vertical lengths, 0 to 2 cm |
| Default borders | Grid, Horizontal lines. When the table style draws borders, one line says that the rule does nothing |
| Images: maximum width, alignment, captions | 100 % or 10 to 100 %; left, center, right; Yes, with a sample in the variant's language |
| Body text: first-line indent, justify, line spacing | 0 to 5 cm; Yes, No; 1, 1.15, 1.5, 2 or another from 1 to 3. One line says that they go on a style of their own, `Formwork Body`, so the cover and the tables keep theirs (LAY-17) |
| Page break before headings | "Yes" checks the levels 1–6, starting from those the template already breaks before; No |
| Page break after headings | "Yes" checks the levels 1–6, starting from level 1 |
| Heading numbering | Yes, No. "No" on a numbered template says that manual numbers then stay in the text. "Yes" on a template without numbers says that Formwork adds `1.`, `1.1.`… (LAY-18) |
| Keep with next, widow control | Yes, No |
| TOC levels | 1 to 9 |
| Page break after the TOC (`options.page_break_after_toc`) | No writes `false`. The first choice reads "As the template (page break)" |
| Fill page numbers when Word opens the file (`options.toc_update_on_open`) | Yes writes `true` (FLD-01) |
| One proofing language (`align_proofing`) | Yes writes `true`. One line says that Word then checks every style in the variant's language, except code and styles never checked |

For a rule that no template can carry (page break after headings, captions, the two last options), the first choice reads "As the template (nothing changes)" and stores nothing.

**Page numbers** (`page_numbers`), under "Apply these rules": whether the pages show a number (Yes, No) and, unless No, its format (the three formats as they read in the variant's language) and its position. Each shows the template's value. A custom text and a number that shares its line are explained in one line. "Yes" on a template without a number says what it adds.

## Bake into the template

"Bake into the template…" opens a window from the dry run of the [bake](template-bake.md), for the rules as edited.

- **Rules it can bake.** Each has a ticked box with its template changes, and says whether it leaves the profile. Unticked, it stays as it is. When it writes into the table style, one line says that the template's own tables that use the style change too (LAY-09).
- **Rules that stay** in the profile are listed with their reason.
- **Unsaved changes.** The window says that it takes the rules as edited and, when the profile has other unsaved changes, that it does not see them yet, with a button that saves the profile and reads the template again.
- **Disabled "Bake"**: a line says why: nothing ticked, no rule the template can carry, no rule set, or the rules turned off.
- **Warnings** of the dry run show under their row (LAY-06 to LAY-08 under the page numbers), and the page break row repeats the cover note (LAY-02).
- **Languages.** The styles in another language each have an empty box, with the styles that follow them and those that keep their language. Ticking a style switches its spell-checking to the variant's language in the template (V4-D4).
- **Copy.** "Save a copy of the current template", on by default, asks where to save it before the bake is taken.
- **Export the fixed template…** writes the baked template to a file at once and changes nothing else.

The bake is a draft, made at Save before the profile is saved, and the variant's rules show what it leaves in the profile. Reopened before Save, the window starts from the pending bake, and confirming again replaces it with the merged one.

Replacing the template, removing the language or turning the rules off drops a pending bake, with a message. The variant gets back the rules the bake had taken out. With the rules turned off, the window bakes no rule and offers only the languages, and the rules stay off.
