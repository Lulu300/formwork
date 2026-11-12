<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/banner-dark.png">
  <img src="docs/assets/banner-light.png" alt="Formwork">
</picture>

# Formwork

Formwork turns Markdown into Word documents that follow your company template, and turns the Word file back into Markdown. It runs on your computer, offline. People use the app, scripts use the CLI, and AI agents use the MCP server.

Version 2 covers:

- Markdown ⇄ DOCX, with cover page, fields, version table and table of contents filled from the Markdown front matter;
- the way back: unchanged blocks return as you wrote them, field values edited in Word return to the front matter, and comments and tracked changes go to a review file;
- PDF, through Microsoft Word or LibreOffice;
- profiles: one Word template plus its settings, shared as a `.formwork-profile` file;
- a CLI (`formwork`), an MCP server (`formwork mcp`) and a desktop app with three tabs: Convert, Profiles (create, edit the field mapping, export, import, remove) and Settings (default profile, PDF engine, output folder, language);
- installers for macOS, Windows and Linux.

## Install

**macOS (app and CLI).**

1. Download `Formwork-2.0.0-macos-universal.pkg` from the [releases page](https://<forgejo-host>/Lulu300/formwork/releases). It runs on Apple Silicon and Intel Macs, macOS 11 or later.
2. Open it. The package is not signed, so macOS may block it the first time. Then either:
   - open System Settings → Privacy & Security, scroll down and click "Open Anyway"; or
   - run `xattr -d com.apple.quarantine Formwork-2.0.0-macos-universal.pkg` in a terminal, then open the package again.
3. Follow the installer. It installs `/Applications/Formwork.app` and `/usr/local/bin/formwork`.

**Windows (app and CLI).**

1. Download `Formwork-2.0.0-windows-x64-setup.exe` from the [releases page](https://<forgejo-host>/Lulu300/formwork/releases). It runs on Windows 10 or later, 64-bit.
2. Open it. The file is not signed, so Microsoft Defender SmartScreen may warn you: click "More info", then "Run anyway".
3. Follow the installer. It installs Formwork for your account only, without administrator rights, in `%LOCALAPPDATA%\Formwork`, and adds `%LOCALAPPDATA%\Formwork\bin` (the `formwork` CLI) to your user `PATH`.
4. Open a new terminal to get the `formwork` command: terminals opened before the install keep the old `PATH`.

**Linux (app and CLI).** Debian 12 or later, Ubuntu 22.04 or later, x86_64.

1. Download `formwork_2.0.0_amd64.deb` from the releases page.
2. Run `sudo apt install ./formwork_2.0.0_amd64.deb`. It installs the app (`formwork-app`, with its menu entry) and `/usr/bin/formwork`, and pulls WebKitGTK and GTK from your distribution.

The `.deb` is not signed: `apt` installs a local file without a signature check, and nothing else warns you. Check the download against its `.sha256` file if you want to be sure.

For the CLI alone, download `formwork-2.0.0-linux-x64.tar.gz`, unpack it and copy `formwork` to a folder on your `PATH`.

Each file comes with a `.sha256` file on the releases page. To check a download, run `shasum -a 256 -c <file>.sha256` (macOS), `sha256sum -c <file>.sha256` (Linux) or `Get-FileHash <file>` (Windows PowerShell) and compare.

**PDF.** To write PDFs, Formwork needs Microsoft Word (macOS, Windows) or LibreOffice (all three). On the first PDF, macOS asks twice: let the calling app control Word, and let Word read the Formwork folder. The PDF through Word on Windows is not verified yet: use LibreOffice there for now.

**From source (developers).** You need a recent Rust toolchain.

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
formwork convert report.md --to docx,pdf   # a PDF too, with Word or LibreOffice
```

Warnings are printed as `ID: message` and make the exit code `2`. An existing output file needs `--force`.

**With the app.** Open Formwork, drop `report.md` on the window (or choose the file), check the profile and the fields, and click Convert. The result shows the path, with "Open" and "Show in folder". Tick DOCX, PDF or both before converting. Drop a `.docx` to go back to Markdown; comments and tracked changes go to a `.review.md` file. The Profiles tab manages your templates and the Settings tab keeps your defaults.

Both use the built-in `default` profile, a blank A4 template, unless the front matter names another profile.

## Use your company template

1. Look at what Formwork finds in your Word template:

   ```sh
   formwork inspect template.docx
   ```

   This prints the proposed `profile.yaml`: the fields found (title, version, date, owner...), where each one goes, and where the body starts.
2. Create the profile:

   ```sh
   formwork profile new --from template.docx --id corp --name "Corporate report"
   formwork profile show corp
   ```

   Check the fields in the output. To change them, edit the `profile.yaml` inside the exported package (see [the guide](docs/GUIDE.md#profiles)).
3. Use it in a document with `profile: corp` in the front matter, or with `formwork convert report.md --profile corp`.
4. Share it with a colleague:

   ```sh
   formwork profile export corp -o corp.formwork-profile
   formwork profile import corp.formwork-profile
   ```

   The second command is for the colleague. In the app, use "Import a profile…". To delete a profile you no longer use, run `formwork profile remove corp`.

## Use with an AI agent

The MCP server lets an agent convert files, check Markdown, list, create and remove profiles, and bump versions. It reads a short guide (`formwork://guide`) that tells it how to write Markdown for Formwork.

**Claude Code**

```sh
claude mcp add formwork -- /usr/local/bin/formwork mcp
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

You can then ask: "Write a specification of the billing module and give it to me as a Word document with the `corp` profile." Paths given to the tools must be absolute.

## Uninstall

**macOS.**

```sh
sudo rm -rf /Applications/Formwork.app /usr/local/bin/formwork
sudo pkgutil --forget io.github.lulu300.formwork
```

**Windows.** Open Settings → Apps → Installed apps (Windows 11) or Apps & features (Windows 10), find Formwork, then choose "Uninstall". This removes the app, the CLI and its entry in your user `PATH`.

**Linux.** Run `sudo apt remove formwork` (or delete the `formwork` you copied from the `.tar.gz`).

Your profiles stay. They live in `~/Library/Application Support/Formwork/profiles` on macOS, in `%APPDATA%\Formwork\config\profiles` on Windows and in `~/.config/formwork/profiles` on Linux (or in `$FORMWORK_HOME/profiles` when that variable is set). Delete that folder too if you want them gone.

## More

- [docs/GUIDE.md](docs/GUIDE.md): front matter, Markdown features, every command, profiles, warnings, known limits.
- [CHANGELOG.md](CHANGELOG.md): what each version contains.
- [SPEC.md](SPEC.md): the full specification. [docs/PITFALLS.md](docs/PITFALLS.md): the conversion traps and the rule for each.

## Layout

```
crates/core/       format-neutral core: profiles, front matter, metadata, images
crates/docx/       Markdown ⇄ DOCX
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

Rules for contributors and agents: [AGENTS.md](AGENTS.md). Plan and progress: [docs/work/](docs/work/).

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
