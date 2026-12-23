# 14. Desktop app: window and look

This page covers what every screen shares. The [index](README.md) lists the other pages of §14.

| Screen | Content | Pages |
|---|---|---|
| **Convert** | Home page, then profile picker, work screen and result | [home](app-home.md), [convert](app-convert.md), [document fields](app-document.md) |
| **Profiles** | List, import, export, and the profile editor | [profiles](app-profiles.md), [editor](app-editor.md) |
| **Settings** | Appearance, Home, Conversion, Advanced, Command line and AI, Profiles and fields | [settings](app-settings.md) |

The interface is in English and French. It follows the OS language, else English. Its texts are in `app/src/lib/i18n/en.json` and `fr.json`. The spec names them in English.

## Look

- **Themes.** Automatic, Light, Dark and OLED. Automatic follows the OS and uses the dark theme chosen in "Dark theme in automatic mode" (Dark or OLED). The native window, its title bar and the logo follow the app theme. Pictures of documents stay white paper in every theme, slightly dimmed in the dark ones.
- **Fonts.** Avenir Next on macOS when present, else Nunito Sans; IBM Plex Mono for paths, keys and extensions. Nunito Sans and IBM Plex Mono ship with the app (WOFF2, SIL OFL 1.1, licence in `OFL.txt`). Nothing is loaded from the Internet.
- **Window.** About 1200 × 680 at first, at least 900 × 600. On macOS the window buttons sit in the app's top bar, which moves the window and zooms it on a double-click, as a native title bar does. Windows and Linux keep the native title bar. The window shows once its theme and interface size are applied.
- **Interface size.** Small 90 %, Normal 100 %, Large 110 % and Very large 120 %, through the webview zoom. `⌘+`, `⌘−` and `⌘0` (Ctrl on Windows and Linux) change it, and on macOS the View menu too. It is saved with the other settings.
- **Layout.** Cards on a stage background. The layout changes at 1100, 1440, 1800 and 2400 CSS pixels (media queries, so the tiers follow the interface size). The text never grows with the window.
- **Dialogs and messages.** The app draws its confirmations and windows, not the OS. Messages (toasts) show one at a time at the bottom right. Lists are custom drop-downs that work with the keyboard and screen readers. The system save dialog asks before it replaces a file, so the app does not ask again.
- **French texts.** "de" before a name that starts with a vowel or a mute h elides to "d’" ("les profils d’Acme"). Texts never put "le" or "de" before a date, a number or a phrase that would elide.

## Local files

The window may show images from the Formwork folder only (asset protocol). The content security policy allows nothing wider. The only frame it may show is a theme web page of the Formwork folder (`frame-src` asset protocol). The asset scope is `cache/previews/` and `cache/theme-files/`.

`open_path` and `reveal_path` accept the input and outputs of the last conversion, the files of the conversions in the history and the files listed in pinned folders, and nothing else.

## French engine messages

Each warning and engine error has a message per language, chosen by its ID, with the same values filled in. The app shows them in the interface language, with the ID. The CLI and the MCP server stay in English.

## Conversions run in the CLI

The app does not link the Mermaid renderer. Every conversion (work screen, "Convert again", a file of a pinned folder), every check and every Word preview render, but not a PDF made again (below), runs in the hidden `run-job` helper of the `formwork` CLI installed with the app, which keeps their memory out of the app. That helper sends the diagrams to its own `render-diagrams` helper, so the output is the CLI's.

- The app looks for the CLI next to its own executable, never on `PATH`: `Contents/MacOS/formwork` in the macOS bundle, `/usr/bin/formwork` beside `/usr/bin/formwork-app` in the `.deb`, `bin\formwork.exe` in the Windows install folder, `target/<profile>/formwork` in development.
- A CLI that is missing, fails or has another version stops the conversion, the check or the preview with an error (`error.helper`). It never falls back to leaving the diagrams as code.
- A diagram helper that fails inside a running conversion leaves its diagrams as code, each with its MER-02 warning.
- Previews draw no diagram.
- A PDF made again on its own runs in the app process: "Retry the PDF", or the PDF of a document whose existing PDF got another choice than the document (`export_pdf`, `export_theme_pdf`). Word, LibreOffice or ONLYOFFICE is started from there. For a theme PDF, the app reads the Markdown and the CLI draws the diagrams and the pages.

### The job helper

The app and the MCP server ([§13](mcp.md#calls-and-cancel)) share the client and the protocol (`crates/ops/src/job.rs`): one process per job, one JSON request on stdin, a header and the result on stdout.

- The caller keeps the helper's stdin open and closes it to cancel. It also closes when the caller quits or is killed. The helper then stops its PDF engine and its diagram helper, removes its temporary files and ends. A document already written stays; one with diagrams that is not written yet is not written.
- When a helper crashes or is killed, the job fails with what the helper said on stderr. The caller stops the processes the helper started and removes its temporary files. Word is not one of them: the system starts it, so it can stay open after a crash, with the document it was exporting; on macOS the copy of that document stays in `word-export` until the next Word export. An empty file that held an output name goes with the next conversion to that name (ENC-06).
