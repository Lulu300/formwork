# Release checklist

Steps for the maintainer, in order. One release ships four files, each with its `.sha256` file, published on the Forgejo repository:

- `Formwork-<version>-macos-universal.pkg`;
- `Formwork-<version>-windows-x64-setup.exe`;
- `formwork_<version>_amd64.deb`;
- `formwork-<version>-linux-x64.tar.gz`.

For 3.0.4: `Formwork-3.0.4-macos-universal.pkg`, `Formwork-3.0.4-windows-x64-setup.exe`, `formwork_3.0.4_amd64.deb` and `formwork-3.0.4-linux-x64.tar.gz`.

## 1. Bump the version

- Set `version` in `[workspace.package]` of `Cargo.toml`. Every crate and the app take it from there: `tauri.conf.json` and `app/package.json` have no version.
- Run `cargo update --workspace` to write the new version to `Cargo.lock`. It changes only the versions of the workspace crates.
- Keep the new `CHANGELOG.md` entry as `## [<version>] - unreleased`: the date goes in at the tag (step 6).
- Update the file names in the README Install section, in the first lines of the GUIDE and at the top of this file, and the version in the GUIDE's opening sentence ("Reference for Formwork <major>.<minor>.").
- If `rust-version` in `Cargo.toml` changed since the last release, update the `msrv` job of `.forgejo/workflows/ci.yml` and the README "From source" line (Rust 1.92 for 3.0.0).
- If `profiles/default/` changed since the last release, run `scripts/default-previews.sh` (Word on the Mac, else LibreOffice) and commit the new `profiles/default/previews/`. `cargo test` fails while the shipped previews do not match the built-in profile.
- Commit: `release: <version>`.

## 2. Run the checks

