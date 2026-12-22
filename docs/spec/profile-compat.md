# 6.1 Profile: compatibility, formats and limits

Read this page before you add a key to a profile. A profile without unknown keys or files is written byte for byte as before, with the same hash and previews.

## Rule for new settings

In a format 2 file, a later Formwork adds new settings only under new top-level or variant keys, such as `theme:`. It never adds new keys or values inside the existing records, nor new values of their enums. A theme PDF default, for example, goes under the variant `theme:` record rather than in `options.pdf_engine`. Anything else needs a new format.

The exceptions are new keys of `layout:`, `toc_update_on_open` inside `options`, the field keys `multiple` and `join`, and a field's `options` list for fields other than `choice:`. An older Formwork converts without them and drops them when it saves, which only loses those rules, or makes the field one value again with no list.

## Unknown keys

Formwork keeps what a later Formwork adds to a profile (PRF-06). A key of the family or of a variant that this version does not know is kept with its value through load, edit, save, import, export and template replace.

- It is written back in its record, after the known keys of a variant and before `variants:` for the family. The writer chooses quotes and flow or block style, and a number such as `1.10` comes back as `1.1`.
- Its value must be plain YAML: mappings with plain scalar keys (a number or boolean key comes back as a string), sequences and scalars, without tags.
- An edit that leaves such a key out (the app, a variant mapping) keeps it. A whole family mapping that gives one replaces that key. The kept keys count in the profile hash.
- **Strict and open records.** Only the family, the variants and the `theme` records (SMP-04) keep unknown keys. Inside the other records (`body`, each field, `version_table`, `styles`, `options`, `typography`, `layout`, `page_numbers`), an unknown key is ignored and dropped on save. A known key keeps its checks, and a field `default` mapping allows only `date`. An unknown value of a known key (`thematic_break: dotted`, a new style role) makes the whole profile unreadable. Only the engine values of PRF-09 load, with the option unset + warning.

## Unknown files

A package entry outside `profile.yaml`, the templates the variants use, the originals and the `templates/`, `previews/` and `theme/` folders is kept as it is and written back after the theme files. It does not count in the profile hash. An entry with an unsafe path (absolute, with a colon, `..`, `.`, an empty part or a backslash) is left out + warning (PRF-07), and so is one that would take the kept entries past 64 MB in all; its size is checked before it is read.

## Originals

A variant with a Word template may keep the file as the user gave it, `originals/<lang>.docx` (`.dotx` after its template), named by the optional variant key `original:`. The template in `templates/` is the [marked copy](template-marks.md) Formwork works with. The original does not count in the profile hash. A variant keeps an original while it names a file of its language that the package holds; the originals no variant names are not written.

- **Formwork 4.0.4** keeps the key and the file, within the same 64 MB as the theme files (PRF-07). The file is not under `templates/`, because 4.0 drops entries there that no variant uses.
- **What 4.0.x cannot do**: replace the original when it replaces a template (it then stays the old file), remove it with its variant, and keep it past 64 MB with the theme files (left out + warning). The first copy of a variant by 4.0 also copies the key; this version sees it names another language and takes it off (PRF-11).
- A save warns when the theme files and kept entries pass 80 % of 64 MB (PRF-10).

## Limits and import checks

- Every package entry that Formwork reads (`profile.yaml`, a template, a preview image) is at most 100 MB, checked before and while reading. A larger template is an error, a larger preview image leaves the previews out (PRF-05).
- A package file inside a bundle larger than 100 MB is left out + warning (PRF-07), by the import and by its dry run.
- An enabled field without a target in a variant with a Word template is disabled at import + warning (PRF-12), as a save would refuse it.

## Formats

| Format | Use |
|---|---|
| 1 | Formwork 2.0.0, still read: a `profile.yaml` without `format_version` is one variant's keys at the top level (`id`, `name`, `template`, `output_name`, then `body`, `fields`…). It loads as a family with that one variant, in the template's default [proofing language](profile-languages.md#proofing-language). Loading never rewrites a stored file; saving, importing or editing writes format 2, which 2.0.0 cannot read |
| 2 | Every profile whose languages all have a Word template, theme or not. 3.x and 4.0 read it and convert with its Word part, and 4.0 keeps its theme |
| 3 | Only for a profile with a language without a Word template. 4.0 refuses it with "needs Formwork 4.1 or later", 3.x with "reads up to 2" |

Formwork writes the format of the file it saves, so removing the last language without a template brings it back to 2. Another reason for a new format takes format 4. Loading a format later than 3 fails with "this profile needs a later Formwork"; `profile list` skips it + warning, and a bundle import skips that package + warning and imports the others.
