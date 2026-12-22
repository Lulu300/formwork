# 14. Desktop app: Settings

A rail with six sections, one card per group. Each change is saved at once and applies at once, the interface language too. Cards sit side by side from 1800 px up, except the tables and the two help sections, which keep one card per row.

The settings live in `settings.json` in the Formwork config folder (§12) and apply to the app only, except the two font watch settings (below). A file without the newer keys loads with their defaults. A settings or app state file that already holds what would be written is not rewritten.

## Appearance

`theme` (`auto`, `light`, `dark`, `oled`; default `auto`), `dark_variant` (`dark`, `oled`; default `dark`), `ui_scale` (90, 100, 110, 120; default 100) and the interface language (system, English or French). [Look](app.md#look) says what they do.

## Home

`start_view` (`advanced`, `simple`), `folder_column` (`left`, `right`), `recent_count` (3, 5, 10 or 20), "Clear history…" and the pinned folders table. The [home page](app-home.md) reads them.

## Conversion

- `default_profile`, used when the document names none: one line with its cover, name, organization · kind and languages, "Back to the built-in profile" when another one is chosen, and "Change…", which opens the picker. A default profile that is not installed falls back to `default` at load (`missing_profile`).
- `default_formats`, the formats checked at first on the work screen: `docx` (the document: Markdown for a Word input), `pdf` and `html`, at least one.
- "Save next to the original file". Off, the outputs go to `output_folder`, where they keep the names and warnings of §12. Turning it on keeps that folder in `chosen_folder`, so turning it off again brings it back.
- `on_existing`, the `formwork-ops` rule of §12: `fail` (the app asks, the default), `keep_both` (add a number) or `replace`.
- `after_conversion`: `show_result` (default), `open_file`, `open_folder` or `nothing`.

## Advanced

- **PDF engine.** Automatic, Word, LibreOffice or ONLYOFFICE, each with the state found on this computer, and its version when the engine's files tell it without starting it (on macOS the app bundle, on Linux the folder of the libreoffice.org packages). The theme PDF is not here: it is a choice per conversion.
  - ONLYOFFICE names the suite found, ONLYOFFICE or Euro-Office, with its version on macOS. Its hint says that the app must have been opened once (PDF-13).
  - `settings.json` stores the ONLYOFFICE choice as `newer_pdf_engine: onlyoffice` with `pdf_engine: null`. Formwork 4.9 ignores the unknown key, so it keeps every other setting and uses Automatic. A 4.9 save drops the key, and the app then reads Automatic.
  - "Redetect" looks again and shows the time. With no engine found, the card shows the install help (`pdf.no-engine`: the LibreOffice download page and this OS's install command). A look-up that fails says so instead.
- **Profile folder** (§12). "Open" and "Change…", which uses the new folder as it is, or copies or moves the current profiles there. For each profile id both folders hold, the user chooses: mine replaces theirs, or the folder keeps its own. Nothing changes until each has a choice. With `FORMWORK_HOME` set, the folder is only shown.
- **All profiles.** Export them as one bundle, import a package or bundle, or delete them all after a word typed in the interface language ("delete", "supprimer"), with an export offered first. The built-in `default` stays.
- **ONLYOFFICE fonts.** A switch (`watch_fonts`, on by default) for the font watch (PDF-16, §11), the font folders watched by default on this OS, and a list of added folders (`font_folders`). The engine list warns on ONLYOFFICE when a font file of these folders is missing from its font list.
  - Both settings live in `config.json`, which the CLI and the MCP server read at start. Every save writes both files, so an older app keeps its settings. The first start moves the values found in `settings.json` there, once. A `config.json` that lacks them gives the defaults.
  - The app gives them to the PDF engines when it loads or saves the settings. The settings export and import carry them.
- **Formwork.** The version, "Check" and "Check for updates at start" (`check_updates`, on by default): see [updates](app-updates.md).
  - **Export and import** of the settings, as a JSON file. A file that holds none of the settings (an empty object, another tool's file) is refused and nothing changes. An imported folder that does not exist on this computer is kept and marked (`missing_folders`), and a default profile that is not installed falls back to `default`.
  - **Reset…** puts every setting back to its default. The profiles, the profile folder (`config.json`), the history, the pinned folders and the user's files stay.

## Command line and AI

What the CLI and the MCP server are for, the CLI installed with the app, the basic commands, and the Claude Code (`--scope user`), Claude Desktop and Codex setups with that path filled in, plus an English text an agent can follow to set itself up. The section only shows and copies text: no network call, no agent configuration is edited.

- `command_line` gives the CLI's path and whether `--version` answers within 5 s. On macOS it is the `/usr/local/bin/formwork` link when it leads there; in an AppImage, the AppImage file, which runs the CLI when given arguments or started as `formwork`.
- Each card has rows of a text on the left (two fifths) and its box to copy on the right (three fifths), stacked below 1100 px. A command wraps only between its arguments, an option with its value, the next line indented. A path, JSON or TOML never wraps and scrolls in its box. Copy copies the text as is.

## Profiles and fields

Help on fields and marks: what a field is; what Formwork does by itself (`#auto`: it reads marks first, then placeholders, marks its own copy of the template, keeps the user's file, keeps the marks in step with field edits and marks the new copy on replace); how to mark a field in Word (`#mark-word`: Developer tab, content control, Tag `formwork:<key>` and Title, Show as None) or in LibreOffice (`#mark-libreoffice`: the text `{{formwork:<key>}}`, or a content control with its Tag); where the body starts; how keys are written; with the examples ready to copy.

The Fields section, the place picker and the check after a replace link to its anchors. A link inside an in-app window closes the window first. The section only shows and copies text, with no web link. From 1100 px up each card sets its text in two columns.