From a clean checkout of that commit:

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo clippy -p formwork-app --all-targets -- -D warnings
cargo test -p formwork-app
(cd app && npm ci && npm run check && npx vitest run)
scripts/libreoffice-check.sh                          # finds soffice via $SOFFICE, PATH or LibreOffice.app
cargo run --release -p formwork-ops --example perf    # under 2 s each way
```

Check that the CI runs of the commit are green on the three systems: `ci.yml` on Linux (every push: tests, speed, LibreOffice, schema and PDF checks, and the build with the minimum Rust version), the `app` job of `linux.yml` (pull requests and dispatch), the `macos` job of `ci.yml` on the Mac runner and `windows.yml` on the Windows runner (both by dispatch). Start the Mac runner before the macOS jobs and stop it after.

Locally on the Mac, also run:

- `scripts/samples-check.sh` on the real files in `samples/`, never committed or quoted. It prints only counts, exit codes and warning IDs.
- `scripts/app-memory.sh` on the release app (`cd app && npm run tauri build -- --bundles app` builds it), with `FORMWORK_HOME` set to an empty temporary folder so that your own settings and profiles stay out of it: idle memory, target under 100 MB of physical footprint.

## 3. Check the output in Word

SPEC §15 asks for a manual check in Word before each release. Convert a few fixtures from `tests/fixtures/` with the default profile and with a synthetic template, and a document with `lang: fr` through a French variant, so that the typography rules show (`tests/fixtures/typ/`). Open each DOCX in Word and look for repair prompts, broken numbering, the table of contents, fields, images, and the no-break spaces and quotes of the French text. Also export a PDF through Word (`formwork convert report.md --to pdf --pdf-engine word`) and compare it with the Word page layout. Do it on macOS and, once a Windows machine with Word is available, on Windows: the PDF through Word on Windows was not verified for 2.0.0, and is still not verified for 3.0.0.

## 4. Build the package

### macOS

```sh
scripts/package-macos.sh
```

It needs the Xcode command line tools, Node and the two Rust targets (`rustup target add aarch64-apple-darwin x86_64-apple-darwin`). It builds the universal CLI and app, puts the CLI inside the app at `Contents/MacOS/formwork`, where the app finds it to draw diagrams, adds a postinstall script that links `/usr/local/bin/formwork` to it, signs both ad hoc with the hardened runtime, checks the package (one copy of the CLI, the postinstall script, the hardened runtime, the renderer in the CLI only, the CLI's diagram helper answering this version) and prints its path and SHA-256:

```
target/package/Formwork-<version>-macos-universal.pkg
target/package/Formwork-<version>-macos-universal.pkg.sha256
```

The `package` job of `ci.yml` runs the same script on the Mac runner. Start it by hand (workflow dispatch of `ci.yml`, with the Mac runner running); it keeps both files as the `formwork-macos-package` artifact.

### Windows

On Windows, in PowerShell 7:

```powershell
scripts/package-windows.ps1
```

It needs Node, the Visual Studio C++ build tools and the `x86_64-pc-windows-msvc` Rust target; 7-Zip is optional. It builds the CLI and the app with the C runtime linked statically, makes the NSIS setup file (Tauri downloads NSIS on its first build), checks the version in the file properties, the DLLs both programs load, `formwork --version`, the renderer in the CLI only and the CLI's diagram helper, lists the files of the setup file when 7-Zip is there, and prints its path and SHA-256:

```
target/package/Formwork-<version>-windows-x64-setup.exe
target/package/Formwork-<version>-windows-x64-setup.exe.sha256
```

The `package` job of `.forgejo/workflows/windows.yml` runs the same script on the Windows runner. Start it by hand (workflow dispatch). It installs the setup file silently in the runner account, checks `formwork --version` with the user `PATH` of a new process, the app, the diagram helper of `bin\formwork.exe` beside it and one conversion, then uninstalls it and checks that the files and the `PATH` entry are gone. It keeps both files as the `formwork-windows-package` artifact.

### Linux

```sh
scripts/package-linux.sh
```

Run it on Ubuntu 22.04, the oldest supported release (the binaries need its glibc or newer; Debian 12 is covered). It needs Rust, Node, the Tauri build dependencies (`libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev libssl-dev patchelf build-essential pkg-config`) and `dpkg-deb`. It builds the CLI and the app, checks both files and prints their paths and SHA-256:

```
target/package/formwork_<version>_amd64.deb
target/package/formwork-<version>-linux-x64.tar.gz
```

Each file has a `.sha256` file next to it. The `package` job of `.forgejo/workflows/linux.yml` runs the script in an Ubuntu 22.04 container, installs the `.deb` there, checks the diagram helper of `/usr/bin/formwork`, converts a fixture and removes the package again. Start it by hand (workflow dispatch); it keeps the files as the artifact `formwork-linux-package`.

## 5. Install on a clean account

### macOS

Log in to a macOS user account that never had Formwork, copy the package there and install it. The package is unsigned, so macOS blocks the first opening. Allow it in System Settings → Privacy & Security → "Open Anyway".

Then check that:

- `formwork --version` prints `formwork <version>`, through the link `/usr/local/bin/formwork` to `/Applications/Formwork.app/Contents/MacOS/formwork`;
- Formwork opens from `/Applications`, shows the new icon, and converts a Markdown file with a Mermaid diagram to DOCX and back, the diagram as a picture;
- `pkgutil --pkg-info io.github.lulu300.formwork` shows the new version.

Then check the upgrade from 3.0.x, where `/usr/local/bin/formwork` was a regular file: on an account with Formwork 3.0.4 installed, install the new package over it, then check that `readlink /usr/local/bin/formwork` prints `/Applications/Formwork.app/Contents/MacOS/formwork` and that `formwork --version` prints `formwork <version>`. From Terminal, run `formwork convert x.md --to pdf --pdf-engine word` once: the CLI is now signed with the hardened runtime, and its PDF through Word must still work.

To start again from scratch:

```sh
sudo rm -rf /Applications/Formwork.app /usr/local/bin/formwork
sudo pkgutil --forget io.github.lulu300.formwork
```

### Windows

Log in to a Windows 10 or 11 account that never had Formwork, without the Visual C++ runtime if you can, copy the setup file there and open it. SmartScreen blocks the unsigned file: click "More info", then "Run anyway". The installer follows the Windows language (English or French).

Then check that:

- a new terminal finds `formwork` in `%LOCALAPPDATA%\Formwork\bin`, and `formwork --version` prints `formwork <version>`;
- Formwork opens from the Start menu and converts a Markdown file to DOCX and back;
- Settings → Apps → Installed apps (Windows 11) or Apps & features (Windows 10) lists Formwork with the new version;
- installing the same file again leaves one `Formwork\bin` entry in the user `PATH` (`[Environment]::GetEnvironmentVariable('Path', 'User')`);
- uninstalling from there removes `%LOCALAPPDATA%\Formwork` and the `PATH` entry, and keeps `%APPDATA%\Formwork\config\profiles`.

### Linux

On an Ubuntu 22.04 or Debian 12 machine that never had Formwork, run `sudo apt install ./formwork_<version>_amd64.deb`. Then check that:

- `formwork --version` prints `formwork <version>`;
- Formwork opens from the application menu and converts a Markdown file to DOCX and back;
- the `.tar.gz` holds a `formwork` that runs on its own;
- `sudo apt remove formwork` removes `/usr/bin/formwork`.

## 6. Tag and publish

In `CHANGELOG.md`, replace `unreleased` with the release date, and commit it on top of the release commit (`docs: date the <version> changelog`). Tag that commit:

```sh
git tag -a v<version> -m "Formwork <version>"
git push origin v<version>
```

On https://<forgejo-host>/Lulu300/formwork/releases, create a release from the tag:

- title `Formwork <version>`;
- notes: the CHANGELOG entry, then the SHA-256 of each file;
- attach the four files and their `.sha256` files: the artifacts `formwork-macos-package`, `formwork-windows-package` and `formwork-linux-package` of the three `package` jobs, from runs on the release commit.

Users check a download with `shasum -a 256 -c <file>.sha256` (macOS), `sha256sum -c <file>.sha256` (Linux) or `Get-FileHash <file>` (Windows).
