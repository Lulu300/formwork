# 11. PDF: ONLYOFFICE and Euro-Office

One engine serves ONLYOFFICE Desktop Editors and Euro-Office, which ship the same `x2t` converter. Formwork ships none of it (AGPL).

## Finding it

`$X2T`, else the `x2t` of ONLYOFFICE Desktop Editors, else of Euro-Office, in the default install folder of each OS:

- macOS: `/Applications/ONLYOFFICE.app` or `/Applications/Nextcloud Office.app` (`Contents/Resources/converter/x2t`);
- Windows: `ONLYOFFICE\DesktopEditors\converter\x2t.exe` or `Euro-Office\DesktopEditors\converter\x2t.exe` under `Program Files`;
- Linux: `/opt/onlyoffice/desktopeditors/converter/x2t` or `/opt/euro-office/euro-office/converter/x2t`.

An `x2t` named by `$X2T` belongs to Euro-Office when its path says `euro-office` or `Nextcloud Office`, else to ONLYOFFICE. The engine list names the suite found, with its version where the app bundle tells it (macOS).

## The export

Each export writes a task file (`m_sFileFrom`, `m_sFileTo`, `m_nFormatTo` 513 for PDF, `m_sAllFontsPath`, `m_sFontDir`, `m_sTempDir`) in its own `formwork-pdf-onlyoffice-` work folder, runs `x2t` on it and moves the PDF out. It has the same lock and time limit as the other engines (PDF-04, PDF-05). The 120 s cover all the passes below, not the font-list refresh before them, which has its own 20 s limit.

- `x2t` reads the font list `AllFonts.js` that the suite's app writes on its first start, in the user's data folder. Without it the export stops with an error that says to open the app once (PDF-13). Formwork never writes there.
- A font family the document names that the list has only as a variable font gets a warning, since `x2t` prints its bold as regular (PDF-14).
- A DOCX whose body is not XML gives a blank page rather than an error: that is `x2t`'s own behaviour.

## Page numbers of the TOC

`x2t` updates no field: it prints the stored result of each `PAGEREF`, empty in a Formwork document. So a document with a table of contents is exported in passes on the work copy (PDF-15). A document without a TOC is exported once.

1. **First pass.** Each TOC entry stores a placeholder as wide as the final numbers (as many `8` as the page count, guessed from the text length, has digits), so the TOC already has its final length. Each entry is a link (`\h`), and `x2t` writes it as a PDF link annotation to the page of its heading: after the internal links that come before the TOC, the i-th link, in reading order and with the lines of a wrapped entry counted once, gives the page of the i-th entry.
2. **Second pass.** It stores those numbers and exports again. Its links must give the same numbers.
3. **Third pass**, if they do not. It stores the new ones. If its PDF still disagrees, it is kept with a warning that some entries may be one page off (PDF-17).

**The number printed** is the one the section shows (`w:pgNumType`: decimal, Roman numerals or letters, and `start`). A section that restarts the numbering starts on the page of its first TOC heading, which must be the first thing the section shows. The numbering of a section without `start` goes on from the section before.

**Kept as stored**, with a PDF-15 warning:

- the page numbers of the TOC when its entries are not links, a heading's bookmark is missing, a restarting section's start cannot be told, a number format is another one, or the PDF's links do not match the entries (too few, or pages that go back);
- `PAGEREF` fields outside the TOC, and tables of figures (`TOC \c`).

## Font watch

`x2t` knows only the fonts the app listed at its last start (PDF-16). Before an export, and when the engine list is shown (never by polling), Formwork looks for font files (`.ttf`, `.ttc`, `.otf`, `.otc`, `.pfb`, `.pfa`, any case) in these folders and their subfolders:

- macOS: `/System/Library/Fonts`, `/Library/Fonts` and `~/Library/Fonts`;
- Windows: the `Fonts` folder and `%LOCALAPPDATA%\Microsoft\Windows\Fonts`;
- Linux: `/usr/share/fonts`, `/usr/local/share/fonts`, `~/.local/share/fonts` and `~/.fonts`;
- the folders added in the app's Settings. The CLI and the MCP server read them at start from `config.json` (`watch_fonts`, `font_folders`).

**Stale list.** Formwork compares them with `fonts.log`, the file beside `AllFonts.js` where the app records every file it scanned at its last font refresh. `AllFonts.js` itself leaves out a face it already has from another file, so it cannot serve. A font file the log does not name, by its path or the path a link leads to (on Windows without case and with either slash), makes the list stale, and the engine list warns. So does a missing `fonts.log`. A folder that merely changed, a touched font file or a file that is no font does not.

**Refresh.** Before the export, Formwork starts the suite's app hidden, waits up to 20 s for a new `AllFonts.js` or `fonts.log` and for their folder to be quiet for 1.5 s, and kills only the instance it started.

- macOS and Windows: `QT_QPA_PLATFORM=offscreen`, no window and no focus taken.
- Linux: the app ignores Qt's `offscreen` and `minimal` platforms and needs an X display. Formwork starts an `Xvfb` server on a free display number that the server picks (`-displayfd`), reachable only from this computer, with `DISPLAY` set to it and `WAYLAND_DISPLAY` removed, so nothing shows on the user's screen, and stops it after. Without `Xvfb` Formwork starts nothing, since the app would open a window, and warns that `xvfb` or one start of the app is needed.
- If the app is already running, it cannot be started hidden, or no new list appears in time, the export uses the old list and warns.
- The app rewrites its files only when the set of files changed, so a stale list always gets a new one, except for a font file the app does not scan (a folder it does not know). The font files still missing after the start are recorded in a file in the temp folder (`formwork-fonts-<suite>-unlisted.txt`), which the check reads as listed, so that they start no refresh again.
