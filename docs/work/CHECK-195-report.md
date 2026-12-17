# CHECK-195 report: 4.14.0 installs on Windows and Linux, 4.7 settings in Word

Release source `7e28a1ab8b6d6fd927ff8e60ff23a405e0139c23`. Nothing in the product changed. Packages: `formwork-windows-package` of run 3884 (artifact 5041) and `formwork-linux-package` of run 3885 (artifact 5044). Windows: the fleet's Windows 11 VM, Word 16 (French UI) through COM with `DisplayAlerts` on. Linux: Docker on `vm-agents` (stock `ubuntu:22.04`, `debian:12`, `debian:13`, `ubuntu:24.04` containers named `formwork-c195-*`, Xvfb, never `--privileged`). Synthetic files only, temporary `FORMWORK_HOME`s.

Deviations from the brief:
- Copy: `scp` from the Mac ran at about 30 KB/s (the Mac reaches the VMs through a tunnel), so each VM downloaded the artifacts and the old setup files from Forgejo itself, with the VM's own `tea` login (token never printed). Every file's sha256 was then compared with the one computed on the Mac from the same download: all equal.
- Old versions: 3.0.4, 4.0.4, 4.1.1, 4.2.0 and 4.3.0 are not on the public GitHub releases (the oldest there is 4.6.0). The same files came from the Forgejo releases 42, 49, 51, 52 and 53. The 4.13.0 setup (update path) came from GitHub.
- Windows GUI: the new account `formwork-clean` cannot have a desktop session (no logon without a person), so the GUI, update and upgrade checks ran as the agent account, after setting its old `%APPDATA%\Formwork` aside (restored at the end) and showing no other leftover (no registry key, no `%LOCALAPPDATA%\Formwork`, no `PATH` entry). The clean account ran the CLI, `PATH`, Installed apps, reinstall and uninstall checks.

## Results

