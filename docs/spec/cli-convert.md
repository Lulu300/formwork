# 12. CLI: `convert`

## Outputs

Without `--to`, an `-o` ending in `.docx`, `.md`, `.markdown`, `.pdf`, `.html` or `.htm`, in any case, chooses the format, which then follows the rules of the same `--to`. Otherwise the default comes from the input type: a `.docx` gives `md`; a `.md` gives `docx` when the variant has a Word template, else `pdf`. A `--to` equal to the input type fails. `pdf` is accepted from both input types, and `--to docx,pdf` writes both from a Markdown file ([§11](pdf.md)).

What a Markdown conversion may write depends on the parts of the variant used (§6.1). It is checked before anything is written:

- `docx` needs a Word template in that variant, else an error naming the profile and the language (PRF-08).
- `pdf`: one PDF per conversion, from the Word template or from the theme (§11, "Engine choice").
- `html`, a [web page](web-page.md), needs a theme: the profile's, or a built-in one with `--theme`. A Word-only profile is an error that suggests both.
- A DOCX input refuses `html` and `--theme`: convert it to Markdown first.

**Built-in theme.** `--theme <id>` converts with a [built-in theme](themes.md) instead of a profile: no Word template, and the fields come from the front matter only. It cannot be given with `--profile`. Without either, the front matter `formwork: theme` acts as `--theme`; a front matter `profile` that a theme overrides gives a warning (SMP-05). The front matter asks for the theme PDF with `formwork: pdf: theme` (`word`: from the Word template), never with `pdf_engine` (FMT-12).

**`-o`** names the document (the DOCX from Markdown, the Markdown from Word) when one is asked for, else the PDF, else the web page. The PDF next to a document takes its name with `.pdf`, the web page with `.html`. The extension of `-o` must match the file it names (`.docx`; `.md` or `.markdown`; `.pdf`; `.html` or `.htm`), else the command fails before writing anything: an output never holds another format than its extension says. `.docm` is refused too, as Word refuses a DOCX under that name. No extension, or another one (`notes.txt`), is accepted only for a DOCX or a Markdown that is the only output: not for a PDF or a web page, nor for a document written with one. [Files](cli-files.md) has the default names.

DOCX → MD also writes `<name>.review.md` when the DOCX has comments or tracked changes ([§6.4](review-file.md)).

## Profile and language

- **Profile:** `--profile`, else the Markdown front matter `profile`, else the profile id embedded in the DOCX, else `default`. A DOCX whose profile is not installed is read with `default` + warning (WRD-09).
- **Variant:** `--lang`, else the document's language, else the profile's `default_lang` (§6.1). The JSON result names the variant used in `lang`.

## Options of one conversion

- `--typography off` skips the [typography rules](typography.md#bypass).
- `--layout off` skips the layout rules of the variant (§6.1), the table width included, as `enabled: false` does. The default `on` applies them.
- `--math on|off` and `--mermaid on|off` decide whether `$…$` and math blocks are equations (MTH-01) and whether ```` ```mermaid ```` fences are pictures (MER-01). The request wins over the front matter `formwork:` option, which wins over the profile's; unset everywhere, they are on. The choice is recorded in the DOCX's embedded front matter (§6.3), so DOCX → MD reads the body as it was made, and the returned Markdown shows that `formwork:` key (`math: false`, say) even when the source did not have it. The input is not changed, with or without `--write-back`.
- A DOCX input converts as it is: `--math`, `--mermaid`, `--layout off` and `--typography off` given for it (CLI or app) have no effect, and one warning names them (`PDF-10.options-unused`).
- `--pdf-engine` picks the PDF engine ([§11](pdf.md#engine-choice)).

## `--set`

A key given once is one value. A key given several times gives one value per `--set`, in order, only for a field with several values (`multiple`, §6.1, "Options and several values") whose key holds several, as the form lists it (`multiple` in `FormField`). Any other repeated key is refused before anything is written: `--set date=A --set date=B`, a title, a field without `multiple`, a key no field uses, a built-in theme, a DOCX input. The error reads "the key `date` accepts only one value" (TPL-41). The last value never silently wins.

A missing required field is an error that lists the missing keys, unless `--allow-missing` is set. `--write-back` writes the values [into the Markdown](cli-files.md#write-back).
