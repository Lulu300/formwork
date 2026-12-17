# CHECK-193 report: 4.14.0 release checks

Release source `7e28a1ab8b6d6fd927ff8e60ff23a405e0139c23` (main; every run below was confirmed on this commit). Nothing in the product changed. Windows: the fleet's Windows 11 VM, Word LTSC 2024 (`Office16`), app and CLI installed silently from the `formwork-windows-package` artifact of run 3884 (`Formwork-4.14.0-windows-x64-setup.exe`, sha256 `69ba6ac2...eabd`, checked on the VM), a temporary `FORMWORK_HOME`, synthetic fixtures only, Word opened with `DisplayAlerts` on and a 90 s timeout per file. Word PDF export and the app ran in the logged-on (disconnected) session through a scheduled task.

## Results

| Check | OS | Result | Evidence |
|---|---|---|---|
| Runs: windows.yml `tests` 3883, package 3884, linux.yml 3885 | CI | PASS | 25 min 51 s; 51 min 42 s; 15 min 27 s (all `success`) |
| Run: macos.yml `all` 3888 | CI | FAIL | `macos` job passed in 6 min; `package` job cancelled at 14:40:00, 30 min after its start (the cap). Not retried. No macOS artifact. |
| Fixtures typ (fr variant), lay, mth, mer/MER-01 plus report, layout-rules and field documents: 21 DOCX open in Word | Windows | PASS | No repair prompt or timeout; counts per file (pages, tables, pictures, OMaths, fields, content controls, no-break spaces, guillemets) read through COM |
| Numbering, TOC, list, pictures, equations, diagram | Windows | PASS | Headings `1.`, `1.1.`, `1.1.1.`; TOC 5 entries; list 1-3; diagram is an SVG inline shape (type 17) with its `accTitle` as alt text; equations are `OMaths` (11 in report.docx's two formulas) |
| French: typ fixtures | Windows | PASS | 4 to 16 no-break spaces and 8 guillemets in TYP-04 |
| Layout rules (`page_break_after: [1]`, `toc_levels: 2`, `split_rows: false`) | Windows | PASS | 6 pages, no blank page (each page has text), TOC lists levels 1-2 only, `AllowBreakAcrossPages` off on the 3-row table |
| Edit paragraph, equation, resized diagram in Word, convert back | Windows | PASS | Only 2 lines differ (paragraph, `$E=mc^{3}$`); resized diagram unchanged, no warning |
| Diagram cropped / replaced in Word | Windows | PASS | MER-01 warnings: crop lost, whole source back; replaced: image `![](images/pic.png)`, source dropped |
| `multiple` fields: `join: line` extra line, `join: comma` with "Paris, France", date, conflict | Windows | PASS | `WRD-11` warnings for each; `WRD-11` "read as 5 values" split warning; conflict warns "edited differently ... takes the first"; back, forward and back again gives identical Markdown |
| App converts through its CLI (WP-177) | Windows | PASS | A `formwork.exe` child process seen during the conversion; with `bin\formwork.exe` renamed the app says "the Formwork command line installed with the app did not answer" and names the path |
| Options per conversion (WP-187a) | Windows | PASS | Formulas and Mermaid off: 0 `m:oMath`, diagram as code; defaults: 1 `m:oMath`, SVG+PNG; layout off: table `5000 pct` instead of `auto` |
| New version and history editor (WP-187b) | Windows | PASS | 1.0 to 1.1 with note and author written to the Markdown; history editor added a row and edited another, saved in front matter order |
| Write-back with the Markdown held open elsewhere (ENC-06) | Windows | PASS | File held without write sharing: conversion done, Markdown unchanged, warning `ENC-06 ... cannot be written, as another program holds it` |
| `convert report.md --to pdf --pdf-engine word` (logged-on session) | Windows | PASS | 3 pages, same as Word's layout of `report.docx` (3 pages); the same through the app ("PDF exported with Word"). Over SSH (session 0) it fails with "Word returned no object", as STATUS notes |
| Marked field, baked template, Formwork page number (RELEASE.md step 3, follow-up) | Windows | PASS | Synthetic template with `{{formwork:title}}` and `{{formwork:client}}`; `profile new` marks it by itself (`profile template mark` answers "the template is marked already"). Word shows two controls tagged `formwork:title`/`formwork:client`, filled; client edited in Word reads back with a WRD-11 warning. Page number: footer `PAGE`/`NUMPAGES` "Page 1 of 4", first page different (cover without number). Bake wrote the heading page breaks into the template and took them out of the profile (`toc_levels` and `page_numbers` stay, LAY-07); the baked conversion opens with no prompt and keeps the 4 pages |
| Signatures, checksums of Windows setup, `.deb`, AppImage; tar.gz checksum | Mac host | PASS (3 of 4 signed files) | `scripts/release-preflight.sh 4.14.0` reported no problem for these files; trusted comments name `version:4.14.0` |
| `latest.json` (six platforms), macOS `.app.tar.gz` universal check, macOS `.pkg` | Mac host | NOT DONE | Needs run 3888's artifact; preflight lists the 4 missing macOS files |
| Word on the Mac (item 2) | macOS | NOT DONE | No macOS package (above); Word was not started |

## Observations

1. Follow-up done on the same 4.14.0 package: marked field, baked template and page number (row above). Not covered: the 4.7 settings by property. The macOS package was re-dispatched as run 3890 (see below).
2. After a silent uninstall (`/S`, exit 0) the NSIS registry key `HKCU\Software\<publisher>\Formwork` stays with the old install folder, and the next silent install goes back into that folder, even if it was deleted and is not the default one. The uninstall entry and the `PATH` entry are removed. This looks like Tauri's NSIS template, not Formwork code; the package job does not check it. The folder of CHECK-191 was reused this way and its leftover key removed at the end.
3. TPL-26 warns on every conversion with `--lang fr` through a profile whose fr variant is a copy of the English template (date control set to en-GB): expected for a copied template.

## Run 3890 (macOS package)

Still `waiting` for the shared Mac runner when this was written; the signed-package items left and Word on the Mac stay open.

## Product bugs

None found.

## Removed and retained

Removed on the VM: the app install (uninstaller run), the leftover registry key and the empty install folder, `C:\Users\agent\formwork-c193` (43 MB), the WebView2 folder, the scheduled tasks, every Word and app process. Left, not mine: `AppData\Roaming\Formwork` (2026-12-09). On the Mac: the downloaded artifacts and scratch under `/tmp/formwork-c193` removed. Retained: nothing but this report; the worktree has no `target/`.
