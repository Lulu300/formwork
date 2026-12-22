# Release checklist

Steps for the maintainer, in order. One release ships five files, each with its `.sha256` file, published on GitHub Releases, with the update files and `latest.json` (step 6), 16 files in all (`release_names` in `scripts/package-paths.sh`):

- `Formwork-<version>-macos-universal.pkg`;
- `Formwork-<version>-windows-x64-setup.exe`;
- `formwork_<version>_amd64.deb`;
- `Formwork-<version>-linux-x86_64.AppImage`;
- `formwork-<version>-linux-x64.tar.gz`.

For 4.14.0: `Formwork-4.14.0-macos-universal.pkg`, `Formwork-4.14.0-windows-x64-setup.exe`, `formwork_4.14.0_amd64.deb`, `Formwork-4.14.0-linux-x86_64.AppImage` and `formwork-4.14.0-linux-x64.tar.gz`.

## 1. Bump the version

- Set `version` in `[workspace.package]` of `Cargo.toml`. Every crate and the app take it from there: `tauri.conf.json` and `app/package.json` have no version.
- Run `cargo update --workspace` to write the new version to `Cargo.lock`. It changes only the versions of the workspace crates.
- Keep the new `CHANGELOG.md` entry as `## [<version>] - unreleased`: the date goes in at the tag (step 6).
- Write the what's-new section of the version in every app language, in `app/src/lib/whats-new/<language>.md` (the format is at the top of each file): the release package writes it, from the user's point of view, in at most five short lines: what people see or can now do in the app, what works better. Nothing technical (crates, CI, APIs, file formats, warning IDs). The app shows it after an update; `npx vitest run` fails while the app's version has no section or keeps the `- TODO` line. The coordinator shows these texts to the user with the request to publish. `CHANGELOG.md` stays the full list, in English only.
- Update the file names in the README Install section, in the first lines of the GUIDE and at the top of this file, and the version in the GUIDE's opening sentence ("Reference for Formwork <major>.<minor>.").
- If `rust-version` in `Cargo.toml` changed since the last release, update the `msrv` job of `.forgejo/workflows/ci.yml` and the README "From source" line (Rust 1.92 for 3.0.0, Rust 1.95 for 4.0.0).
- If `profiles/default/` changed since the last release, run `scripts/default-previews.sh` (Word on the Mac, else LibreOffice) and commit the new `profiles/default/previews/`. `cargo test` fails while the shipped previews do not match the built-in profile.
- Commit: `release: <version>`.

## 2. Run the checks

