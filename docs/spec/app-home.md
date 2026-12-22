# 14. Desktop app: home page, history and pinned folders

The Convert tab opens on this page until a file is open. "Home" on the work screen goes back to it.

## Layout

A narrow folder column sits on the side `folder_column` sets: Home, the pinned folders (a section that folds, each with the count of its top-level `.md` and `.docx` files and a badge of the files modified since their conversion) and "Pin a folder…". The column button of the top bar hides it (simplified view); `start_view` chooses the default. The main card holds the drop zone, compact above a folder, and the recent files or a pinned folder.

A dropped or chosen `.md` or `.docx` opens through `openFile(path, { folderProfile, folderOutput })` (`convert.ts`), then the [picker and the work screen](app-convert.md), with the profile and the output of the pinned folder that holds it. Another file type gets a message. A dropped folder opens the pin window.

## History

`history.json`, next to `settings.json`, holds at most 500 conversions and is written atomically. A missing or unreadable file is an empty history. Conversions made by the CLI or MCP are not in it. Each entry records:

- the input, its size and its modification time, read after the write-back, so that the write-back alone never makes a file "modified";
- the time, the profile and its language, or the built-in `theme`;
- the formats asked for and the files written (document, PDF, `html`, review file);
- what made the PDF (`pdf_engine`, also the engine a failed PDF was asked of);
- a failed PDF with its error key, until a PDF of that DOCX is made. A PDF exported apart by `export_pdf`, or its failure, joins the newest conversion of its DOCX;
- only while a theme PDF failed, the field `values` and `allow_missing` it was given. They stay in the Formwork folder, even when they were not written back to the Markdown.

## Status and recent files

- **Status.** Up to date (same size and time), modified since the conversion, or not found. A file that a conversion wrote shows "written from …", any other file "never converted". A failed PDF is never shown as up to date ("Word up to date · PDF not created").
- **Recent files.** The last conversion of each file, newest first, `recent_count` of them (the "Last N" menu changes the setting), with profile, language, state, one button per output that still exists and "Convert again". A missing file asks "Remove from list" or "Locate…": its conversions follow the file, which must be an existing Markdown or Word file.
- **Names.** Lists say "Web page", "PDF (Word)" or "PDF (theme)".
- **Most used.** `most_used_profiles` counts the conversions per profile for the picker's "Most used" group, hidden before the first conversion.

**Convert again** opens the work screen with the same file, profile or built-in theme, language, formats, PDF source and output folder, and converts at once through the same steps as its Convert button (PDF engine and `on_existing` of the settings, after-conversion action). The output folder shows as chosen only when it is not where the outputs go by default, the pinned folder's output included. A built-in theme whose language was not known (`und`) takes the document's language as found now. The document's own choices are read again. An empty required field stops it on the work screen.

**Retry the PDF** is offered by the recent files and the file detail, after a restart too.

- From Word, it uses `export_pdf` with the Settings engine, else the one the conversion used or was asked of. `export_pdf` accepts the DOCX of the last conversion, or of a conversion in the history whose PDF failed. An existing PDF follows the same rule as a conversion.
- From a theme, it makes the PDF again from the Markdown input beside the document, with the same values (`export_theme_pdf`), never through Word or LibreOffice. When the Markdown changed since, the button and the message say that the PDF follows the new text.
- A retry that fails opens the window of the work screen, over whichever tab is on screen, with the technical detail, "Copy the detail" and "Retry the PDF".

## Pinned folders

`pinned.json`, next to `settings.json`, holds each folder's path, an optional profile with its language (`null`: the document's; a built-in theme is `{ "id": "report", "theme": true }`, without a language), and its output: `beside`, `general` for `output_folder`, or `folder` with a path.

- A folder whose profile is no longer installed uses the default profile and keeps the id.
- The formats offered are the language's own. A language the profile no longer has takes its default language's, as the conversion does (PRF-03). Without a language, they are those any language makes.
- The profile menu of the pin window has the "Outputs" filter, a chip per profile, and the built-in themes after the profiles.
- Settings › Home lists the pinned folders (Folder, Profile, Output) with "Edit…", the same window as pinning, and ✕, which removes one with Undo in a message.
- The settings reset leaves `pinned.json` and `history.json` as they are. "Clear history…" in Settings › Home asks first and keeps the files.

**Folder view.** A header with the folder's path, profile and output, then a tree with subfolders first. Each level is listed only when opened and only inside a pinned folder (a path with `..` is refused). It lists `.md`, `.markdown`, `.docx` and `.docm`, not hidden files nor Word lock files, with Name, Modified and Last conversion, and a convert button per file. The detail of the chosen file shows its profile's cover (a static preview), its title, author and date (`document_summary`), the profile and language, the last conversion, Open buttons for the Markdown, Word and PDF that exist, and "Convert again".

**Reading.** Pinned folders are read at the same time. One that does not answer within 4 s or does not exist shows as unavailable, and is not read again while its previous reading hangs. A refused one (macOS privacy) says how to allow it, and never shows as empty. On macOS, the app declares why it reads Documents, Desktop, Downloads and network volumes, so the system asks once. [Live changes](app-live-changes.md) says when the lists are read again.
