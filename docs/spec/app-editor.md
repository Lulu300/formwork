# 14. Desktop app: profile editor

| Section | Page |
|---|---|
| General: identity, output files, languages and their templates | This page |
| Fields | [app-editor-fields.md](app-editor-fields.md) |
| Typography, Advanced | [app-editor-typography.md](app-editor-typography.md) |
| Layout, page numbers, bake | [app-editor-layout.md](app-editor-layout.md) |
| Appearance, theme texts and words | [app-editor-theme.md](app-editor-theme.md) |

## Header, draft and preview

- **Header.** Back, path, Cancel and Save. The subtitle says what the profile produces: organization, kind, "Word", "Theme" or "Word and theme", and the languages, e.g. "Acme · Report · Word and theme · FR, EN". It hides below 1100 px.
- **Draft.** Name, organization, kind (suggested from the values in use), output file name pattern with its live example (clean names applied), default language, fields, typography, options, layout, theme look and texts, and a bake are a draft until Save. Leaving with changes lists them and asks.
- **At once.** Adding or removing a language, replacing or copying a template, editing template texts, adding or removing the theme, and setting a logo or custom file change the installed profile at once.
- **Preview column.** The template preview of the language shown: pages, thumbnails, and "Open in Word", which opens a copy of the template from `cache/templates/` in the Formwork folder.
- **Which preview.** Layout always shows the Word preview, Appearance the theme's. General, Fields and a linked Typography have a Word / Theme switch. An unlinked Typography shows the part its control selects, without the switch. Layout and the Word preview list only the languages with a Word template.

## Language cards

One card per language, under one hint that depends on what the profile produces. Every row of every card uses the same five columns: label (64 px, 50 below 1100 px), info, two buttons of equal width (128 px, 118 px), "⋯" (30 px).

- **Header**: language code, the language's name in the interface language, "Default" or "Set as default", "⋯" (Remove the variant…).
- **WORD**: the template, "Open in Word", "Replace…", "⋯" with Template texts…, Copy the {lang} template… (one entry per other language with a Word template), Check the template, Mark fields, Export the template (or its marked and original copies), and Body start…, a small window that sets where the body starts: at the body marker, after the table of contents, at the first Heading 1, or in place of the whole template. The body start is a draft until Save.
- **WORD without a template**: "No Word template" and "Add a Word template…", which gives the language its first template through the replace window and lists the fields it has no place for (they become disabled). A new profile is saved first.
- **THEME**: the state of the language's texts and words ("Texts: 3/5, 2 as FR · Words: built in, 2 changed"; "Words: English (SMP-19)" for a language without built-in words), "Texts…" and "Theme words…", which open Appearance and the words window on that language, and "⋯" (Reset the texts; Copy from FR…, which gives the language the default language's texts as its own, after asking when it has texts of its own).
- **Without a theme**, one dashed "No theme · Add a theme…" follows the cards. It picks the base in the gallery and saves the theme at once.

**Add a language.** The new language copies the language shown in the editor, not the default one.

- **Without a theme**, the button asks for a Word template file. The fields copied then follow that template, as in a [replace](template-replace.md).
- **With a theme**, a window offers to copy the template of the language shown, to choose a Word template, or "No Word template" (saved at once). The window says what the theme words are in that language: built in (to review) or none, with SMP-19. The switch "Open the theme words after adding" opens the words window once added. The new language takes no texts or words from the language it copies: its texts follow the default language until translated.

## Replace and check a template

"Replace…" shows the fields found, lost (disabled) and new (suggested) before it applies. Then a panel above the section shows the check ([§10](template-replace.md#check)): each problem with its ID and a button to its fix, the fields matched at the same position with Undo, then "Keep the new template" and "Go back to the previous template".

| Problem | Fix |
|---|---|
| Field without a place | "Replace the field" opens the field in Fields |
| Body start not found | "Change where the body starts" opens its window for that language |
| Styles proofed in another language (`TPL-14.other-languages`) | "Check every style in {language}" turns "One proofing language" on in the draft |
| Broken SharePoint properties part (TPL-39) | "Repair" repairs the stored template at once and checks again |

- The user may leave first: the next visit of the editor shows the pending check again, with both choices, and the matches without Undo. Saving a fix checks the template again.
- **Check at any time (TPL-23)**, for an installed profile. "Check the template" runs `check_template` on the stored template, not the draft, and shows the same panel, titled "Check of the {lang} template". "Keep" and "Go back" show only while a replace is pending; otherwise the panel has a close button. A check of the language already shown is refreshed in place and keeps its matched fields. A check of another language replaces the panel, and a pending replace shows again on the next visit. The check writes nothing, and a failure shows as a message.

## Copy a template from another language

"Copy the {lang} template…" asks first: the target's Word template is replaced, and its fields, layout and typography are kept. Its result shows as a replace does. The TPL-36 warning has a button that opens the template texts of that language ([§10](template-texts.md#copying-a-template-from-another-language)).

## Template texts window

One language's fixed texts ([§10](template-texts.md)), for a language with a Word template, with a search and "Changed only". They come in groups by part (cover, table of contents, version table, header 1…, footer 1…), one row per line.

- On the left the original, read-only and muted. It has no language label, since the app does not guess which language a copy came from. On the right the current text, whose tokens are chips that cannot be removed or moved (`{PAGE}` reads "Page no.", a field its label).
- A changed row has a button back to the original, offered only when the original has the same tokens.
- A row that the listing flags with `renames` says what follows it (TPL-35). The app works out nothing itself.
- "Apply" runs the edit at once, shows its warnings under their rows (TPL-31, TPL-33, TPL-34) and marks the previews stale.
