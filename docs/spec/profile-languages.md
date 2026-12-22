# 6.1 Profile: languages

## Variant choice

By primary language subtag (`fr-FR` finds `fr`): the explicit language (`--lang`, MCP `lang`), else the front matter `lang` of a Markdown file, else `default_lang`.

- For a DOCX, the variant language recorded in its metadata (`ProfileRef.lang`) comes before its embedded front matter `lang`: it is the variant the file was built with. The front matter `lang` only serves files written by 2.0.0, which record none.
- A language the family lacks gives the `default_lang` variant + warning naming both languages (PRF-03). A family of one variant has no choice to make, so a document `lang` gives it no PRF-03; an explicit language it lacks does.
- The engine converts with one variant merged with the family data.

## Proofing language

The output proofs in the document `lang`, else in the language asked for the conversion (`--lang`, MCP `lang`) as given, region included, else in the variant language when the template proofs in another one (a variant copied from another language's template). It replaces the template's proofing language in the document defaults and in every style that holds it, except the code styles; a style in another language keeps it.

- **The template's proofing language** is the `w:lang` of its `Normal` style (the paragraph style with `w:default="1"`) in `styles.xml`, else the one of the default run properties (`w:docDefaults`), else `und`. Word users set it on `Normal` and often leave English in the defaults. The same rule, reduced to its primary subtag, gives the language of `profile new` without `--lang` and of a format 1 profile, and the proofing language that `info` reports for a plain Word file.
- **Region.** A bare subtag is written with the template's tag for that language, else its usual region (`de` → `de-DE`), since Word proofs no text in a bare one. A bare subtag with no known region leaves the template's language + warning (TPL-14).
- **One proofing language** (`align_proofing`): `true` or absent (off). On, every style the template sets in another proofing language takes the document's as well, except the code styles and the styles that are not proofed (`w:noProof`). Off, `inspect`, `profile new`, `profile template check` and a template replace warn, naming those styles and the option (TPL-14). It is a variant key, not an `options` key, so that Formwork 4.3 and older keep it as a key they do not know (PRF-06). It counts in the profile hash. A variant mapping (`profile save`, MCP `save_profile`) sets it, and one that leaves it out keeps it.

## Adding and removing languages

- **Copy.** A variant is added as a copy of another one (the default one unless named), with its fields, body start, version table, styles, options, typography, layout, page numbers, theme override and template, under `templates/<lang>.docx`.
- **Own template.** It can get its own template at once. The fields of a copied Word variant then follow it as in a [replace](template-replace.md): found, matched at the same position (TPL-22) or lost (TPL-20). A copy of a language without a Word template takes the body location `inspect` finds, and its fields are not matched.
- **Without a template.** In a profile with a theme, a language can be added without a Word template: it copies the fields, options, typography and theme override, and none of the Word settings.
- **Removal.** The last variant cannot be removed. When the default variant goes, the first remaining one becomes the default + warning (PRF-04). The default language can be changed to any variant.
- An existing language can take the Word template of another one ([copying a template](template-texts.md#copying-a-template-from-another-language), TPL-36), and its fixed texts can be edited line by line ([template texts](template-texts.md)).