| Check | OS | Result | Evidence |
|---|---|---|---|
| Setup sha256 equals the artifact's | Windows | PASS | `69ba6ac2...eabd`, equal to the `.sha256` file and to the Mac's |
| Clean account: install `/S`, `PATH`, `formwork --version` | Windows | PASS | as `formwork-clean` (batch logon, fresh profile): one `Formwork\bin` entry, `formwork 4.14.0` |
| Clean account: Installed apps lists the version | Windows | PASS | `Formwork 4.14.0` in the user's Uninstall key |
| Clean account: second install leaves one `PATH` entry | Windows | PASS | 1 entry after the reinstall |
| Clean account: Markdown with formula and Mermaid to DOCX and back (CLI) | Windows | PASS | `back.md` holds `$E = mc^2$`, the `$$` block and the `mermaid` fence |
| Clean account: uninstall | Windows | PASS | `%LOCALAPPDATA%\Formwork` and the `PATH` entry gone, Installed apps entry gone, a profile in `%APPDATA%\Formwork\config\profiles` kept with identical hash. The `HKCU\Software\<publisher>\Formwork` key stays (observation 1) |
| App from the Start menu (`Formwork.lnk`, logged-on session through a scheduled task) | Windows | PASS | window "Formwork" responding; through UI Automation on a pinned folder: Convert `doc.md` (default profile) wrote `doc.docx` ("Conversion done"), then `back.docx` converted to `back.md` with the formula, the `$$` block and the Mermaid fence |
| Update path 4.13.0 to 4.14.0 (`/S`, then `/P /UPDATE`) | Windows | PASS | `formwork 4.14.0`, one `PATH` entry, profile file hashes unchanged, Installed apps `Formwork 4.14.0`, `formwork-app.exe` started with a temporary home and stopped |
| Reinstall of the same file | Windows | PASS | one `PATH` entry, `formwork 4.14.0` |
| Upgrade over 3.0.4, 4.0.4, 4.1.1, 4.2.0, 4.3.0 | Windows | PASS | each: one `PATH` entry, `formwork 4.14.0`, Installed apps 4.14.0, the profile `up-<version>` listed, its files unchanged, `convert --profile` wrote a 14.7 KB DOCX (TPL-08 warning only) |
| Word 4.7: pictures | Windows | PASS | `max_width: 40`: 3 inline shapes 180.5 pt = 40.0 % of the 451.3 pt text width, paragraphs `Alignment` 1 |
| Word 4.7: table padding | Windows | PASS | `LeftPadding` 14.15, `TopPadding` 5.65 (0.5 cm and 0.2 cm in twips: 283 and 113); version table keeps 5.4 and 0 |
| Word 4.7: borders on a borderless table style | Windows | PASS | no rule: all six `Borders` 0; `grid`: all 1; `horizontal`: top, bottom, inside horizontal 1, left, right, inside vertical 9999999 (undefined); the version table stays 0 |
| Word 4.7: body text | Windows | PASS | `1.5cm`, `justify`, `1.5`: 4 paragraphs in `Formwork Body`, `FirstLineIndent` 42.5, `Alignment` 3, `LineSpacingRule` 1 (18 pt); table cells (`Normal`, 0, 0, 0) and the cover title (`Titre`, 0) unchanged |
| Word 4.7: hanging-indent template | Windows | PASS | `first_line_indent: 1cm`: `FirstLineIndent` 28.35 (left 28.35); cells and cover keep the template's -28.35, as without the rule |
| Word 4.7: heading numbering | Windows | PASS | numbered template, `numbering: false`: empty `ListString`, TOC without numbers, also after `TablesOfContents.Update`; unnumbered template, `true`: `1.`, `1.1.`, `1.1.1.` and a TOC with the numbers, also after Update; no rule leaves each template as it was |
| Word 4.7: captions, English and French | Windows | PASS | after `Fields.Update` the two `SEQ` fields read 1, 2; picture paragraphs `KeepWithNext` -1; caption paragraphs in the `Caption` style (`Légende` in this French Word); "Figure 1: First picture" (French: "Figure 1 : ..." with a no-break space). Edit the caption text in Word, `SaveAs2`, convert back: the only line that differs from the unedited back conversion is the picture's title |
| Word 4.7: template texts and a copied template | Windows | PASS | `profile template texts --apply` changed two texts (shown in Word: "Contents (edited)"), `profile template copy --from en` gave the fr variant the en template; both DOCX open with no prompt, 6 content controls each, all filled, cover values and version table right. TPL-26 (date control en-GB in fr) is the expected warning |
| `.deb`, Ubuntu 22.04 (the app was shown to open; the conversions ran with the CLI): install, version, app, conversion, remove | Linux | PASS | `apt install` exit 0, `formwork 4.14.0`, `dpkg` version 4.14.0, `Formwork.desktop` (`Exec=formwork-app`) started under Xvfb: window titled "Formwork" (`xdotool`, `xwininfo`, 1200x680) and the process stayed up; `doc.md` to `doc.docx` to `back.md` with formula and diagram; `apt remove` removed `/usr/bin/formwork` |
| `.deb`, Debian 12: same (app shown to open, conversions with the CLI) | Linux | PASS | identical results |
| `.tar.gz` CLI on its own | Linux | PASS | on a bare `debian:12`: no missing library (`ldd`), `formwork 4.14.0`, conversion to DOCX and back |
| AppImage, Debian 13 and Ubuntu 24.04, no `libfuse2` (the app was shown to open; the conversions ran with the CLI through the `formwork` link) | Linux | PASS | with `fuse3`, GTK 3 and WebKitGTK 4.1 installed (a desktop's baseline), `/dev/fuse` passed to the container: no `libfuse2`, a link named `formwork` on `PATH` answered `formwork 4.14.0` and converted to DOCX and back; the AppImage opened a window "Formwork" under Xvfb and stayed up |
| Upgrade over the 3.0.4, 4.0.4, 4.1.1, 4.2.0, 4.3.0 `.deb` files | Linux | PASS | Ubuntu 22.04: each old `.deb` installed, a profile made with it, then 4.14.0 installed over it: `formwork 4.14.0`, profile files unchanged, profile listed, `convert --profile` wrote a 17 KB DOCX |
| `.deb` and AppImage update path (dev.1 to dev.2) | Linux | ACCEPTED on CHECK-129 (2026-12-11), user decision | User decision 2026-12-17: "Accepter, citer le test du 11/12 (Recommandé) — La preuve cite le test du 11/12 et le diff ; aucun temps en plus." CHECK-129 ran the `.deb` update through `pkexec` by hand. The diff `17638348..7e28a1ab` does not touch the install or replace path (observation 3 lists the files) |
| Word 4.7: page counts against the LibreOffice PDF of the same DOCX | Windows | PASS | `ComputeStatistics(2)` against the pages of `convert --to pdf --pdf-engine libreoffice`, nine documents regenerated for this check from the same settings (pictures and padding 4/4, borders grid 4/4, body text 5/5, hanging template 4/4, numbering false 4/4, numbering true 4/4, captions en 5/5, captions fr 5/5, edited texts 4/4); each with 2 tables and 3 pictures in Word |
| sha256 of every installed file equals the artifact's | both | PASS | see the install records |

On Linux the app was only shown to open (window title under Xvfb); the conversions there ran with the CLI. The app converts through that same CLI (WP-177), and the app's own conversion path was exercised on Windows (UI Automation rows above).

## Install records (for the release evidence)

- `Formwork-4.14.0-windows-x64-setup.exe`: pass, sha256 `69ba6ac22d8d0d1b8951bd2ccdd667194b5398ac3caf3c37c402e863bbbceabd`, clean account (`PATH`, version, Installed apps, reinstall, uninstall keeps profiles), Start menu app conversion, update from 4.13.0 (`/P /UPDATE`), upgrades over 3.0.4, 4.0.4, 4.1.1, 4.2.0 and 4.3.0.
- `formwork_4.14.0_amd64.deb`: pass, sha256 `c8840d0f4c9dd92d15cfea82a141d8680d5d1bb4abf69d4967414f783ccb8236`, Ubuntu 22.04 and Debian 12: `apt install`, `--version`, app window, conversion to DOCX and back, `apt remove`; upgrades over the 3.0.4, 4.0.4, 4.1.1, 4.2.0 and 4.3.0 `.deb` files. The update path is accepted on CHECK-129 (observation 3).
- `Formwork-4.14.0-linux-x86_64.AppImage`: pass, sha256 `1fcaddf1567d6c0a6e78da4d5246767655e8c27918514faf22751a4ac3adba3f`, Debian 13 and Ubuntu 24.04 without `libfuse2` (with `fuse3`): app window, `formwork` link answers `--version` and converts.
- `formwork-4.14.0-linux-x64.tar.gz`: pass, sha256 `0e0df1265e928ebc44a43e900eba34e5e4e627f787a697b17d2ea010cdc2486a`, bare Debian 12: runs on its own, `--version` and conversion to DOCX and back.

## Observations

1. After a silent uninstall the NSIS key `HKCU\Software\<publisher>\Formwork` stays (CHECK-193 observation 2, same cause: the Tauri template). The uninstall entry and the `PATH` entry are removed. I removed the key at the end on the agent account.
2. The AppImage with no FUSE at all (no `fusermount`, no `/dev/fuse`) prints "No suitable fusermount binary" and then runs through its extract fallback. On a bare container it then failed on a missing system library (`libfribidi.so.0`), which a GTK 3 desktop has; with a desktop's libraries it passed (row above).
3. **Update path accepted on CHECK-129 (user decision, 2026-12-17), not re-run.** Between CHECK-129's base (`17638348`, 2026-12-10) and the release source these files changed: `app/src-tauri/src/updates.rs` (heap trim after the check, `open_release_page` made async), `app/src-tauri/src/update_note.rs`, `app/src-tauri/tauri.conf.json` (`incognito: true` on the window) and `scripts/package-linux.sh` (AppImage tools pinned by SHA-256). The updater plugin and the signing did not change. RELEASE.md says to run it again then. It needs two debug Tauri builds with `FORMWORK_UPDATE_ENDPOINT` and a throwaway key; `vm-agents` has no Rust toolchain and no sudo for the build libraries, and the `.deb` half asks the administrator password through `pkexec`, which only a person can type (as in CHECK-129). The AppImage half needs no password but needs the same builds and a click on "Install and restart" in the app. The diff does not touch the install or replace path.
4. The `profile new --from` profile conversions print TPL-08 ("the version table has no sample row"); the template was the default template's own output, so this is expected.
5. The COM Word runs and the app ran in the logged-on (disconnected) session through a scheduled task, as in CHECK-193. Word's UI is French here, so style names are French (`Titre`, `Légende`); the checks read built-in style IDs and outline levels.

## Product bugs

None found.

## Removed and retained

Removed: the Windows installs and the user `PATH` entry, the registry key, `%LOCALAPPDATA%\io.github.lulu300.formwork` (WebView2), the test profiles in `%APPDATA%\Formwork` (the pre-existing 4-file `%APPDATA%\Formwork` of 2026-12-09 is restored as it was), `C:\formwork-c195` (205 MB), the scheduled tasks, the `SeBatchLogonRight` entry added for `formwork-clean` (the secedit list is back to its original four groups), the `formwork-clean` account; on `vm-agents` the six `formwork-c195-*` containers, the `debian:12`, `debian:13` and `ubuntu:24.04` images pulled for this check (`ubuntu:22.04` and `hello-world` were already there) and `~/formwork-c195` (402 MB); on the Mac the 801 MB download folder and the `fw` archive.

Retained: `C:\Users\formwork-clean` on the Windows VM (1.6 MB of hive files, `NTUSER.DAT` and logs, plus an empty `AppData`): the account is deleted, but its registry hive stays loaded (Windows refuses `reg unload` and the profile removal with "Access is denied", and no process of that user is running); a reboot of the VM releases it, then `Get-CimInstance Win32_UserProfile` removal or `rd` finishes. Three tiny `formwork-*.lock` files from the CLI remain in the agent's `%TEMP%`. Nothing else is kept on the Mac.

## Independent review

Mac verifier, tip 36e1b75f on base 8dc08d0a: **PASS** with one open point, since closed.

- The diff touches only this report. `fw check CHECK-195` reports scope OK.
- Every acceptance item and every bullet of step 5 Windows and Linux is covered or reported. The five 4.7 bullets of step 3 rest on property reads.
- The deviations are justified and disclosed: downloads on the VMs, old versions from the Forgejo releases, and the GUI checks in the agent account.
- The diff of `17638348..7e28a1ab` on `updates.rs`, `update_note.rs`, `tauri.conf.json` and `package-linux.sh` does not touch the install or replace path. The user accepted CHECK-129 for the update path (2026-12-17).
- Follow-ups after the review, at 2dfbc40e:
  - page counts in Word against the LibreOffice PDF added (9 of 9 equal);
  - the Linux app evidence reworded (the app opens; conversions ran through the CLI);
  - the update path decision recorded.
- The install sha256 values are checked against the artifacts' `.sha256` files when the coordinator assembles the release folder (`release-preflight.sh`).
