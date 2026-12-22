# 12. CLI: `profile template` and `inspect`

What each command does to a template is in §10. Here is what the commands print and take. `--lang` names the variant, else the default one. `--dry-run` changes nothing.

## Replace, check, accept, restore

- `profile template replace` gives a variant a new template and prints the report as YAML (`found`, `lost`, `new`), then its [check](template-replace.md): one line per problem with its fix, and, unless `--dry-run`, how to keep the new template or go back. On a language that the theme alone served, it gives the first Word template: the body location, version table and styles `profile new` inspects, each field the template places under its key, and the others disabled + warning (TPL-20).
- `profile template check` checks a variant's template again, with the fields a pending replace matched. It lists the styles in another proofing language (TPL-14) and the content controls bound with an undeclared XPath prefix (TPL-30) as problems without a fix.
- `accept` keeps the new template and deletes the previous one. `restore` goes back to the previous one (with `--json`, it prints the profile). Both fail when no replace of that variant is pending (TPL-23).
- `profile template copy` gives the variant the Word template of the language `--from` ([§10](template-texts.md)), and prints the report and the check as `replace` does. It then waits for `accept` or `restore`.

## Marks and bake

- `profile template mark` and `export` are described with the [marks](template-marks.md).
- `profile template bake` bakes the variant's layout rules into its template ([§10](template-bake.md)). It prints the template changes, the rules that leave and that stay in the profile with why, and the styles in another language. `-o` writes the fixed template to a file and installs nothing. Each `--align-language` names a style to align.

## Fixed texts

`profile template texts` prints the [fixed texts](template-texts.md) of a variant's template as YAML that `--apply` reads back: one `<id>: <text>` per line, quoted as YAML needs, under a comment per part (`# Cover`, `# Header 1`…), each preceded by a comment with its original when it differs (`# original: Page {PAGE} sur {NUMPAGES}`).

- `--apply <texts.yaml>` takes such a map, all of it or the lines to change, and writes the texts that differ, then prints the ids written and the warnings. An unknown id or a text that loses a token is an error naming the id, and nothing is saved (TPL-32). `--dry-run` checks and saves nothing.
- `--json` prints the list (`texts`: `id`, `part`, `text`, `original`, `style`, and `renames` when set), or with `--apply`, `changed` and `texts`.

## Styles

`profile template styles` prints one line per paragraph, character and table style of a variant's template (TPL-15), tab separated: id, name, kind and `built-in` or `custom`. `--json` gives `{id, name, kind, built_in}`.

## Layout report

The [layout report](template-layout.md) is printed by `inspect`, for the template with the proposed profile, and by `profile show --layout-report`, for each variant.

- **As text** it follows the YAML as comments, so the output stays a `profile.yaml` that `profile save` and `profile new` take. There is one line per rule, named by its `layout` key (and `options.page_break_after_toc`, and `page_numbers`), with its state (`on`, `off`, `mixed`, `unset`; `content` or `page` for the table width; the table rules marked as hints) and its sources. Lengths are in centimetres. `tables.align_numbers` and `lists.keep_with_intro` are each `never`, since no template can carry them (LAY-20, LAY-21). Then come the TOC depth and each paragraph outside the body that a heading rule reaches (LAY-02).
- **With `--json`** it is `layout_report`: one report for `inspect`, a map by language in the variant order for `profile show`.
- **A variant whose template cannot be prepared** has no report: its line reads `# Layout of the <lang> variant: <error>`. In JSON its report is `null` and `layout_errors` gives its error by language. The command still succeeds.