From a clean checkout of that commit:

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo clippy -- -D warnings -D unreachable_pub -D clippy::unwrap_used
cargo test
cargo clippy -p formwork-app --all-targets -- -D warnings
cargo clippy -p formwork-app -- -D warnings -D unreachable_pub -D clippy::unwrap_used
cargo test -p formwork-app
(cd app && npm ci && npm run check && npx vitest run)
scripts/libreoffice-check.sh                          # finds soffice via $SOFFICE, PATH or LibreOffice.app
cargo run --release -p formwork-ops --example perf    # under 2 s each way
```

Measure speed and memory on a quiet machine and record the load average. Measure again when the load is above the number of cores.

Check that the CI runs of the commit are green on the three systems: `ci.yml` on Linux (tests, speed, LibreOffice, schema and PDF checks, and the build with the minimum Rust version), the `app` job of `ci.yml`, the `macos` job of `macos.yml` on the Mac runner and `windows.yml` on the Windows runner. See "CI runs" below for what starts each of them. Start the Mac runner before the macOS jobs and stop it after.

For a manual run, use the Actions page or the Forgejo dispatch API. Select `jobs=linux` in `ci.yml` for the five Linux jobs or `jobs=lint` for formatting and strict Clippy with front-end preparation. In `windows.yml`, choose `lint`, `tests`, `package` or `all` (default). In `macos.yml`, choose `tests`, `package` or `all` (default). Use `tests` for checks without installers on either platform. A manual `linux.yml` run only builds the installers. For a toolchain change, build the new CI image first (see "CI machines" below).

Locally on the Mac, also run:

- `scripts/samples-check.sh` on the real files in `samples/`, never committed or quoted. It prints only counts, exit codes and warning IDs.
- A round trip of each 4.1 and 4.2 feature with the CLI on synthetic files, in a temporary `FORMWORK_HOME`: a theme PDF and a web page with each of the seven built-in themes (`formwork convert x.md --theme <id> --to pdf,html`, no Word or LibreOffice needed), `profile template bake`, page numbers, `template check`, `accept` and `restore`, `template mark`, `template export --marked` and `--original`, a marked field filled and read back, and for 4.2 the five theme texts (`notice`, `cover_note`, `closing`, header, footer) in each built-in theme, `""` in one language, a language that inherits the default's texts, changed words and `formwork theme words` (a conversion in a language with no built-in words warns SMP-19 once; `theme words` itself does not warn), `profile typography unlink` and `link`, and `profile theme export` then `profile theme set --look` giving the same hash. The theme PDF and web page of a 20-page document each take well under 2 s.
- A round trip of the 4.7 features with the CLI on synthetic files, in a temporary `FORMWORK_HOME`: `scripts/convert-fixtures.sh` makes `LAY-19-captions-rules.docx` with every layout rule; `profile save` of each new `layout` key and `profile show` back; `borders` on a template whose table style (and its first-row format) has no border, and the same rule left as it is on `Table Grid`; `profile template texts`, edit three lines and `--apply` (a lost `{…}` token is an error naming the id, `--dry-run` saves nothing); `profile template copy --from fr --lang en`, `accept`, then a conversion that fills its fields and marks (TPL-26 is expected on the copy).
- A round trip of the 4.5 rule with the CLI on synthetic files, in a temporary `FORMWORK_HOME`: `profile save` sets `layout.headings.page_break_after: [1]`; a document converted with it and read back has no `<!-- pagebreak -->` added; `profile template bake --dry-run` keeps the rule in the profile with LAY-12; a level 1 heading in a quote warns LAY-12 (exit code 2).
- A round trip of each 4.4 fix with the CLI on synthetic files, in a temporary `FORMWORK_HOME`: a `.docx` with a part over 256 MB unpacked is refused with an error naming the part; a heading first in a list item and a table first in a quote come back as written; `--to docx --pdf-engine theme` warns PDF-10; a template with a style in another proofing language gives TPL-14 at `profile new`, `align_proofing: true` aligns it, and `info` of a document made with `--lang en-GB` says `en-GB`. For 4.4.1: `variant add --template` with a template that has a style in another proofing language warns TPL-14, a template with an undeclared XPath prefix in a content-control binding warns TPL-30 at `profile new`, and the "sets nothing" error of `profile save` names `align_proofing`. `scripts/app-screenshots.sh` (macOS, background, no clicks) takes pictures of the app's screens when a visual check is needed.
- `scripts/app-memory.sh --tour convert,profiles,settings` on the release app (`cd app && npm run tauri build -- --bundles app` builds it; copy `target/release/formwork` to `Contents/MacOS/formwork` first, so that theme previews and gallery covers render), with `FORMWORK_HOME` set to an empty temporary folder so that your own settings and profiles stay out of it. Run it three times. Targets: idle under 100 MB of physical footprint, and after the tour about 100 MB (4.14.0 from the version commit, release bundle with the CLI copied in, empty folder, load 9 to 12 at idle and 6 to 22 for the tour: 98.7, 91.6 and 91.0 MB idle and 114.5, 114.6 and 115.6 MB after the tour (91.5 to 91.7 MB before it); the app process alone is 30 to 37 MB, and the app binary is 25.5 MB against 29.5 MB since the app runs its conversions in the CLI (WP-177: 96.0 against 99.9 MB idle and 46.2 against 47.9 MB after a conversion and a preview, measured the same way). 4.13.0 from the version commit, release bundle with the CLI copied in, empty folder, load 7 to 9 at idle and 4.5 to 7.3 for the tour: 101.6, 102.9 and 102.3 MB idle and 128.0, 126.6 and 136.5 MB after the tour (93 to 98 MB before it); the app process alone is 30 to 38 MB. CHECK-176 (base `6ef4495f`) read 104.4, 103.7 and 101.8 MB idle and 132.7, 130.9 and 125.2 MB after the tour, and a 4.12.0 build rebuilt that day read 96 to 103 MB idle: the WebKit WebContent helper idles about 10 MB higher than at CHECK-167 on an unchanged system, so CHECK-176 is the reference for later releases, and idle sits just above the 100 MB target while the app's own process is flat. `perf --full` of the 4.14.0 build, load 26 (above the 18 cores, a busy machine), three runs: MD to DOCX 0.093 to 0.108 s, DOCX to MD 0.078 to 0.083 s, peak memory 94.3 to 98.8 MiB, maximum resident 114 to 118 MB and peak footprint 57 to 58 MB, so no change from 4.13.0. `node scripts/mcp-measure.mjs` (load 11): idle 6.9 MB, 28.6 MB after one conversion, 46.1 MB after the PDF export and 46.1 MB after 25 s idle (the macOS heap trim was removed, so the footprint no longer drops at idle: FIX-80), `ping` answered in 0 ms during the export, and a cancel at 1 s stops the engine 78 ms later and writes no PDF. The 4.13.0 `perf --full`, load 9, medians of three: MD to DOCX 0.091 s, DOCX to MD 0.076 s, peak memory 95.0 MiB, maximum resident 114 MB and peak footprint 57 MB, against 0.166 s, 0.102 s, 117.1 MiB, 136 MB and 108 MB for 4.12.0 (CHECK-167). `node scripts/mcp-measure.mjs`: idle 6.7 MB, 28.2 MB after one conversion, 45.4 MB after the PDF export and 41.4 MB after 25 s idle (the idle release is not regular: 24 to 43 MB across runs), `ping` answered in 0 ms during the export and a second export with a cancel. 4.12.0 against 4.11.0, the packaged apps of the dist runs, empty folder, same hour: 4.12.0 97.2, 86.6 and 87.4 MB idle (load 1.3 to 1.4) and 117.1, 114.9 and 116.0 MB after the tour (load 1.6 to 3.7); 4.11.0 91.0, 87.3 and 87.1 MB idle (load 1.5 to 1.7) and 114.2, 113.8 and 120.9 MB after the tour (load 1.6, then 30 and 8.7 from another job), so no change beyond noise; 4.11.0, empty folder, the three apps measured the same afternoon, load 6.5 to 17: 4.9.0 had 90.3, 89.6 and 90.8 MB idle and 115.1, 114.4 and 115.1 MB after the tour, plain idle 92.5, 87.1 and 86.7 MB; 4.10.0 91.7, 90.5 and 91.0 MB idle and 111.9, 104.1 and 115.2 MB after the tour, plain idle 87.4, 86.9 and 86.3 MB; 4.11.0 92.0, 91.9 and 91.7 MB idle and 112.2, 119.8 and 115.6 MB after the tour, plain idle 87.9, 86.7 and 87.9 MB, so no change beyond noise; 4.10.0 on an earlier day, load 4.3 to 6.5, the same day as a 4.9.0 copy that measured 89.4, 89.6 and 90.2 MB idle and 114.1, 111.4 and 113.1 MB after the tour, plain idle 87.0 MB: 92.6, 97.5 and 91.0 MB idle and 114.0, 115.7 and 114.9 MB after the tour, plain idle 86.8 MB; the totals count the app and its WebKit helpers, so they sit above the 4.9.0 figures of its own release check, which follow; 4.9.0, empty folder, load 2.5 to 5: 80.5, 84.0 and 80.6 MB idle and 102.6, 100.8 and 99.2 MB after the tour; plain idle 81.8 MB; 4.8.0: 97.2 MB idle; 4.4.0: 99, 99 and 100 MB idle and 132, 138 and 137 MB after the tour, empty folder, load 5 to 8; 4.3.0: 126, 147 and 140 MB on the release check, 122 to 129 MB in WP-100; 4.2: 203 to 241 MB). The app runs in the background and never takes the screen.

## 3. Check the output in Word

SPEC §15 asks for a manual check in Word before each release. Convert a few fixtures from `tests/fixtures/` with the default profile and with a synthetic template, and a document with `lang: fr` through a French variant, so that the typography rules show (`tests/fixtures/typ/`). Since 4.0, add the layout, formula and diagram fixtures: `tests/fixtures/lay/`, `tests/fixtures/mth/` and `tests/fixtures/mer/MER-01-families/`, plus one document converted with layout rules set in its profile (heading page breaks, `toc_levels`, `split_rows: false`). Open each DOCX in Word and look for repair prompts, broken numbering, the table of contents, fields, images, the no-break spaces and quotes of the French text, tables that fit their content, equations that Word can edit, and diagrams drawn in the template's font. Edit one equation and one diagram picture in Word, save, and convert back: the equation comes back as LaTeX. A diagram picture resized in Word comes back as its Mermaid block, unchanged and with no warning; cropped, it comes back as its block with an MER-01 warning that the crop is lost; replaced by another picture, it comes back as an image with an MER-01 warning. Also export a PDF through Word (`formwork convert report.md --to pdf --pdf-engine word`) and compare it with the Word page layout. Do it on macOS and on Windows. Check a document with `page_break_after: [1]` in Word: no blank page, and the table of contents entries carry no break.

**Word on Windows, 4.7 settings.** On the Windows VM, in Word through COM (see [Machines](machines.md#word-on-the-windows-vm) for session 0), convert one synthetic document per group with `doc.md` (headings of three levels, long paragraphs, a table, three pictures of 1200 × 600 px, two with a title) and check each by property (page and layout counts against the LibreOffice PDF of the same file; Word's PDF through the scheduled task when a user is logged on):

- **Pictures and tables**: with `images.max_width: 40` and `align: center`, `InlineShapes.Width` is 40 % of the text width and the paragraph is centered; with `cell_padding` 0.5 cm and 0.2 cm, `Table.LeftPadding` and `TopPadding` are 14.2 and 5.7 pt, the version table keeps its own; on a template whose table style has no border (also none in its first-row format), `borders: grid` gives every `Borders` line style 1, and `horizontal` gives the top, bottom and inside horizontal lines (the vertical ones read as undefined, which is no line).
- **Body text**: with `first_line_indent: 1.5cm`, `justify` and `line_spacing: 1.5`, the body paragraphs are in `Formwork Body` with `FirstLineIndent` 42.5, `Alignment` 3 and `LineSpacingRule` 1; table cells and the cover keep their look. On a template whose body style has a hanging indent (`w:ind w:left="567" w:hanging="567"`), `first_line_indent: 1cm` gives `FirstLineIndent` 28.35.
- **Heading numbering**: `numbering: false` on a numbered template gives an empty `ListString` and a TOC without numbers (also after `TablesOfContents.Update`); `true` on a template without numbers gives `1.`, `1.1.`, `1.1.1.` and the TOC numbers.
- **Captions**, in English and in French: after `Fields.Update`, each `SEQ` field reads 1, 2…, the picture paragraph has `KeepWithNext`, the caption is in the `Caption` style (`Légende` in a French Word); a title edited in the caption in Word, `Save`, and a conversion back changes the picture's title and nothing else.
- **Template texts and a copied template**: a template whose fixed texts were edited, and a language that took another language's template, open with no repair prompt (open every file with `DisplayAlerts` on and a timeout: a prompt hangs) and convert with their content controls and marks filled.

**Word on Windows (V4-D6).** The Windows VM has a licensed Word LTSC 2024 since 2026-12-04. Open the gate DOCX files in Word there, run `formwork convert report.md --to pdf --pdf-engine word` (the PDF export only works in an interactive session, so it runs through a scheduled task in the user's logged-on session; after a VM reboot, log on once over RDP and disconnect without signing out) and an app conversion with the PDF engine set to Word, and compare the PDFs with the Word page layout. Also open a DOCX with a marked field (content control tagged `formwork:<key>`), a baked template and a page number added by Formwork.

## 4. Build the package

Set the dispatch input `release: true` on the three package runs (`macos.yml` with `jobs: package`, `windows.yml` with `jobs: package`, `linux.yml`): the installers are then built with the `dist` profile (full LTO, one codegen unit: slower to build, smaller and faster binaries). Without the input they use the quicker `release` profile (thin LTO), which is right for every test run. Locally, `FORMWORK_DIST=1 scripts/package-<os>` does the same.

Each package script also signs the files the app's updater installs, through `scripts/sign-update.sh` (the setup file on Windows, in the script itself): the macOS app archive, the Windows setup file, the Linux `.deb` and the Linux AppImage each get a `.sig` file, bound to the version. The key comes from `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, which the `package` jobs take from the Forgejo secrets (see [Update signing key](#update-signing-key)). Without them a local build warns and writes no `.sig`; a `dist` build fails.

The three package scripts build without the build machine's folder paths: they pass `--remap-path-prefix` to rustc for the home folder, the checkout, `$CARGO_HOME` and `$RUSTUP_HOME`, so that panic messages show `~`, `/formwork`, `/cargo` or `/rustup` and the path inside (macOS and Linux: `scripts/package-paths.sh`). Each script then fails if the CLI or the app still holds a path under the home folder, the checkout, Cargo's or rustup's folder, `/Users/`, `/home/` or `C:\Users\`. These folders must not hold a space, since Cargo splits its flags there. Local `cargo build` runs keep the full paths.

### macOS

```sh
scripts/package-macos.sh
```

It needs the Xcode command line tools, Node and the two Rust targets (`rustup target add aarch64-apple-darwin x86_64-apple-darwin`). It builds the CLI for both architectures with one `cargo build` that takes both `--target` flags (the two long full-LTO links run at the same time), then the universal app with `tauri build`, joins the two CLIs into a universal binary, puts the CLI inside the app at `Contents/MacOS/formwork`, where the app finds it to draw diagrams, adds a postinstall script that links `/usr/local/bin/formwork` to it, signs both ad hoc with the hardened runtime, checks the package (one copy of the CLI, the postinstall script, the hardened runtime, the renderer in the CLI only, no build-machine path in the CLI and the app, the CLI's diagram helper answering this version) and prints its path and SHA-256:

```
target/package/Formwork-<version>-macos-universal.pkg
target/package/Formwork-<version>-macos-universal.pkg.sha256
target/package/Formwork-<version>-macos-universal.app.tar.gz
target/package/Formwork-<version>-macos-universal.app.tar.gz.sig
```

The `.app.tar.gz` is the update: the same `Formwork.app`, CLI inside, which the script unpacks again to check its signature and its CLI. The `package` job of `macos.yml` runs the same script on the Mac runner, whose job cap is now 60 minutes (it was 30); a `dist` package took 23.5 minutes there when the CLI was built one architecture after the other (macos.yml run 3888, 4.14.0), and about 13 minutes on the 18-core development Mac with the two built at once ([WP-197](https://github.com/Lulu300/formwork/blob/a43df660/docs/work/WP-197-report.md)). Start it by hand (workflow dispatch of `macos.yml`, with the Mac runner running); it keeps the four files as the `formwork-macos-package` artifact.

### Windows

On Windows, in PowerShell 7:

```powershell
scripts/package-windows.ps1
```

It needs Node, the Visual Studio C++ build tools and the `x86_64-pc-windows-msvc` Rust target; 7-Zip is optional. It builds the CLI and the app with the C runtime linked statically, makes the NSIS setup file (Tauri downloads NSIS on its first build), checks the version in the file properties, the DLLs both programs load, `formwork --version`, the renderer in the CLI only, no build-machine path in both programs and the CLI's diagram helper, lists the files of the setup file when 7-Zip is there, and prints its path and SHA-256:

```
target/package/Formwork-<version>-windows-x64-setup.exe
target/package/Formwork-<version>-windows-x64-setup.exe.sha256
target/package/Formwork-<version>-windows-x64-setup.exe.sig
```

The `package` job of `.forgejo/workflows/windows.yml` runs the same script on the Windows runner. Start it by hand (workflow dispatch). It installs the setup file silently in the runner account, checks `formwork --version` with the user `PATH` of a new process, the app, the diagram helper of `bin\formwork.exe` beside it and one conversion, then uninstalls it and checks that the files and the `PATH` entry are gone. It keeps the three files as the `formwork-windows-package` artifact.

### Linux

```sh
scripts/package-linux.sh
```

Run it on Ubuntu 22.04, the oldest supported release (the binaries need its glibc or newer; Debian 12 is covered). It needs Rust, Node, the Tauri build dependencies (`libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev libssl-dev patchelf file build-essential pkg-config`) and `dpkg-deb` and `curl`. No FUSE is needed: the script sets `APPIMAGE_EXTRACT_AND_RUN=1`. One app build makes the `.deb` and the AppImage; the bundler marks the app binary of each with its format, which the updater reads to pick its file in `latest.json`, and the script checks both marks. It checks the three files, with no build-machine path in the programs, `--version` through the AppImage (which runs its CLI when given arguments), and prints their paths and SHA-256:

```
target/package/formwork_<version>_amd64.deb
target/package/Formwork-<version>-linux-x86_64.AppImage
target/package/formwork-<version>-linux-x64.tar.gz
```

The AppImage tools are pinned: the script downloads them from fixed release URLs, checks each against its SHA-256 (variables at the top of the script) and puts them in a new `$XDG_CACHE_HOME/tauri`, where the bundler looks first, so it downloads nothing. A wrong checksum stops the build. The pins are AppRun (`tauri-apps/binary-releases`, tag `apprun-old`), linuxdeploy (the same repository, tag `linuxdeploy-07333c6`, the commit the bundler of `@tauri-apps/cli` 2.12.4 names) and the `linuxdeploy-plugin-appimage` release `1-alpha-20250213-1` (its GTK plugin is inside the bundler, so `package-lock.json` pins it). After raising `@tauri-apps/cli`, read `src/bundle/linux/appimage/linuxdeploy.rs` of its `tauri-bundler` on docs.rs or crates.io: if the AppRun or linuxdeploy tag or the file names changed, change the URLs and cache names in the script, download each file once, put its `sha256sum` in the script, and run the `package` job of `linux.yml` (its log must show no `Downloading` line of the bundler).

Each file has a `.sha256` file next to it, and the `.deb` and the AppImage a `.sig` file. The `package` job of `.forgejo/workflows/linux.yml` runs the script in an Ubuntu 22.04 container, installs the `.deb` there, checks the diagram helper of `/usr/bin/formwork`, converts a fixture, removes the package again, and converts the fixture through the AppImage. Start it by hand (workflow dispatch); it keeps the files as the artifact `formwork-linux-package`. The update check uses the system's TLS (OpenSSL on Linux). The `.deb` has no `Depends` line for it, because OpenSSL 3 is in every base install of the supported releases and its package name differs (`libssl3`, `libssl3t64` on Ubuntu 24.04); the job runs `ldd /usr/bin/formwork-app | grep -q libssl` after installing the `.deb`, which confirms libssl resolves on Ubuntu 22.04.

### Check the update files

Download the artifacts of the three `package` runs with the Forgejo API (`GET /repos/<owner>/<repo>/actions/runs/<run>/artifacts`, then each artifact's download URL) into one empty `formwork-` temporary folder, write `latest.json` there and check the folder offline:

```sh
scripts/write-latest-json.sh <version> <folder>
scripts/release-preflight.sh <version> <folder>
```

`write-latest-json.sh` gives the version, the CHANGELOG entry as `notes`, and one `url` and `signature` for each of `darwin-aarch64`, `darwin-x86_64`, `windows-x86_64`, `linux-x86_64` and `linux-x86_64-deb` (both the `.deb`; the first is for 4.7 apps) and `linux-x86_64-appimage` (the AppImage). It checks no signature. Both scripts read and write the JSON files with Node, and `release-preflight.sh` checks the signatures with Node's crypto, so they need no `jq` or OpenSSL. `release-preflight.sh` lists every problem it finds and exits 1, else 0:

- **Files.** The folder holds exactly the 16 files the package rules name for this version, regular files only: a missing file, any other file (another version's, a folder, a link) fails.
- **Checksums.** Each `.sha256` is one `<sha-256>  <file>` line that matches its package.
- **Signatures.** The macOS `.app.tar.gz`, the Windows setup file, the `.deb` and the AppImage each have a `.sig` that verifies against `plugins.updater.pubkey` of `app/src-tauri/tauri.conf.json`. Both are base64 of a minisign file; the script checks the key ID, the Ed25519 signature of the file's BLAKE2b-512 ("ED") and of the trusted comment, which must end in `version:<version>`.
- **`latest.json`.** It names this version and its CHANGELOG entry, has a `pub_date`, lists exactly the six platforms, and routes each to the download URL of its file with that file's `.sig` as `signature`.

Without evidence the script says the folder alone was checked: the release is not ready to publish (see [Release evidence](#release-evidence)). It installs nothing and makes no network call.

Also check **the macOS update** by hand: unpack the `.app.tar.gz` in a `formwork-` folder: one `Formwork.app` at the top, with `lipo -archs Contents/MacOS/formwork-app` and `lipo -archs Contents/MacOS/formwork` both printing `x86_64 arm64`, and `Contents/MacOS/formwork --version` printing the release.

## 5. Install on a clean account

### macOS

Install the package over the previous release on the user's own account: there is no clean macOS account (user decision, 2026-12-18), so the user opens the package and the checks below run with a temporary `FORMWORK_HOME`, except the app check, which the user makes. The package is unsigned, so macOS may block the first opening. Allow it in System Settings → Privacy & Security → "Open Anyway".

Then check that:

- `formwork --version` prints `formwork <version>`, through the link `/usr/local/bin/formwork` to `/Applications/Formwork.app/Contents/MacOS/formwork`;
- Formwork opens from `/Applications`, shows the new icon, and converts a Markdown file with a Mermaid diagram to DOCX and back, the diagram as a picture;
- `pkgutil --pkg-info io.github.lulu300.formwork` shows the new version.

Then check the upgrade from 3.0.x, where `/usr/local/bin/formwork` was a regular file: on an account with Formwork 3.0.4 installed, install the new package over it, then check that `readlink /usr/local/bin/formwork` prints `/Applications/Formwork.app/Contents/MacOS/formwork` and that `formwork --version` prints `formwork <version>`. From Terminal, run `formwork convert x.md --to pdf --pdf-engine word` once: the CLI is now signed with the hardened runtime, and its PDF through Word must still work.

Also check, after that upgrade, that the profiles made with 3.0.4 are still listed (`formwork profile list`) and convert, and that a DOCX made with 3.0.4 converts back to the same Markdown. The other way: a DOCX made by the new version, with a formula and a diagram, converts back in Formwork 3.0.4 without an error, the equation as text and the diagram as an image.

Then check the upgrade from 4.0.4 the same way: with 4.0.4 installed, install the new package over it, then check that `formwork --version` prints `formwork <version>`, that the 4.0.4 profiles are still listed and convert unchanged (they are marked only when you ask: `profile template mark`), and that a profile made or marked by the new version is still listed by 4.0.4, which keeps its new keys and files (`originals/`, `theme/`) and shows a stale original after an edit.

For 4.14.0, run the same check from 4.13.0 (`Formwork-4.13.0-macos-universal.pkg`, `pkgutil --expand-full` into a `formwork-` temporary folder, run only with a temporary `FORMWORK_HOME`); 4.14 adds no profile key. A profile written by 4.14.0 (`profile show`, then `profile save`) changes only `modified` in its `profile.yaml`, and the 4.13.0 CLI reads and saves it the same way. On the Mac, replace a file on an SMB share (`mount_smbfs` to a Samba container named `formwork-…`) with `convert --force`, `--write-back` and `version bump`: they work, with one `ENC-06.flush-weakened` warning per replaced file, where 4.13.0 fails with "Operation not supported". With the 4.13.0 app and the 4.14.0 app on the same temporary `FORMWORK_HOME`, the settings of one are kept by the other; 4.9.0 drops `watch_fonts`, `font_folders` and `newer_pdf_engine` when it saves a 4.11 or later `settings.json`, and 4.10.0 keeps everything (CHECK-191). A 4.14.0 app next to a CLI of another version stops its conversions and previews with an error (the installers put both in place).

For 4.13.0, run the same check from 4.12.0 (`Formwork-4.12.0-macos-universal.pkg`, `pkgutil --expand-full` into a `formwork-` temporary folder, run only with a temporary `FORMWORK_HOME`); 4.13 adds no profile key. A profile written by 4.13.0 (`profile show`, then `profile save`) changes only `modified` in its `profile.yaml`, and the 4.12.0 CLI reads and saves it the same way. Guarded writes, on a synthetic Markdown file with an extended attribute (`xattr -w com.example.formwork-test v1 a.md`) and mode 640: `formwork convert a.md --to docx --set author=Ann --write-back` keeps the attribute and the mode, with a new inode when the file has no other link, and writes in place (same inode, the other name sees the value) when it has a hard link; a Finder tag set in the Finder survives the same way. The "updated" window shows once, on screen. On the Windows VM, write-back with the Markdown open in Notepad succeeds and a file held by a program that shares only reads stops `version bump` with a message that says which of the two it is (ENC-06).

For 4.12.0, run the same check from 4.11.0 (`Formwork-4.11.0-macos-universal.pkg`, `pkgutil --expand-full` into a `formwork-` temporary folder; its `Contents/MacOS/formwork` is the CLI; run only with a temporary `FORMWORK_HOME`). A profile without the new keys, loaded and saved by 4.12.0 (`profile show`, then `profile save`), changes only `modified` in its `profile.yaml`. A profile with the 4.12 keys (`multiple` and `join` on a field, `options.toc_update_on_open`, `tables.align_numbers`, `lists.keep_with_intro`), shown and saved by the 4.11.0 CLI, loses exactly those keys and nothing else; the 4.11 app also drops the `options` list of a field whose target is not a `choice:` (the CLI keeps it). The "updated" window shows once, on screen. Word on the Windows VM (the `agent` account, Word through COM in session 0 as in CHECK-106a): convert a synthetic document with a field of two values joined by commas, a repeated status, a version with a decimal comma and a date; edit the date and the version in Word, `Save`, convert back and again: the date comes back in ISO form, the decimal comma stays, the lines of the status stay; and with `options.toc_update_on_open` the TOC page numbers are filled when Word opens the file. Source replacement: on Windows, write-back with the Markdown open in Notepad succeeds; with the file held by a program that shares only reads, the conversion stops with the system's "used by another process" error (exit code 1) and keeps the outputs; an edit made while a conversion runs is kept with ENC-06 (exit code 2), also on an SMB share (`New-SmbShare` on the VM, used as `\\localhost\<share>`), where two conversions to one output give one success and one refusal under `fail` and two files under `keep-both`.

For 4.12.0, the checks on the packaged files of the dist runs (windows.yml 3643, linux.yml 3644, macos.yml 3645): every update file (`.app.tar.gz`, setup `.exe`, `.deb`, AppImage) has a `.sig` that verifies against the `pubkey` of `tauri.conf.json` (minisign "ED": BLAKE2b-512 of the file, checked with OpenSSL; `scripts/write-latest-json.sh` does not verify), every `.sha256` matches, and `write-latest-json.sh 4.12.0 <folder>` gives a `latest.json` with the six platforms (`darwin-aarch64`, `darwin-x86_64`, `linux-x86_64`, `linux-x86_64-appimage`, `linux-x86_64-deb`, `windows-x86_64`). The Appearance tab test runs the app's own tour (`FORMWORK_TOUR=profiles,profiles,profiles,profiles,profiles`, which opens a themed profile's Appearance section and its font list each time and leaves it) and then samples the CPU of the app and its helpers: 0 % after leaving, three WebKit helpers, no font process left, 139.5 MB footprint after five visits (4.11.0: 129.3 MB; load 11 to 30, indicative). Screens on vm-agents: the AppImage extracted with `--appimage-extract`, run under `Xvfb` with `GDK_BACKEND=x11`, `FORMWORK_TOUR=show:<screen>` and a small Python `ctypes` capture of the X root window (vm-agents has no capture tool); an `app-state.json` of `{"last_version":"4.11.0"}` shows the "updated" window at the first start and not at the second. Word on the Windows VM from the installed setup file (`/S`, then `uninstall.exe /S`): the visible Word session is a scheduled task with an interactive token in the disconnected session; a window poll finds one question ("update the fields", French), and answering Oui fills the TOC numbers; the first question's answer is all Word asked for with `Documents.Open`.

For 4.11.0, run the same check from 4.10.0 (`Formwork-4.10.0-macos-universal.pkg`, `pkgutil --expand-full` into a `formwork-` temporary folder, run only with a temporary `FORMWORK_HOME`); 4.11 adds no profile key. After `profile show` and `profile save` of an untouched profile, only `modified` changes in its `profile.yaml`. The "updated" window shows once, on screen (`screencapture` fails over SSH on the Mac: use the Windows VM, or vm-agents under `Xvfb`). The settings that 4.11 shares through `config.json` (`watch_fonts`, `font_folders`) stay in `settings.json` too, so 4.9.0 and 4.10.0 keep the language, theme and other settings of a folder 4.11 wrote, with ONLYOFFICE chosen and a font folder added: check on screen. On vm-agents, GTK picks Wayland when its socket exists: start an app under `Xvfb` with `GDK_BACKEND=x11`, and run an AppImage from its `--appimage-extract` folder through `AppRun`. On the Windows VM, with the 4.11.0 window minimized, renaming the parent of a watched pinned folder succeeds (WP-143); with the window shown it may still be refused. Minimize the main window found by its class `Tauri Window` (`FindWindow`/`EnumWindows`), never through `Process.MainWindowHandle`: early in a run that returns tao's hidden event window, and minimizing it leaves the watch on (FIX-67). On the Mac, an ONLYOFFICE PDF of a DOCX with a stale `STYLEREF` result shows the right text (WP-144; set `{"watch_fonts": false}` in the temporary folder's `config.json` so that the check never starts ONLYOFFICE's app); on Linux, a new font is picked up with `Xvfb` and no `xvfb-run`, and a `config.json` with `font_folders` is used by the CLI (WP-145). The CLI round trips of 4.11 (a Markdown-made DOCX holds the value in an unnamed bound header copy, a template check offers the repair of a broken SharePoint part) run on a template made by script, since the synthetic templates live in the crates' tests.

For 4.10.0, run the same check from 4.9.0 (`Formwork-4.9.0-macos-universal.pkg`, or a copy of the installed `Formwork.app`, run only with a temporary `FORMWORK_HOME`); 4.10 adds one optional variant key, `linked_properties`, which 4.9.0 keeps. An untouched 4.9.0 profile written back by 4.10.0 (`profile show`, then `profile save`) changes only `modified` in its `profile.yaml`, and converts to the same `word/document.xml`. The "updated" window shows once, at the first start of the new app on a folder last run by 4.9.0, never again, and not on an empty `FORMWORK_HOME`. Formwork 4.9.0 lists, shows, saves and converts with a profile that has `linked_properties` and keeps the key. A `settings.json` with ONLYOFFICE chosen holds `newer_pdf_engine: "onlyoffice"` and no `pdf_engine`, so that 4.9.0 starts and keeps the other settings (the test `an_onlyoffice_engine_setting_leaves_the_file_readable_by_4_9` covers the file; check on screen that a 4.9.0 app keeps the language and theme of that file).

A round trip of the 4.10 features with the CLI on synthetic files, in a temporary `FORMWORK_HOME`:

- **Drop-down aliases (TPL-22):** `option_aliases: {status: {Brouillon: Draft}}` on a drop-down field, then `status: Brouillon` picks "Draft" with no TPL-25.
- **Bound fields (TPL-38):** a template whose title control is bound to the core title, in the body (tagged) and in the header (untagged); edit the body control's text in the DOCX, and `convert x.docx --to md` returns the edited title with TPL-38 and WRD-11.
- **SharePoint part (TPL-39):** a template with a custom XML part that has lost its `p:properties` root: `profile template check` lists it, each conversion repairs it with a warning, and `--pdf-engine libreoffice` opens the result.
- **Header fields (FLD-04):** a header with a nested `IF` over a `TITLE` field gives one label in the LibreOffice PDF (`pdftotext`).
- **ONLYOFFICE (PDF-13 to PDF-17):** with the ONLYOFFICE app opened once, `--pdf-engine onlyoffice` on a document of 130 headings (a three-page TOC) gives TOC numbers equal to the pages of the headings in the PDF text (check with a script over `pdftotext -layout`); `profile save` of `options.pdf_engine: onlyoffice` is refused, and `formwork: pdf_engine: onlyoffice` in a front matter is ignored with FMT-12. Quit any ONLYOFFICE the check started.
- **Property fields (TPL-40):** a template with `Company` set gives a `company` field with that default; `linked_properties: [Title]` binds the tagged title control to the core title in the output; open that DOCX in Word with alerts on (see section 3) and look for a repair prompt.

For 4.9.0, run the same check from 4.8.0 (`Formwork-4.8.0-macos-universal.pkg`); 4.9 adds no profile key. Compare the files of the profile packages after unzipping them, not the packages: `profile save` of an untouched profile changes only `modified` in `profile.yaml`. The "updated" window shows once, at the first start of the new app on a folder last run by 4.8.0 (`app-state.json` then reads `4.9.0`), never again, and not on an empty `FORMWORK_HOME`. A DOCX made by 4.9.0 converts back in 4.8.0, except that the rows of a version table in a repeating section are dropped from `history` with a WRD-11 warning (4.8.0 does not read them).

A round trip of the 4.9 features with the CLI on a synthetic template whose version table sits in a repeating section (`repeating_history()` of `crates/docx/tests/all/common/controls.rs`), in a temporary `FORMWORK_HOME`: `inspect` finds the table and its `d MMMM yyyy` format; a 3-entry `history` gives 3 items, each date picker with its `w:fullDate`, and one section; an empty `history` keeps one empty item and reads back as no entry; a row added by hand in the XML as Word's + button adds it reads back with a `WRD-11` warning (TPL-37); a French `d MMMM yyyy` date on the 1st reads `1er septembre 2026` (FMT-07).

For 4.8.0, run the same check from 4.7.0 (`Formwork-4.7.0-macos-universal.pkg`); 4.8 adds no profile key, so the profiles are the same files. The "updated" window must show once, at the first start of the new app on a folder last run by the old one, and never again.

Then check the upgrade from 4.6.0 to 4.7 the same way: a profile made by 4.6.0 is used by the new version and, untouched, written back byte for byte (`profile show` identical, and the profile folder's file hashes unchanged after `profile save` of it; the same input gives a byte-identical DOCX); a profile with the 4.7 `layout` keys is listed and converts in 4.6.0, which drops the keys when it saves it; a DOCX made by the new version with every 4.7 rule converts back in 4.6.0 without an error, to the same Markdown as the new version reads except for the caption paragraphs. Take the 4.6.0 CLI from `Formwork-4.6.0-macos-universal.pkg` of the GitHub release (`pkgutil --expand-full`), in a `formwork-` temporary folder removed afterwards.

Then check the upgrade from 4.5.0 to 4.6 the same way: a profile made by 4.5.0 is used by the new version and, untouched, written back byte for byte (`profile show` identical, and the profile folder's file hashes unchanged after `profile save` of it); a DOCX made by the new version converts back in 4.5.0 without an error, to the same Markdown as the new version reads. Take the 4.5.0 CLI from `Formwork-4.5.0-macos-universal.pkg` (`pkgutil --expand-full`), in a `formwork-` temporary folder removed afterwards.

Then check the upgrade from 4.4.1 to 4.5 the same way: a profile made by 4.4.1 is used by the new version and, untouched, written back byte for byte; a profile with `page_break_after` saved by the new version is listed by 4.4.1, which drops the key when it saves the profile; a DOCX made by the new version with `page_break_after` converts back in 4.4.1 without an error, the breaks as `<!-- pagebreak -->` lines. Build 4.4.1 from a worktree of the `v4.4.1` tag, in a `formwork-` temporary folder removed afterwards.

Then check the upgrade from 4.3.0 to 4.4 the same way: a profile made by 4.3.0 is used by the new version and, untouched, written back byte for byte (`profile save` of its own `profile show`); a profile with `align_proofing` saved by the new version loads in 4.3.0 and keeps the key; a DOCX made by the new version converts back in 4.3.0 without an error. Build 4.3.0 for that from a worktree of the `v4.3.0` tag, in a `formwork-` temporary folder removed afterwards.

Then check the upgrade from 4.1.1 to 4.2 the same way: a profile made by 4.1.1 is used by the new version and, untouched, written back byte for byte; a 4.2 profile (texts, words, `typography`) read and saved by 4.1.1 keeps every new key (SMP-04 warnings).

Then check the update of an app that belongs to root, as the `.pkg` installs it. Never run it on the Mac that has the real app: use a test copy. Build two native-arch debug apps, `4.7.0-dev.1` and `4.7.0-dev.2` (`FORMWORK_UPDATE_ENDPOINT=http://127.0.0.1:8765/latest.json npm run tauri build -- --debug --bundles app --config '{"version": "…", "plugins": {"updater": {"pubkey": "…"}}}'` in `app/`; only debug builds accept the endpoint override), with the public half of a throwaway key (`npx tauri signer generate`). Archive the dev.2 `Formwork.app` as a `.app.tar.gz`, sign it with the throwaway key (`npx tauri signer sign --app-version 4.7.0-dev.2`) and serve a `latest.json` for it on `127.0.0.1:8765`. Then, as root, copy dev.1 to `/Applications/Formwork Update Test.app` (`chown -R root:wheel`), open it as your user with a temporary `FORMWORK_HOME`, click "Install and restart" and enter the administrator password: the app must be dev.2 and open again. Cancelling the password dialog must leave dev.1 in place, with a banner that names the password. Remove the test app afterwards.

To start again from scratch:

```sh
sudo rm -rf /Applications/Formwork.app /usr/local/bin/formwork
sudo pkgutil --forget io.github.lulu300.formwork
```

### Windows

Log in to a Windows 10 or 11 account that never had Formwork, without the Visual C++ runtime if you can, copy the setup file there and open it. SmartScreen blocks the unsigned file: click "More info", then "Run anyway". The installer follows the Windows language (English or French).

Then check that:

- a new terminal finds `formwork` in `%LOCALAPPDATA%\Formwork\bin`, and `formwork --version` prints `formwork <version>`;
- Formwork opens from the Start menu and converts a Markdown file with a formula and a Mermaid diagram to DOCX and back;
- Settings → Apps → Installed apps (Windows 11) or Apps & features (Windows 10) lists Formwork with the new version;
- installing the same file again leaves one `Formwork\bin` entry in the user `PATH` (`[Environment]::GetEnvironmentVariable('Path', 'User')`);
- uninstalling from there removes `%LOCALAPPDATA%\Formwork` and the `PATH` entry, and keeps `%APPDATA%\Formwork\config\profiles`;
- the update path: with the previous release installed (its setup file run with `/S`), run the new setup file with the arguments the updater passes for a passive install, `/P /UPDATE` (`installMode: passive` in `tauri.conf.json`; the updater adds `/R /ARGS …` only to restart the app). `formwork --version` then prints the new version, the user `PATH` still holds one `Formwork\bin` entry, the profile folder's files are unchanged, Installed apps lists the new version and `formwork-app.exe` starts (start it with a temporary `FORMWORK_HOME`, then stop it);
- installed over Formwork 3.0.4, 4.0.4, 4.1.1, 4.2.0 and 4.3.0, the setup file leaves one `Formwork\bin` entry in the user `PATH`, `formwork --version` prints the new version, and the 3.0.4, 4.0.4, 4.1.1, 4.2.0 or 4.3.0 profiles are still listed and convert.

### Linux

On an Ubuntu 22.04 or Debian 12 machine that never had Formwork, run `sudo apt install ./formwork_<version>_amd64.deb`. Then check that:

- `formwork --version` prints `formwork <version>`;
- Formwork opens from the application menu and converts a Markdown file to DOCX and back;
- the `.tar.gz` holds a `formwork` that runs on its own;
- the AppImage, made executable, opens the app on Debian 13 or Ubuntu 24.04 without `libfuse2`, and a link to it named `formwork` on the `PATH` answers `formwork --version` and converts a file;
- `sudo apt remove formwork` removes `/usr/bin/formwork`;
- the update path (run by a person on 2026-12-11, CHECK-129: `.deb` dev.1 to dev.2 through `pkexec`, the administrator password asked, the app reopened as dev.2), with two debug builds `<version>-dev.1` and `.2` made with `FORMWORK_UPDATE_ENDPOINT`, a throwaway key and a local `latest.json`, as for the macOS root-owned app above (`--bundles deb,appimage`, each file signed; `latest.json` with `linux-x86_64-deb` and `linux-x86_64` on the dev.2 `.deb` and `linux-x86_64-appimage` on the dev.2 AppImage): with dev.1 installed from its `.deb`, "Install and restart" asks for the administrator password and the app opens again as dev.2; dev.1's AppImage replaces its own file with the dev.2 AppImage without a password and opens again;
- installed over `formwork_3.0.4_amd64.deb`, `formwork_4.0.4_amd64.deb`, `formwork_4.1.1_amd64.deb` and `formwork_4.2.0_amd64.deb` and `formwork_4.3.0_amd64.deb`, `formwork --version` prints the new version and the 3.0.4, 4.0.4, 4.1.1, 4.2.0 or 4.3.0 profiles are still listed and convert.

### Release evidence

Before publication, write down what the steps above proved, for the release commit (the "release source", `release: <version>`), in a JSON file kept **outside** the release folder. Record only what was seen to pass: a package job, an uploaded artifact or a file in the folder proves no install.

```json
{
  "version": "4.14.0",
  "source": "<full SHA of the release commit>",
  "tests": {
    "ci-linux": {"status": "pass", "source": "<same SHA>", "report": "ci.yml run <n>: the five Linux jobs, app included"},
    "ci-macos": {"status": "pass", "source": "<same SHA>", "report": "macos.yml run <n>, jobs=tests"},
    "ci-windows": {"status": "pass", "source": "<same SHA>", "report": "windows.yml run <n>"},
    "package-macos": {"status": "pass", "source": "<same SHA>", "report": "macos.yml run <n>, jobs=package, release=true"},
    "package-windows": {"status": "pass", "source": "<same SHA>", "report": "windows.yml run <n>, jobs=package, release=true"},
    "package-linux": {"status": "pass", "source": "<same SHA>", "report": "linux.yml run <n>, release=true"},
    "word-macos": {"status": "pass", "source": "<same SHA>", "report": "step 3 in Word on the Mac: <check report>"},
    "word-windows": {"status": "pass", "source": "<same SHA>", "report": "step 3 in Word on the Windows VM: <check report>"}
  },
  "installs": {
    "Formwork-4.14.0-macos-universal.pkg": {"status": "pass", "source": "<same SHA>", "sha256": "<SHA-256 of the file installed>", "report": "step 5 macOS: upgrade over the previous release on the user's account"},
    "Formwork-4.14.0-windows-x64-setup.exe": {"status": "pass", "source": "<same SHA>", "sha256": "<SHA-256 of the file installed>", "report": "step 5 Windows: clean account, update path and upgrades"},
    "formwork_4.14.0_amd64.deb": {"status": "pass", "source": "<same SHA>", "sha256": "<SHA-256 of the file installed>", "report": "step 5 Linux: apt install, remove and upgrades"},
    "Formwork-4.14.0-linux-x86_64.AppImage": {"status": "pass", "source": "<same SHA>", "sha256": "<SHA-256 of the file installed>", "report": "step 5 Linux: AppImage without libfuse2 and as formwork"},
    "formwork-4.14.0-linux-x64.tar.gz": {"status": "pass", "source": "<same SHA>", "sha256": "<SHA-256 of the file installed>", "report": "step 5 Linux: the CLI on its own"}
  }
}
```

Every key above is required. `installs` has one record for each of the five packages, by file name, with the SHA-256 of the very file installed in step 5 (`shasum -a 256 <file>`). `scripts/release-preflight.sh <version> <folder> <evidence>` then also requires every record above with `status` `pass`, the release source as `source` and a non-empty `report`, each install's `sha256` equal to the package in the folder, the release source's `Cargo.toml` at this version, and the published commit (the tag `v<version>` when it exists, else `HEAD`) equal to the release source or adding to it only `CHANGELOG.md` (step 6). A failed, pending or missing record, or an install of another build, stops the release.

## 6. Tag and publish

In `CHANGELOG.md`, replace `unreleased` with the release date, and commit it on top of the release commit (`docs: date the <version> changelog`). This commit changes nothing else, so the evidence of the release commit still holds for it. Tag that commit:

```sh
git tag -a v<version> -m "Formwork <version>"
git push origin v<version>
```

Push the tag, wait for the Forgejo push mirror to bring it to GitHub, then publish the release on GitHub Releases (`https://github.com/Lulu300/formwork/releases`), where users download Formwork. Collect the artifacts `formwork-macos-package`, `formwork-windows-package` and `formwork-linux-package` of the three `package` jobs (runs on the release commit) into one empty folder: the five packages (with the AppImage), their `.sha256` files, the macOS `.app.tar.gz` and the four `.sig` files. Then, on the Mac, write `latest.json`, the file the app's updater reads (version, CHANGELOG entry, date, and per platform the download URL under `https://github.com/Lulu300/formwork/releases/download/v<version>/` with its signature), rehearse, and publish:

```sh
scripts/write-latest-json.sh <version> <folder>
scripts/publish-github-release.sh --dry-run <version> <folder> <evidence>
scripts/publish-github-release.sh <version> <folder> <evidence>
```

The apps find it at `https://github.com/Lulu300/formwork/releases/latest/download/latest.json`, so a release is offered as soon as it is the latest one on GitHub: publish only when its files are complete.

The script first runs `scripts/release-preflight.sh` on the folder and the evidence, and stops before any `gh` call when it fails. `--dry-run` stops after the checks, printing the files and the notes, and calls `gh` not at all. Otherwise it waits until the tag is on GitHub, then creates the release `Formwork <version>` from it. The notes are the CHANGELOG entry and the SHA-256 of each file. It refuses to run when the release already exists. It makes no network call besides `gh`.

Releases up to 4.5.0 stay on Forgejo (only their tags are on GitHub); GitHub Releases start at 4.6.0.

Users check a download with `shasum -a 256 -c <file>.sha256` (macOS), `sha256sum -c <file>.sha256` (Linux) or `Get-FileHash <file>` (Windows).

### Update signing key

The updater installs only files signed with Formwork's update key (a minisign key pair made with `tauri signer generate`, protected by a password). The public key is `plugins.updater.pubkey` in `app/src-tauri/tauri.conf.json`. The private key and its password live in two places only, never in the repository:

- the Forgejo Actions secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` of the repository, which the `package` jobs pass to the package scripts (Forgejo masks them in the logs);
- the coordinator Mac's login keychain, as a backup: the generic passwords `formwork-updater-key` and `formwork-updater-key-password`.

Losing the private key or its password means the installed apps accept no update any more: a new key pair needs a new public key in the app, which users then have to install by hand from the releases page once. Should the key leak, anyone could sign an update the apps would install, if they could also serve it from the releases of `Lulu300/formwork`: make a new pair, release with the new public key, and ask users to install that release by hand. To restore the secrets from the backup, read each keychain item with `security find-generic-password -s <name> -w` and send it through the Forgejo API (`PUT /api/v1/repos/Lulu300/formwork/actions/secrets/<NAME>`) from standard input, without printing it.

## CI runs

- [Checks](checks.md#ci) lists the workflows, what each one covers and what a change runs. Tags and pushes to other branches start no automatic jobs. A new push to a pull request cancels its run. Pushes to `main` or a release branch queue instead.
- The push of a merge runs no suite when its pull request passed on the same tree: the checks of that commit are then those of the pull request. Dispatch the workflows when a release needs runs of the commit itself.
- For a branch without a pull request, dispatch `ci.yml` with `jobs=linux`. Use `jobs=tests` on Windows and macOS where needed. Reserve `linux.yml` for packaging.
- One heavy job at a time on the home server, which hosts the Linux runner and the Windows VM. Forgejo reads `concurrency` at the workflow level only (a job-level block is ignored), so the manual runs of `ci.yml`, `linux.yml` and `windows.yml` and the nightly run of `ci.yml` share the workflow-level group `formwork-home-server`, with `cancel-in-progress: false`: they queue behind each other, across files. Push and pull-request runs use a group per branch, and start Windows after their Linux jobs. One overlap is left: a push or pull-request run can still run beside a manual run or the run of another branch. `macos.yml` is manual only and in no shared group, so the Mac jobs never wait behind the home server.

## CI machines

### Linux image

The Linux jobs run in `${REGISTRY_HOST}/lulu300/formwork-ci:<rust version>-<n>-<ubuntu version>`, where `REGISTRY_HOST` is the repository Actions variable that holds the registry host (`vars.REGISTRY_HOST` in the workflows), built from `ci/Dockerfile` (the pinned Rust with rustfmt and clippy, Rust 1.95 for the `msrv` job, Node, the Tauri build dependencies, LibreOffice, Poppler, the XML tools and the ECMA-376 schemas, ShellCheck, actionlint, cargo-deny and cargo-about). `ci-image.yml` builds and pushes two tags from it: `-22.04` for the installers of `linux.yml` and the `app` job of `ci.yml` (22.04 is the oldest release the installers support) and `-24.04` for the jobs of `ci.yml`, whose LibreOffice 24.2 is the one the checks were written against (LibreOffice 7.3 of 22.04 cannot load the `marks-output.docx` fixture). When the Rust of `rust-toolchain.toml` or `ci/Dockerfile` changes, dispatch `ci-image.yml` with the next build number, then name the new tags in `container:` of `ci.yml` (`-24.04` and `-22.04`) and `linux.yml` (`-22.04`), and in each `prefix-key` of `ci.yml`. Everything the image downloads outside apt and rustup is pinned in `ci/Dockerfile` with its SHA-256 (Node: `SHASUMS256.txt` of the release).

### Rust cache (Linux)

The `linux` and `app` jobs of `ci.yml` restore the crates registry and the compiled dependencies with `Swatinem/rust-cache`, pinned to a commit. The workspace's own crates and test binaries are never in it. The key holds the image tag, the job, the installed toolchains, the `CARGO_*` variables, the dependencies in `Cargo.lock` and the crates' manifests.

- **Who writes.** Only a successful full run on `main` whose key has no entry yet, so in practice the nightly run: a merge skips the suites. To fill it sooner, start `ci.yml` on `main` with `jobs=linux`. The Forgejo runner also keeps what a pull request writes in a scope of its own, which `main` and the other pull requests cannot read.
- **Changed dependencies.** The job starts from the last cache of the same image and toolchain, and Cargo rebuilds what changed. The action first drops what was compiled over a week ago, so an old cache saves only the downloads. A new image or toolchain starts from nothing.
- **Size.** About 2.7 GB for both jobs. The runner has no size limit: it deletes an entry after 7 days without use, and 30 days after its creation at the latest. One entry per job and night at most gives a ceiling of about 21 GB, if the dependencies changed every day.
- **Trouble.** A missing entry, or a download that fails, means a normal build. If a damaged entry makes a build fail (`E0786`), change `prefix-key` in both jobs, and in the test that checks it.

### sccache (Mac and Windows)

The macOS and Windows jobs set `RUSTC_WRAPPER=sccache` when `sccache` is on the runner's `PATH`, with a size cap (10 GB on the Mac, 20 GB on the Windows VM), the default cache folder (so other projects share it) and print `sccache --show-stats` at the end. Without sccache they build as before. Install it once on each machine (sccache 0.21.0, done on 2026-12-06):

```sh
# macOS: Homebrew; the job also looks in /opt/homebrew/bin, which is not on the runner's PATH
brew install sccache
```

```powershell
# Windows VM, elevated: the official binary, checked against its .sha256, into C:\tools\cargo\bin
# (on the machine PATH that the runner account sees)
$v = '0.21.0'; $n = "sccache-v$v-x86_64-pc-windows-msvc"
$u = "https://github.com/mozilla/sccache/releases/download/v$v/$n.zip"
Invoke-WebRequest $u -OutFile s.zip; Invoke-WebRequest "$u.sha256" -OutFile s.sha256
if ((Get-FileHash s.zip).Hash -ne (Get-Content s.sha256 -Raw).Trim().Split(' ')[0]) { throw 'checksum' }
Expand-Archive s.zip .; Copy-Item "$n\sccache.exe" C:\tools\cargo\bin\
```

To empty a cache: `sccache --stop-server`, then delete the folder printed as "Cache location" by `sccache --show-stats`.
