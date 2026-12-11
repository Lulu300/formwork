# STUDY-135 report: TOC page numbers with ONLYOFFICE

Measured on 2026-12-11 with ONLYOFFICE Desktop Editors 10.0.0 on all three machines, and Euro-Office 9.3.8 on vm-agents. Synthetic test document (`default` profile): 74 pages, a 158-entry TOC over 5 pages, "Overview", "Details" and "Notes" headings repeated in each of the 14 chapters, and 14 headings ending at the right margin so that a page number wraps them. Ten variants add 0 to 36 sections, moving the end of the TOC across a page break.

## Figures

Seconds per document, PDF included. Route A = driver plus `x2t` on the saved copy.

| Machine (load) | `x2t` once | B: two-pass | A: app already running | A: app start until the port answers |
|---|---|---|---|---|
| Mac, M5 Pro (load avg 9 to 25) | 1.2 | 2.4 to 2.5 | 6.9 to 8.1 (9.1 to 9.7 at load 141) | 0.4 |
| vm-agents, 8 vCPU (load 0.3 to 2) | 4.2 | 8.2 to 8.9 | 13.8 to 21.7 | 1.7 |
| Windows VM, 4 vCPU (CPU 93 to 100 %: a CI job and Defender) | 4.7 | 8.6 to 9.4 | 18.5 to 20.1 | 9.7 |

Route A on the Mac: window found 1.9 to 2.5 s after the open, layout 1.5 to 2.5 s, TOC updates 1.6 to 2.3 s (3 rounds), save 0.7 to 1 s. Euro-Office on vm-agents: 11.0 s plus `x2t`.

## B. Two-pass export

- **Mapping.** `x2t` writes each TOC hyperlink as a PDF link annotation with an explicit page destination: 126 of 126 and 158 of 158 entries. So the i-th TOC link gives the page for the i-th `PAGEREF`. No text matching is needed, and repeated headings cause no trouble. `lopdf` (already in `Cargo.lock`) can read these annotations.
- **Naive version is wrong.** With empty results in pass 1, 4 variants of 10 had every entry one page off (126/126 to 162/162): the numbers of pass 2 wrapped the 14 edge headings and pushed the TOC one page longer.
- **Fix: placeholders.** Pass 1 writes `88` (the page count's digits) in each result, so the TOC has its final width. 0 wrong in every variant on all three machines, checked against the final PDF's link targets at no extra `x2t` cost.
- **Robustness.** Headless (SSH, Windows session 0), touches no app state, same result on every run.

## A. Running app and debugging port

The chain works on the Mac, vm-agents and the Windows VM, and with Euro-Office: 158 of 158 entries were right on each. The steps:

1. Open the copy: `open -a` on macOS, `DesktopEditors <file>` on Linux, a scheduled task with an interactive token on Windows.
2. Find its window among the DevTools targets: `AscDesktopEditor.LocalFileGetSourcePath()` equals the path.
3. Call `Asc.editor.asc_UpdateTableOfContents(true)`, wait for the `asc_onEndCalculate` event, and read the numbers back (builder API through `editor.callCommand`). Repeat until two reads agree.
4. `asc_Save`, close the window through `/json/close/<id>`, then run `x2t`.

What broke it, or what it costs:

- **One update is not enough** (PDF-03 again): the first counts pages before the TOC grows (all 126 entries one off); runs needed 3 rounds. Waiting for a stable page count instead of the event failed on vm-agents, where layout is slow: 122 of 158 wrong.
- **App already running without the port.** On macOS, files reach the app through Apple events; a command-line path is ignored. `open -n --args --remote-debugging-port=…` starts a second instance with the port, but no file opens in it (`open -a` goes to the first, the start page's `open:recent` fails). Formwork would have to ask the user to quit ONLYOFFICE.
- **The port is saved in the user's settings.** After one start with the flag, the app writes `<remote-debugging-port>` into `settings.xml` (Mac, Linux). Every later start, the user's too, opens an unauthenticated DevTools port on 127.0.0.1: any local process can read and change the open documents.
- **Windows.** The `DesktopEditors.exe` launcher drops command-line flags, and `editors.exe` started directly exits with 0xc0000135 (DLL not found): the port works only through `settings.xml`. The GUI needs the interactive session, as Word does (PDF-09).
- **Recent files.** Every document Formwork opens lands in the app's recent files (`recents.xml`) on all three OSes.
- **PDF export from the editor.** `asc_DownloadAs` to PDF opens a native "Save As" dialog, hence the save and `x2t`. Lighter variant: read the numbers back, write them into Formwork's own DOCX and run `x2t` once. The editor's numbers matched `x2t`'s link targets on every run.
- **Internal, unversioned calls.** Every call above is internal. The builder's documented `UpdateAllTOC` is not loaded in the editor; only `callCommand` reaches it.
- **Other windows and dialogs.** Other open documents did not get in the way (the window is matched by its path), nor did a modal "Save As" in another window (vm-agents). The editor window shows on screen during the run.
- **ONLYOFFICE and Euro-Office on one Linux machine** share the single-instance lock: starting one while the other runs exits with code 0.
- **No display.** Route A needs a graphical session on every OS: no CI, no plain SSH.

## Code size and risk in Formwork (estimates)

- **B:** about 150 to 200 lines in `crates/pdf`. It runs `x2t` twice (WP-136 provides the call), writes the placeholders and then the `PAGEREF` results into the temporary copy, reads the link annotations with `lopdf`, checks the result, and allows at most one extra pass. No new dependency, and the tests run in CI. Cost: one more `x2t` run, +1.2 s on the Mac and about +4 s on the VMs.
- **A:** about 400 to 600 lines: finding and starting the app on each OS (scheduled task and `settings.xml` on Windows), a DevTools client over HTTP and WebSocket (new dependency `tungstenite`), JS snippets, window matching, waits, closing, recent-files cleanup and error mapping, then `x2t`. Any app update can break it, only manual GUI tests cover it, and its loopback connection is something principle 9 (no network calls) does not plan for.

## Recommendation

Use the two-pass export (B), with placeholders and the check of the final PDF. It was exact in every case tested, 2 to 3 times faster than route A, runs without a display (CI, SSH, Windows session 0) and changes nothing in the user's ONLYOFFICE. Requiring the running app looks cleaner by analogy with Word, but Word has official automation and ONLYOFFICE has none. The debugging port is a side door: it stays open in the user's settings, fails when the app already runs without it, fills the recent files and rests on internal calls any update can break. If the user still wants route A, take the read-back variant (the editor only counts pages, `x2t` exports Formwork's DOCX once), with the user's consent to the port in `settings.xml`.

## Open questions for WP-138

1. **Page numbering.** Link targets are physical page indexes; `PAGEREF` shows the section's number (`w:pgNumType` `start` and `fmt`: unnumbered cover, roman front matter). How to map them? Test with a template that restarts numbering; `default` does not, the company templates were not checked.
2. **TOC without `\h`.** Does every TOC Formwork writes carry `\h`? Without it there are no link annotations; fallbacks are the PDF outline `x2t` writes, or the heading texts in order.
3. **Retry rule.** If the check still disagrees (an edge heading on a one-digit page), one more pass, then a warning with a new PDF pitfall ID.
4. **Other fields.** Body `PAGEREF` cross-references and tables of figures (`TOC \c`) also print stored results in `x2t`: in scope?
5. **New pitfalls.** `x2t` prints stored field results; a naive two-pass is one page off when the numbers lengthen the TOC.
