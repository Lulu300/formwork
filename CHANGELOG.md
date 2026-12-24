# Changelog

All notable changes to Formwork are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [4.15.1] - 2026-12-24

### Changed

- App: the front end is built with SvelteKit 3, which clears the three `npm audit` findings of SvelteKit 2.

### Fixed

- `convert -o report.pdf` without `--to` wrote Markdown or a DOCX into the `.pdf` file. The extension of `-o` (MCP `output` without `formats`) now chooses the format (`.docx`, `.md`, `.markdown`, `.pdf`, `.html`, `.htm`), and an extension that names another format than the file, or `.docm` for a DOCX, fails before anything is written. Any other extension, or none, still works for a DOCX or a Markdown written alone; with a PDF or a web page it is refused, as before.
- A DOCX with comments or tracked changes was replaced by its own review file when `<name>.review.md` was a link to it and existing files were replaced. The conversion now fails before writing anything.
- Reading back a Word file where one column got a width in Word now gives the TBL-06 warning, also when the other columns keep automatic widths.
- A table that spans the page no longer gives the TBL-06 warning after a split of its cells or columns, or after two columns were joined in every row, in Word: nobody set a width. Widths set by hand that still fill the page, within half a point of multiples of a share of up to twelve, go unseen, and a split or a join that needs more than twelve equal shares of the page may still warn, as may one after a column was added or deleted.

### Compatibility

