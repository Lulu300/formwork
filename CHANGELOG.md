# Changelog

All notable changes to Formwork are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added

- Warnings and engine errors in French in the app, from one English and French message catalog. CLI and MCP output stay in English; `--json` and MCP warnings gain `key` and `args`.
- DOCX → Markdown gives back the original Markdown of every block left unchanged in Word, byte for byte: line wrapping, bullet style, nested quotes and remote images are kept. Changed and new blocks are canonical Markdown.
- DOCX to Markdown writes `<name>.review.md` with the comments and tracked changes of the Word file; the CLI, MCP `convert_docx` (`review`) and the app list it with the outputs.
- Field values edited in Word (title, version, dates, checkboxes, properties) come back into the front matter, with a `WRD-11` warning per change.
- PDF engines (`formwork-pdf`): a DOCX exports to PDF with Microsoft Word (macOS, Windows) or LibreOffice, with the page numbers of the table of contents updated.
- `formwork convert --to pdf` (also `--to docx,pdf`, and from a Word file), `--pdf-engine`, and MCP `formats` and `pdf_engine` write PDFs; the result states the engine used.
- The app has Convert, Profiles and Settings tabs. Settings (default profile, PDF engine, output folder, language) are saved in `settings.json`, and the Convert screen writes PDFs and lists every file it writes.
- Windows installer `Formwork-<version>-windows-x64-setup.exe`: installs the app and the `formwork` CLI for the current user (Windows 10 or later, x64, English or French) and puts the CLI on the user `PATH`.
- The Profiles tab of the app creates profiles (from the blank template or a company template), edits their fields on a mapping screen, opens a template in Word, replaces it, exports, imports and removes profiles.
- Linux installers: a `.deb` with the app and the CLI for Debian 12+ and Ubuntu 22.04+, and a `.tar.gz` with the CLI alone.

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
