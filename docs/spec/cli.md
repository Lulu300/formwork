# 12. CLI

| Topic | Page |
|---|---|
| Commands, results, exit codes, `info`, `new`, folders | This page |
| `convert`: outputs, profile and language, options, `--set` | [cli-convert.md](cli-convert.md) |
| File names, existing files, `--write-back`, the PDF in the result | [cli-files.md](cli-files.md) |
| `profile`: list, create, edit, languages, previews, import, export, folder | [cli-profiles.md](cli-profiles.md) |
| `profile template`, `inspect` and the layout report | [cli-templates.md](cli-templates.md) |
| `theme`, `profile theme`, `profile typography` | [cli-themes.md](cli-themes.md) |
| The web page (`--to html`) | [web-page.md](web-page.md) |
| The seven built-in themes | [themes.md](themes.md) |

The CLI, the MCP server and the app share one library of file operations (`formwork-ops`), so they pick profiles, name outputs and refuse overwrites the same way.

## Commands

```
formwork convert <file> [-o <out>] [--to docx|md|pdf|html[,…]] [--pdf-engine auto|word|libreoffice|onlyoffice|theme]
                       [--profile <id> | --theme <id>]
                       [--lang <lang>] [--set key=value]... [--allow-missing] [--write-back]
                       [--typography on|off] [--layout on|off] [--math on|off] [--mermaid on|off]
                       [--force | --on-existing fail|replace|keep-both] [--json]
formwork info <file> [--json]                 # summary and language of a .md or .docx file
formwork check <file.md>                      # lint against PITFALLS, no output file
formwork inspect <template.docx>              # detected fields, as proposed profile.yaml,
                                              # and the layout report as comments
formwork version bump <file.md> -m "<changes>" [--major] [--author <name>]
formwork new <file.md> --profile <id> [--lang <lang>] [--force]   # Markdown starter (§6.2)
formwork profile list [--organization <org>] [--kind <kind>] [--lang <lang>] [--part word|theme]
formwork profile show <id> [--suggestions] [--layout-report] | places <id> [--lang <lang>]
formwork profile new --from <template> | --theme <id> [--id <id>] [--name <name>]
                     [--organization <org>] [--kind <kind>] [--lang <lang>[,…]] [--force]
formwork profile theme set <id> [<base>] [--look <theme.yaml>] | remove <id>
formwork profile theme export <id> [-o <folder>] [--force]
formwork profile typography unlink <id> [--lang <lang>] | link <id> [--lang <lang>]
formwork profile set <id> [--name <name>] [--organization <text>] [--kind <text>]
                         [--output-name <pattern>]
formwork profile save <id> --mapping <profile.yaml> [--lang <lang>]
formwork profile variant add <id> --lang <lang> [--copy <lang>] [--template <file> | --no-template]
formwork profile variant remove <id> --lang <lang> | default <id> --lang <lang>
formwork profile template replace <id> <file> [--lang <lang>] [--dry-run]
formwork profile template check|accept|restore <id> [--lang <lang>]
formwork profile template mark <id> [--lang <lang>] [--dry-run]
formwork profile template export <id> [--lang <lang>] [--marked | --original] -o <file> [--force]
formwork profile template bake <id> [--lang <lang>] [--dry-run] [-o <fixed.docx> [--force]]
                              [--align-language <style>]...
formwork profile template texts <id> [--lang <lang>] [--apply <texts.yaml> [--dry-run]] [--json]
formwork profile template styles <id> [--lang <lang>] [--json]
formwork profile template copy <id> --from <lang> [--lang <lang>] [--dry-run]
formwork profile export <id>... | --all [-o <file>] [--force]
formwork profile import <file> [--force | --keep-both | --skip-existing] [--dry-run]
formwork profile remove <id> | --all --yes
formwork profile preview <id> [--lang <lang>] [--pdf-engine <engine>] [--part word|theme]
                         [-o <folder>] [--force]
formwork profile dir [--set <path> | --reset] [--copy | --move]
                    [--on-conflict replace|keep] [--conflict <id>=replace|keep]...
formwork theme list                           # the built-in themes: id, name, purpose
formwork theme words [--lang <lang>] [--profile <id>]   # the 26 words a theme writes on its own
formwork mcp                                  # start MCP server on stdio
```

## Results

- `--json` prints the result and warnings as JSON (`{"value": …, "warnings": […]}`, or `{"error": …}`). Otherwise warnings go to stderr as `ID: message`.
- Exit codes: `0` ok · `1` error · `2` ok with warnings.

## `info`

Prints what a `.md` or `.docx` file says about itself, without converting it: title, author, date, version, profile, language and every front matter key with a text (`--json`: `fields`). It reads the front matter of a Markdown file, the metadata embedded in a Formwork DOCX, or the title and author properties of a plain Word file.

The language comes from the first of these. The result names the source (`front_matter`, `variant`, `proofing`, `guess`), so a guess shows as one.

1. The front matter `lang`.
2. The variant a DOCX records, as the document proofs it: with its region when its default proofing language is in the variant's language (`en-GB` after `--lang en-GB`, the language the conversion wrote, TPL-14).
3. The `lang` of its embedded front matter.
4. The default proofing language of a plain Word file.
5. A guess from the text (offline, `whatlang`) among English, French, German, Spanish, Italian, Dutch and Portuguese, only for a text of 20 words or more and a reliable guess.

## `new`

Writes the [Markdown starter](front-matter-starter.md) of the variant `--lang` (else the default one) of the profile `--profile` to a `.md` file and prints its path. An existing file needs `--force`.

## Formwork folder

`$FORMWORK_HOME` when set, else the OS config folder for Formwork: macOS `~/Library/Application Support/Formwork`, Linux `~/.config/formwork`, Windows `%APPDATA%\Formwork\config`. `FORMWORK_HOME` moves the whole folder, `config.json` included. It holds:

- `config.json`, the settings shared by the CLI, the MCP server and the app. Among them is the ONLYOFFICE font watch, which the CLI and the MCP server read at start: `watch_fonts`, on by default, and `font_folders`, empty by default ([PDF-16](pdf-onlyoffice.md#font-watch)).
- `cache/`, files Formwork can make again, such as the preview images the app shows (§6.1).
- `profiles/`, the installed profiles, unless `profiles_dir` in `config.json` names another folder ([profile folder](cli-profiles.md#profile-folder)).
