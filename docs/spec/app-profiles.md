# 14. Desktop app: profile list, import and new profile

[Profile editor](app-editor.md) covers what happens inside a profile.

## Names of the parts

A profile holds "Word templates" (one per language), a "Theme", or both, with the chips `Word`, `Theme`, `Word + Theme`. The theme settings are the editor section "Appearance"; the Word layout is "Layout". With both parts, the editor's rail groups them under "WORD" and "THEME".

## List

Cards show the cover (the first preview image of the default language), name, organization · kind and languages, grouped by organization or by kind. Profiles without one come last. A search covers name, organization and kind. A language filter shows the number of profiles per language. The Outputs and Organization filters are those of the [picker](app-convert.md#profile-picker).

- The search, the grouping, the filters, the folded groups and the scroll position stay for the session, across a visit to the editor and the other tabs.
- On hover or keyboard focus: Preview (the pages in large, per language), Edit, Export…, Delete….
- The delete window is the editor's: template count, languages, the pinned folders that use the profile, and a note for the built-in profile. After it, the list keeps its filters and its scroll position.
- A profile file dropped on the tab is imported.

## Import

The same window serves Profiles, Convert and Settings. A `.formwork-profile` or `.formwork-profiles` file lists its profiles, new or already present with both modification dates. A present one is kept both (the default, under `<id>-2`), replaced or skipped. Each profile shows its parts. One whose theme carries custom Typst or CSS has a "Custom Typst or CSS" badge, and the window says to import it only from someone trusted.

Package warnings (PRF-05) and the warnings of each action show in the window with their ID.

## Inspect a Word template

"Inspect a Word template…", before "Import…" and "New profile", takes a `.docx` or `.dotx`. A read-only window shows what `inspect` finds (`inspect_template`, `template_language`, `template_places`): the language, the proposed fields with the place each one writes to, every place of the template with the fields that use it, the body start and the styles it names, and the warnings (TPL-16 among them). Nothing is saved, installed or changed. "Create a profile from it" opens the new-profile editor on the same file (`chooseTemplate`).

## New profile

A profile without a language opens General on one large drop zone, "Start here": drop or choose a Word template ("Choose a Word template…", the primary button), "Choose a theme…" (the gallery), or "Start from the blank template". The template's language is detected and can be changed. Save stays off until then. The rail shows only General, Fields and Typography until a part exists. Identity (four fields in a row, two below 1100 px) and Output files follow the drop zone. The header says "Draft".

**From a theme.** The chosen theme starts the draft from the backend's theme profile (fields title, subtitle, author, date, version, status), in the interface language, with a card per language. The rail has no layout section. Save installs it (`save_theme_profile`) and asks before replacing an installed id.

For every new profile, Save waits until the id made from the name is known.

## Previews

When a language is added, a template replaced, a profile created or imported without images, the preview is made in the background through the PDF engine of the settings, one at a time. The language shows a dot and a banner says it is being made. A failed preview keeps the template and offers Retry.

- **Out of date.** Pages rendered before a change of what they draw (template, styles, typography, layout…: the profile hash without the theme part, so a theme edit leaves them current), or whose record names no hash, show "Preview out of date" with "Update the preview", in the preview column and the preview window. Nothing renders on its own after a save.
- The preview window also shows an update running over the old pages, and a failed one with its message and Retry.
- A save that marked a template again (TPL-29) says so under that note: the marks moved with the fields, the pages look the same.
- A cover or a preview window of a language without a Word template shows its first theme page.
