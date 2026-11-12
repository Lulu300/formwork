# Release checklist

Steps for the maintainer, in order. A release is one macOS package, published on the Forgejo repository.

## 1. Bump the version

- Set `version` in `[workspace.package]` of `Cargo.toml`. Every crate and the app take it from there: `tauri.conf.json` and `app/package.json` have no version.
- Run `cargo update --workspace` to write the new version to `Cargo.lock`.
- In `CHANGELOG.md`, replace `unreleased` with today's date on the new entry.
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

Check that the CI run of the commit is green on Linux.

## 3. Check the output in Word

SPEC §15 asks for a manual check in Word before each release. Convert a few fixtures from `tests/fixtures/` with the default profile and with a synthetic template. Open each DOCX in Word and look for repair prompts, broken numbering, the table of contents, fields and images.

## 4. Build the package

### macOS

```sh
scripts/package-macos.sh
```

It needs the Xcode command line tools, Node and the two Rust targets (`rustup target add aarch64-apple-darwin x86_64-apple-darwin`). It builds the universal CLI and app, signs them ad hoc, checks the package and prints its path and SHA-256:

```
target/package/Formwork-<version>-macos-universal.pkg
target/package/Formwork-<version>-macos-universal.pkg.sha256
```

The `package` job of the CI workflow runs the same script on the Mac runner. Start it by hand (workflow dispatch); it keeps both files as a workflow artifact.

### Windows

On Windows, in PowerShell 7:

```powershell
scripts/package-windows.ps1
```

It needs Node, the Visual Studio C++ build tools and the `x86_64-pc-windows-msvc` Rust target; 7-Zip is optional. It builds the CLI and the app with the C runtime linked statically, makes the NSIS setup file (Tauri downloads NSIS on its first build), checks the version in the file properties, the DLLs both programs load and `formwork --version`, lists the files of the setup file when 7-Zip is there, and prints its path and SHA-256:

```
target/package/Formwork-<version>-windows-x64-setup.exe
target/package/Formwork-<version>-windows-x64-setup.exe.sha256
```

The `package` job of `.forgejo/workflows/windows.yml` runs the same script on the Windows runner. Start it by hand (workflow dispatch). It installs the setup file silently in the runner account, checks `formwork --version` with the user `PATH` of a new process, the app and one conversion, then uninstalls it and checks that the files and the `PATH` entry are gone. It keeps both files as the `formwork-windows-package` artifact.

### Linux

```sh
scripts/package-linux.sh
```

Run it on Ubuntu 22.04, the oldest supported release (the binaries need its glibc or newer; Debian 12 is covered). It needs Rust, Node, the Tauri build dependencies (`libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev libssl-dev patchelf build-essential pkg-config`) and `dpkg-deb`. It builds the CLI and the app, checks both files and prints their paths and SHA-256:

```
target/package/formwork_<version>_amd64.deb
target/package/formwork-<version>-linux-x64.tar.gz
```

Each file has a `.sha256` file next to it. The `package` job of `.forgejo/workflows/linux.yml` runs the script in an Ubuntu 22.04 container, installs the `.deb` there, converts a fixture and removes the package again. Start it by hand (workflow dispatch); it keeps the files as the artifact `formwork-linux-package`.

## 5. Install on a clean account

### macOS

Log in to a macOS user account that never had Formwork, copy the package there and install it. The package is unsigned, so macOS blocks the first opening. Allow it in System Settings → Privacy & Security → "Open Anyway".

Then check that:

- `formwork --version` prints `formwork <version>`;
- Formwork opens from `/Applications`, shows the new icon, and converts a Markdown file to DOCX and back;
- `pkgutil --pkg-info io.github.lulu300.formwork` shows the new version.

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

## 6. Tag and publish

```sh
git tag -a v<version> -m "Formwork <version>"
git push origin v<version>
```

On https://<forgejo-host>/Lulu300/formwork/releases, create a release from the tag:

- title `Formwork <version>`;
- notes: the CHANGELOG entry, then the SHA-256 of the package;
- attach the `.pkg` and its `.sha256` file.

Users check the download with `shasum -a 256 -c Formwork-<version>-macos-universal.pkg.sha256`.
