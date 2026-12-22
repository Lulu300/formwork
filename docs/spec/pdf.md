# 11. PDF

| Topic | Page |
|---|---|
| Engines, engine choice, inputs, failures, Word, LibreOffice | This page |
| ONLYOFFICE and Euro-Office: TOC page numbers, font list | [pdf-onlyoffice.md](pdf-onlyoffice.md) |
| The theme PDF, made by Typst | [pdf-theme.md](pdf-theme.md) |

## Engines

| Engine | Platforms | Result |
|---|---|---|
| Microsoft Word | Windows (COM), macOS (JXA) | Identical to "Save as PDF" in Word |
| LibreOffice (if installed, not bundled) | All | Very close |
| ONLYOFFICE or Euro-Office (if installed and started once, not bundled) | All | Close; the table of contents gets its page numbers from a second export (PDF-15) |
| Theme, through Typst, built in | All | The look of a theme, not of the Word template |

`auto` tries Word, then LibreOffice, then ONLYOFFICE, and takes the first one available. It never picks the theme (V4-D10), except for a language without a Word template, which only the theme serves. The output always states which engine was used (`word`, `libreoffice`, `onlyoffice` or `theme`).

**Where they are found:**

- **Word:** the Word app on macOS (scripted with JXA through `osascript`), Word through COM on Windows.
- **LibreOffice:** `soffice` on `PATH`, the default install folder of each OS, or `$SOFFICE`.
- **ONLYOFFICE:** [its page](pdf-onlyoffice.md#finding-it).

## Engine choice

One PDF per conversion: from the Word template, or from the theme. The first of these that is set decides:

1. `--pdf-engine` (in the app: the Settings value; in MCP: `pdf_engine`, or `pdf: theme`).
2. The document: `formwork: pdf: theme`, else its `formwork: pdf_engine`.
3. The variant's theme default (`theme: { pdf: default }`, §6.1), unless `formwork: pdf: word` sets it aside.
4. The profile option.
5. `auto`.

- **Theme.** It needs a profile with a theme, or a built-in theme (`--theme`). It also serves a language without a Word template, with a warning when a Word engine was asked for it (PRF-08). `--pdf-engine theme` is a CLI flag only: a front matter never says `pdf_engine: theme`, which Formwork 4.0 cannot read in a DOCX that embeds it; there it is ignored + warning (FMT-12).
- **ONLYOFFICE** (`onlyoffice`) is a choice of the conversion only: `--pdf-engine`, MCP `pdf_engine` or the app's Settings. A profile option or a front matter that names it is refused as `theme` is, since Formwork 4.9 cannot read it there (PRF-09, FMT-12).
- A named engine that is not available is an error. With `auto` and no engine, the error names the engines Formwork looks for and how to install LibreOffice.

## Inputs

- **Markdown** goes through DOCX first, for a PDF from Word, LibreOffice or ONLYOFFICE. The DOCX is kept only when it is also asked for (`--to docx,pdf`); otherwise it is a temporary file. A [theme PDF](pdf-theme.md) is made from the Markdown, with no DOCX.
- **DOCX** converts directly, through a copy when it needs one. The input itself is never changed. A DOCX never gives a theme PDF: asking for it, or a DOCX whose front matter asks for it (`formwork: pdf: theme`), is a PDF failure that says to convert the Markdown, never an export with another engine.

**Copies.** A DOCX input, a DOCX made from Markdown and the sample of a profile preview go to the engine through the same copies. The repairs and the engine's own changes are made in one copy, opened and saved once. A DOCX just made from Markdown is copied from memory, not read back from its file.

- **All engines:** its SharePoint properties part repaired (TPL-39) and its bound fields in sync (§10, TPL-38). ONLYOFFICE ignores bindings, so its copies of a bound field need the sync.
- **LibreOffice:** each field LibreOffice shows wrong is replaced by the result Formwork works out for it (§10), as plain text in the field's formatting. These are an `IF` whose condition holds another field (LibreOffice shows the nested result) and a character-style `STYLEREF` (LibreOffice finds no text). Other fields stay fields, so LibreOffice still computes page numbers and the `STYLEREF` of each page. Such an `IF` Formwork cannot work out stays, with an FLD-04 warning.
- **ONLYOFFICE:** the result of each field Formwork can work out is stored (§10), since `x2t` computes none: a DOCX edited in another app or made by hand prints them as Word would. A field Formwork cannot work out keeps its stored result, with an FLD-04 warning. A DOCX Formwork made from Markdown stores those results already and goes as it is.

## Partial result

The document (DOCX, or Markdown from a DOCX) is written first, then the PDF is exported (D18). When the export fails, a theme PDF included, the document stays and the result carries `pdf_error`: the catalog `key` and `args`, the English `message` and the technical `detail` (the engine's output when it gave one).

When only a PDF was asked for, the failure is an error and nothing stays: the temporary DOCX goes with its folder. `export_pdf` in `formwork-ops` exports the PDF of an existing DOCX again (the app's "Retry the PDF"), with the same engine choice and existing-file rule.

## Messages

Every engine failure is a catalog message in English and French (§14). What a library, the OS or an engine reported (YAML, zip, I/O, the engine's output) stays as it is: it is the technical detail, which the app shows apart, under "Détail technique", never inside a French sentence. A file failure, in any command and in the CLI and MCP too, is first said by its kind: not found, access denied, disk full, file in use.

## Time limit and cancel

One conversion runs at a time per engine. Each run has a timeout (120 s), after which the engine is stopped and the conversion fails (PDF-05).

A caller can also cancel an export; the MCP server does it for a [cancelled call](mcp.md#calls-and-cancel). No PDF is written. LibreOffice, ONLYOFFICE (with the app a font-list refresh started) and the Word that Formwork started on Windows are killed with every process they started. Word on macOS is asked to close the document; a Word Formwork started that does not answer within 20 s is stopped.

## Word

The Word engine opens the DOCX, updates all fields (TOC, page numbers), exports, then closes without saving. It never leaves a document open or a Word dialog waiting. A Word that Formwork started is quit after the export, whether it worked or failed, unless it has other documents open. Formwork never closes a document it did not open.

- **Windows.** Formwork drives Word through COM from Rust (late binding over `IDispatch`, on a thread of its own): a hidden Word instance of its own, alerts off, the copy opened read-only. On timeout, only the Word process this export started is killed, found by comparing the Word process ids before and after the start. A failed COM call gives a PDF error that names the step. Word exports only in a user session: a process with no logged-in user (a service, the CI runner) cannot export through Word (PDF-09).
- **macOS.** Word is sandboxed, and other apps cannot write in its container. Formwork copies the DOCX into `word-export` in the Formwork folder, the same folder every time and empty between exports. Word opens it there and saves the PDF next to it, and Formwork moves the PDF to its output. The first export shows two prompts: macOS asks whether the calling app (Terminal, Formwork…) may control Word, and Word asks for access to `word-export` ("Grant File Access"), once. A refusal is an error that says where to allow it. A timeout says Word may be waiting for that access.

## LibreOffice

- **Profile.** Each run has a profile of its own, copied from a skeleton that the first run fills and keeps in the temp folder, so later runs start LibreOffice once. A LibreOffice update makes a new skeleton (PDF-04).
- **Fonts on macOS.** LibreOffice would see only its own fonts. Formwork writes a fontconfig file listing `/System/Library/Fonts`, `/Library/Fonts`, `~/Library/Fonts` and the fonts folder of the LibreOffice app, with a font cache in the skeleton folder so that only the first export builds it, and sets `FONTCONFIG_FILE` for `soffice` (PDF-12). A `FONTCONFIG_FILE` the user set wins, because it is the user's explicit choice of fonts: Formwork then writes nothing.

## Profile previews

The sample document of a variant ([§6.1](profile-store.md#previews)) is exported with the same engines, locks, time limit and Word folder, the engine chosen by the caller, else the variant's `pdf_engine` option, else `auto`. Its first 4 pages become PNG images through `hayro`, with no program or library to install. The work files go to a temporary folder, removed afterwards.
