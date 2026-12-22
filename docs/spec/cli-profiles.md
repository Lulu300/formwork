# 12. CLI: `profile`

The format of a profile is in [§6.1](profile.md). Commands on templates are in [cli-templates.md](cli-templates.md), on themes in [cli-themes.md](cli-themes.md).

## List and show

- `profile list` prints one line per profile, tab separated: id, name, organization, kind (`-` when unset), the languages of its variants and its parts (`word`, `theme` or `word+theme`). `--organization`, `--kind` (both ignoring case), `--lang` (a variant in that language) and `--part` (holds Word templates, or a theme) narrow the list. `--json` gives each family with its variants and `parts`.
- `profile show` prints the family and its variants as YAML, the theme keys as stored: the texts `notice`, `cover_note` and `closing` on the family `theme`, and in a language's override the same texts, `words` (word key: text) and `typography` (the record of §7.1; absent while linked). `--suggestions` adds `suggestions`, the suggested fields of each variant (§10). `--layout-report` adds the [layout report](cli-templates.md#layout-report).
- `profile places` prints one line per template place (§10), tab separated: target, kind, part, label and the fields using it, `-` when none.

## Create

`profile new` makes a family of one variant from `--from <template>`. The name comes from `--name`, else from the template file name; replacing the built-in `default` without `--name` keeps the name `Default`. `--organization` and `--kind` set the family fields, `--lang` the variant language, else the template's (§6.1).

- It refuses to replace an installed profile with the same id unless `--force` is set. The built-in `default` can always be overridden.
- It adds one optional field per standard document property that no field targets yet, with the template's values as defaults (§6.1, "Property fields"). `inspect` proposes the same.
- **Template without styles** (no `styles.xml` part): it gets a styles part made of the Formwork defaults, with a warning (TPL-15). The same goes for a profile saved with a mapping (MCP `save_profile`, a new profile or "Replace template" in the app) and at conversion.
- `profile new --theme` makes a profile [without a Word template](cli-themes.md).

## Change the family

`profile set <id>` changes the name, organization, kind and output file name pattern (`--output-name`) of an installed profile and prints it as `profile list` does. At least one flag is required. An empty value clears an optional one, and an empty `--name` becomes the id. The rest of the profile is written back unchanged. A pattern with a `{` without its `}` or an empty `{}` fails (PRF-02).

## Save an edited `profile.yaml`

`profile save <id> --mapping <profile.yaml>` saves the file over an installed profile and keeps its templates. The id stays the one given. MCP `save_profile` reads its mapping by the same rules.

- **A whole family**, as `profile show` prints it. Each of its variants must be installed. A variant it leaves out stays as it is: only `profile variant remove` removes one.
- **The settings of one variant** (`body`, `fields`, `version_table`, `styles`, `options`, `typography`, `layout`, `page_numbers`, `align_proofing`, `linked_properties`, `theme`), saved to `--lang`, else the default variant. They need no `id`, `name` or `template`, and change only that variant. Family keys in them (`id`, `name`, `output_name`…) and `template` are ignored, so a format 1 file can be saved as it is.
- **Parts.** A part the settings leave out keeps its installed value, so `typography:` alone changes only the typography. A part is saved whole: `layout:` with one rule leaves the variant with that rule only. `version_table: null` removes the version table; any other part set to null or left empty (`fields:`) keeps its installed value, while an empty map (`fields: {}`) clears it. A file that sets no part is an error.
- **Themes.** The `theme` override of a variant holds its header, footer, `pdf`, `notice`, `cover_note`, `closing`, `words` and `typography`, as [§6.1](profile-theme.md#per-language) shapes them. `theme: null` in a variant removes its override, and so does an override that sets nothing (`theme: {}`). A whole family that leaves out the family `theme`, or a variant's override, keeps the installed ones. A family `theme` or an override it gives keeps the installed keys this Formwork does not know (SMP-04), so a front end that drops them, such as the app, never loses them.
- **Linked properties** (§10): a link Formwork cannot make warns at conversion (TPL-40).

## Languages

`profile variant add|remove|default` manage the variants (§6.1) and print the profile as `profile list` does.

- With `--copy`, a language gets the source's settings, typography included, but none of its theme texts or words: it follows the family's texts and its own built-in words, and SMP-19 names those it lacks.
- With `--template`, it gets the warnings of `profile new` on that template: TPL-14 for styles in another proofing language, TPL-30 for a content control bound with an undeclared XPath prefix.
- With `--no-template`, the theme alone serves it.

## Previews

`profile preview` renders the preview images of a variant (`--lang`, else the default one) and stores them in the profile (§6.1). It prints the image files, one per line: the app's cached copies, or with `-o` copies in that folder named `<id>-<lang>-<n>.png`. With `-o`, every name up to the fourth image is checked before the render: an existing file needs `--force`, else nothing is rendered or stored. `--json` gives `lang`, `pages`, `engine`, `date`, `hash` (of the profile rendered) and `files`. `--part theme` renders the [theme previews](cli-themes.md#theme-previews).

## Remove

`profile remove <id>` deletes an installed profile. Removing `default` brings back the built-in one, which cannot be removed. `--all --yes` deletes every installed profile; the built-in `default` stays. The command, like MCP `remove_profile`, also removes from `cache/previews/` the folders of every profile no longer installed.

## Export and import

A `.formwork-profiles` file, a bundle, is a zip of `.formwork-profile` packages, stored as they are.

- `profile export` writes one profile to a package, and several to a bundle. `--all` exports every installed profile and fails when none is installed. The output is also a bundle when `-o` ends in `.formwork-profiles`. The default file is `<id>.formwork-profile`, else `profiles.formwork-profiles`.
- `profile import` takes a package or a bundle, keeps each profile's `modified` and prints the ids installed. When a profile with the same id is installed, nothing is imported and the error names those ids and the flags, unless a flag decides for all of them; the new profiles of the file are then always imported. `--force` replaces, `--keep-both` imports it as `<id>-2` (`-3`…) named `<name> (2)`, `--skip-existing` skips it. The app and MCP choose per profile, and see both modification dates first.
- `profile import --dry-run` takes the same flags and writes nothing. It prints one line per profile of the file with its outcome (`added`, `replaced`, `kept_both`, `skipped`, or `conflict` for an installed id without a flag), the id it would be installed as (`-` when none) and `custom-theme` when its theme has custom files. The real import needs no flag for a file with no `conflict`.

## Profile folder

Installed profiles live in the folder named by `profiles_dir` in `config.json`, else in `profiles/` of the [Formwork folder](cli.md#formwork-folder). A folder set there that cannot be reached is an error naming it: Formwork never falls back to the default folder.

- `profile dir` prints the folder in use. `--set <path>` uses another folder as it is, created when missing; one that cannot be created or written is an error naming it, and nothing changes. `--reset` goes back to the default.
- `--copy` copies the profiles of the current folder into the new one first. `--move` also deletes them, once every copy was read back.
- An id both folders hold changes nothing and fails naming the ids, unless `--conflict <id>=replace|keep` (the current profile wins, or the new folder's stays) decides for each of them, and `--on-conflict replace|keep` for the ids left out.
- The app's folder change goes through the same ops function (`change_profiles_dir`).
