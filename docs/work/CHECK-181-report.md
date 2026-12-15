# CHECK-181 report: 4.13.0 release checks

Base `db6803d0`. Word LTSC 2024 on the Windows VM (Windows 11), CLI and setup file from the dist package of run 1237. Packages: Windows run 1237 (`3aebb87a`, 57 min) and Linux run 1238 (`3aebb87a`, 15 min); the macOS package of run 1236 on `3aebb87a` hit the 30-minute Mac cap during the artifact upload (the build itself passed), so the macOS package comes from the rerun, run 1244 on `db6803d0` (about 30 minutes; runs 1241, 1242 and 1243 were cancelled or failed during the artifact upload because of a bad network link on the Mac, the build itself passing each time). Only `docs/work` differs between `db6803d0` and `3aebb87a`, and no build embeds the commit. Synthetic files only (fixtures of `tests/fixtures/` with a front matter, plus two synthetic profiles made from a generated DOCX).

| Check | OS | Result | Evidence |
|---|---|---|---|
| Setup file silent install, agent account | Windows | pass | SHA-256 matches the artifact's `.sha256`; `formwork --version` prints `formwork 4.13.0`; one `Formwork\bin` entry in the user `PATH`; Installed apps lists 4.13.0 |
| Open in Word: TYP fixtures through a French variant (`lang: fr`) | Windows | pass | no repair prompt (`DisplayAlerts` on, 90 s timeout per open); 3 pages, numbered headings `1.` `2.`, TOC with entries, French no-break spaces (U+00A0, U+202F: 30 found, `Bonjour<U+202F>!`, `<U+00AB><U+202F>Name<U+202F><U+00BB>`), guillemets in text, straight quotes only inside code blocks |
| Open in Word: LAY fixtures (tables, captions, lists, content width) | Windows | pass | no prompt; 5 pages; 8 tables; 7 pictures with alt text; captions and lists present |
| Open in Word: MTH fixtures | Windows | pass | no prompt; 14 `OMath` objects (display and inline), so equations are editable |
| Open in Word: `mer/MER-01-families` | Windows | pass | no prompt; 8 diagram pictures (SVG, inline shape type 17), alt text from `accDescr` or "Mermaid diagram (<type>)" |
| Layout rules in the profile (`headings.page_break_before: [1]`, `toc_levels: 2`, `tables.split_rows: false`) | Windows | pass | level 1 headings on pages 3 and 5 (break before the second one), TOC field `\o "1-2"` with levels 1 and 2, `Rows.AllowBreakAcrossPages` 0 on the 7 body tables (the cover table keeps -1) |
| Edit one paragraph, one equation, one diagram picture in Word, save, convert back | Windows | pass | diff of the two Markdown files shows only the edited paragraph and the equation (`x=y+1`, written as a `$$` block); the second equation, both diagrams (the first resized to 60 %), the list, table, links and every other block are unchanged; no warning (diagram resize: MER-01 unchanged) |
| FIX-74: field with several values (`join: line` and `join: comma`) and a date field, edited and saved in Word | Windows | pass | Word edit of the date (typed `12/06/2026`, which Word read as 6 December under the VM's US locale and displayed `06/12/2026`), one line of the line field and one comma value; back: `date: 2026-12-06` (ISO), line field `[Brouillon, Validation]`, comma field `[omega, "Paris, France", "1,5"]` (value with a comma and a decimal comma kept whole); three WRD-11 warnings; converting that Markdown to DOCX and back again gives byte-identical front matter |
| FIX-73 on Windows: write-back with the Markdown held open by another program (read access only, writers refused) | Windows | pass | ENC-06 warning "cannot be written, as another program holds it or it is read-only (... os error 32); it is left as it is"; the Markdown is byte-identical, the DOCX is written. Without the hold, the write-back adds `version: "2.0"` |
| `convert --to docx,pdf --pdf-engine word` through the scheduled task in the logged-on session | Windows | pass | session 2 of the agent account (disconnected) is logged on, so no RDP log-on is needed; `lay` 5 PDF pages and 5 pages in Word's layout, `typ-fr` 3 and 3, round-trip document 4 and 4; JSON reports `pdf_engine: word` |
| Uninstall | Windows | pass | `%LOCALAPPDATA%\Formwork` and the `PATH` entry gone, the Installed apps entry gone, `%APPDATA%\Formwork` kept |
| Signature, Windows setup file | all | pass | verifies against `plugins.updater.pubkey`; trusted comment `file:Formwork-4.13.0-windows-x64-setup.exe version:4.13.0`; `.sha256` matches |
| Signature, Linux `.deb` and AppImage | all | pass | both verify; trusted comments end in `version:4.13.0`; the three Linux `.sha256` files match |
| Signature, macOS `.app.tar.gz` | macOS | pass | verifies against the pubkey; trusted comment `file:Formwork-4.13.0-macos-universal.app.tar.gz version:4.13.0`; the `.pkg.sha256` matches |
| Universal `Formwork.app` from the update archive | macOS | pass | one `Formwork.app` at the top; `lipo -archs` of `Contents/MacOS/formwork-app` and `Contents/MacOS/formwork` both print `x86_64 arm64`; `formwork --version` prints `formwork 4.13.0` |
| `scripts/write-latest-json.sh 4.13.0` on the four update files and their signatures | all | pass | version 4.13.0; six platforms (`darwin-aarch64`, `darwin-x86_64`, `windows-x86_64`, `linux-x86_64`, `linux-x86_64-deb`, `linux-x86_64-appimage`); each `signature` equals its `.sig` file and each `url` names the matching file; notes are the CHANGELOG entry |

## Observations

- The Windows dist package run took 57 minutes (Linux 15, the cancelled Mac run 30 minutes at the cap).
- A heading equal to the front matter title is taken as the cover title and left out of the body, so the headings under it start at `1.1.`; the fixtures were retitled to avoid this. It follows the documented rule, so it is not a bug.
- `PAGEREF` results in the TOC are empty until Word updates fields; the TOC entries themselves are filled.
- Not run: crop and replacement of a diagram picture (MER-01 warnings), a document with `page_break_after: [1]`, the app GUI, screenshots.
- A copy of the setup file moved over `scp` was slow (about 50 KB/s); downloading the artifact on the VM took a second.

## Product bugs

None found.

## Cleanup and retained paths

VM: `C:\Users\agent\formwork-check181`, the two `systemprofile\Desktop` folders, the 4.13.0 install and the scheduled task are removed. Mac: the downloaded artifacts and unpacked archives are removed; only the signature verifier folder (2.2 MB) and a copy of the generated `latest.json` stay for the reviewer (see the summary).
