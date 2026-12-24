<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/banner-dark.png">
  <img src="docs/assets/banner-light.png" alt="Formwork">
</picture>

# Formwork

Formwork turns Markdown into Word documents that follow your company template, and turns the Word file back into Markdown. It runs on your computer, offline. People use the app, scripts use the CLI, and AI agents use the MCP server.

Version 4.15 uses much less memory in the AI assistant and less processor time on documents with pictures, warns when a size or a crop set in Word is lost on the way back to Markdown, and withstands damaged or oversized files. Version 4.14 gives the app, the command line and the AI assistant the same possibilities: the app edits every field setting and profile option, adds a "New version" button and a version history editor, sets the options of one conversion, shows the document properties a field copies, and checks or inspects a Word template on demand, while the CLI and the assistant gain the profile name and folder settings, the template styles list and the theme tools; a Word file saved by another program gives back its fields, and a cancelled PDF export stops. Version 4.13 makes conversions faster and lighter on memory, keeps the Finder tags, permissions and hard links of the files Formwork rewrites, and keeps the AI assistant responsive during a long export and able to cancel it. Version 4.12 shows each field's default in the form and adds lists with one or several choices, fields with several values and a calendar for dates, lets you delete a profile from the list, shows linked document properties only when they work, right-aligns amounts and keeps a list with its introduction, offers "Comme le modèle" on every layout setting and bakes the table layout into the template, and can have Word fill the table of contents page numbers when the file opens. Version 4.11 lets go of watched folders on Windows when the window is minimized and when a drive is ejected, repairs a template that SharePoint or ONLYOFFICE broke with one click, makes ONLYOFFICE PDFs show the right header fields and pick up new fonts, and gives the CLI and the AI assistant the app's font folders. Version 4.10 follows changes made outside the app at once, makes PDFs through ONLYOFFICE or Euro-Office too, converts drop-down lists in every language of a profile, and gives each document property (company, manager...) its own field. Version 4.9 fills a version table that sits in a Word repeating section (so that Word's + button still adds a row), writes the first of the month as "1er" in French dates, and uses less memory. Version 4.8 shows the progress of an update, tells you what changed once it is installed (in your language), and updates itself on Linux, with a new AppImage. Version 4.7 adds seven layout settings (picture width, alignment and captions, table cell padding and default borders, body text, heading numbering), lets you edit the fixed texts of a Word template line by line, and copies a template from one language to another, all in the app and the CLI. Version 4.6 is the first release on GitHub, and the app now offers updates (see [Updates](#updates)). Version 4.5 added a page break after chosen heading levels (`layout.headings.page_break_after`). It covers:

- Markdown ⇄ DOCX, with cover page, fields, version table and table of contents filled from the Markdown front matter;
- the way back: unchanged blocks return as you wrote them, field values edited in Word return to the front matter, and comments and tracked changes go to a review file;
- PDF, through Microsoft Word or LibreOffice;
- themes: seven built-in looks (`paper`, `article`, `report`, `memo`, `spec`, `docs`, `handout`) that make a PDF with Typst and a self-contained web page, with no Word or LibreOffice and no Word template; a profile can hold a theme of its own (accent, fonts, logo, custom Typst and CSS), edited in the app's Apparence tab, with per language a header, a footer, a notice, a cover note and a closing text, the theme's words (Contents, Page, alert titles…, built in for English, French, German, Spanish, Italian, Dutch and Portuguese) and, if you want, typography of their own instead of the Word one;
- profiles: a Word template plus its settings, with one variant per language (`fr`, `en`…), an organization and a kind of document, field labels and default values, and preview images of their pages; shared as a `.formwork-profile` file, or several at once as a `.formwork-profiles` file;
- layout rules per profile language: tables that fit their content, table rows kept whole, cell padding and default borders, page breaks before or after chosen heading levels, headings kept with the next paragraph, heading numbers on or off, the first-line indent, justification and line spacing of the body text, the width and alignment of pictures and a numbered caption under each picture with a title, widow control, the depth of the table of contents and the page break after it, each shown against what the template already does;
- template texts and translation: the fixed texts of a Word template (cover, titles of the table of contents and the version table, headers, footers) are listed and edited line by line next to the original, and a language can take the template of another language, with its fields found again, then be translated;
- page numbers per language (number, 3 / 12 or Page 3 of 12, and where), and "bake into the template", which writes the layout rules into the Word template itself so that everyone who uses it in Word gets them;
- replaced templates are checked (the body start, a place for each field, a test conversion) and the previous one comes back with one command;
- marked fields: your template is kept as given, and the profile works on a copy whose fields are invisible Word content controls, found again in any language or version of the template;
- formulas: LaTeX math (`$…$`, `$$…$$`, ```` ```math ````) becomes native Word equations, prices stay text, and a formula Word cannot hold stays code with a warning; an unchanged equation comes back as you wrote it, and one edited in Word comes back as checked LaTeX;
- Mermaid diagrams: a ```` ```mermaid ```` block becomes a picture in the template's font, drawn offline the same way in the app, the CLI and the MCP server, and an unchanged picture comes back as its block;
- typography per language: French profiles get thin no-break spaces before `; ! ?`, « » quotes, curly apostrophes and French numbers in the Word output, while the Markdown stays as you wrote it;
- one proofing language: a template whose styles are proofed in another language than the document's (English headings in a French template) is flagged (TPL-14), and the variant option `align_proofing` makes Word check every style in the document's language;
- clean output file names (no accents, spaces or symbols), and a choice when an output file exists: stop, replace, or keep both;
- a CLI (`formwork`), an MCP server (`formwork mcp`) and a desktop app:
  - **Convert** opens on a home page: drop a file, find your recent conversions with their state, or browse pinned folders, each with its own profile and output folder. An opened file goes through a profile picker (covers grouped by organization or kind, the file's language detected) to a work screen with its fields, the exact output names and the result;
  - **Profiles** lists your profiles with their cover and a large preview, and edits them: name, organization, kind, languages and their templates, fields picked in the template, typography, formulas and diagrams on or off, and layout;
  - **Settings**: appearance (Automatic, Light, Dark or OLED theme, interface size, language), home page, conversion defaults, PDF engine and profile folder;
- installers for macOS, Windows and Linux.

## Install

**macOS (app and CLI).**

1. Download `Formwork-4.15.1-macos-universal.pkg` from the [releases page](https://github.com/Lulu300/formwork/releases/latest). It runs on Apple Silicon and Intel Macs, macOS 11 or later.
2. Open it. The package is not signed, so macOS may block it the first time. Then either:
   - open System Settings → Privacy & Security, scroll down and click "Open Anyway"; or
   - run `xattr -d com.apple.quarantine Formwork-4.15.1-macos-universal.pkg` in a terminal, then open the package again.
3. Follow the installer. It installs `/Applications/Formwork.app`, with the CLI inside it, and `/usr/local/bin/formwork`, a link to that CLI.

Or install from a terminal, which skips the Gatekeeper prompt:

```sh
sudo installer -pkg ~/Downloads/Formwork-4.15.1-macos-universal.pkg -target /
formwork --version
```

**Windows (app and CLI).**

1. Download `Formwork-4.15.1-windows-x64-setup.exe` from the [releases page](https://github.com/Lulu300/formwork/releases/latest). It runs on Windows 10 or later, 64-bit.
2. Open it. The file is not signed, so Microsoft Defender SmartScreen may warn you: click "More info", then "Run anyway".
3. Follow the installer. It installs Formwork for your account only, without administrator rights, in `%LOCALAPPDATA%\Formwork`, and adds `%LOCALAPPDATA%\Formwork\bin` (the `formwork` CLI) to your user `PATH`.
4. Open a new terminal to get the `formwork` command: terminals opened before the install keep the old `PATH`.

**Linux (app and CLI).** Debian 12 or later, Ubuntu 22.04 or later, x86_64.

1. Download `formwork_4.15.1_amd64.deb` from the [releases page](https://github.com/Lulu300/formwork/releases/latest).
2. Run `sudo apt install ./formwork_4.15.1_amd64.deb`. It installs the app (`formwork-app`, with its menu entry) and `/usr/bin/formwork`, and pulls WebKitGTK and GTK from your distribution.

The `.deb` is not signed: `apt` installs a local file without a signature check, and nothing else warns you. Check the download against its `.sha256` file if you want to be sure.

**Linux, AppImage (app and CLI, from 4.8.0).** The same app in one file, without administrator rights, for any distribution as recent as those above.

1. Download `Formwork-4.15.1-linux-x86_64.AppImage` from the [releases page](https://github.com/Lulu300/formwork/releases/latest).
2. Move it to a folder of your own under a name that will not change, and make it executable:
   ```sh
   mkdir -p ~/Applications
   mv Formwork-4.15.1-linux-x86_64.AppImage ~/Applications/Formwork.AppImage
   chmod +x ~/Applications/Formwork.AppImage
   ```
3. Open it from your file manager, or run `~/Applications/Formwork.AppImage`. It needs FUSE, which current desktops have (the `fuse3` package); if it says FUSE is missing, install `fuse3` or run it with `--appimage-extract-and-run`.
4. For the `formwork` command, link it under that name in a folder on your `PATH`: `ln -s ~/Applications/Formwork.AppImage ~/.local/bin/formwork`. The AppImage runs the CLI when it is started as `formwork` or with arguments (`~/Applications/Formwork.AppImage --version`), and the app otherwise.

Updates replace the AppImage file in place, so the link and the name stay valid. The AppImage adds no entry to the application menu.

For the CLI alone, download `formwork-4.15.1-linux-x64.tar.gz`, unpack it and copy `formwork` to a folder on your `PATH`.

Each file comes with a `.sha256` file on the releases page. To check a download, run `shasum -a 256 -c <file>.sha256` (macOS), `sha256sum -c <file>.sha256` (Linux) or `Get-FileHash <file>` (Windows PowerShell) and compare.

**PDF.** To write PDFs, Formwork needs Microsoft Word (macOS, Windows) or LibreOffice (all three). On the first PDF, macOS asks twice: let the calling app control Word, and let Word read the Formwork folder. On Windows, Word exports in a user session (a logged-in user, not a service); without it, use LibreOffice or a theme (`--theme`, no Word or LibreOffice needed).

**From source (developers).** You need Rust 1.95 or later.

```sh
cargo install --path crates/cli
```

This installs the CLI only, in `~/.cargo/bin`. If you have both versions, the first `formwork` on your `PATH` runs; check with `which -a formwork`. To remove the cargo one: `cargo uninstall formwork`.

## Quick start

Write `report.md`:

```markdown
---
title: Billing module
author: Jean Dupont
date: 2026-10-20
version: "1.0"
---

## Scope

Some **bold** text, a list and a table.
```

**With the CLI**

```sh
formwork convert report.md        # writes report.docx next to it
formwork convert report.docx -o back.md
formwork convert report.md --to docx,pdf --on-existing replace   # a PDF too, with Word or LibreOffice
```

Warnings are printed as `ID: message` and make the exit code `2`. An existing output file stops the conversion: add `--on-existing replace` (or `--force`) to replace it, or `--on-existing keep-both` to write `report_2.docx` next to it.

**With the app.** Open Formwork and drop `report.md` on the home page (or choose it there). Pick a profile in the picker: the one the file names comes first, and a language pill picks another language. On the work screen, check the fields and the output names, tick Word, PDF or both, and click Convert. The result lists each file written, with "Open" and "Show in folder". Drop a `.docx` to go back to Markdown; comments and tracked changes go to a `.review.md` file. The file then shows in the recent files of the home page, with its state and "Convert again".

Both use the built-in `default` profile, a blank A4 template, unless the front matter names another profile.

## Use your company template

1. Look at what Formwork finds in your Word template:

   ```sh
   formwork inspect template.docx
   ```

   This prints the proposed `profile.yaml`: the fields found (title, version, date, owner...), where each one goes, and where the body starts.
2. Create the profile:

   ```sh
   formwork profile new --from template.docx --id corp --name "Corporate report" --organization ACME --kind Report
   formwork profile show corp
   ```

   Check the fields in the output. To change them, edit the profile in the app's Profiles tab, or write it to a file with `formwork profile show corp > profile.yaml`, edit it, and save it back with `formwork profile save corp --mapping profile.yaml` (see [the guide](docs/GUIDE.md#profiles)).
   To see what the profile looks like, `formwork profile preview corp` renders images of its first pages through Word or LibreOffice.
   For a version of the template in another language, add a variant: `formwork profile variant add corp --lang en --template template-en.docx`. A document with `lang: en` then uses it.
3. Use it in a document with `profile: corp` in the front matter, or with `formwork convert report.md --profile corp`.
4. Share it with a colleague:

   ```sh
   formwork profile export corp -o corp.formwork-profile
   formwork profile import corp.formwork-profile
   ```

   The second command is for the colleague; in the app, drop the file on the Profiles tab. `formwork profile export --all -o team.formwork-profiles` puts every profile in one file. To delete a profile you no longer use, run `formwork profile remove corp`.

## Use with an AI agent

The MCP server lets an agent convert files, check Markdown, read a file's summary, list, create, edit, preview, export, import, remove and set up profiles, start a Markdown document for a profile, check, accept or undo a replaced template, bake or mark a template, make a PDF or a web page with a theme, list themes and their words, and bump versions. It reads a short guide (`formwork://guide`) that tells it how to write Markdown for Formwork.

**Claude Code**

```sh
claude mcp add --scope user formwork -- /usr/local/bin/formwork mcp
```

**Claude Desktop.** Add this to `claude_desktop_config.json`, then restart the app:

```json
{
  "mcpServers": {
    "formwork": {
      "command": "/usr/local/bin/formwork",
      "args": ["mcp"]
    }
  }
}
```

The app shows these setups with the path of your computer filled in, ready to copy, in Settings → "CLI & AI" ("CLI et IA" in French).

You can then ask: "Write a specification of the billing module and give it to me as a Word document with the `corp` profile." Paths given to the tools must be absolute.

## Updates

From 4.6, the app checks GitHub for a newer version a few seconds after it starts. When there is one, a banner offers "What's new", "Later" and "Install and restart"; nothing installs without your click. On macOS, an app installed by the `.pkg` asks for the administrator password. On Linux (from 4.8), the `.deb` asks for the administrator password and the AppImage replaces itself; 4.7 and earlier on Linux link to the release page. Update files are signed, and the app installs only files signed with Formwork's key.

This check is the only network call Formwork makes. To turn it off, clear Settings → Advanced → Formwork → "Check for updates at start". The CLI and the MCP server never check. Details: [guide](docs/GUIDE.md#updates).

## Upgrading from 4.15.0

Install 4.15.1 over 4.15.0 with the installer of your system, or with an update from the app. Your profiles are kept and written back byte for byte, and a DOCX made by either version converts back in the other. 4.15.1 adds no profile key.

- **Output names in scripts.** The extension of `-o` now decides the format when `--to` is not given, and must match it otherwise: `convert report.docx -o report.pdf` makes a PDF, where it wrote Markdown into that file. A name of another format is refused with exit code 1.
- **Exit code 2.** Reading back a Word file where a single column got a width in Word now warns (TBL-06), as several columns already did.

## Upgrading from 4.14

Install 4.15.1 over 4.14.x with the installer of your system, or, from a 4.14 app, with an update. Your profiles are kept and written back byte for byte, and a DOCX made by 4.15.1 converts back in 4.14.x. 4.15 adds no profile key.

- **After the update**, the "Formwork has been updated" window shows once.
- **The app and the CLI must be the same version**, as in 4.14: the installers put both in place.
- **Exit code 2 in scripts.** Reading back a Word file with pictures resized or cropped in Word, or columns resized there, now warns (IMG-02, TBL-06, MER-01), so the command ends with exit code 2 where it gave 0 when nothing else warned.
- **Damaged files.** A Word file whose XML nests more than 512 levels deep is refused with an error. Markdown lists past 64 levels are flattened with a warning.
- **Known limits.** Sizes and crops set in Word are not kept in Markdown. With `join: comma`, a new value typed in Word with a comma and a space still reads as two values, with a warning. See the [guide](docs/GUIDE.md#known-limitations).

## Upgrading from 4.13

Install 4.15.1 over 4.13.x with the installer of your system, or, from a 4.13 app, with an update. Your profiles are kept and written back byte for byte, and a DOCX made by 4.15.1 converts back in 4.13.x. 4.14 adds no profile key.

- **After the update**, the "Formwork has been updated" window shows once.
- **The app and the CLI of 4.14.0 must be the same version.** The app now runs its conversions and previews through the CLI installed with it (the installers put both in place), so without that CLI they stop with an error.
- **Empty values.** An empty value for a key that no field reads (`--set key=`, MCP `values`, the app) removes that key from the front matter, also with write-back. An empty value for a field of the profile still means its default.
- **Word files saved elsewhere.** A DOCX without Formwork's data (a plain Word file, or one saved by Google Docs) now gives back its title, fields and version table, read through the profile, with a warning for what could not be read.
- **Math and Mermaid for one conversion** (`--math`, `--mermaid`, the app's options area): the choice is recorded in the DOCX, so converting it back shows that `formwork:` key in the Markdown.
- **Network shares.** Replacing an existing file on an SMB share from a Mac (write-back, `version bump`, `--force`) failed in 4.13.0; it works now, with a warning that the flush to disk was not a full one.
- **Known limits.** A save into the Markdown in the last instant between Formwork's last check and its replacement is not seen. A file with other hard links is written in place, not atomically. See the [guide](docs/GUIDE.md#known-limitations).

## Upgrading from 4.12

Install 4.15.1 over 4.12.x with the installer of your system, or, from a 4.12 app, with an update. Your profiles are kept and written back byte for byte, and a DOCX made by 4.15.1 converts back in 4.12.x. 4.13 adds no profile key.

- **After the update**, the "Formwork has been updated" window shows once. Previews and the theme gallery are drawn again once.
- **Files Formwork rewrites** (write-back, `version bump`, an output replaced with `--force`) keep their permissions and, on macOS and Linux, their extended attributes such as Finder tags. A file that has other hard links is written in place, so the other names see the new content.
- **Known limits.** A damaged byte inside a stored template now fails only a full read, where a conversion names the template; a preview does not. A value typed in Word with a comma and a space still reads as two values with `join: comma`. See the [guide](docs/GUIDE.md#known-limitations).

## Upgrading from 4.11

Install 4.15.1 over 4.11.x with the installer of your system, or, from a 4.11 app, with an update. Your profiles are kept and written back byte for byte: a profile without the new keys loads and saves unchanged. A DOCX made by 4.15.1 converts back in 4.11.x.

- **After the update**, the "Formwork has been updated" window shows once.
- **New profile keys.** Fields take `multiple`, `join` and a list of `options` for any place, the layout takes `tables.align_numbers` and `lists.keep_with_intro`, and the options take `toc_update_on_open`. Formwork 4.11 and older drop them when they save a profile (the 4.11 app also drops the `options` of a field that is not a `choice:`), so keep the 4.12 profile until every editor has 4.12.
- **Tables.** A table with no width rule now spans the page when the template's table style is 100 % wide, and its rows stay whole when the style keeps them whole. Baking the table width, rows and cell padding into the template (Layout tab) also changes the template's own tables that use that table style.
- **Known limits.** An editor that saves the Markdown in the instant between Formwork's last check and its replacement is not seen (4.14 does see a program that writes into the file after that check, on macOS and Linux): turn write-back off while another editor is saving. A conversion that was killed can leave an empty file reserved for its output; delete it after checking that it belongs to a failed job. With `join: comma`, a value that holds a comma and a space comes back as two values after an edit in Word: use one value per line. See the [guide](docs/GUIDE.md#known-limitations).

## Upgrading from 4.10

Install 4.15.1 over 4.10.x with the installer of your system, or, from a 4.10 app, with an update. Your profiles are kept and written back byte for byte, and a DOCX made by 4.15.1 converts back in 4.10.x. 4.11 adds no profile key.

- **After the update**, the "Formwork has been updated" window shows once.
- **Font folders:** the ONLYOFFICE font watch switch and the added folders are now in `config.json`, shared with the CLI and the MCP server; the app moves them on first start and keeps them in `settings.json` too, so 4.10.x keeps its settings. 4.9.x drops `watch_fonts`, `font_folders` and `newer_pdf_engine` from `settings.json` when it saves one that 4.11 or later wrote (`config.json` keeps the font settings), and shows the ONLYOFFICE choice as Automatic.
- **Repair:** the template check offers "Repair" for a SharePoint part that an ONLYOFFICE save broke.
- **Windows:** the app lets go of watched folders while its window is minimized, and of a drive when Windows asks to eject it. While the window is shown, a watched folder (profiles, pinned folders, the open file) may still block renaming or deleting its parent folder.
- **Linux:** ONLYOFFICE's font refresh needs `Xvfb` (package `xvfb`), no longer `xvfb-run`.

## Upgrading from 4.9

Install 4.15.1 over 4.9.x with the installer of your system, or, from a 4.9 app, with an update. Your profiles are kept and written back byte for byte, and a DOCX made by 4.15.1 converts back in 4.9.x. 4.10 adds one optional key to a variant, `linked_properties`, which 4.9.x keeps and ignores.

- **After the update**, the "Formwork has been updated" window shows once.
- **New profiles** get one optional field for each document property (title, company, manager...), with the template's values as defaults. Existing profiles get none; add the fields in the editor if you want them.
- **ONLYOFFICE** is chosen in Settings, the CLI (`--pdf-engine onlyoffice`) or the MCP server, never in a profile or a front matter. 4.9.x keeps the other settings of a `settings.json` that 4.10 wrote, but see the note on font folders under 4.10 for one that 4.11 or later wrote.
- **Windows:** while the app window is shown, a folder it watches (profiles, pinned folders, the open file) may block renaming or deleting its parent folder; minimize the window first. Ejecting a drive works.
- **Linux:** ONLYOFFICE's font refresh needs `Xvfb` (package `xvfb`).

## Upgrading from 4.8

Install 4.15.1 over 4.8.x with the installer of your system, or, from a 4.8 app, with an update. Your profiles are kept and written back byte for byte, and a DOCX made by 4.15.1 converts back in 4.8.x, except that 4.8.x does not read the rows of a version table that sits in a repeating section (they are dropped from `history`, with a WRD-11 warning). 4.9 adds no profile key.

- **After the update**, the "Formwork has been updated" window shows once. On a Formwork folder that is empty, nothing is shown: it is a first start.
- **Version table:** a template whose version table is a Word repeating section now gets one item per `history` entry. Documents made with other templates are unchanged.

## Upgrading from 4.7

Install 4.15.1 over 4.7.x with the installer of your system, or, from a 4.7 app, with an update. Your profiles are kept and written back byte for byte, and a DOCX made by 4.15.1 converts back in 4.7.x. 4.8 adds no profile key.

- **After the update**, the app opens in front and shows a short "Formwork has been updated" window, once. The progress bar and the Linux installs are run by the app you update from, so they start with the update after this one; a 4.7 app on Linux links to the release page.
- **Linux:** the AppImage is new. An installed `.deb` keeps updating as a `.deb`.

## Upgrading from 4.6

Install 4.15.1 over 4.6.x with the installer of your system, or, from a 4.6 app, with an update. Your profiles are kept and written back byte for byte, and a DOCX made by 4.15.1 converts back in 4.6.x. Nothing changes in your documents unless you use a new setting.

- **New in a profile:** optional `layout` keys (`tables.cell_padding`, `tables.borders`, `images`, `body`, `headings.numbering`, see the [guide](docs/GUIDE.md#layout)). A profile that does not set them converts as before.
- **4.6 drops the keys** when it saves a 4.7 profile, as it drops any `layout` key it does not know. Edit such profiles with 4.7.
- **A DOCX made with the new rules** converts back in 4.6.x without an error. Captions come back as ordinary paragraphs of their text; 4.7 reads them back as the picture's title.
- **Template texts and copying a template** change the Word template of a language only when you ask, and the previous template is kept until you accept the change.

## Upgrading from 4.5

Install 4.15.1 over 4.5.x with the installer of your system, or, from a 4.6 app, with an update. Your profiles are kept and written back byte for byte, and a DOCX made by 4.15.1 converts back in 4.5.x. 4.6 adds no profile key. The default template and the built-in themes have new colours, so documents made with the default profile look different; profiles made from your own template are unchanged. Releases up to 4.5.0 are on the old releases server only, with their tags on GitHub.

## Upgrading from 4.4

Install 4.15.1 over 4.4.x with the installer of your system. Your profiles are kept and written back byte for byte, and a DOCX made by 4.15.1 converts back in 4.4.x. Nothing changes in your documents unless you use the new rule.

- **New in a profile:** one optional key, `layout.headings.page_break_after` (a list of heading levels, see the [guide](docs/GUIDE.md#layout)). A profile that does not set it converts as before.
- **4.4 drops the key** when it saves a 4.5 profile (4.4 does not know it and keeps no unknown `layout` keys). Edit such profiles with 4.5, or set the key again after a save by 4.4.
- **A DOCX made with the rule** converts back in 4.4.x without an error: the page breaks come back as `<!-- pagebreak -->` lines after the headings. 4.5 reads them back without them.
- **Also fixed:** the app's delete dialog names the profile, and "Convert" (not "Convert again") is offered for a file that was never converted.

## Upgrading from 4.3

Install 4.15.1 over 4.3.x with the installer of your system. Then:

- **Your profiles are kept** and written back byte for byte until you change them. 4.4 adds one optional key, `align_proofing`, in a variant (off when absent, see the [guide](docs/GUIDE.md#one-proofing-language)). 4.3.x reads a profile with it and keeps the key, without using it, so its documents keep the template's proofing languages. A DOCX made by 4.4 converts back in 4.3.x (a list item that starts with a heading or a table comes back there with an LST-04 warning, as any such file does).
- **New warning on templates:** TPL-14 names the styles of a template that proof in another language than the variant's, when you create a profile, check or replace a template. Nothing changes in your documents unless you turn `align_proofing` on.
- **PDF-10:** `--pdf-engine` given with no PDF output now warns that it has no effect (CLI and MCP); the exit code is 2 for such a command.
- **A `.docx` is read within limits:** a part over 256 MB unpacked, or a file over 1 GB unpacked, is refused with an error naming the part.
- **Building from source** still needs Rust 1.95 or later.

## Upgrading from 4.2

Install 4.15.1 over 4.2.x with the installer of your system. Then:

- **Your profiles are kept** and nothing changes in their format: 4.3 adds no key and no file to a profile, and writes an untouched 4.2 profile back byte for byte. 4.2.x reads the profiles and the DOCX files made by 4.3.
- **Same documents, faster.** Markdown to DOCX takes about 40 % less time, `--to docx,pdf,html` parses the Markdown once, and `check` takes about half the time and memory. A DOCX or a profile needs no conversion.
- **Nested Markdown is converted more carefully.** A link inside a link is split and reopened, so both keep their address (INL-10), a footnote that starts with a table or a code block gets its number apart (FTN-03), and a table of contents inside a quote or an alert no longer breaks the theme PDF. Very deep or looping nesting (HTML tags, quotes, footnotes that refer to each other) is cut with a warning instead of crashing, and the text is kept. HDG-04 now also removes the typed number of a heading inside a quote, an alert, a list or a footnote.
- **Security.** `serde_json` is upgraded (RUSTSEC-2026-0649 and 0650).
- **Building from source** still needs Rust 1.95 or later.

## Upgrading from 4.1

Install 4.15.1 over 4.1.x with the installer of your system. Then:

- **Your profiles are kept** and are written back unchanged until you edit them. A profile with a theme keeps its look.
- **New in a profile:** per language, the `notice`, `cover_note` and `closing` texts, `words` and `typography` of the language's theme override. A 4.2 profile edited with 4.1.x keeps all of them, because 4.1.x keeps the keys it does not know (with an SMP-04 warning); it does not show them. Edit and replace such profiles with 4.2.
- **Theme words in German, Spanish, Italian, Dutch and Portuguese are new translations** (English and French were already there), not yet reviewed by native speakers. A language without built-in words shows the English ones, with an SMP-19 warning; the profile can set its own (`formwork theme words`, the app's "Mots du thème").
- **The theme follows the Word typography** by default, as in 4.1. `formwork profile typography unlink` gives a language its own theme rules.
- **Building from source** still needs Rust 1.95 or later.

## Upgrading from 4.0

Install 4.15.1 over 4.0.x with the installer of your system. Then:

- **Your profiles are kept** and work as before. A profile made with 4.0 is not changed until you ask: `formwork profile template mark <id>` (the app's "Marquer les champs") marks its fields, and keeps your template as given in `originals/`. A new profile, a language added with a template and a replaced template are marked by themselves.
- **A 4.1 profile edited with 4.0.x** keeps its theme, its originals and its marks, because 4.0.x keeps the keys and files it does not know. Its original template, however, is not updated by 4.0.x, so it is stale. Replace the templates of 4.1 profiles with 4.1 only: a 4.0.x replace swaps the template, which loses the marks, and disables the text fields it cannot find. To recover, run `formwork profile template mark <id>` with 4.1: it takes the template as it is for the new original, marks a copy, and lists the fields whose marks are gone (TPL-20, disabled), which you place again.
- **Theme outputs need no Word or LibreOffice.** The theme PDF (`--to pdf --pdf-engine theme`, or `--theme <id>`) and the web page (`--to html`) are made by Formwork itself; its fonts ship with it.
- **Page numbers and baked rules** are written only when you ask (`page_numbers:` in a variant, `profile template bake`).
- **Building from source** still needs Rust 1.95 or later.

## Upgrading from 3.0

Install 4.15.1 over 3.0.x with the installer of your system (read the 4.0 section above too). Then:

- **Your profiles are kept** and read as they are. The new `layout:` part is optional; Formwork 3.0.x converts with such a profile without its layout rules, and drops them if it imports or saves it.
- **Tables now fit their content**, instead of spanning the page with equal columns, in every profile, so existing documents get new tables at their next conversion. To keep the 3.0 tables, set `layout: { tables: { width: page } }` in the variant (or "Full width" in the app's Layout tab), or convert once with `formwork convert report.md --layout off` (MCP `layout: false`), which skips every layout rule.
- **Formulas and diagrams are on by default**: `$…$` becomes a Word equation and a ```` ```mermaid ```` block a picture. To keep the 3.0 output, set `math: false` or `mermaid: false` in the profile options or in the document's `formwork:` block, or turn off "Formulas" or "Mermaid diagrams" in the app's Typography tab.
- **macOS: the CLI becomes a link into the app.** `/usr/local/bin/formwork`, a file in 3.0, is now a link to `/Applications/Formwork.app/Contents/MacOS/formwork`. The installer replaces it; your commands and MCP settings stay the same.
- **Building from source** needs Rust 1.95 or later.
- **Files made by 4.0 in Formwork 3.x.** A 3.x Formwork cannot use the equation and diagram data of a DOCX made by 4.0. It opens such a file and reads it as before, without the round trip of formulas and diagrams: 3.0.4 gives each equation back as plain text (an MTH-03 warning) and each diagram as an image. Keep everyone who converts a document back on 4.0 to get the LaTeX and the Mermaid you wrote.

## Uninstall

**macOS.**

```sh
sudo rm -rf /Applications/Formwork.app /usr/local/bin/formwork
sudo pkgutil --forget io.github.lulu300.formwork
```

The `formwork` command is a link to the CLI inside the app, so dragging the app to the Trash breaks it too: uninstall with the commands above.

**Windows.** Open Settings → Apps → Installed apps (Windows 11) or Apps & features (Windows 10), find Formwork, then choose "Uninstall". This removes the app, the CLI and its entry in your user `PATH`.

**Linux.** Run `sudo apt remove formwork` (or delete the `formwork` you copied from the `.tar.gz`). For the AppImage, delete the file and the `formwork` link you made to it.

Your profiles and settings stay. They live in the Formwork folder: `~/Library/Application Support/Formwork` on macOS, `%APPDATA%\Formwork\config` on Windows and `~/.config/formwork` on Linux (or `$FORMWORK_HOME` when that variable is set). The profiles are in its `profiles` folder, unless you chose another one: `formwork profile dir` prints it. Delete those folders too if you want them gone.

## More

- [docs/GUIDE.md](docs/GUIDE.md): front matter, Markdown features, every command, profiles, warnings, known limits.
- [CHANGELOG.md](CHANGELOG.md): what each version contains.
- [docs/spec/](docs/spec/README.md): the full specification. [docs/pitfalls/](docs/pitfalls/README.md): the conversion traps and the rule for each.

## Layout

```
crates/core/       format-neutral core: profiles, front matter, metadata, images
crates/docx/       Markdown ⇄ DOCX
crates/math/       LaTeX ⇄ Word equations (vendored from easydoc-math)
crates/mermaid/    Mermaid diagrams as SVG
crates/ops/        file operations shared by the CLI, the MCP server and the app
crates/cli/        `formwork` binary (CLI + MCP server)
crates/pdf/        PDF export through Word or LibreOffice
app/               desktop app (Tauri 2 + SvelteKit)
profiles/default/  blank template + default profile
tests/fixtures/    conversion and round-trip fixtures
docs/              guide, pitfalls and other design notes
samples/           private real-world files (git-ignored)
```

## Development

Rules for contributors and agents: [AGENTS.md](AGENTS.md). Tasks are issues on the project's Forgejo. The plans and records up to 4.14.0 are in [docs/work at v4.14.0](https://github.com/Lulu300/formwork/tree/v4.14.0/docs/work).

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option, except the equation converter in `crates/math`, vendored from easydoc-math, which stays under Apache-2.0 only ([THIRD_PARTY.md](THIRD_PARTY.md)). The licences of the third-party code inside the programs are in [THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt), which every installer ships.
