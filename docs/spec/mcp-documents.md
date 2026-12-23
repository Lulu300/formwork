# 13. MCP: document tools

| Tool | Arguments | Does |
|---|---|---|
| `convert_markdown` | `path`, `profile?`, `theme?`, `lang?`, `values?`, `output?`, `allow_missing?`, `force?`, `on_existing?`, `formats?`, `pdf_engine?`, `pdf?`, `typography?`, `layout?`, `math?`, `mermaid?`, `write_back?` | MD → DOCX, PDF or web page of a `.md` file. See below |
| `convert_docx` | `path`, `profile?`, `lang?`, `output?`, `force?`, `on_existing?`, `formats?`, `pdf_engine?` | DOCX → MD or PDF of a `.docx` file. See below |
| `document_info` | `path` | Same as CLI [`info`](cli.md#info): the summary and language of a `.md` or `.docx` file, without converting it. A DOCX gives the language it was made in, region included (`en-GB` after `lang: en-GB`) |
| `check_markdown` | `path` or `markdown` | Lint a file or string, returns warnings. Formulas are read as the conversion reads them: off when the front matter `formwork: math` or, when it does not say, the variant of the document's profile sets `math: false` (MTH-01), as CLI `check` does. Mermaid diagrams are drawn, following `mermaid` the same way, and each one that would stay code is reported (MER-02) |
| `bump_version` | `path`, `changes`, `major?`, `author?` | Same as CLI `version bump`; returns the new `version` + warnings |
| `document_starter` | `profile`, `lang?`, `path?`, `force?` | The [Markdown starter](front-matter-starter.md) of a profile variant as `markdown` + warnings; with an absolute `path`, also writes it there (an existing file only with `force`) and returns `path` |

## Both convert tools

- `formats` lists the outputs. Without it, the extension of `output` chooses the format, and `output` must match the file it names, as CLI [`-o`](cli-convert.md#outputs). `pdf_engine` is `auto`, `word`, `libreoffice` or `onlyoffice`, never `theme`.
- `on_existing` is `fail`, `replace` or `keep_both` ([§12](cli-files.md#existing-files)). `force` stays as `replace`, and giving both is a tool error.
- **Result.** `output` (the document, or the PDF or web page when no document is asked for), `profile`, `lang` (the variant used) and, with a PDF, `pdf` and `pdf_engine`.
- **Failed PDF.** Next to a written document it is no tool error: the result has the document in `output` and the failure in `pdf_error` (`key`, `args`, `message`, `detail`, [§11](pdf.md#partial-result)), so the agent knows the document exists.
- A link to a document property Formwork cannot make warns (TPL-40).

## `convert_markdown`

The rules of CLI [`convert`](cli-convert.md) apply.

- `formats` takes `docx`, `pdf` and `html`. Without it and without an `output` that names a format, the default is `["docx"]`, or `["pdf"]` for a language without a Word template.
- `pdf` (`word` or `theme`) picks the part that makes the PDF, as the front matter `formwork: pdf` does. `theme` cannot be given with `pdf_engine`.
- `theme` names a built-in theme to convert with instead of a profile. It cannot be given with `profile`.
- `typography: false` skips the typography of §7.1. `layout: false` skips the layout rules of §6.1, the table width included.
- `math` and `mermaid` (booleans) decide for this conversion. Unset, the front matter `formwork:` option decides, else the profile's, else `true`. The DOCX records the choice, so `convert_docx` reads the body as it was made and returns Markdown with that `formwork:` key.
- `values` are embedded in the DOCX. A value may be a list for a field with several values (`multiple`), as `--set` is repeated in the CLI; one string with one value per line works too. A list of more than one value for a field that takes one is a tool error (TPL-41).
- `write_back` (default `false`) also writes the `values` into the Markdown front matter after converting, through the [guarded write](cli-files.md#write-back) of CLI `--write-back`: a Markdown changed or removed meanwhile, or that cannot be written, is left alone with an ENC-06 warning, and the outputs stay. `values` is a JSON object read as a sorted map: the new keys go at the end of the front matter in alphabetical order, not in the order the call gives them. Existing keys stay in place.
- **Result.** Also `input_updated`, always (`false` without `write_back`); `html` when a web page is written; `theme`, with an empty `profile`, when a built-in theme is used. `pdf_engine` may be `theme`.

## `convert_docx`

- `formats` is `["md"]` by default (`["pdf"]` with an `output` in `.pdf`), or `["pdf"]`, or `["md", "pdf"]`. `html` is a tool error, and a DOCX whose front matter asks for the theme PDF a PDF failure, that say to convert to Markdown first.
- It takes none of `math`, `mermaid`, `layout` and `typography`: a Word document converts as it is.
- **Result.** Also `images`, and the `review` file when one is written ([§6.4](review-file.md)). It has no `input_updated`.
