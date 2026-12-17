# CHECK-193 report: 4.14.0 release checks

Release source `7e28a1ab8b6d6fd927ff8e60ff23a405e0139c23` (main; every run below was confirmed on this commit). Nothing in the product changed. Windows: the fleet's Windows 11 VM, Word LTSC 2024 (`Office16`), app and CLI installed silently from the `formwork-windows-package` artifact of run 3884 (`Formwork-4.14.0-windows-x64-setup.exe`, sha256 `69ba6ac2...eabd`, checked on the VM), a temporary `FORMWORK_HOME`, synthetic fixtures only, Word opened with `DisplayAlerts` on and a 90 s timeout per file. Word PDF export and the app ran in the logged-on (disconnected) session through a scheduled task.

## Results

| Check | OS | Result | Evidence |
|---|---|---|---|
| Runs: windows.yml `tests` 3883, package 3884, linux.yml 3885 | CI | PASS | 25 min 51 s; 51 min 42 s; 15 min 27 s (all `success`) |
| Run: macos.yml `all` 3888 | CI | tests PASS, package cancelled | `macos` tests job passed in 6 min (the ci-macos evidence); its `package` job hit the 30 min cap at 14:40:00 and was not retried. Replaced by run 3890 below |
| Run: macos.yml package 3890 (`release=true`, source 7e28a1ab, job 9409) | CI | PASS | 15:08:06 to 15:37:59, 29 min 53 s, just under the cap; artifact `formwork-macos-package` (92 MB) |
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
| Signed packages: all 16 files, checksums, signatures | Mac host | PASS | The artifacts of 3884, 3885 and 3890 in one folder: `release-preflight.sh 4.14.0` says "Release folder OK: 16 files ... checksums, signatures and latest.json" (the four signed files verify against `plugins.updater.pubkey`, trusted comments `version:4.14.0`) |
| `latest.json` | Mac host | PASS | `write-latest-json.sh 4.14.0`: version 4.14.0, six platforms (darwin-aarch64, darwin-x86_64, windows-x86_64, linux-x86_64, linux-x86_64-deb, linux-x86_64-appimage), notes start with the CHANGELOG entry (`### Added`, parity item) |
| macOS `.app.tar.gz`: universal app, CLI 4.14.0, bundled-CLI lookup (WP-177) | macOS | PASS | One `Formwork.app`; `lipo -archs` of `formwork-app` and `formwork` both `x86_64 arm64`; `Contents/MacOS/formwork --version` is `formwork 4.14.0`; ad hoc signature with hardened runtime, `codesign --verify --deep --strict` OK. The app finds the CLI beside its executable (`installed_cli`, `Contents/MacOS/formwork`), which is there; the lookup was not driven from the GUI |
| Word on the Mac (item 2): 21 DOCX open with the CLI of run 3890 | macOS | PASS | Converted in a temporary home under `/private/tmp/formwork-c193-word`; each opened through Word's own AppleScript with alerts on and a 100 s timeout: no repair prompt or timeout; paragraph, table, inline shape (diagrams and pictures), field and TOC counts equal the Windows ones for every file (e.g. report 45/2/2/11/1, layout 47/2/2/9/1, MER-01 28/1/8/1/1, LAY-19 31/1/7/1/1). Content controls, equations and layout were not read through Word's AppleScript (no usable class); not repeated by hand |
| `convert report.md --to pdf --pdf-engine word` | macOS | PASS | PDF of 3 pages, same as Word's 3 pages on Windows; Word asked a file-access grant for the `docs/` folder and for `home/word-export`, both clicked by the user |

## Observations

1. Follow-up done on the same 4.14.0 package: marked field, baked template and page number (row above). Not covered: the 4.7 settings by property. The macOS package was re-dispatched as run 3890 and passed.
2. After a silent uninstall (`/S`, exit 0) the NSIS registry key `HKCU\Software\<publisher>\Formwork` stays with the old install folder, and the next silent install goes back into that folder, even if it was deleted and is not the default one. The uninstall entry and the `PATH` entry are removed. This looks like Tauri's NSIS template, not Formwork code; the package job does not check it. The folder of CHECK-191 was reused this way and its leftover key removed at the end.
3. TPL-26 warns on every conversion with `--lang fr` through a profile whose fr variant is a copy of the English template (date control set to en-GB): expected for a copied template.

## Product bugs

None found.

## Slip

To see how the unpacked macOS app starts I ran `Formwork.app/Contents/MacOS/formwork-app --version`: it starts the GUI, with the user's real Formwork folder. I killed it within about a minute. It rewrote `~/Library/Application Support/Formwork/app-state.json` (`last_version` now `4.14.0`, modified 15:43:48); the coordinator restored it to `last_version: 4.13.0`, the installed app's version. Nothing else under that folder changed.

Second slip, while driving Word's grant dialog with System Events keystrokes (Cmd+Shift+G, a temporary folder path, two Returns): the frontmost app was Discord, not Word's open panel, so those keystrokes went to a Discord window (`@squitel`). If a message was sent, it holds only that path text. I stopped all UI scripting at once. Word's clicks (`click button` on its own dialogs) were sent to Word.

## Removed and retained

Removed on the VM: the app install (uninstaller run), the leftover registry key and the empty install folder, `C:\Users\agent\formwork-c193` (43 MB), the WebView2 folder, the scheduled tasks, every Word and app process. Left, not mine: `AppData\Roaming\Formwork` (2026-12-09). On the Mac: the downloaded artifacts and scratch under `/tmp/formwork-c193` removed. Mac scratch removed (`/tmp/formwork-c193d.*`, and `/private/tmp/formwork-c193-word` with the 4.14.0 app, artifacts and outputs, about 300 MB); Word quit with no document open. Retained: nothing but this report; the worktree has no `target/`.

## Independent review

Mac verifier, tip 5314947c, base 7e28a1ab: **PASS**.

- The diff touches only this report; `fw check CHECK-193` from the base archive reports scope OK.
- Forgejo API: runs 3883, 3884, 3885, 3888 and 3890 are on 7e28a1ab with the stated workflows, results and durations (25:51, 51:42, 15:27, 29:53). In 3888 `macos` passed and `package` was cancelled; 3890's `package` job is 9409 (corrected from 9408 by the coordinator).
- Not independently checkable: the Windows COM counts, the Mac Word counts and the macOS package inspection (no Word, VM or artifact download in this review).
- Open point, scheduled in CHECK-195: on the Mac, equations, French typography, the edit round trip and layout rules were not checked in Word, and the 4.7 settings by property (RELEASE.md step 3) were not covered on Windows.
- Hygiene: 3 observations, no private paths, organization names or `samples/` content.
