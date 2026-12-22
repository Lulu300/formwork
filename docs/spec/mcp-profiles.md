# 13. MCP: profile tools

Profiles are families of language variants ([§6.1](profile.md)). The tools for their Word templates are in [mcp-templates.md](mcp-templates.md).

| Tool | Arguments | Does |
|---|---|---|
| `list_profiles` | `organization?`, `kind?`, `lang?`, `part?` | The profile families with their variants and fields (label, target, required, disabled, format…), narrowed like `profile list`, and `dir`, the profile folder in use |
| `get_profile` | `id` | One profile family: id, name, organization, kind, output name, default language, `modified`, and its variants. See below |
| `save_profile` | `template?`, `id`, `name?`, `mapping?`, `organization?`, `kind?`, `lang?`, `force?`, `theme?` | Installs a profile, or saves settings over an installed one, and returns the family. See below |
| `set_profile` | `id`, `name?`, `organization?`, `kind?`, `output_name?` | Same as CLI [`profile set`](cli-profiles.md#change-the-family): each given value replaces the profile's, an empty `organization`, `kind` or `output_name` clears it and an empty `name` becomes the id; the rest of the profile is written back unchanged. An `output_name` with a `{` without its `}` or an empty `{}` is refused (PRF-02). Returns the `profile` + warnings |
| `set_default_language` | `id`, `lang` | Same as CLI `profile variant default` (PRF-03, PRF-04); an unknown language is an error. Returns the `profile` |
| `add_variant` | `id`, `lang`, `copy_from?`, `template?`, `no_template?` | Same as CLI `profile variant add`; a copied language gets the source's settings but none of its theme texts or words (it follows the family; SMP-19 names the words it lacks). `no_template` adds a language that the theme alone serves (not with `template`). Returns the `profile` + warnings, with a template those of `save_profile` |
| `remove_variant` | `id`, `lang` | Same as CLI `profile variant remove`; returns the `profile` + warnings (PRF-04) |
| `remove_profile` | `id` | Same as CLI `profile remove` |
| `remove_all_profiles` | `confirm` | Same as CLI `profile remove --all --yes`: `confirm: true` deletes every installed profile, the built-in `default` stays; without it nothing is deleted. Returns the ids `removed` |
| `export_profiles` | `ids?`, `output`, `force?` | Same as CLI `profile export`; without `ids`, every installed profile. Returns the `ids` written |
| `import_profiles` | `path`, `choices?`, `dry_run?` | Installs a package or bundle. See below |
| `render_profile_preview` | `id`, `lang?`, `pdf_engine?`, `part?`, `output?`, `force?` | Same as CLI [`profile preview`](cli-profiles.md#previews): `part` is `word` by default; `theme` renders the theme previews, not with `pdf_engine`. With `output` (an absolute folder) the images are also written there (as `-o`, `force` overwrites; nothing is rendered when one exists) and `files` lists these copies. Returns `lang`, `pages`, `engine`, `date`, `hash`, `files` (the image paths) + warnings |
| `profile_folder` | `set?`, `reset?`, `copy?`, `move?`, `on_conflict?`, `choices?` | Same as CLI [`profile dir`](cli-profiles.md#profile-folder): returns `dir`, the profile folder in use, `copied` and `conflicts`. `set` (absolute) uses that folder from now on, `reset: true` goes back to the default one. `copy` or `move` first copies the profiles of the current folder (`move` deletes them once each copy is checked). An id both folders hold changes nothing and is returned in `conflicts`, unless `choices` gives each id `replace` (the current profile wins) or `keep` (the new folder's stays), and `on_conflict` the choice for the ids it leaves out |
| `export_theme` | `id`, `output`, `force?` | Same as CLI [`profile theme export`](cli-themes.md#export): writes the theme files of a profile into the absolute folder `output` and returns the `files` |
| `list_themes` |  | Same as CLI `theme list`: the `themes`, each with `id`, `name` and `purpose` |
| `theme_words` | `lang?`, `profile?` | Same as CLI `theme words`: the 26 `words`, each with `key`, `text` and `source` (`built-in`, `profile` or `english`) |

## `get_profile` and `list_profiles`

Both give each profile its `parts` (`word`, `theme` or `word+theme`) and its `theme`, with each variant's `theme` override, as stored (§6.1). `part` in `list_profiles` keeps the profiles that hold that part. A variant has `align_proofing: true` and `linked_properties` only when set.

`get_profile` reads the whole profile, since it reports every variant; `save_profile` reads only the family where it needs no template. `get_profile` also returns:

- `suggestions`, the suggested fields of each variant (§10);
- `layout_report`, the [layout report](template-layout.md) of each variant: per rule a `state` and its `sources`, `toc_levels`, `page_break_after_toc`, `page_numbers`, `outside_body`; `table_width` and `split_rows` are hints from the table style. The rules no template can carry (`page_break_after`, `align_numbers`, `keep_with_intro`) have no field in it. A variant whose template cannot be prepared has a `null` report and its error in `layout_errors`, so the profile is still returned;
- `theme_words`, from each language to its 26 theme words, each key mapping to `{ text, source }` with the sources of the `theme_words` tool;
- `typography_linked`, from each language to `true` (its theme outputs follow the variant's typography) or `false` (its override has its own).

## `save_profile`

- **With `template`:** installs a profile from a template + `mapping` (a format 1 profile in JSON, without `id`, `name` or `template`) as a family of one variant, in `lang`, else the template's language. Without `mapping`, it takes the proposal of `inspect_template`. `name` defaults to the id. An installed profile with the same id is replaced only with `force`. With or without a mapping, the profile gets one optional field per standard document property that no field targets yet, the template's values as defaults (§6.1, "Property fields").
  - It warns when styles of the template proof in another language than the variant's (TPL-14), and for a content control bound to data by an XPath prefix its binding does not declare (TPL-30).
- **With `mapping` alone:** saves it over the installed profile `id`, by the rule of CLI [`profile save`](cli-profiles.md#save-an-edited-profileyaml): the settings of one variant (to `lang`, else the default one; they change only that variant, and `name` is then an error) or a whole family with `variants` (named `name`, else its own name). Each part, `layout`, `page_numbers`, `align_proofing` and `linked_properties` included, is saved whole.
- **With `theme` alone, and no profile `id` installed:** creates a profile with that theme and no Word template, in `lang` (default `en`; several languages comma separated, `fr,en`, one variant each), named `name`, with `organization` and `kind`.
- **With both `mapping` and `theme`,** everything is checked first and the profile is saved once: a failure leaves it unchanged.

**`theme`** adds or changes the theme part of `id`. It is one of:

- a built-in theme id, from which the theme part starts;
- a whole theme record (§6.1);
- the absolute path of a `.yaml` or `.yml` theme file, whose named files and `texts/<lang>.yaml` files are read from beside it, as [`profile theme set --look`](cli-themes.md#set-and-remove) reads them. A relative path, another extension, or a file that is no theme record is a tool error that gives the line, never the file's text;
- `null`, which removes it, refused while a language has no Word template.

**Language overrides.** The settings of one variant in `mapping` may hold its `theme` override: the texts (`header`, `footer`, `notice`, `cover_note`, `closing`, which the family record takes too), `words` (an object from a word key to its text, the changed words only: `{ "contents": "Table of contents" }`), `typography` and `pdf`, as §6.1 shapes them.

- `""` means "nothing in this language", and an unset key takes the family's text.
- `typography` present, even `{}`, is used alone by the theme; absent or `null`, the variant's applies.
- The override sent replaces the installed one, except its unknown keys (SMP-04): `{theme: {typography: null}}` alone leaves an override with no texts and no words. To change one key, read the override with `get_profile` and send it back whole.
- A value of the wrong type is refused with the position of its key.

## `import_profiles`

`choices` gives `replace`, `keep_both` or `skip` per installed id, and a conflict without one is not imported. It returns `profiles`, each with `id`, `installed_as`, `outcome` (`added`, `replaced`, `kept_both`, `skipped`, `conflict`), `parts`, and `custom_theme: true` when its theme carries custom Typst or CSS.

With `dry_run`, nothing is written. It returns `profiles`, the profiles of the file: id, name, organization, kind, languages, `modified`, `status` (`new` or `installed`), `installed_modified`, `parts` and `custom_theme`; and `planned`, the outcome each would have with `choices`. A package that needs a newer Formwork (a format later than 3) is left out of that list; the real import warns about it (PRF-06).
