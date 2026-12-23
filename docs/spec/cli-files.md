# 12. CLI: output files

These rules hold for the CLI, the MCP server and the app.

## Names

An output goes next to the input by default. A DOCX is named by the profile `output_name` (`{key}` filled from the front matter and `--set`), else after the input. Markdown is named after the input. A name taken from the input file is never changed.

- **Fallback.** A pattern key without a value falls back to the input name + warning (PRF-02).
- **Clean names.** A name built from `output_name` is cleaned: accents are removed (as in keys, §10), runs of spaces become one `_`, and characters other than letters, digits, `-`, `_` and `.` are dropped, as are dots at the ends (`Évaluation : coût-V1.2` → `Evaluation_cout-V1.2`). With `clean_file_names: false` (profile, or document `formwork:`), only the characters invalid in file names become `_`.
- **Empty names.** A cleaned name that comes out empty (`« ? » !`), or without any letter or digit, falls back to the input name + warning (PRF-02). So does a name with a value that has no letter or digit once cleaned, so `{title}-V{version}` never gives `-V`.
- `output_name_preview` in `formwork-ops` gives the app the name for given values.

## Existing files

`--on-existing` decides for every output of the conversion, checked before anything is written:

- `fail` (default): the error names the file and both options.
- `replace`. `--force` is the older spelling. An output replaced keeps its permissions and extended attributes as a [write-back](#write-back) does.
- `keep-both` adds the first suffix `_2`, `_3`… under which the document, the PDF and the review file are all free, so they keep one base name (`report_2.md`, `report_2.pdf`, `report_2.review.md`).

The input file is never an output: naming it in `-o` is an error, whatever `--to` and the rule for existing files. An existing image with different content is never replaced ([§9](images.md)).

**Reservation.** Unless replacing, the names are held with empty files before anything is written, so two conversions running at once never take the same one: under `fail` the later one fails, under `keep-both` it takes the next suffix. Suffixes advance from the first free set found before rendering, even if an earlier name becomes free. Formwork only fills or removes a reservation if it still finds the same empty file. A replacement or an edit detected before writing fails that output.

- Another program can still change a file after this check, including just before cleanup.
- A crash or interrupted write can leave empty or incomplete files behind. An empty output file that a killed conversion reserved is removed by the next conversion that targets its name; one a live conversion holds, or a file written since, is never touched.

## Write-back

`--write-back` writes the `--set` values into the Markdown front matter ([§6.2](front-matter.md#write-back)). The body is kept byte for byte.

- **Guarded.** The new file is written in full beside the old one, then replaces it atomically, and only when it still holds what the conversion read, compared once before and again just before the rename (bytes, size, modification time and, on macOS and Linux, file identity). Changed or removed meanwhile, it is left alone, the outputs stay, `input_updated` is `false` and ENC-06 warns.
- **Not writable.** A file held by another program that shares reads only (Windows), or read-only, is left alone the same way, with an ENC-06 warning that gives the system's reason; the exit code is `2`. Other write errors fail. `version bump` on such a file fails with an ENC-06 message that says whether another program holds it or it is read-only. On Windows, when that program shares writing but not deletion, the replacement is tried again for half a second, and the file compared again each time.
- **Taking turns.** Formwork writers, `version bump` included, take turns through a lock file in the temporary folder.
- **Swap.** On macOS and Linux, where the file system can swap two files in one step (not exFAT or network shares, nor FAT and HFS+ on macOS), the replaced file is compared once more before it is removed. A save made in the instant before the swap is swapped back, as a file changed meanwhile. When it cannot be put back, or another program saves or removes a file between the two swaps, every version that is still there stays on disk and the command fails with an ENC-06 message that names each one. A replaced file that cannot be removed stays in a `.formwork-*.tmp` file beside the new one, named in an ENC-06 warning (`ENC-06.replaced-left`). An error of the swap that does not mean "not supported" is reported, and the file is left alone.
- **Late writes.** On macOS and Linux the compared file stays open, so a program that writes into it after the last comparison is seen once it is replaced and warned as overwritten (`ENC-06.source-overwritten`). Not seen are: without the swap, a save through a rename in the instant between the last comparison and Formwork's rename (on Windows, any save in that instant), a save into a hard-linked file during its in-place copy, and a late write that keeps the file's size and modification time.
- **Attributes.** The new file gets the permissions and extended attributes (Finder tags) of the old one. An attribute that cannot be copied is named in an ENC-06 warning.
- **Hard links.** A file with other hard links (on Windows, from its link count) is written in place instead, so the other names see the new content: the new bytes are complete and on disk beside it before they are copied over it in one pass. A crash during that copy leaves it half written, with the whole new content in the `.formwork-*.tmp` file beside it. A failed copy keeps that file and names it in the error.

## The PDF and the web page in the result

The plain output lists each path, and the PDF line ends with its engine, e.g. `report.pdf (libreoffice)`. In JSON, the `convert` value has:

| Key | Holds |
|---|---|
| `output` | The DOCX or Markdown file; the PDF when only a PDF is asked for; else the web page |
| `pdf`, `pdf_engine` | Only when a PDF is written: its path, and `word`, `libreoffice`, `onlyoffice` or `theme` |
| `pdf_error` | A failed PDF. `pdf_engine` beside it names the engine asked for (`auto` included), so a retry keeps its source |
| `html` | Only when a web page is written |
| `theme` | Only when a built-in theme is used, with an empty `profile` |

A failed PDF export next to a written document or web page is a [partial result](pdf.md#partial-result): the command prints the written path, then the PDF error on stderr, and exits with `1`. With `--json`, the value has both `output` and `pdf_error`.