- An `-o` whose extension cannot hold what is written (another format than `--to`, the input's own, a web page from Word, `.docm` for a DOCX) now exits with 1 instead of 0, and so does `keep-both` with an `-o` that names the input file, which moved to `_2`. Without `--to`, an `-o` in `.pdf` or `.html` now makes that format: a PDF needs a PDF engine or a theme.
- Reading back a Word file where one column got a width in Word now ends with exit code 2, because of the TBL-06 warning, and one where cells of a table that spans the page were only split or joined can end with 0. It was the other way round.

## [4.15.0] - 2026-12-23

### Added

- Read-back warnings for sizes that Markdown cannot hold and that were dropped in silence: column widths set in Word (TBL-06) and pictures resized in Word (IMG-02), one warning per document with the number of tables or pictures, and each resized Mermaid diagram (MER-01). A size that Formwork writes gives none, also once Word or LibreOffice saved the document. Column widths in a table with a fixed layout, as LibreOffice gives every table, never warn: nothing tells who set them. Known limit: a width set on one column only, the others staying automatic, gives no warning yet.
- Read-back warning for ordinary pictures cropped in Word, which come back whole (IMG-02): one per document, with the number of pictures. Cropped Mermaid diagrams already warned.

### Changed

- The MCP server runs each tool call that reads a document, a template or a whole profile in a helper process, so its memory no longer grows. On the Mac, after 100 conversions of a document with 10 pictures of 700 KB: 7 MB instead of 480 MB. A call takes about 10 ms more. A helper that crashes fails its own call only, and a server that is killed leaves no PDF engine running.
- A cancelled MCP call also stops the render of a Word preview and the drawing of Mermaid diagrams. A document with diagrams that is not written yet is not written.
- The app's "Check" runs in the CLI installed with it, as its conversions do, so the app no longer keeps its memory: up to 60 MB after one check on the Mac.
- Converting a document with pictures to or from Word takes much less processor time, most of all on Apple Silicon, and the more so the larger the pictures or the more often one is used.

### Fixed

- A crafted or damaged file no longer takes gigabytes of memory, or crashes the conversion, through a count it holds: a huge `w:gridSpan` or `w:gridBefore`, a `rowspan` or `colspan` over many rows of an HTML table (TBL-09), a note referred to thousands of times (FTN-01), fields, quote ranges and text boxes nested in each other (HTM-01, WRD-03). What is lost gives a warning. A Word file whose XML nests more than 512 levels deep is refused with an error instead of overflowing the stack.
- A Markdown file with thousands of HTML tables side by side, or lists nested hundreds of levels deep, no longer crashes the program: every table is kept, and lists past 64 levels are flattened with a warning (`LST-03.flattened`). The PDF from a theme still fails with an error when lists or quotes nest more than 31 levels deep (SMP-10).
- A paragraph or a table cell that holds many amounts (`5 M$`) beside code, a backslash escape or a tag such as `<br>` no longer slows down the conversion of a long document.
- With `join: comma`, a value that holds a comma and a space ("Paris, France") comes back whole from Word when it is an option of the field, another name of an option or the default, not only when the document already held it, and also in a Word file without Formwork's data or when typography changed it (`Wait...` shown as `Wait…`). A list whose values are all known no longer warns. A new value typed in Word with a comma still reads as two. The warning now also comes when the list has no more values than before, if two new values follow each other; `Paris, Texas` typed where `Paris` is a known value still reads as two without it. The warning (WRD-11, WRD-09) says how to fix the Markdown (TPL-41).
- A Word file without Formwork's data no longer gives an untouched default back as a value of the front matter when typography changed how Word shows it (`Wait...` shown as `Wait…`), for text, lists, authors and document properties, or when the default of a check-box group or a closed drop-down list names its option in another case or by an alias (`restricted` or `Limitée` for `Restricted`). An edit that only changes the case is still read in a combo box, a text or a property, and between two items of a list, or two check boxes, that differ only by case (WRD-09). Markdown to DOCX checks the box with the exact text: it always checked the first of two such boxes (TPL-06).
- Write-back and `version bump` on macOS (APFS) and Linux: a save made by another program in the instant before the Markdown is replaced is put back instead of lost, and when that is not possible every version stays on disk and is named (ENC-06).
- Windows: replacing a file (write-back, `version bump`, `--force`, profiles, settings) no longer fails as "read-only" while another program, or another Formwork job, reads it. When a program shares writing but not deletion, the replacement is tried again for half a second, then the file is reported as held (ENC-06).
- In a table cell, amounts (`5 M$`) after an escaped backslash and a pipe (`\\|`) stay text, as they do outside a table, instead of becoming a formula (MTH-01).
- When two other names of a field's options differ only by case, a value now takes the option of the one written the same way, not the first of the two (TPL-22).
- App: a long organization menu stays in the window and scrolls. It ran off the bottom.
- App, Settings: when the look-up of the system's font folders fails, a message says so, and the next visit looks again. The list stayed empty without a message.

### Compatibility

- The hidden CLI command `app-job` is now `run-job`, with protocol 2. The app needs the CLI of its own version, as before.
- Reading back a Word file with pictures resized or cropped in Word, or columns resized there, now ends with exit code 2, because of the new warnings (IMG-02, TBL-06, MER-01). It was 0 when nothing else warned.

### Library API

- `formwork-core`: `home::write_keeping_flushed` takes an `Option<&Unchanged>` instead of the `ready` check; new type `home::Unchanged` and new field `home::Written::left`, the replaced file that could not be removed. Removed: `home::write_keeping` (use `write_keeping_flushed`) and `FamilyPackage::family_from_bytes` (use `family_from_reader`).
- `formwork-ops`: the `job` module (`Job`, `Failure`, `FailureKind`, `NoHelper`, `run`, `serve`, `HELPER_COMMAND`, `PROTOCOL`) replaces `app_job`; `render_preview`, `check_file` and `check_markdown` take a `Cancel`; new `CliRenderer::with_cancel`. Removed: `with_time_limit` of `CliRenderer` and `CliCompiler`.
- `formwork-docx`: new `Inline::children`.
- `formwork-pdf`: `remove_killed_exports`.

## [4.14.0] - 2026-12-18

### Added

- Parity across the app, the CLI and the MCP server: what one surface does, the others do.
- App, fields: the field editor offers the Markdown key a field reads (`source`: its own key, another field's key or a typed key, refused when fields read each other's keys in a loop), a text, date or version format for any field, a typed place name for any target (`#n` included), up and down arrows (and Alt+↑ and Alt+↓) to reorder fields, and the other names of each value (`option_aliases`).
- App, conversion form: a property field that copies another field (a document property, or a second field that reads the same key) is shown greyed and read-only, with the value of the typed field live and a note saying which field it follows; the typed field says which properties it also fills. A copy is not required, not counted as filled and not sent.
- App, profile editor: a new Advanced tab for the options that had no screen (`first_h1`, `strip_heading_numbers`, `date_format`, `code_theme`, `thematic_break`, `styles_from_samples`, `author_separator`, `pdf_engine`), the version table (columns, date format, order, removal) and the style of each role, picked from the styles of the variant's template. Appearance has a "PDF from the theme" switch, and Typography a switch for `typography.enabled`.
- App, document tools on the work screen: "New version…" (note, author, minor or major, as `version bump`), a small button that opens the whole `history` as a table (add, edit, move, remove, with a calendar), "Check", "Info", and `author`, `toc` and `lang` of the document. A history edit made from an older reading of a file that changed meanwhile is refused (ENC-06).
- App, options of one conversion, in an area under the planned files: PDF engine, layout off, typography off, formulas and Mermaid (the document's and the profile's value shown as the default), and the output name or path, with a wrong extension named at once.
- App, template tools: "Check the template" on demand from a language's card, with Accept and Restore while a replace is pending, and "Inspect a Word template…" in the Profiles header, which lists a template's fields, places and styles without creating a profile and can hand the file over to a new profile.
- CLI: `profile set` changes the name, organization, kind or output file name of an installed profile (an empty value clears an optional one); `profile template styles` lists a template's styles; `profile import --dry-run` prints what each profile of a file would become; `profile dir --set` and `--reset` take `--conflict ID=replace|keep` and `--on-conflict` for a profile folder copy or move; `--math on|off` and `--mermaid on|off` switch formulas and diagrams for one conversion.
- MCP: eight new tools, `set_profile`, `set_default_language`, `template_styles`, `remove_all_profiles` (with `confirm`), `profile_folder` (`set`, `reset`, per-profile `choices`), `export_theme`, `list_themes` and `theme_words`, 35 tools in all; `convert_markdown` takes `math`, `mermaid` and `write_back` and always reports `input_updated`; `values` takes a list for a field with `multiple`; `save_profile` with a theme and no template takes several languages; `render_profile_preview` takes `output` and `force`; `import_profiles` with `dry_run` also returns `planned`, the outcome of each profile. A test compares the tool tables of the spec and the guide with the registry.
- The Markdown starter shows every possibility: a `multiple` field is a YAML list, the commented `toc` and `formwork:` options (all 13, with `theme` and `pdf`), the author list, which key a title comes from and which property a field also fills.
- Read-back: a Word file that holds none of Formwork's data (a plain Word file, a file saved by Google Docs) is read in plain mode through the places of the profile (WP-190): content controls (the `formwork:<key>` marks of a marked template included), properties, check-box groups and the version table give their values back, a value equal to its profile default is not written, and what cannot be read or is guessed warns (WRD-09). LibreOffice 26.8 keeps Formwork's data when it saves, so it is not read in plain mode.
- Read-back warnings (FIX-78): two places of one field edited differently, or two fields of one key (the first wins, the warning names both values), a deleted table of contents (`toc: true` is dropped) and a list that comes back with more values than were stored (WRD-11).
- Maintainers: `scripts/release-preflight.sh` checks a release folder offline before it is published (the exact set of 16 files, checksums, signatures, `latest.json`, and the evidence of the checks), and the Linux CI checks share one sealed corpus (the Linux job went from 11:54 to 9:14).

### Changed

- The app runs every conversion and every Word preview render in the hidden `app-job` command of the CLI installed with it (WP-177), so the app process no longer loads the conversion engines. On the Mac (Apple M5 Pro, release builds, 3 runs each, 4.13.0 against this change): footprint of the app after a conversion and a preview 47.9 to 46.2 MB, total footprint of the app and WebKit idle 99.9 to 96.0 MB, app binary 29.5 to 25.4 MB, bundle 114.5 to 110.6 MB, with the same conversion and preview times. The helper itself peaks at 8.4 MB for a conversion and 14.6 MB for a Word preview render. Without the CLI installed beside the app, a conversion or a preview stops with an error.
- A cancelled MCP call now stops its PDF export: LibreOffice, ONLYOFFICE and Word on Windows, and its processes, end within about 0.2 s on a 120-section document (the export ran to its end, 6 to 10 s, in 4.13), and no PDF is written. On macOS, Word is asked to close the document, and a Word that Formwork started and that does not answer is stopped.
- An empty value for a key that no field of the profile reads (`--set key=`, MCP `values`, the app's cleared authors) removes that key from the front matter, also with write-back; an empty value for a field of the profile still means its default. A key that a field of another variant reads is kept, with a warning (FMT-06).
- Math and Mermaid can be switched for one conversion, over the front matter and the profile. The choice is recorded in the DOCX's embedded front matter, so DOCX → MD reads the body as it was made and shows that `formwork:` key. Markdown options given for a Word document (math, Mermaid, layout off, typography off) warn once (PDF-10).
- The `output_name` of a profile with an unclosed `{` or an empty `{}` warns when it is saved, by every surface (PRF-02); `profile set` refuses it.
- The new keys that MCP `write_back` adds from `values` go at the end of the front matter in alphabetical order, not in the order the call gives them; existing keys stay in place.
- The macOS call that was meant to return freed memory (`malloc_zone_pressure_relief`) returns no page on macOS 27, so it is no longer called; Linux and Windows still trim.

### Fixed

- Files and write-back (FIX-79): a file with other hard links is detected on Windows too and written in place; the new bytes are always complete and on disk beside the file before they are copied over it; write-back and `version bump` compare the file twice, once when the new file is ready and again just before the replacement, and on macOS and Linux a program that writes into the file after that is reported (`ENC-06.source-overwritten`).
- Replacing an existing file on an SMB share from macOS failed in 4.13.0 with "Operation not supported" (write-back, `version bump`, `--force`): the flush to disk falls back to a plain one the share accepts, with one warning per file (`ENC-06.flush-weakened`), also for profile and template saves (FIX-84).
- A history or document edit made from an older reading of a file that changed meanwhile is refused with its own wording (`ENC-06.edit-refused`) (FIX-85).
- Previews, conversions and the theme page name a damaged stored template (profile, language and template) instead of failing without saying which (PRF-13, FIX-81).
- A document whose template's Normal style is numbered gets the right hashes for block reuse, so unchanged blocks come back as written (FIX-81).

### Compatibility

- The profile format is unchanged (format 3), and Formwork 4.13 and older read and write the profiles of 4.14.0. 4.9.x drops `watch_fonts`, `font_folders` and `newer_pdf_engine` from a `settings.json` that 4.11 or later wrote when it saves it (`config.json` keeps the font settings); 4.10.0 keeps every setting.
- The app and the CLI of 4.14.0 must be the same version: the app calls the CLI's `app-job` helper (protocol 1), and the installers put both in place.
- A DOCX made with a per-conversion math or Mermaid choice carries it in its embedded front matter, and converts back to Markdown with that `formwork:` key.
- Hard links: a file with other hard links is written in place, not atomically (ENC-06), on Windows too. A save in the instant between the last comparison and the rename is still not seen (on Windows, any save in that instant).

### Library API

- `formwork-core`: `HistoryEntry` derives `Serialize` and `Deserialize`; `Warning`, `Text` and `Location` can be read back from JSON (additive `Deserialize`, no signature change); new `home::write_atomic_flushed`, `home::write_keeping_flushed` and `home::Written`; `home::write_keeping` now takes a `ready` check and returns `Option<Vec<String>>` (`None` when the file changed); `ProfileStore::save_flushed` and `install_flushed`.
- `formwork-ops`: new `app_job` module (`HELPER_COMMAND`, `PROTOCOL`); `edit_document` and `DocumentEdit`; `set_profile_info` and `ProfileInfoEdit`; `change_profiles_dir`; `plan_import`; `template_styles`, `TemplateStyle` and `StyleKind`; `list_themes`, `ListedTheme` and `split_langs`; `HistoryEntry` re-exported; `ConvertRequest` and `DocumentChoice` gain `math` and `mermaid`; `Form` gains `author`, `toc`, `lang`, `history` and `hash`; `Output<T>`, `Converted`, `PdfError` and `Preview` can be read back from JSON, and so can the new edit and style types; `memory::trim_heap` does nothing on macOS.
- `formwork-docx`: `PreparedMarkdown::override_options` for a per-conversion math or Mermaid choice.
- `formwork-pdf`: `export_cancellable`, which stops an export when its `cancelled` closure returns true and writes no PDF; `export_with` calls it with no cancel.

## [4.13.0] - 2026-12-15

### Added

- MCP server: it answers `ping`, resource reads and `notifications/cancelled` while a conversion or an export runs, and a cancel ends the call at once. After 20 s with no call it releases its caches and returns memory to the system.
- App: a gallery tile that cannot be drawn or written is left out and drawn again at the next open, and a line on standard error names the theme, the language and the cause (SMP-21).
- `scripts/mcp-measure.mjs` (macOS and Linux) measures the MCP server's memory, the `ping` latency during an export and the cancel. It runs the server in its own process group and ends it on timeout, on a signal and at exit, so no `soffice` is left behind.

### Changed

- MD → DOCX and DOCX → MD are faster and use less memory. On the 100-page `perf --full` document (Apple M5 Pro, release build, 4.12.0 against this version): MD → DOCX 0.166 s to 0.091 s, DOCX → MD 0.102 s to 0.076 s, peak memory 117.1 to 95.0 MiB and peak footprint 108.3 to 57 MB. Converting that document with the CLI peaks at about 37 MB of footprint instead of 75 MB. The writer hands the blocks it typeset to the reuse check, which reads back only the blocks Word or the writer transforms (every block with an HTML comment included); the body is read once; DOCX → MD skips the second Markdown parse for plain text; regexes are compiled once; fonts are subset in parallel; and the DOCX package is compressed at a lighter level (the file is about 7 % larger). The DOCX parts are the same as before.
- The profile store reads less: listing profiles, previews, the theme page and the variant a conversion needs read the ZIP directory of each stored template instead of inflating it. Listing 10 profiles takes 1.5 ms instead of 6.1 ms, and a warm preview lookup 2.4 ms instead of 158 ms. A damaged byte inside a stored template or image now fails only a whole read, where a conversion names the template.
- A conversion to DOCX and PDF opens the DOCX once, changes it for the PDF engine and saves it, instead of reading the file back for each engine, and the theme helper receives its files through a temporary folder rather than in its request.
- MCP server: tool calls run on a small pool, two at a time (a third waits), so a long export no longer blocks the protocol. `ping` during a PDF export is answered in 0 ms where it waited about 1.4 s. After a cancel, the LibreOffice, Word or ONLYOFFICE export itself runs on for about 1.7 s.
- App: commands run on a blocking pool and give memory back after a heavy one; the window clears its browsing data when it is hidden or minimized; WebView2 is suspended while the window is minimized and idle; the system font names are listed once per session and only when a font menu opens; and the font menus draw only the rows in view. Window focus no longer starts a burst of folder reads: pinned folders are opened once and in parallel, the history is read once, and a file whose content did not change is not written again (pinned folders, history, `config.json`, `settings.json`). The theme gallery draws its tiles in one helper run (77 ms instead of 1.6 to 3.1 s cold, 86 KB on disk instead of 569 KB), a theme's page 1 is cached, and its pages 2 to 4 load when the pager opens. Idle footprint is 102 MB (101.6, 102.9 and 102.3 MB, load 7 to 9) and 127 MB after the tour of the three main screens (128.0, 126.6 and 136.5 MB); the app's own process stays at 31 to 38 MB. The WebKit helper reads about 10 MB higher than for 4.12.0 on this machine, also for a 4.12.0 build rebuilt the same day.
- A lazily loaded dialog shows a spinner while it loads, and a plain "could not load" message in English and French if it fails (the updated window included).

### Fixed

- Write-back, `version bump` and the replacement of an existing output (PDF included) keep the permissions and the extended attributes of the file, Finder tags among them, which the new file lost before. They stay atomic. A file with other hard links is written in place, so the other names see the new content; an attribute that cannot be copied is named in an ENC-06 warning (hard links are not detected on Windows).
- `version bump` on a Markdown file that another program holds or that is read-only says which of the two it is, in English and French, instead of the system's message (ENC-06).
- An empty file reserved for an output by a killed conversion is removed by the next conversion that targets it, also by "keep both" and "fail", and the names the app shows before converting match the conversion (ENC-06).
- A field with `multiple` on a date, version, language, profile or table-of-contents source keeps its picker when marked, instead of becoming a text control (TPL-41).
- With `join: comma`, a value that holds a comma and a space ("Paris, France") is no longer split into two when another value is edited in Word. A value newly typed in Word with a comma and a space inside still reads as two (TPL-41).
- App: the home page's modified count and the latest conversion of a pinned folder no longer show a stale reading, and the newest conversion names the source of an output that two conversions share.

### Compatibility

- The profile format is unchanged, and Formwork 4.12 and older read and write the profiles of 4.13.0. Previews and the theme page cache are drawn again once, under new keys, and the gallery tiles in a new folder.
- The CLI and the app of 4.13.0 must be the same version: the protocol of the theme helper went from 1 to 3. The installers put both in place.
- A new Unix dependency, `xattr` 1.7, copies extended attributes.
- A file with other hard links is written in place, not atomically (ENC-06): a crash in the middle of that write leaves it half written.

### Library API

- `formwork-docx`: removed `pdf_copy`, `libreoffice_copy` and `onlyoffice_copy`. Use the new `PdfCopy` (`open`, `for_libreoffice`, `for_onlyoffice`, `into_copy`), which reads, changes and saves once for any number of engines.
- `formwork-core`: added `ProfileStore::load_variant`, `load_previews` and `load_summary`, with `PackageSummary`, `PreviewSummary`, `VariantPackage`, `VariantPreviews`, `FamilyPackage::variant` and `variant_previews`; `Field::holds_several`; and `home::write_keeping`, which writes a file as guarded writes do and returns the warnings of the attributes it could not copy.
- `formwork-ops`: added the `memory` module (`track_job`, `ActiveJob`, `has_active_jobs`, `on_idle`, `trim_heap`, `trim_working_set`), `theme_pdf::render_gallery_tiles` and `CliCompiler::run_all`; `theme_pdf::PROTOCOL` is 3.

## [4.12.0] - 2026-12-13

### Added

- App: a profile can be deleted from its card in the list, without opening the editor.
- App: the conversion form shows a field's profile default as its value, marked "par défaut" until edited and not written to the Markdown unless changed. A field with options is a list, or a multiple-choice list when it takes several values; a field with several values and no options is a multi-line box; a date field has a calendar that writes the day in the field's format.
- Layout: two new Word settings, also in the app's Layout tab. `tables.align_numbers` right-aligns table columns that hold only numbers or amounts, even without `---:` in the Markdown (LAY-20). `lists.keep_with_intro` keeps a list on the page of the paragraph that introduces it, and moves a list of up to 8 items to the next page whole (LAY-21).
- Templates: fields with several values. A field with `multiple: true` takes a YAML list in the front matter, or one value per line in `--set` (repeated), MCP `values` or the app, and Word shows them one per line or, with `join: comma`, on one line separated by commas; a checkbox group checks a box for each, and DOCX → MD gives them back as a list. `options` now lists the values to pick from for any field, not only a checkbox group (TPL-41).
- App: the field editor offers values to choose from for any field (add, rename, reorder, remove), a "Several values" switch with how they are written (one per line, or on one line separated by commas), and the conversion date as the first date default. A Word drop-down list keeps its items in the editor, which could lose them before; renaming a value keeps its old text as an alias.
- Profile option `toc_update_on_open` (Layout tab, off by default): Word asks, on opening, whether to update the fields, and may then ask how to update the table of contents; after that it fills the page numbers.

### Changed

- App: every setting of the Layout tab offers, the table width included, "Comme le modèle". Where no template can carry the setting (page break after headings, captions, number columns, lists kept with their introduction, TOC page numbers, one proofing language) it reads "Comme le modèle (rien n'est changé)", and the page break after the TOC shows its default, "Comme le modèle (saut de page)". Saved profiles keep their meaning.
- Bake into the template: the table width, rows split across pages and cell padding now go into the template's table style, so they leave the profile, as the default borders already did; a template without the profile's table style keeps them, and says why (LAY-09). The bake window says whether each rule leaves the profile, why "Bake" is disabled when it is, what ticking a style language does, and offers to save first when other changes are not saved yet.
- Word output: a table with no width rule now spans the page when the profile's table style is 100 % wide, and its rows stay whole when the style keeps them whole, in LibreOffice too (LAY-09). Other templates give the same tables as before.

### Fixed

- App: the Layout tab's "Modèle :" hint for table width and split rows follows the table style alone, as "Comme le modèle" does (LAY-09). The bake window says that baking into the table style also changes the template's own tables that use it. `Table Grid` shows as "Grille du tableau" in French.
- App: the profile editor no longer shows a document property as kept in sync when it is not. "Linked document properties" in the Fields tab lists Title, Subject, Author and the other properties the profile writes or links, profiles made before 4.10 included; a switch is on only when the link can be made in the template, and otherwise is off with the reason and what to do, such as "Add the field". A conversion now warns when the field that shows a linked property names a control the template does not have (TPL-40).
- App: a property field added with "Add the field" takes the property's name as its label and its front matter example reads the right key, instead of `title-2`.
- App: the Appearance settings ask for the system fonts once per visit; leaving the tab releases the list and a late answer is ignored (FIX-412a).
- Conversion: when the Markdown is edited or removed while Formwork writes the outputs, write-back keeps the file as it is now and keeps the outputs already written, with warning ENC-06, `input_updated: false` in JSON and exit code 2 (success with warnings). Two conversions to the same output follow the chosen existing-file policy: "fail" lets one through, "keep both" writes both (FIX-412b).
- Fields with several values keep them on a second conversion. Dates edited in Word come back as ISO dates, a decimal comma in a value is kept, and an invalid date edit keeps the earlier values with a warning (WRD-11). A field that reads a single-value key such as `title` refuses extra values and says why (FIX-412c).
- App: the field editor follows the key a field reads (its source or its own key): it offers "Several values" only where that key accepts them, says why otherwise, lets an incompatible setting be turned off, and shows a YAML example that matches (FIX-412c2).
- Templates: a field with options and several values works in a marked profile. Its Word control stays a text control, one value per line (or on one line with `join: comma`), instead of becoming a drop-down list that kept only the first value (a date field with several values likewise stays text instead of a date picker), and the app's field editor now offers "Several values" for it; turning "Several values" off makes the control a drop-down list again. A `--set` given twice for a key that takes one value is refused instead of joining the two, and extra values typed in Word for such a key keep the earlier value with a warning (WRD-11) instead of failing the read. The editor says that a value holding ", " comes back as two after an edit in Word with commas, and advises one per line (FIX-69, TPL-41).
- A value of several lines saved by Word in a document property (such as Status) comes back with plain line breaks, without a WRD-11 warning. Write-back to a Markdown file that another program holds or that is read-only keeps the outputs and the file as it is, with warning ENC-06 and exit code 2, instead of failing with the system error (FIX-71).

### Compatibility

- Formwork 4.11 and older drop these 4.12 keys when they save a profile: `multiple` and `join` on a field, `options.toc_update_on_open`, `tables.align_numbers` and `lists.keep_with_intro` of the layout. The 4.11 app also drops the `options` list of a field whose target is not a `choice:` content control, since 4.12 uses it for date and text fields too. Keep the 4.12 profile file until every editor of the profile has 4.12.
- A 4.12 bake removes `tables.width: page` from a profile whose template table style carries the width. A 4.11 user then gets content-width tables from that profile, because 4.11 writes a direct table width and Word ignores the style's (LAY-09).

### Library API

- `formwork-core`: removed `RuleSource::SampleTable`; the layout report's `table_width` and `split_rows` now come from the table style alone, and a template without a table style reports `On` with no source.
- `formwork-core`: `Field::multiple`, `Field::join` (`Join`), `ResolvedField::values`, `FrontMatter::items`, `front_matter::value_lines`; `formwork-ops`: `FormField::multiple` and `FormField::join`. A struct literal of `ResolvedField` or `FormField` needs the new fields.
- `formwork-docx`: added `property_links`, `PropertyLink` and `LinkBlock`; `formwork-ops`: added `profile_links`, `template_links` and `LinkQuery`.
- `formwork-docx`: `Place::drop_down` (serialized only when true, also in `ProfilePlace` and MCP `template_places`): the place is a Word drop-down list. A struct literal of `Place` needs the new field.
- `formwork-core`: `LayoutRules::table_width` is an `Option<TableWidth>`, `None` following the table style. `formwork-docx`: `BakeChange::TableWidth`, `BakeChange::SplitRows`, `BakeChange::CellPadding` and `KeptReason::NoTableStyle`; `formwork-ops` re-exports `TableWidth`. A match on `BakeChange` or `KeptReason` needs the new variants.
- `formwork-core`: `Options::toc_update_on_open`, `Layout::lists` (`ListLayout`), `TableLayout::align_numbers` and `LayoutRules::{align_numbers, keep_list_intro}` are new public fields: a struct literal of any of these types needs them. Added `front_matter::holds_several`. `FrontMatter::set_list` now joins the items of `title`, `subtitle` and `status` with a newline and refuses extra values for the other single-value keys.
- `formwork-docx`: `LayoutKey::AlignNumbers`, `LayoutKey::KeepWithIntro` and `KeptReason::Lists` are new variants of exhaustive enums; `KeptReason::Tables` now means only the number columns.

## [4.11.0] - 2026-12-12

### Added

- App: the template check offers "Repair" for a SharePoint properties part an ONLYOFFICE save broke, which repairs the profile's stored template once instead of in every output (TPL-39).

### Changed

- CLI, MCP and app: the ONLYOFFICE font watch switch and the added font folders are stored in `config.json`, so the CLI and the MCP server use the same ones as the app (PDF-16). The app moves its values there on first start.

### Fixed

- App: live changes on Windows no longer hold watched folders while the window is minimized or hidden, and let go of a drive as soon as Windows asks to eject it; on every OS, an outside change made while the app writes another profile or file shows at once, and a profile folder changed in `config.json` (`formwork profile dir --set`) is followed without a restart.
- PDF: an ONLYOFFICE PDF of a DOCX edited in another app or made by hand shows the `IF`, `STYLEREF`, `REF` and `DOCPROPERTY` results Formwork works out, not the stale ones the file stores (FLD-04); a font folder that merely changed no longer makes the font list stale nor delays the PDF by 20 s with a warning, since Formwork now looks for font files the app has not listed; on Linux the hidden font refresh needs `Xvfb` instead of `xvfb-run` (PDF-16).
- Templates: a Word document made from Markdown holds the filled value in every bound copy, headers and footers included, also those without a tag or title, not the template's sample text, so ONLYOFFICE, a preview tool or a text search shows it (TPL-38).

### Library API

- `formwork-docx`: added `onlyoffice_copy`.
- `formwork-core`: `Config` has the new public fields `watch_fonts`, `font_folders` and `extra` (the keys of `config.json` it does not know, kept when it is written), so a struct literal of `Config` now needs `..Default::default()`; added `home::font_watch`.
- `formwork-docx`: added `repaired_properties`.
- `formwork-ops`: added `repair_template` and `apply_font_watch`; `CheckFix::RepairProperties` (a new variant of an exhaustive enum).

## [4.10.0] - 2026-12-12

### Fixed

- PDF: a PDF that ONLYOFFICE makes from Markdown shows the filled value in the header and footer copies of a bound field that have no tag or title, not the template's sample text, and a LibreOffice profile preview no longer shows a nested `IF` field of a header twice (TPL-38, FLD-04).
- PDF: on macOS, the LibreOffice engine uses the fonts installed on the Mac (system, `/Library/Fonts`, `~/Library/Fonts`), so Arial and a template font no longer fall back to Liberation or Linux Libertine (PDF-12).

### Added

- App: profiles and preview images saved by the CLI, the MCP server or another window show at once, without a restart: the app follows OS file events (no polling), and a default profile removed elsewhere falls back to `default` as at load.
- App: the open profile editor, the work screen's Markdown file and the pinned folders follow outside changes live; an editor with unsaved changes says "This profile was changed elsewhere" with Reload instead of being overwritten, and saving over a newer profile asks first.
- App: the conversion form groups the document property fields under "Document properties", and the profile editor links a property field to its content controls with a switch, or says why it cannot (TPL-40).
- PDF: a third engine, ONLYOFFICE, exports through the `x2t` converter of an installed ONLYOFFICE Desktop Editors or Euro-Office, on macOS, Windows and Linux. It is chosen with `--pdf-engine onlyoffice`, MCP `pdf_engine` or the app's Settings, never in a profile or a front matter, so that Formwork 4.9 reads every profile and document 4.10 writes. `auto` tries it after Word and LibreOffice. The app must have been opened once, for its font list (PDF-13); a font installed only as a variable font warns (PDF-14). It fills in the page numbers of the table of contents, which `x2t` does not update, by exporting twice: once with placeholders as wide as the numbers, then with the page each TOC link of that PDF points to, as the section numbers it (Roman front matter, restart at 1), and checks the result; a third pass runs when the numbers moved pages, and a PDF still off warns (PDF-17). A TOC whose entries are not links keeps its stored numbers with a warning, as do page references outside the TOC and tables of figures (PDF-15).
- PDF: ONLYOFFICE sees the fonts installed since it last started: Formwork compares the font folders with the app's font list when the engine list is shown and before an ONLYOFFICE PDF, and starts the app hidden to list the fonts again when a folder is newer (PDF-16). Settings has a switch and extra font folders.
- Templates: option aliases now serve drop-down lists as they serve checkbox groups: `access: Limitée` picks "Restricted" in the English variant with no TPL-25 warning, aliases are shared between checkbox groups and drop-down lists of a family, and a replace that turns one into the other carries them over (TPL-22).
- Templates: bound fields out of sync: when Formwork converts a DOCX to Markdown or exports it to PDF, a field bound to data (`w:dataBinding`) whose copies and stored value disagree, as LibreOffice and ONLYOFFICE leave them, gets the edited value in every copy and in its store (the stored value when it alone was edited), with a warning naming the field and both values; two different edits warn with both and the first one is used. The Markdown reads that value, and the PDF engine gets a copy with it; the file itself is never changed (TPL-38).
- Templates: SharePoint properties part repaired: a SharePoint `p:properties` custom XML part that an ONLYOFFICE save left without its root, which LibreOffice refuses to open, is wrapped back in `p:properties` in each document Formwork makes from a template that holds it and in the copy of a DOCX handed to a PDF engine, with a warning; `profile template check` and MCP `check_template` list such a template part as a problem (TPL-39).
- Templates: fields for every document property, and properties linked to fields: a new profile gets one optional field per standard property (title, subject, author, keywords, description, category, status, company, manager, abstract, publish date, company address, phone, fax and email), with the template's values as defaults, which the Markdown starter writes. `prop:` now writes and reads the extended (`Company`, `Manager`) and cover page properties (`Abstract`, `PublishDate`…). A variant's `linked_properties` binds a property to the content controls of its field, as Word's Quick Parts do, so that Word keeps the property and every place in sync; a link Formwork cannot make (a custom property, a value shown in no content control) warns and fills as before (TPL-40).
- Templates: Word fields worked out: the `IF`, `STYLEREF`, `REF` and `DOCPROPERTY` fields of a template (nested ones included, such as an access level shown by `IF "{ STYLEREF … }" = "☒ …"`) get their result stored in each DOCX Formwork makes, so ONLYOFFICE shows it too, and the LibreOffice PDF shows an `IF` over another field, or a character-style `STYLEREF`, as Word does. A `STYLEREF` whose style occurs more than once depends on the page and is left to the app; a field Formwork cannot work out stays as it is, with a warning (FLD-04).

### Library API

- `formwork-core`: `Variant::linked_properties` and `VariantSettings::linked_properties` (the `linked_properties` key of a variant, TPL-40).
- `formwork-core`: `Profile` has the new field `linked_properties`. `formwork-docx`: added `add_property_fields`.
- `formwork-docx`: added `libreoffice_copy`. `formwork-pdf`: added `engine_for`.
- `formwork-docx`: no breaking change. Added `pdf_copy` and `broken_properties_warning`; `OpenedDocx::open` syncs bound fields in memory and `docx_to_markdown_opened` gives their TPL-38 warnings.
- `formwork-core`: `PdfEngine::Onlyoffice` (a new variant of an exhaustive enum). `formwork-pdf`: `Engine::OnlyOffice`; `export` returns warnings for it.
- `formwork-pdf`: added `engine_warning`, `set_font_watch` and `default_font_folders` (the ONLYOFFICE font watch, PDF-16).
- `formwork-pdf`: added `export_with`, which exports with an engine already chosen (`export` is `engine_for` then `export_with`).

## [4.9.0] - 2026-12-11

### Fixed

- App: opening Formwork on an empty Formwork folder is a first start and shows no "Formwork has been updated" window; the folder counts as one an earlier version used only when it holds `settings.json`, `config.json`, `history.json`, `pinned.json` or `profiles`.
- Linux packaging: the AppImage build tools (AppRun, linuxdeploy and its AppImage plugin) are pinned by version and SHA-256 in `scripts/package-linux.sh` instead of the moving `continuous` tag, so a build downloads nothing else and a changed file stops it.
- French dates show the first of the month as `1er` (`1er septembre 2026`) when the format has a one-letter day and a month name, as French Word does, so that Word keeps the `w:fullDate` of a date picker Formwork fills when it saves the file again (FMT-07).
- App: lower idle memory by loading non-home screens, dialogs and the inactive UI language on demand, keeping only Latin UI font subsets, bounding the desktop app's Tokio worker pool (2 to 4 threads), streaming profile ZIP metadata on listing, running the web view in ephemeral mode (plus disabling WebKitGTK's page cache on Linux) and returning freed host allocator pages to the OS after startup and heavy commands.
- App: lower active and post-browse memory by serving compact 280 px preview thumbnails for cards, gallery tiles and pager strips, replacing CSS `filter: brightness(0.9)` in Dark/OLED themes with an overlay to avoid GPU compositing layers per card, releasing `syntect` syntax tables and the system font index when conversions finish, streaming single entries and theme files from profile packages, unmounting hidden Settings sections and the inactive Profiles list, releasing editor font lists and finished theme render requests, bounding concurrent theme gallery renders to 2, and suspending WebView2 on Windows while minimized with no active conversion.

### Added

- Version table rows in a Word repeating section, one item per row, as a template made for Word's + button has them: `inspect` finds them and takes the date format from the date picker of the date cell; each `history` entry gets its own item, its date picker filled with the date (`w:fullDate` set, no placeholder look), and the section stays so that + still adds a row with a working date picker (with an empty `history`, one empty row stays, which prints nothing and reads back as no entry); rows added in Word read back, a picked date included. A cell that holds a content control keeps it in every row, without its title, tag or data binding, so that no field fills it. A section Formwork cannot use is left as it is, with a warning (TPL-37).

### Library API

- `formwork-core`: no breaking change. Added: `FamilyPackage::family_from_reader`, `FamilyPackage::read_entry_from_reader`, `FamilyPackage::theme_files_from_reader`, `ProfileStore::read_entry`, `ProfileStore::load_theme_files`.
- `formwork-docx`: `theme::syntect_sets` replaced by `theme::syntect_themes` and `theme::syntect_syntaxes`; added `release_caches`.
- `formwork-ops`: no breaking change. Re-exported `release_caches`.

## [4.8.0] - 2026-12-09

### Added

- Linux: an AppImage, `Formwork-<version>-linux-x86_64.AppImage`, the app and the CLI in one file that runs without installing; started with arguments or through a link named `formwork`, it runs the CLI. The app now installs its updates on Linux: the `.deb` after an administrator password prompt, the AppImage by replacing its own file; each updates from its own format (`latest.json` names one file per format).
- App: a progress bar follows the download and the install of an update; after the update, the app comes to the front and a short window says "Formwork has been updated to <version>", with what changed for users in the interface language (`app/src/lib/whats-new/`, one file per language) and "Full changelog", which opens the release page. The update banner's text and buttons now sit on one line.
- Linux AppImage: the programs the app starts (LibreOffice for PDFs, the browser, the file manager, the app that opens a document) run in the user's environment, not with the AppImage's libraries, which made LibreOffice fail (PDF-11).

### Library API

- `formwork-core`: no breaking change. Added: the module `appimage` (`running`, `user_environment`).

## [4.7.0] - 2026-12-09

### Added

- Layout, seven new settings per profile language (`layout` in the profile; the report shows what the template already does, and `profile template bake` takes what a template can hold):
  - `tables.cell_padding`: the space between a cell's border and its text, 0 to 2 cm (LAY-15);
  - `tables.borders`: `grid` or `horizontal` lines for a table style that draws none (LAY-16);
  - `images.max_width` and `images.align`: the width of pictures, as a share of the text width, and their alignment (LAY-13, LAY-14);
  - `images.captions`: a numbered caption, `Figure 1: Title`, under each picture that has a title, with a Word `SEQ` field so that Word renumbers it; the label follows the profile language; a caption edited in Word comes back as the picture's title (LAY-19);
  - `body`: the first-line indent, justification and line spacing of the body paragraphs, on a paragraph style of their own, `Formwork Body`, so that the cover and the tables keep their look (LAY-17);
  - `headings.numbering`: the headings' numbers off or on, in the document and in the table of contents (LAY-18).
- Template texts: `formwork profile template texts` lists the fixed texts of a Word template (cover, titles of the table of contents and the version table, headers, footers) as YAML, with the original beside each changed text, and `--apply` writes edited lines back; fields, Word fields and check boxes are `{…}` tokens that must stay (TPL-31 to TPL-35). MCP: `template_texts` and `edit_template_texts`.
- Copy a template: `formwork profile template copy` gives a language the Word template of another language of the profile, its fields found again and its settings kept, ready to translate; it stays pending until `accept` or `restore`, and warns how many texts are still untranslated (TPL-36). MCP: `copy_template`.
- App: the Layout tab sets the 4.7 rules, in groups (tables, headings, body text, pictures, document): cell padding, default table borders, heading numbering, first-line indent, justification, line spacing, picture width and alignment, and captions; each shows what the template does, and the bake window takes them. The WORD "⋯" of a language opens "Template texts", which edits the fixed texts of the template line by line beside the original, with fields and page numbers as fixed chips, and "Copy the XX template", which gives the language another language's template and flags the texts left untranslated (TPL-36).

### Compatibility

The profile format stays 2. Formwork 4.6 reads and converts a profile with the new `layout` keys without them, and drops them when it saves the profile; a profile without them is written back byte for byte. A DOCX made with the new rules converts back in 4.6 without an error, the captions as paragraphs of their text.

### Library API

- `formwork-core`:
  - New public fields, which code that builds these structs must set: `TemplateText::renames` (what editing the text also renames in the profile, TPL-35), `Layout::images` and `Layout::body`, `TableLayout` (`cell_padding`, `borders`), `HeadingLayout::numbering`, and in `LayoutRules` the resolved picture, table cell, border, body and heading numbering rules.
  - Added: in `layout`, `BODY_STYLE`, `CellPadding`, `TableBorders`, `ImageLayout`, `ImageWidth`, `ImageAlign`, `BodyLayout`, `LineSpacing`, `Length`, `Padding` and `BodyRules`; the module `template_text` (`TemplateText`, `TextPart`, `TextEdit`, `Piece`, `pieces`, `literal`, `check_edit`).
- `formwork-docx`: no breaking change. Added: `template_texts`, `edit_template_texts`, `EditedTemplate`, `RenamedPlace` and `default_heading_list`.
- `formwork-ops`: no breaking change. Added: `template_texts`, `edit_template_texts`, `copy_template`, `EditedTexts`, and the re-exported `TemplateText`, `TextEdit` and `TextPart`.

## [4.6.0] - 2026-12-09

### Added

- App: updates. A few seconds after start, and on Settings › Advanced › Formwork › "Check", the app looks for a newer version on GitHub Releases; a banner offers "What's new" and "Install and restart", and nothing installs without that click. On macOS an app installed by the `.pkg` asks for the administrator password; on Linux the banner links to the release page. "Check for updates at start" turns the check off; it is the only network call Formwork makes, and it uses the system's certificate store, so a company proxy that inspects TLS with its own certificate works.
- Releases: each release carries signed update files (a macOS `.app.tar.gz`, beside the `.pkg`, and a `.sig` for each update file) and `latest.json`, which the app reads; the app installs only files signed with Formwork's update key.

### Changed

- Downloads: releases are published on GitHub Releases from 4.6.0, and the repository is mirrored to GitHub; the README and the guide link to the new releases page. Older installers stay where they were; their tags are on GitHub.
- Default look: a few colours of the built-in template (accent, table header tint, callout fills), the report theme accent, the docs theme code text, the dark code string colour and the theme cover pictures are replaced by new ones; the template and its previews are regenerated.

## [4.5.0] - 2026-12-08

### Added

- Layout: `layout.headings.page_break_after` makes the content after each heading of the chosen levels start a new page, without a blank page or a break in the TOC (LAY-12); the CLI, the MCP guide and the app's Layout tab ("Page break after headings") set and show it. No break is added when the next block already starts a page, and a heading in a quote, an alert or a list gets none, with a LAY-12 warning. Back in Markdown the break is not shown, so the text is unchanged. `profile template bake` keeps the rule in the profile. Formwork 4.4 and older drop the key when they save a profile that has it.

### Changed

- App: the conversion no longer sends a PDF engine when no PDF is asked, so it no longer triggers PDF-10.

### Fixed

- App: the delete dialog names the profile by its name, as its title does, not by its organization and kind.
- App: a file of a pinned folder that was never converted offers "Convert", not "Convert again".

### Library API

The public library crates are `formwork-core`, `formwork-docx`, `formwork-ops` and `formwork-pdf`. The other crates are internal (`publish = false`), `formwork` is the CLI and MCP server, and `formwork-app` the desktop app. Changes since 4.0.4:

- `formwork-core`:
  - Templates are optional, since a language can have a theme only: `Profile::template` and `Variant::template` are `Option<String>`, `ProfilePackage::template` is `Option<Vec<u8>>` (`ProfilePackage::word_template` returns it or an error), and `Variant::body` is `Option<Body>`.
  - `PdfEngine::Typst` is renamed `PdfEngine::Theme`; `typst` still reads as `theme`.
  - New public fields, which code that builds these structs must set: `Profile` and `Variant` (`align_proofing`, `page_numbers`; `Variant` also `original` and `theme`), `VariantSettings` (`align_proofing`, `page_numbers`, `theme`), `ProfileFamily::theme`, `FamilyPackage::theme_files`, `ProfilePackage` (`organization`, `pdf_from_theme`, `theme`, `theme_files`), `FrontMatter` (`pdf`, `theme`), `LayoutReport::page_numbers`, `HeadingLayout::page_break_after` and `LayoutRules::page_break_after`.
  - Added: the modules `theme` (theme records, built-in themes, `Parts`), `pending` (templates kept until a replace is accepted) and `archive` (bounded zip reads), and page number settings in `layout`.
- `formwork-docx`: no breaking change. Added: the `theme` module (input of the theme PDF and web page), `prepare_markdown` and `markdown_to_docx_prepared`, `markdown_to_docx_warnings`, `OpenedDocx` and `docx_to_markdown_opened`, template marking (`mark`, `remark`, `unmark`), `bake_template` and its report types, `proofing_warning`, `binding_warning` and `link_scheme`.
- `formwork-ops`:
  - `read_bundle` returns `Output<Vec<BundleEntry>>`, with the warnings of the packages it leaves out (PRF-06, PRF-07).
  - `replace_template` returns `Output<Replaced>`: the `TemplateReport` and the `TemplateCheck` of the new template.
  - `export_previews` takes the `Preview` to write (from `render_preview` or `preview_files`) instead of rendering it, and returns `Vec<PathBuf>`.
  - New public fields: `ConvertRequest` (`theme`, `cancel`), `Converted` (`html`, `theme`), `BundleEntry` (`parts`, `custom_theme`), `ImportedProfile::custom_theme`, `FormField::word`, `ProfileFilter::part` and `TemplateReport` (`marked`, `disabled`). `Format` has a new variant, `Html`.
  - Added: theme parts (`set_theme`, `read_theme`, `export_theme`, `new_theme_profile`, `add_theme_variant`…), the `theme_pdf` and `web_page` helper modules, `Cancel`, template checks (`check_template`, `accept_template`, `restore_template`), `mark_template`, `bake_template`, `document_choice`, `edit_profile` and `warn_unused_pdf_engine`.
- `formwork-pdf`: `page_images(&[u8], …)` is replaced by `page_images_owned(Vec<u8>, …)`.

## [4.4.1] - 2026-12-08

### Added

- TPL-30: a template with a content control bound to data by an XPath prefix its binding does not declare now warns at inspect, profile new, template check, replace and variant add, naming the control and the prefix (LibreOffice before 24.2 cannot open such documents). The binding is left unchanged.

### Changed

- Adding a language with its own template (`variant add --template`, MCP `add_variant`, the app's add language with a file) now warns about styles in another proofing language (TPL-14), as profile new does.

### Fixed

- The "sets nothing" error of `profile save` now lists every variant setting, `align_proofing` included.

## [4.4.0] - 2026-12-08

### Added

- The variant option `align_proofing` checks every template style in the document language, except code and no-proof styles. Formwork warns when a template's styles use another proofing language (TPL-14), at `inspect`, `profile new`, `profile template check` and a template replace.
- PDF-10: `--pdf-engine` (MCP `pdf_engine`) without a PDF output warns that it has no effect.
- App: a built-in theme's work screen lets you pick the document language, and Convert again keeps it.
- App: a "One proofing language" switch per language in the Layout tab, offered from the template check.
- App: the preview note says when a save moved the field marks.
- `scripts/app-screenshots.sh` takes screenshots of the app's screens in the background (for maintainers).

### Changed

- DOCX to Markdown reads each part of the document once for all fields (about 10 % less work on a 100-page document).
- `formwork check` parses the Markdown once (about 5 % less work).
- On Linux, the app's web view frees pictures no screen shows; on Windows it uses less memory while the window is minimized.
- The German, Spanish, Italian, Dutch and Portuguese theme words are reviewed.
- Small windows (900 x 600): field places, the drop zone and the theme gallery are no longer cut.

### Fixed

- A crafted `.docx` can no longer fill the memory: each part is capped at 256 MB unpacked and the whole file at 1 GB, with an error naming the part.
- A list item that starts with a heading or a table no longer comes back twice or before its list; one that starts with code or a sublist keeps it after an edit (LST-04).
- A quote that starts with a table keeps it after a Word save (QUO-02).
- `info` (MCP `document_info`) reports the language a Formwork document was made in with its region (`fr-FR`, or `en-GB` after `--lang en-GB`), not the bare variant.

## [4.3.0] - 2026-12-07

### Added

- A prepared Markdown and an opened DOCX can be reused by the library, so `--to docx,pdf,html` parses the Markdown once.
- `scripts/app-memory.sh --tour` measures the app's memory after an unattended tour of its screens.
- New warnings for hostile or looping Markdown, which is now cut instead of crashing, with the text kept: HTM-01 (tags nested more than 64 deep), FTN-01 (a footnote that refers to itself, or nests too deep), FTN-02 (a footnote that nothing refers to, or that a later one replaces) and INL-09 (an image, a footnote or a comment inside `<kbd>`).
- FTN-03: a footnote that starts with a table, a code block, a comment or a formula gets its number in a paragraph of its own.

### Changed

- Speed, on a 53-section document (about 290 KB of Markdown, 100 pages): Markdown to DOCX takes about 0.15 s instead of 0.26 s (about 40 % less), DOCX to Markdown about 0.12 s instead of 0.15 s, and the work is linear in the size of the document, with no slow case left in long paragraphs, many links or many dollar signs.
- `--to docx,pdf,html` parses the Markdown once (0.57 s down to 0.48 s on the rich test document), and the theme PDF is compiled while the DOCX and the web page are written. The theme PDF of a 20-section, 41-page document takes about 0.5 s and its web page about 0.05 s.
- `formwork check` takes about half the time and half the memory (80 ms down to 43 ms, 71 MB down to 37 MB).
- Listing profiles reads only `profile.yaml`, so a folder of 20 profiles lists in under 2 ms. The theme previews of the app are cached and stopped when an edit makes them out of date; the gallery covers are cheaper to draw.
- The Mermaid and Typst engines read each font once, and LibreOffice starts once per export.
- HDG-04 removes the typed number of a heading in a quote, an alert, a list item or a footnote, as it does at the top level.
- The theme logo in WebP or TIFF is refused with SMP-16, as the specification says.
- App memory: after browsing every screen, the app holds about 125 to 145 MB instead of 200 to 240 MB, and about 95 to 100 MB when idle. Preview pictures are freed when no screen shows them, and the macOS WebKit page cache is kept small; a cover on the Profiles screen reappears in about 20 ms instead of 5 ms.
- Settings: "CLI et IA" and "Champs" show one card per row at every width, with aligned code boxes and Copy buttons; commands wrap only between arguments, and paths and JSON blocks scroll.
- On macOS, a double-click on the top bar zooms the window.

### Fixed

- A link inside a link is split and the outer one reopened after it, in DOCX, the web page and the theme PDF, so no address is lost (INL-10).
- A table of contents inside a quote or an alert no longer breaks the report and spec theme PDF.
- A theme preview no longer stays busy after a change is undone.
- Nested links, lists in alerts, footnote numbers and list levels stay valid in the DOCX.
- A very long or very deep document (quotes nested past 64 levels, tags past 64 levels, footnotes that refer to each other) no longer crashes or loses text: the excess is flattened or cut with a warning.

### Security

- `serde_json` is upgraded to 1.0.157 (RUSTSEC-2026-0649 and RUSTSEC-2026-0650).

## [4.2.0] - 2026-12-06

### Added

- Three theme texts per language next to the header and footer: `notice` (the "Mention", a line above the title), `cover_note` (the "Note de garde", under the title block) and `closing` (the "Texte de fin", after the body). The seven themes place them in the PDF and the web page (on the cover when the theme has one). They take field tokens and inline Markdown; a picture, raw HTML or a block is shown as plain text with an SMP-20 warning. `""` shows nothing in that language, and a language that sets none shows the profile's text.
- The words a theme writes (Contents, Page, Revision history, the alert titles, 26 in all) are built in for English, French, German, Spanish, Italian, Dutch and Portuguese, and a profile can change any of them per language (`words` in the language's theme settings). The German, Spanish, Italian, Dutch and Portuguese words are new translations. A language without built-in words shows the English ones with an SMP-19 warning. `formwork theme words [--lang] [--profile]` lists them with their source; MCP `get_profile` returns `theme_words`.
- Theme typography per language, linked to the Word typography by default: `formwork profile typography unlink <id> --lang <l>` gives the theme outputs a copy to edit, `link` goes back (MCP `get_profile` returns `typography_linked`).
- `formwork profile theme export` writes `texts/<lang>.yaml` for each language (texts and words), and `profile theme set --look` reads them back.
- The app's profile editor is reorganized. General has a "Commencez ici" start area and one card per language with a Word line and a Theme line. Typography has a `Word ⛓ Theme` control. Appearance has "Textes de la langue" with the five texts per language and a "Mots du thème" dialog (search, modified only, reset). "Ajouter une langue" can open the theme words afterwards.

### Changed

- The theme's own typography rules also stop with `--typography off`.
- A theme record with an unknown word key keeps it and warns (SMP-04).
- In the app, "Emplacement (Word)" is hidden for a language without a Word template.
- MCP `save_profile`: a language's `theme` settings replace the installed ones (unknown keys stay); read them with `get_profile` and send them back whole.

### Fixed

- The SMP-19 warning names exactly the words shown in English (the figure caption word and nested alerts included; Page and of only where the theme shows them), once per conversion even with `--to pdf,html`.
- A theme word with `"`, `<` or `&` can no longer break the web page's endnotes markup.
- `formwork profile variant add --copy` and MCP `add_variant` no longer copy the source language's theme texts and words: the new language follows the profile's texts and its own built-in words.

## [4.1.1] - 2026-12-06

### Fixed

- On Windows, the PDF through Word works: Formwork drives Word through COM instead of Windows PowerShell 5.1, which hung (PDF-09). `auto` tries Word first again, as on macOS. Word exports only in a user session.

## [4.1.0] - 2026-12-06

### Added

- Marked fields in profiles: a new profile, language or replaced template keeps your file as given (`originals/` in the package) and works with a copy whose fields are invisible Word content controls tagged `formwork:<key>`, so they are found again in any language or version of the template; field edits keep the marks in step, `formwork profile template mark` (MCP `mark_template`) marks an existing profile, and `profile template export --original|--marked` (MCP `export_template`) writes either file; a replace of a marked template pairs a field marked in several places, fixing a lost field afterwards keeps the way back to the previous template, and `mark` after a replace by Formwork 4.0.x takes the template as it is for the new original and lists the fields to place again.
- Page numbers per language variant (`page_numbers:` in `profile.yaml`, "Numéros de page" in the app's Layout tab): turn them on or off, choose `number` (3), `of_total` (3 / 12) or `page_of_total` (Page 3 of 12, Page 3 sur 12 in French) and the position; each setting left out follows the template, which `inspect`, `profile show --layout-report` and MCP `get_profile` now report. The cover never gets a number, and a number that shares its line is left as it is with a LAY-06 warning.
- Bake the layout rules into the template: `formwork profile template bake` (MCP `bake_template`, the app's "Intégrer au modèle…" in the Layout tab) writes the heading page breaks, keep with next, widow control, TOC depth and page numbers into the variant's Word template, or into a fixed copy (`-o`), so that everyone using the template in Word gets them; the rules the template then follows leave the profile, and the table rules stay. It also lists the styles whose spell-check language differs from the variant's and aligns those you choose.
- Profiles may hold a theme besides their Word templates, or instead of them (`theme:` in `profile.yaml`, `formwork profile new --theme`, `formwork profile theme set|remove`, `formwork profile variant add --no-template`, `formwork theme list`, `--part` filters, MCP `theme`, `part` and `no_template`); they make the theme PDF (`--pdf-engine theme`, front matter `formwork: pdf: theme`) and the web page (`--to html`).
- The theme PDF: a profile with a theme, or a built-in theme (`--theme`), gives a PDF made with Typst, with no Word or LibreOffice (`--to pdf`, `--pdf-engine theme`, MCP and the app); its fonts (SIL OFL) ship with Formwork.
- Formulas for the theme outputs: the LaTeX that becomes a Word equation also becomes Typst math for the theme PDF and MathML for the web page, and the same formulas are refused (MTH-02).
- Web page: `formwork convert --to html` (MCP `formats: ["html"]`) writes one self-contained, offline `.html` file from a theme profile or a built-in theme (`--theme`): semantic HTML with heading anchors, tables, highlighted code, endnotes, task lists, alerts, a table of contents, inline Mermaid diagrams and pictures, light and dark colours, and only the faces of the shipped fonts it shows, reduced to its characters (`html: { fonts: system }` leaves them out); no script.
- The seven built-in themes have their looks in the theme PDF and the web page: `paper` (GitHub), `article` (LaTeX, in Computer Modern Unicode, which now ships with Formwork), `report` (cover, revision history, contents), `memo` (To, From, Date, Subject), `spec` (control table, numbered headings, DRAFT watermark), `docs` (top bar and sidebar) and `handout` (sidenotes); they read the front matter keys `organization`, `abstract`, `history`, `to` and `from`, show their words in English or French, and warn about a setting they cannot use (SMP-12).
- The app's Profiles tab edits themes: a `Word`, `Thème` or `Word + Thème` chip on each profile and a "Sorties" filter, what each profile produces with "Ajouter un thème…" and "Retirer le thème…", the "Apparence" tab (starting theme, accent, fonts, logo, cover, contents, numbering, header and footer per language, page size, web page, custom Typst and CSS) with a live PDF and "Page web" preview drawn by the CLI, new profiles started from a theme, languages without a Word template, and the custom Typst or CSS flag in the import window; turning the layout rules off now drops a pending bake.
- A profile's theme can carry a logo (SVG, PNG or JPEG, on the cover and in the running header), custom Typst and CSS ("theme API 1", sandboxed) and a header and footer per language; `formwork profile theme export` writes it to a folder that `profile theme set --look` reads back, `formwork profile preview --part theme` draws its pages in a fraction of a second (MCP `part: "theme"`), and `profile template replace` gives a theme-only language its first Word template. The `theme/` files travel in the profile and count in its hash.
- A replaced Word template is checked (TPL-23): the body start, a place for each field and a test conversion read back, each problem with its fix, without Word or LibreOffice; the previous template stays until you keep the new one or go back to it exactly (`formwork profile template check|accept|restore`, MCP `check_template`, `accept_template`, `restore_template`, the app's check panel, which also sets where the body starts in General).
- The app converts with themes: the picker filters profiles by output and lists the seven built-in themes, the work screen offers Word, PDF and Page web with "d'après Word / Thème" for the PDF, and the results, recent files, history and pinned folders know web pages and theme PDFs.

### Changed

- `formwork check` (and MCP `check_markdown`) reports what the conversion would warn, such as a missing image, a list nested too deep or an unknown code theme, by running the conversion without writing anything (MCP `check_markdown` given text, which has no folder, checks only remote images); on the torture corpus it takes 14 ms a document instead of 6 ms.

### Fixed

- On Windows, a PDF with `auto` takes LibreOffice before Word, because the Word export hangs under Windows PowerShell 5.1 (PDF-09); the PDF through Word is planned for 4.1.1. The theme PDF of a very deeply nested document gives Typst's error on Windows instead of stopping the helper.
- Importing a `.formwork-profiles` bundle leaves out a package file larger than 100 MB with a warning (PRF-07) instead of reading it whole, and the dry run (MCP `dry_run`, the app's import window) now warns for the packages it leaves out.
- Importing a profile with an enabled field that has no place in a Word template disables the field with a warning (PRF-12), so the profile can be saved afterwards.
- Leaving the profile editor without edits no longer asks to save a field whose allowed values sit on a place that is not a checkbox group.
- A field marked on a text control and on a checkbox with the same tag keeps `cc:formwork:<key>#n` pointing at the control the places listing numbers.
- A template with a Word repeating section no longer gives a document Word cannot open, even with repair: the section is left as it is, with a TPL-24 warning, and `inspect` no longer proposes it as a field.
- A template saved by LibreOffice keeps its `formwork:body` body marker, which LibreOffice moves into a paragraph.
- Word date formats such as `M/d/yyyy` and `dddd d MMMM yyyy` show and read back dates, and filling a date picker also sets the date Word keeps for it (`w:fullDate`).
- `inspect` reads a control tagged `formwork:<key>`, or the text `{{formwork:<key>}}`, as the field `<key>` instead of `formwork-<key>`, no longer proposes the sample text inside a tagged control as a second field, and takes the control's title, date format and list choices as the field's label, format and options (a title such as `Title` that only names a built-in field gives no label, so the app keeps that field's name in the user's language; a date format with a time warns FMT-07); a checkbox group marked `formwork:<key>` is found by its mark even when its label changed.
- A value that is not a choice of a Word drop-down list is written with a TPL-25 warning, and a date picker set to another language than the variant's warns (TPL-26).
- The installed programs no longer hold the folder paths of the machine that built them, which named its user account: panic messages show `/cargo/…`, `/rustup/…` or `/formwork/…` instead, and each package script fails if a home folder path remains.
- Word equations: a space before a command's argument no longer stands in for the argument, as in LaTeX: `$\hat x$` puts the hat on x, and `$\frac{a} {b}$` is a over b.
- Memory: a document with a Mermaid diagram or an SVG picture no longer reads every installed font into memory while it converts (about 460 MB, in the app too); the font files are mapped instead.
- App: the Apparence tab of the profile editor no longer makes the whole window scroll, which pushed the top bars out of view.
- App: a built-in theme converts in the language the picker shows (detected or stated), with that language's typography and theme words, and the recent files no longer tag such a conversion `UND`.
- App: a profile made from a theme shows its fields (title, author…) on the work screen, and their values reach the theme PDF and the web page; a Word output still asks only for the fields the template holds.
- App: the preview of a new theme profile shows before a name is typed.
- Unknown keys inside the nested records of a profile theme (`html`, `fonts`, `toc`, `custom`) are kept through a save, with an SMP-04 warning, as the theme's own unknown keys are.
- App: deleting a theme-only profile no longer counts Word templates it does not have.
- App: a pinned folder's header names only the formats its profile or theme can make.
- App: the PDF source of the work screen goes back to its default when the language's outputs change, e.g. once a Word template is added to it.
- Theme outputs without a Word document no longer warn that the template names no body font (MER-03), and the window of a failed theme PDF names the web page written beside it as a web page.
- A formula after dollars that stay text in the same paragraph is a formula again: in `x$^2$ and ($x$)`, `$x$` was read as text, as the 4.0.2 fix for amounts (`M$`) escaped all those dollars at once.
- The theme PDF no longer fails on a link with an empty address (`[text]()`): it shows the text, as the DOCX does (LNK-04).
- YAML anchors, aliases and merge keys (`<<: *base`) in the front matter are resolved instead of failing every conversion (up to 10 000 values once expanded, so that nested aliases cannot fill the memory), and a YAML null (`key:`, `null`, `~`) is no value instead of the text `null` or `~` (FMT-01).
- The conversion warns when it removes a manual heading number (HDG-04), as `formwork check` did.
- Links that run code (`javascript:`, `vbscript:`, `data:`) keep their text only in the DOCX and the theme PDF too, with a new LNK-10 warning, and the web page now warns about a link to no heading (LNK-01), as the other outputs do.
- Control characters a Word document cannot hold still become U+FFFD, now with one TXT-12 warning that lists them, those of character references such as `&#1;` included. In a front matter value (`title: "A\x01"`) or a link address they made a document Word could not open; they now become U+FFFD there too.
- A Markdown file with classic Mac line endings (CR only) converts: its front matter is found (ENC-02).
- A paragraph of plain text with thousands of amounts such as `x$y$` no longer takes seconds to convert: the dollars that stay text are found in one pass (MTH-01).
- Word → Markdown gives back unchanged blocks as written in more cases: HTML tables (no first row turned into a header), nested quotes side by side, redundant nested emphasis such as `**a **b** c**`, remote and missing images next to text (`![alt](url)` instead of the alt text), HTML without text, and quotes, alerts, tables and headings inside list items, which no longer move after the list. Edited, a table or a heading of a list item stays after its item with an LST-04 warning instead of a warning about alerts and quotes.
- Word → Markdown keeps an HTML comment over several lines, empty headings (`#`, `##`), and the `[ ]` box of a task in a quote of a list item, instead of a ☐ sign.
- The items of a list in an HTML table cell are lines of the Word cell, no longer glued together.
- Word → Markdown with an output file name without a folder no longer writes a second copy of an image whose name differs from the source only by case, on Linux.
- A front matter key with no value (`key:`, `~`, `null`) is written back with no value when Formwork rewrites it, not as the text `"~"` or `"null"`.

## [4.0.4] - 2026-12-04

### Added

- A language added with its own template, or a template replaced by the same document translated, keeps its fields: a field whose text the new template lacks (`TITLE` for `TITRE`, `YYYY-MM-DD` for `JJ/MM/AAAA`, a checkbox group with other labels) takes the place at the same position, with a TPL-22 warning that names both places, instead of being disabled and suggested again (`title-2`). A date takes the format of its new placeholder; a checkbox group takes its new options in order, with the default at the same position. The replace report (`profile template replace`, MCP `replace_template`, its dry run) lists these fields under `matched`.
- Checkbox options in any language: a variant accepts the options of every other variant of the family with as many options, by position, and keeps its own former labels as `option_aliases`, so one Markdown file converts in every language (`accessibilite: Limitée` checks “Restricted” in the English document, and the app's form shows “Restricted”). A variant's own option always wins over an alias. Formwork 4.0.x reads such a profile and keeps the key; 3.x ignores it.
- A language added with its own template, or a replaced template, also brings its version table settings when its header differs (a translation): the header, columns and date format, so the history is still written (TPL-07).
- App: after adding a language or replacing a template, the editor lists the fields matched by position, each with “Undo” (back to disabled), and the fields still disabled. A suggested field offers “Associate with…” (“Associer à…”) to move a disabled field, or another field of the same kind, to its place instead of adding a new one.
- Detection of the English placeholders `YYYY-MM-DD`, `YYYY-MM`, `First Name LAST NAME and Title` and `First name Last name`, as their French forms are, and of dates with the month as a word, `JJ mois AAAA` and `DD Month YYYY` (any case for the month word), which show the month in words (`dd MMMM yyyy`). Each date placeholder is its own field, keyed by its label (`Date d'applicabilité` → `date-applicabilite`), also in a label/value table where the value cell sits under another value. A field keyed by its label keeps that label, accents included, as its name in the form and in the Markdown starter.
- App: a Settings section, “Command line and AI”, explains the command line and the MCP server for AI agents: the path of the installed `formwork` command, six basic commands, copyable setup for Claude Code, Claude Desktop and Codex with this computer's path filled in, and a “Copy instructions for my AI agent” button. Nothing is sent or changed: the setup is only copied.
- Dates as you write them: a date field, `date` and the dates of `history` accept, besides ISO, the field's own display format (`03/12/2026` for `dd/MM/yyyy`) and the usual forms of the document's language: `03/12/2026`, `3/12/2026`, `03.12.2026`, `3 décembre 2026` and `1er décembre 2026` in French; `3 December 2026`, `December 3, 2026`, `December 3 2026` and `3 Dec 2026` in English; `03.12.2026` and `3. Dezember 2026` in German; `3 de diciembre de 2026` in Spanish; the day, month name and year in every language with month names. English reads a numeric date day first only when its day is above 12 (`15/01/2026`). A date Formwork cannot read keeps its FMT-07 warning, which now lists the forms that work; for `03/12/2026` in English, it says that day and month could be swapped. The version table orders `history` by the days the dates mean, then by version within a day, and places an entry whose date cannot be read by its version; the document's creation date reads `date` the same way. A date typed in Word, on the cover or in the version table, is read the same way, and a date left unchanged in Word comes back as written.
- Free-text date fields: "Free text" ("no date formatting") in a field's date formats (`format: ""`) shows the value as written, without date formatting and without a warning. A profile using free text on a field of `date` shows that date empty in Formwork 4.0.3 and earlier: update every machine that shares the profile.
- A Markdown starter for a profile and a language: `formwork new <file.md> --profile <id> [--lang <lang>]`, MCP `document_starter` (returns the text, and writes it to a file when asked) and "New Markdown document" on the app's Convert home page, in the profile editor and on the Convert screen. Its front matter lists every field with a sample value and a comment saying how to fill it (a field with a date default is commented out, so that the default applies), and a `history` list with two sample entries when the template has a version table; it converts without a warning.

### Changed

- Adding a language with its own template disables the fields whose place the template lacks, with a TPL-20 warning, as replacing a template does.
- App: a menu with no room below its button opens above it, and stays inside the window and the panel it opens in.

### Fixed

- A title written as a leading `# Heading` comes back as that heading after a round trip through Word, instead of a `title:` key with the heading gone from the body. A title from the front matter still comes back there, a title changed on the cover in Word goes back to where it came from, and a Word file without Formwork data gives its title as a heading at the top of the body.
- App: the title field of the Convert form shows the title the conversion will use, the leading `# Heading` when the front matter has none, instead of staying empty. Left as shown, the title stays in the heading and is not written back to the front matter; the same goes for the version the cover shows. A value given with `--set` or MCP `values` is written back as given, even when the document already shows it.
- The version table is read back from Word: rows added, edited or removed there update `history`, with a warning for each kind of change that lists the versions, also in a DOCX made by an earlier 4.0. Only the changed values are rewritten, comments kept, in the style and the order of the front matter; a version edited in a row edits its entry, and an entry removed with values the table does not show says so. A table that cannot be read keeps `history` as it was, with a warning naming the row.
- The document's version is the higher of `version` and the highest `history` version, compared as numbers: the cover never shows an old version when one of the two was not updated, and a warning names both (FMT-10). Converting back, `version` gets the higher of the cover and the history, with a warning. No history entry is ever made up.
- The front matter comes back from Word in the layout it was written in (key order, comments, `history` style), with only the values changed in Word patched in.

## [4.0.3] - 2026-12-03

### Fixed

- A `.docx` made from a `.dotx` template now opens in Word: it kept the template's type, so Word called it corrupt, while LibreOffice opened it. The template kept in the profile is still the file as given.

## [4.0.2] - 2026-12-02

### Fixed

- Amounts with a currency after the number, such as `12 217 M$`, `5 k$`, `US$` or `7 $),`, no longer become a formula: in 4.0.1, `Montants en M$. Le total est de 12 M$.` gave an italic Word equation. A `$` right after a letter or a digit, or right before closing punctuation or `/` (`5 $/mois`), no longer opens a formula, and one right before a letter or a digit no longer closes one; no-break spaces inside the `$` count as spaces. Write `\$` to force a dollar sign anywhere. On the way back, a dollar that would read as a formula is escaped, and a letter right against an equation is written so that the equation stays one.
- App: a window with a long text, such as a preview that could not be made, no longer shows its content as a one-line strip with a scroll bar in some macOS webviews. Every window grows with its content up to the window height, then scrolls as a whole, and the technical detail opens to its full text.
- App: “Retry” in the window of a failed preview keeps the window open while the preview is made again. When it fails with the same error, the window says so and points to the likely fix: replace the template, or open it in Word or LibreOffice to check it.
- Replacing a template that lacks where the profile starts the body (a table of contents for `after-toc`, a marker, a `Heading 1` paragraph) warns at once, in the dry run too, with a TPL-21 warning that names the variant; the profile's body start is kept. Converting with such a template fails with an error that names the language and says what is missing and how to fix it, in English and French, instead of “invalid DOCX: the template has no table of contents for body.start after-toc”.
- App: after a template replace, the editor says how many fields were disabled and which ones, since the new template has no place for them (TPL-20), with a button to the Fields section.

## [4.0.1] - 2026-12-02

### Fixed

- A Word template whose XML parts start with a byte order mark (some tools save them so) no longer breaks Formwork: replacing such a template made the app quit or gave a profile whose previews and conversions failed, because every edit landed three bytes early. Formwork now drops the mark when it opens a DOCX or a template.

## [4.0.0] - 2026-11-29

### Added

- Layout rules per language variant (`layout:` in `profile.yaml`): table width (`content` or `page`), table rows kept whole across pages, a page break before chosen heading levels, keep a heading with the next paragraph, widow and orphan control, and the depth of the table of contents. The template itself never changes. `layout: {enabled: false}` turns them off for a variant, and `formwork convert --layout off` (MCP `layout: false`) for one conversion.
- What a template already does for each layout rule, and where it says so (a style, the document defaults, the TOC field): `formwork inspect`, `formwork profile show --layout-report`, MCP `get_profile` and `inspect_template` (`layout_report`). It also names the paragraphs outside the body, such as a cover title, that a heading rule reaches. `profile save` and MCP `save_profile` take a `layout` part.
- App: a "Layout" tab in the profile editor ("Mise en page" in French) turns the rules of each language on or off, sets each one and the page break after the table of contents, shows what the template already does, marks a choice that changes nothing, and warns when a heading page break also reaches the cover.
- App: preview pages made before a change in the profile (layout, typography, template…) say they are out of date and offer "Update the preview".
- Formulas: LaTeX math (`$…$`, `$$…$$` and ```` ```math ```` blocks) becomes native Word equations, which you can edit in Word; prices such as `$5 and $10` stay text. A formula Word equations cannot hold stays code, with an MTH-02 warning that names it, and `formwork check` lists those before you convert. A formula in the title or a field stays LaTeX text (MTH-04).
- Formulas on the way back: an equation left unchanged in Word gives back its LaTeX as written; one edited or made in Word is converted to LaTeX and checked, with an MTH-05 warning when the check fails; only an equation that cannot be converted stays text (MTH-03).
- Mermaid diagrams: a ```` ```mermaid ```` block becomes a picture of the diagram, offline, for all 37 diagram types of Mermaid 12.3. Its text uses the template's body font when that font is installed and may be embedded, else outlines of the bundled Liberation Sans (MER-03). A diagram that cannot be drawn stays code with an MER-02 warning, and `formwork check` lists those. The CLI, the MCP server and the app draw them the same way: the app uses the CLI installed with it.
- Mermaid on the way back: a picture left unchanged in Word, even resized, gives back its block as written; a changed picture comes back as an image, with an MER-01 warning.
- `math: false` and `mermaid: false`, in a variant's options or under `formwork:` in the front matter, keep `$` as text and `mermaid` blocks as code, as in 3.x. In the app, they are the "Formulas" and "Mermaid diagrams" switches of the editor's Typography tab. `formwork check` and MCP `check_markdown` follow them.
- Profiles keep what a later Formwork adds to them (the themes of 4.1): unknown keys and files survive load, edit, save, import, export and template replace. A profile that needs Formwork 4.1 is skipped by `profile list` and by a bundle import, with a PRF-06 warning, and importing it alone is an error that says so; an unknown file with an unsafe name or past 64 MB in all is left out, with a PRF-07 warning.
- Every installer ships `THIRD_PARTY_NOTICES.txt`, the licences of the code and fonts inside Formwork: in the macOS app's resources, the Windows install folder, `/usr/share/doc/formwork/` and the `.tar.gz`.

### Changed

- **Tables fit their content** in every profile, instead of spanning the page with equal columns: this changes the tables of existing outputs. `layout: {tables: {width: page}}` in a variant gives the 3.0 tables back, and `--layout off` does for one conversion.
- Formulas and Mermaid diagrams are on by default: a document with `$x$` or a `mermaid` block gives an equation or a picture where 3.x wrote text or code.
- macOS: the CLI now lives inside the app, at `/Applications/Formwork.app/Contents/MacOS/formwork`, and `/usr/local/bin/formwork` is a link to it, made by the installer.
- The installers are larger, since the CLI draws the diagrams: the macOS package is about 52 MB (3.0.4: 33.5 MB), the `.deb` about 30 MB and the `.tar.gz` about 19 MB.
- Building from source needs Rust 1.95 or later.

### Fixed

- The body starts on a new page after the template's table of contents also when a continuous section break comes between them, which starts no page (TPL-18).
- The built-in template has the `TOC 4` to `TOC 9` styles, so a table of contents deeper than three levels no longer warns TPL-15.
- "No PDF engine found" names the LibreOffice download page and the install command of your system, in the CLI, the MCP server and the app's PDF settings.
- Word on macOS closes Formwork's copy of the document after a failed export, also when another open document cannot be read.
- Word on macOS exports the PDF when the Formwork folder is in the temp folder or behind a symlink, and closes its document and quits after a failure there (PDF-08).
- Refusing Word's "Grant File Access" dialog gives an error that says to grant the access, followed by Word's own message (PDF-01).
- Security: quick-xml 0.42 ends a quadratic duplicate-attribute check that a crafted DOCX could trigger (RUSTSEC-2026-0194); cookie, url and rmcp move to their fixed releases.

### Upgrading from 3.0

- Your profiles are kept and read as they are. The `layout:` part is optional; Formwork 3.0.x converts with such a profile without its layout rules, and drops them if it imports or saves it.
- Tables now fit their content. To keep the 3.0 tables, set `layout: { tables: { width: page } }` in the variant, or convert once with `--layout off` (MCP `layout: false`).
- Formulas and diagrams are on by default. `math: false` and `mermaid: false`, in the profile options or the document's `formwork:` block, keep the 3.0 output.
- macOS: `/usr/local/bin/formwork` becomes a link to the CLI inside the app; the installer replaces the 3.0 file.
- Building from source needs Rust 1.95 or later.
- A 3.x Formwork cannot use the equation and diagram data of a DOCX made by 4.0: it opens such a file and reads it as before, without the round trip (3.0.4 gives equations back as text and diagrams as images).

### Known limitations

- The PDF through Word on Windows has not been verified yet. Use LibreOffice there.
- The app has no updates yet: download each new version from the releases page.
- None of the installers is signed: each system warns at the first opening.
- When Word updates the table of contents, a formula in a heading becomes flat text there. LibreOffice draws equations with its own fonts and spacing.
- Gantt charts draw their labels at about 6 pt on an A4 portrait page, with no warning.
- A diagram picture changed in Word, or deleted, loses its Mermaid source (MER-01).

## [3.0.4] - 2026-11-27

### Fixed

- Word equations no longer vanish on DOCX → Markdown: each comes back as its plain text, in a code span or a `math` code block, with one warning per document (MTH-03).

## [3.0.3] - 2026-11-23

### Fixed

- TOC entries of numbered headings read right before any TOC update, in Word and LibreOffice: a tab stop after the number keeps the dot leader between the title and the page number, and a body TOC shows the numbers too (TPL-16); the spell checker uses the document's language, else the one asked with `--lang` (MCP `lang`), else the variant's, even when the template's `Normal` style sets another one (TPL-14); a paragraph typed in Word after a quote, starting with the URL of the quote's remote image, no longer takes the image away (QUO-05).
- App, small windows: the pinned folder tree keeps file names readable; the work screen, recent files, pinned folder, pin window and preview window show a profile's name before its organization; output names keep `.docx` and `.pdf`; the field form takes one column when narrow; "Convert" stays in view; drop-down lists are no longer cut by a scrolling card, window titles stop at two lines, and short windows lose their scroll boxes inside a page; a file dropped while a window is open no longer switches tabs under it.
- App, small windows: the file-name example of the profile editor no longer crushes the pattern field (at the default size too); "Typography" fits the editor's rail; below 800 px the editor's template preview hides behind a header button; the Typography controls line up; search fields widen with the window; the picker head keeps room for the cards in a short window; a long organization · kind stays on two lines in the profile list; the default-profile pills stay on one line; a recent-file count outside the list shows instead of a blank choice.

## [3.0.2] - 2026-11-23

### Fixed

- Two code blocks in a row stay two boxes in Word and LibreOffice (COD-12), and a two-row table header has one rule under it in LibreOffice too, as in Word (TBL-11); code, lists and tables in an alert come back inside it, and no longer twice after a round trip (QUO-05).
- App: the Profiles list keeps its search, grouping, language filter and scroll position after the editor; "Retry the PDF" from the home page shows a failure in the window of the work screen, with its technical detail; that window shows over whichever tab is on screen, and a window asked for in a hidden tab waits for it instead of leaving the app unresponsive.

## [3.0.1] - 2026-11-19

### Fixed

- The built-in template sets the header row of tables apart (bold, shaded, ruled); `profile save --mapping` and MCP `save_profile` accept a small change such as `typography:` alone; CRLF Markdown gives code blocks without CR and comes back in CRLF; dates shown as `MM/yy` read back from Word; `inspect` no longer takes a placeholder such as `[Nom du vérificateur]` for a date.
- App: the default profile row of Settings › Conversion shows the profile's languages and "Back to the built-in profile"; an export asks only the save dialog's question before replacing a file; French texts elide "de" before a vowel ("les profils d’Acme") and the unsaved-changes list ends with a full stop.
- PDF engine failures read fully in the app's language, with what the engine or the system reported shown apart as a technical detail; a Word that Formwork started is quit after a failed export too; a pitfall note (PDF-07) on the PDF links without destination that Word for Mac writes.
- App: a PDF that failed stays in the history ("Word up to date · PDF not created") with "Retry the PDF" after a restart; file statuses are read again on a tab switch; "Convert again" lists the names it will really write and no longer offers "Use the default"; an opened subfolder's chevron points down; the work screen reloads its fields when its profile is saved meanwhile.
- App: idle memory back under the 100 MB target (about 95 MB physical footprint on macOS, 3.0.0: 98 to 108 MB): the Profiles and Settings screens mount when first shown.

## [3.0.0] - 2026-11-18

### Added

- Installers with the 3.0.0 names: `Formwork-3.0.0-macos-universal.pkg`, `Formwork-3.0.0-windows-x64-setup.exe`, `formwork_3.0.0_amd64.deb` and `formwork-3.0.0-linux-x64.tar.gz`, each with a `.sha256` file.
- Language variants: a profile is a family with one variant per language, each with its own Word template, fields, body start, version table, options and typography. `profile variant add|remove|default` (MCP `add_variant`, `remove_variant`) manage them. The variant comes from `convert --lang` (MCP `lang`), else the document's `lang`, else the profile's default language; the result names it.
- Organization and document kind on each profile (`profile new --organization --kind`), and `profile list --organization --kind --lang`.
- Field labels, shown in the app's forms, and field defaults used when the document has no value: a fixed text, or for a date the conversion day (`{date: conversion}`) or the file's day (`{date: file}`).
- Date tokens `d`, `MMM` and `EEEE`, with month and day names in English, French, German, Spanish, Italian, Dutch and Portuguese; versions in the form `x.y.z`.
- Typography rules per variant (`typography` in `profile.yaml`): the space before `; : ! ?`, quotes, apostrophe, ellipsis, em dash, dates, numbers and hyphenation, each on or off, with defaults for French, English and German. They apply to the Word output only; the Markdown source never changes, and a document converted back comes out byte for byte. `convert --typography off` (MCP `typography: false`) skips them for one conversion.
- Profile previews: `formwork profile preview` (MCP `render_profile_preview`) renders a sample document of a variant through Word or LibreOffice and keeps images of its first 4 pages in the profile; they travel with its export. The built-in `default` profile ships with its previews.
- Profile editing from the CLI and MCP: the places of a template a field can target, with the fields using each (`profile places`, MCP `template_places`); the suggested fields (`profile show --suggestions`); a new template for a variant with a report of the fields found, lost and new (`profile template replace --dry-run`, MCP `replace_template`); an edited `profile.yaml` saved over an installed profile (`profile save --mapping`, MCP `save_profile` without `template`).
- Bundles: several profiles in one `.formwork-profiles` file (`profile export <id>... | --all`, MCP `export_profiles`). `profile import` takes a package or a bundle; for a profile already installed, `--force` replaces it, `--keep-both` installs it as `<id>-2` and `--skip-existing` skips it (MCP `import_profiles` with `choices`). Profiles record when they were last saved.
- `profile remove --all --yes` deletes every installed profile; the built-in `default` stays.
- A configurable profile folder: `profile dir` prints it, `--set` changes it and `--reset` goes back to the default. The setting lives in `config.json` in the Formwork folder and is shared by the CLI, the MCP server and the app.
- `convert --on-existing fail|replace|keep-both` (MCP `on_existing`): `keep-both` adds the first free `_2`, `_3`… to every output of the conversion.
- Partial results: when the PDF export fails after the document is written, the document stays and the result reports the PDF error (`pdf_error` in JSON and MCP); the CLI exits with `1`.
- `formwork info` (MCP `document_info`): the title, author, date, version, profile, language and fields of a Markdown or Word file, without converting it. The language can be guessed from the text, offline.
- The MCP server has 17 tools.
- A new desktop app:
  - the Convert tab opens on a home page: drop or choose a file, the recent conversions with their state (up to date, modified, not found), their outputs and "Convert again", and pinned folders browsed as a tree, each with its own profile and output folder;
  - an opened file goes through a profile picker (covers grouped by organization or kind, the file's profile first, its language detected) to a work screen with the file, the profile and its language, the fields under their labels, the exact output names, and the result;
  - an existing output asks keep both or replace; a failed PDF keeps the document and offers "Retry the PDF";
  - the organization chosen in the top bar filters the profile lists everywhere;
  - the Profiles tab lists the profiles with their cover, grouped by organization or kind, with search, a language filter and a large preview; its editor has General (name, organization, kind, output names, languages and their templates), Fields (label, key, place picked in the template, format, default, suggested fields) and Typography (with a live sample); previews are made in the background;
  - Settings in four sections: Appearance, Home, Conversion and Advanced (PDF engines with their versions, profile folder, export, import or delete all profiles, export, import or reset the settings);
  - Automatic, Light, Dark and OLED themes, bundled Nunito Sans and IBM Plex Mono fonts, a 1200 × 680 window with the macOS window buttons in the top bar, and an interface size from 90 to 120 % (⌘+ / ⌘− / ⌘0).

### Changed

- Profiles are saved in format 2. Formwork 3.0.0 reads the profiles and documents of 2.0.0 as they are and writes format 2 at their next save, which 2.0.0 cannot read.
- French profiles now get French typography at conversion (see "Upgrading from 2.0").
- Output names built from a profile's `output_name` are cleaned: accents removed, spaces turned into `_`, other symbols dropped. `clean_file_names: false` keeps the earlier names.
- `convert --force` is now the same as `--on-existing replace`.
- `profile list` prints the id, name, organization, kind and languages of each profile; `profile show` prints the family and its variants.
- A profile save writes a temporary file, then renames it over the package.
- A template's language comes from its `Normal` style before its document defaults, so a company template with French proofing on `Normal` gives a `fr` variant.
- Building from source needs Rust 1.92 or later.

### Fixed

- The app window no longer shows empty at launch: it appears once drawn in its theme and size.

### Upgrading from 2.0

- Your profiles are kept and read as they are. Each one becomes a profile with one language variant, in the language of its template. It is rewritten in format 2 only when you save, edit or import it.
- French profiles now get French typography: thin no-break spaces before `; ! ?`, a no-break space before `:`, « » quotes, curly apostrophes, `…`, dates written out and French numbers. Turn it off in the profile with `typography: {enabled: false}` in its `profile.yaml`, rule by rule in the Typography section of the app's editor, or for one conversion with `--typography off` (MCP `typography: false`).
- Output names are cleaned. To keep the names of 2.0, set `clean_file_names: false` in the profile options or in the document's `formwork:` block.
- Hyphenation is off by default. A profile turns it on with `typography: {hyphenation: true}`.
- Building from source needs Rust 1.92 or later.

### Known limitations

- The PDF through Word on Windows has not been tested yet (no Word on the CI runner). Use LibreOffice there.
- The app has no updates yet: the "automatic updates" switch and the "Check" button in Settings are disabled until a later version. Download each new version from the releases page.
- None of the installers is signed: each system warns at the first opening.
- Some engine messages stay in English in the French interface, e.g. "the engine stopped without a message".
- A failed PDF is forgotten after a restart of the app: the recent file shows as up to date and "Retry the PDF" is gone. Convert again to get the PDF.
- File states on the home page refresh when the window gets the focus or a folder is clicked, not when you switch tabs.
- After "Convert again" from the recent files, the output card may list the earlier names instead of the `_2` ones it writes.
- Settings › Conversion has no button to go back to the built-in default profile; choose `default` in the picker.
- Two French texts of the app read wrong: one banner does not elide "de" before a vowel, and the last line of the cancel summary ends with ";".
- The app's idle memory is about 105–112 MB, above the 100 MB target (2.0.0: 91 MB); a later version will reduce it.
- Formwork has no PDF engine of its own: it needs Word or LibreOffice.
- Colors, fonts and layout edited in Word are dropped on the way back, with a warning. A block changed in Word comes back as canonical Markdown, whole. The version table is not read back from Word.

## [2.0.0] - 2026-11-12

### Added

- Installers for all three systems. macOS: `Formwork-2.0.0-macos-universal.pkg`. Windows: `Formwork-2.0.0-windows-x64-setup.exe`, a per-user install (Windows 10 or later, x64, English or French) that puts `formwork` on the user `PATH`. Linux: `formwork_2.0.0_amd64.deb` with the app and the CLI (Debian 12+, Ubuntu 22.04+) and `formwork-2.0.0-linux-x64.tar.gz` with the CLI alone. Each comes with a `.sha256` file.
- PDF export through Microsoft Word (macOS, Windows) or LibreOffice, with the page numbers of the table of contents updated. `formwork convert --to pdf` (or `--to docx,pdf`, also from a Word file) and `--pdf-engine`; MCP `formats` and `pdf_engine`. The result states the engine used.
- Desktop app with three tabs. Convert writes PDFs and lists every file it writes. Profiles creates profiles (from the blank template or a company template), edits their fields on a mapping screen, opens a template in Word, replaces it, exports, imports and removes profiles. Settings (default profile, PDF engine, output folder, language) are saved in `settings.json`.
- Warnings and engine errors in French in the app, from one English and French message catalog. CLI and MCP output stay in English; `--json` and MCP warnings gain `key` and `args`.
- DOCX to Markdown gives back the original Markdown of every block left unchanged in Word, byte for byte: line wrapping, bullet style, nested quotes and remote images are kept. Changed and new blocks are canonical Markdown.
- DOCX to Markdown writes `<name>.review.md` with the comments and tracked changes of the Word file; the CLI, MCP `convert_docx` (`review`) and the app list it with the outputs.
- Field values edited in Word (title, version, dates, checkboxes, properties) come back into the front matter, with a `WRD-11` warning per change.
- `body.start: first-heading` starts the body at the first `Heading 1` paragraph of the template; `inspect` proposes it.
- Merged table cells both ways: HTML tables with `rowspan` and `colspan` become merged cells in Word and come back as such tables (TBL-09).
- `formwork profile remove` and the MCP tool `remove_profile` (9 tools).
- A template without a styles part is accepted: Formwork adds one (TPL-15).
- CI checks the XML parts of every generated fixture against the ECMA-376 schemas, and runs the tests on Linux, macOS and Windows.

### Changed

- A content control bound to data keeps its `w:dataBinding`, and Formwork writes the value into the bound node too (TPL-19 when it cannot).
- The numbered heading chain follows the heading styles mapped by the profile, not only the built-in names.
- `profile new --id default` with no `--name` keeps the name `Default`.
- The `-o` option names the document when one is asked for, and the PDF otherwise.

### Fixed

- Word's comment reference marks no longer raise an INL-11 warning.
- Links keep their title, and links in footnotes and endnotes resolve against their own part.
- Word for Mac now exports through one fixed folder, `word-export`, so the file-access prompt appears on the first export only instead of on every export.
- Two tables in a row stay two tables in Word: an empty paragraph separates them (TBL-10).

### Known limitations

- The PDF through Word on Windows has not been tested yet (no Word on the CI runner). Use LibreOffice there.
- None of the installers is signed: each system warns at the first opening.
- Debian 12 and Ubuntu 24.04 were not tested for the Linux package, nor a Windows without the Visual C++ runtime beyond a dependency check.
- On Windows, the PATH entry is edited with Windows PowerShell; a group policy that only allows signed scripts blocks it, and the installer then asks you to add `%LOCALAPPDATA%\Formwork\bin` by hand.
- Formwork has no PDF engine of its own: it needs Word or LibreOffice.
- Colors, fonts and layout edited in Word are dropped on the way back, with a warning.
- A block changed in Word comes back as canonical Markdown, whole.
- The version table is not read back from Word.
- The app window can stay empty for a few seconds at launch, mostly the first time.

## [1.0.0] - 2026-11-04

### Added

- Markdown ⇄ DOCX conversion (CommonMark and GitHub-flavored Markdown): headings, lists, task lists with clickable checkboxes, tables, code blocks with syntax colors, quotes, GitHub alerts, links, footnotes, images, page breaks and a table of contents.
- Profiles: one Word template plus its settings. The built-in `default` profile, profiles created from a company template (`formwork inspect`, `formwork profile new`), and `.formwork-profile` files to share them (`profile export`, `profile import`).
- Front matter that fills the cover page, the fields and the version table of the template, with per-document options under `formwork:`.
- Version history: `formwork version bump` raises the version, adds a history entry and updates the date, keeping the layout of the front matter.
- `formwork check`, which lists the conversion traps in a Markdown file without writing anything. Every warning carries a pitfall ID.
- Metadata stored in each generated DOCX, so a document edited in Word comes back with its profile and front matter.
- CLI `formwork` with `--json` output and exit code `2` for warnings.
- MCP server (`formwork mcp`) with 8 tools and the `formwork://guide` resource, for AI agents.
- Desktop app with the Convert screen (English and French, light and dark) and profile import.
- macOS installer for the app and the CLI: one unsigned package for Apple Silicon and Intel Macs, macOS 11 or later.
- User documentation: README and [docs/GUIDE.md](docs/GUIDE.md).

### Known limitations

- Field values edited in Word are not read back into the front matter.
- The numbered heading chain is found by built-in heading names only.
- A template with no body marker and no table of contents gets its whole body replaced.
- Content controls bound to an external data source lose the binding when filled.
- Merged cells are not supported.
- No PDF export, no review file (comments, tracked changes) and no reuse of the original Markdown for unchanged blocks.
- The app has no Profiles or Settings screen. Engine messages stay in English in the French interface.
- The app window can stay empty for a few seconds at launch, mostly the first time.
- The macOS package is unsigned.
