# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Last release: **4.9.0 on 2026-12-11** (tag `v4.9.0`, GitHub Releases). Releases up to 4.5.0 stay on Forgejo. The GitHub repository is public and fed by the Forgejo push mirror. Finished work and the phase log: `docs/work/archive/STATUS-history.md`.

Current phase: **none**. The next phase is not chosen: offer the user the open points below, or what they bring, and wait for their approval before writing briefs.

## Open points

Candidates for the next phase, none approved:

1. **Linux app build on `main`.** `ci.yml` never builds `formwork-app` and `linux.yml` runs its `app` job only on pull requests and manual runs, so a Linux-only compile error (FIX-57, from FIX-55) reached the release runs. A cheap `cargo clippy -p formwork-app` job on Linux pushes, or a `linux.yml` dispatch after each merge that touches `app/src-tauri`, would catch it earlier.
2. **Test the no-language highlight path.** Since FIX-57, no test checks that highlighting without a language leaves the syntaxes unloaded (the early return in `write/code.rs` guarantees it). A load counter would cover it; the FIX-57 verifier found the loss acceptable.
3. **Nit**: two over-long doc comment lines in `app/src-tauri/src/update_note.rs` (FIX-53 verifier).
4. **LibreOffice PDFs on macOS use none of the Mac's fonts.** Headless `soffice` on macOS finds fonts through fontconfig, whose bundled config lists only LibreOffice's own fonts folder. So every PDF made with the LibreOffice engine on a Mac falls back to Liberation, Linux Libertine or DejaVu: Arial becomes Liberation Sans, and a template font installed in `~/Library/Fonts` (Inter) becomes Linux Libertine. This was measured on 2026-12-11 with LibreOffice 26.8.3 on a company template. It happens both through Formwork and with a plain `soffice --headless --convert-to pdf`. Two runs find the fonts: one with `FONTCONFIG_FILE` pointing to a config that lists `/System/Library/Fonts`, `/Library/Fonts`, `~/Library/Fonts` and LibreOffice's `Contents/Resources/fonts` (with its own `cachedir`), and one without `--headless`. With that config, the PDF matches Word's apart from the field below. Fix: on macOS, `crates/pdf/src/libreoffice.rs` writes such a config next to the private profile and sets `FONTCONFIG_FILE` for `soffice`. Measure the first-run cache time, and check that the skeleton keeps the cache.
5. **Word fields LibreOffice cannot evaluate.** LibreOffice's DOCX import drops an `IF` field whose condition holds another field: it shows the nested field's result instead. A company template shows its access level in the header with `IF "{ STYLEREF "<checkbox label style>" }" = "☒ <level>" "<label> : <level>" ""` (one field per level). LibreOffice prints every level's checkbox and label in a row, while Word prints the one checked. Formwork could evaluate the fields it can (`IF`, `STYLEREF`, `REF`, `DOCPROPERTY` and string comparisons) in the copy it hands to LibreOffice for a PDF, writing their results as plain text. A field it cannot evaluate would stay as it is, with a warning. It could also write those results as the fields' cached results in the DOCX it outputs. A Word document made by hand and opened in LibreOffice is out of reach on the Formwork side. That company template moves its access level to a drop-down list bound to the header (user choice, 2026-12-11: "Pour le point 2 on passe sur un menu déroulant"), so this point is for other templates.
   User decision, 2026-12-11: "le but c'est que le plus possible notre template soit compatible LibreOffice et Word. Et donc ça veut dire qu'il faut qu'on fasse tous les efforts possibles sur notre template et qu'on fasse tous les efforts possibles sur Framwork, parce que ça dire que framework pourra traiter le plus de profils possible sur les 2 logiciels."
6. **The app updates live on changes made outside it (CLI, MCP, another app window).** Today the app reads the profile list at start, after its own changes (`reloadProfiles` in `app/src/lib/profiles.svelte.ts`) and when the UI language changes. So a profile saved by the MCP server or the CLI, which are other processes, shows only after a restart. The user hit this on 2026-12-11 with a profile made through MCP.
   Every view below must follow outside changes, live, without the user switching tabs:
   - the Profiles tab: the list, the covers, the open editor;
   - the preview images (`render_profile_preview` writes new ones to the cache; the app keeps the old ones);
   - the profile picker, "Most used", the organization filter and the Settings default profile (a removed profile falls back as at load);
   - the work screen: the fields of the chosen profile, and the open Markdown file if it changes on disk (to check: today it seems to be read once, when opened);
   - the pinned folders, which today refresh only when the window gets the focus.

   Design: watch the profile folder, the preview cache and the pinned folders with OS file events (`notify`: FSEvents, inotify, ReadDirectoryChangesW). Debounce about 300 ms, then emit one Tauri event per kind of change; the front end reloads only what changed. The app ignores events from its own writes.
   An editor with unsaved changes is never overwritten: it shows "this profile was changed elsewhere" with Reload, which also stops two writers from overwriting each other without notice.
   Budget: no polling (the user turned down a 2 s timestamp check, 2026-12-11: "la verif de la date toutes les 2 secondes me parait lourde"), no CPU when nothing changes, a watcher thread of a few hundred KB. Reading again on window focus stays as the fallback for folders whose events are unreliable (network shares).
   User decision, 2026-12-11: "Il faut que tous les elements de point 1 soit gérés correctement."
7. **Option aliases for drop-down fields.** `option_aliases` (profile.md §6.1) only serve `choice:` fields, so a single Markdown file no longer converts in every language once a field moves to a Word drop-down list (`cc:` target with `options`). A family whose access level moved from checkboxes to a drop-down list (2026-12-11) now writes the French value as it is in the English variant, with a TPL-25 warning. Extend the aliases, and the implicit aliases taken from the other variants, to every field with `options`. Also carry them over when a replace turns a checkbox group into a drop-down list.
8. **ONLYOFFICE as a third PDF engine** (user request, 2026-12-11: "est-ce que c'est possible de tester avec OnlyOffice et peut etre meme l'ajouter dans formwork ?").
   Tested on 2026-12-11 with ONLYOFFICE Desktop Editors 10.0.0 on the Mac, the Windows VM and vm-agents. The engine is the `x2t` converter inside the desktop app (`Contents/Resources/converter/x2t`, `converter\x2t.exe`, `desktopeditors/converter/x2t`). It runs headless: one XML task file, with `m_sFileFrom`, `m_sFileTo`, `m_nFormatTo` 513 (PDF), `m_sAllFontsPath`, `m_sFontDir` and `m_sTempDir`. It takes 0.6 to 1.2 s per document on the Mac and Linux, and 2.4 s on the VM.
   On a company template and a Formwork output, the result is the same as Word's page for page, except for three points:
   - **Font list.** `x2t` needs `AllFonts.js`, which only a first start of the desktop app writes (`~/Library/Application Support/asc.onlyoffice.ONLYOFFICE/data/fonts`, `%LOCALAPPDATA%\ONLYOFFICE\DesktopEditors\data\fonts`, `~/.local/share/onlyoffice/desktopeditors/data/fonts`). Without it, `x2t` exits 80. A font installed later is only seen after the app starts again.
   - **Variable fonts.** A font family installed only as a variable font (Google's `Inter`) prints its bold as regular; LibreOffice and Word pick the weight. The static fonts of the same family fix it. Formwork can detect this case and warn.
   - **Table of contents.** Formwork writes each TOC entry's `PAGEREF` with an empty result, and its Word and LibreOffice engines update the fields before the export (`word_macos.rs` script, LibreOffice macro). `x2t` updates no field: it prints the stored results. Checked on 2026-12-11: results set to `99` print `99`. The desktop editor updates a TOC only on "Refresh". ONLYOFFICE Document Builder (its API has `UpdateAllTOC`) is a separate application, not a plugin; editor plugins run only in the editor window, never in `x2t`. Engine-free way to try: export once, read the page of each heading from the PDF text, write those numbers into the `PAGEREF` results, export again (about twice the time).
     The user finds the two-pass export heavy and prefers to require the app running, as Word is (2026-12-11: "est-ce qu'il ne faut pas se dire que OnlyOffice, par défaut, si on veut faire un PDF [...] il faut absolument avoir OnlyOffice de lancer? Est-ce que ce n'est pas plus propre au final?"). The app has no official automation, meaning no COM, no AppleScript and no command-line export. Its CEF window accepts `--remote-debugging-port`, though. Through it, on vm-agents, the editor page of an open document was reached, and `Asc.editor.asc_UpdateTableOfContents(false)` ran without error. Reading the result back and exporting the PDF that way (`asc_DownloadAs`, or `x2t` on a saved copy) is still to prove. These are internal, unversioned functions that can change with any update. Weigh this against the two-pass export in the work package.
   Design questions for the work package:
   - where the engine sits in `crates/pdf` next to Word and LibreOffice;
   - how `auto` orders the engines;
   - finding the app on each OS;
   - the first-start font list;
   - checking the result as for LibreOffice (PDF-xx pitfalls).
   ONLYOFFICE is AGPL: Formwork calls the installed app and ships none of it.
   - **Font watch (user's design, 2026-12-11).** A Settings option watches the font folders: the default ones of each OS, which the user can extend. They are `/System/Library/Fonts`, `/Library/Fonts` and `~/Library/Fonts` on macOS; `C:\Windows\Fonts` and `%LOCALAPPDATA%\Microsoft\Windows\Fonts` on Windows; `/usr/share/fonts`, `/usr/local/share/fonts`, `~/.local/share/fonts` and `~/.fonts` on Linux. Formwork compares them with the app's `AllFonts.js`. When a folder is newer, the engine list warns. Before a PDF with this engine, Formwork starts the app hidden, waits for the new list and closes it, then converts. The font lists are in `asc.onlyoffice.ONLYOFFICE/data/fonts` and `asc.nextcloud-office.Nextcloud-Office/data/fonts` under `~/Library/Application Support`; in `%LOCALAPPDATA%\ONLYOFFICE\DesktopEditors\data\fonts` and `%LOCALAPPDATA%\Euro-Office\DesktopEditors\data\fonts`; and in `~/.local/share/onlyoffice/desktopeditors/data/fonts` and `~/.local/share/euro-office/desktopeditors/data/fonts`. User decision, 2026-12-11: "si on sait qu'on fait une conversion avec OnlyOffice et que les dossiers ont changé Dans ce cas-là on lance l'app avant de faire la conversion, comme ça on est sûrs qu'on a bien les polices".
   - **Euro-Office** (the Nextcloud, IONOS and Proton fork of ONLYOFFICE, 9.3.8) ships the same `x2t`, tested on 2026-12-11 on all three machines with the same task file. It took 0.36 s on the Mac, 0.56 s on Linux and 2.2 s on the VM, and its PDF matches ONLYOFFICE's. The paths are:
     - on the Mac, Nextcloud's signed build: `/Applications/Nextcloud Office.app/Contents/Resources/converter/x2t`;
     - on Windows: `C:\Program Files\Euro-Office\DesktopEditors\converter\x2t.exe`;
     - on Linux: `/opt/euro-office/euro-office/converter/x2t`.
     Its Linux build is Qt 6 and needs `libxcb-cursor0` to start. So one engine serves both suites, found by install path.
   - **Other suites:**
     - Collabora Office is LibreOffice-based. "Classic" is the LibreOffice engine with another install path, sold with a support subscription; no free download was found, so it was not tested. The new desktop app (26.04.6, tested 2026-12-11 with the snapshot builds; stable builds are store-only) differs per OS:
       - macOS: a sandboxed app with no `soffice` and no command line, so no engine.
       - Windows: no `soffice.exe`, but `program\COConvert.exe pdf --outdir <dir> <file>` converts. That took 1.8 s, or 61 s on the first run while it builds its font cache, and left `%APPDATA%\CollaboraOffice` behind. It runs no macro, so TOC page numbers stay empty.
       - Linux: the Snap holds a full `usr/lib/collaboraoffice/program/soffice`. Unpacked without root, it runs once `libicu74` from Ubuntu 24.04 is on `LD_LIBRARY_PATH`. `--convert-to pdf` took 0.55 s. Basic macros do not run: `macro:///` and `vnd.sun.star.script:` URLs exit 0 and do nothing, so the Formwork macro (index and field update) cannot be used and TOC page numbers stay empty.
       - Rendering on Windows and Linux matched LibreOffice, data-bound headers included.
       So the new desktop app adds nothing over the LibreOffice engine; it could serve only as a fallback when LibreOffice is missing, without page numbers in the TOC.
     - SoftMaker Office (TextMaker `/pdf:` with an INI file) exports to PDF only in the paid edition and needs a graphical session.
     - WPS Office has no documented command-line export.
     - Pages could export through AppleScript, but its DOCX import drops content controls.
     - Online suites (Google Docs, Microsoft 365 on the web) break the no-network rule.
9. **Data-bound fields edited in LibreOffice or ONLYOFFICE.** User report, 2026-12-11: in LibreOffice and ONLYOFFICE, a field edited on the cover does not update its copies in the headers and footers, and the version table has no + button. Measured the same day on a Formwork output (LibreOffice 26.8.3, ONLYOFFICE 10.0):
   - **LibreOffice** applies `w:dataBinding` when it opens a file: every bound copy shows the custom XML value. It does not sync while editing, and it does not write the edited value back to the custom XML part on save.
   - **ONLYOFFICE** ignores the binding when it opens a file, while editing and on save. x2t does the same. It keeps the binding and the custom XML part unchanged on save.
   - **So an edit to a bound field made in either suite is lost.** Word, LibreOffice and Formwork (`formwork info`) all show the custom XML value again on the next open. Formwork could compare each bound control's text with its custom XML value when it reads a DOCX, prefer the text when they differ, and warn. It could also offer to resync the custom XML part and every copy from the first copy.
   - **Field alternative:** a header `STYLEREF` field is computed by LibreOffice. x2t prints its cached result. The ONLYOFFICE editor parses `STYLEREF` (it is in `sdk-all.js`), but whether it recomputes the field in a header is untested.
   - **ONLYOFFICE save corrupts a SharePoint custom XML part.** The editor (not x2t) saves the SharePoint `p:properties` part without its root element or namespace declarations, which leaves `xsi:nil` with an unbound prefix. LibreOffice then refuses the file ("source file could not be loaded") and Word's PDF export through Formwork stopped after 120 s. The other custom XML parts, `ct:contentTypeSchema` included, came through. Removing that part from a template should avoid the bug (not confirmed in the editor). `check_template` could warn about it. The bug could also be reported to ONLYOFFICE.
   - **Repeating sections** (`w15:repeatingSection`, the + button) exist in neither suite: neither LibreOffice nor ONLYOFFICE's `sdk-all.js` knows them. Both drop the section and its item on save, while the date pickers, drop-down lists and bindings come through, so after such a save Word has no + button either. This is a product limit; `formwork version bump` on the Markdown remains the editor-independent way to add a row.

## Accepted, not fixed

- 4.8.x reading a DOCX made by 4.9.0 with a version table in a repeating section drops those rows from `history`, with a WRD-11 warning (an old-version limit, noted in the README and RELEASE.md).
- A remembered language filter comes back when the organization filter changes back (FIX-18 verifier F2).
- In a plain Word file without the `_Formwork*` bookmarks, a bold paragraph whose whole text is an alert type, right after code in an alert, is read as a new alert's label. This is the QUO-05 rule.
- An empty bullet typed in Word before a sub-item reads back as an item that starts with a sublist (`-` then the nested item): Word shows the two the same, and FIX-40 keeps the latter (LST-04, coordinator decision 2026-12-08).
- 4.0.x reading a 4.1 profile can leave `originals/<lang>.docx` stale or orphaned (`docs/spec/profile.md`).

## Notes

- **Releases** go to GitHub Releases through `scripts/write-latest-json.sh` and `scripts/publish-github-release.sh` (RELEASE.md §6), after the tag reaches GitHub through the push mirror. The apps read `latest.json` from the latest GitHub release, so publish only when its files are complete.
- **Update signing key**: the private half and its password are only in the Forgejo secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, and backed up in the user's keychain (`formwork-updater-key`, `formwork-updater-key-password`). If the key is lost, installed apps can never update again.
- **Push mirror token**: a fine-grained GitHub token with Contents read and write on `Lulu300/formwork`, made on 2026-12-08 for one year. It is in the keychain (`formwork-github-mirror`) and in the Forgejo push mirror. Renew it before 2027-12-08.
- **Private rewrite material**: `../formwork-rewrite/` (the replacement lists and the two pre-rewrite backups) was deleted on 2026-12-09 at the user's request. The original private values now exist nowhere outside the user's own files.
- The user's SSH key is held by the Bitwarden SSH agent, which asks the user to approve its first use after Bitwarden or the Mac restarts. Until the user approves, SSH to Forgejo fails with "agent refused operation". This happened overnight on 2026-12-09, and the user then approved it. If it happens again, ask the user to approve the key in Bitwarden, or push over HTTPS with the API token in an `Authorization` header (never printed).
- The Mac runner caps jobs at 30 minutes (`~/.local/share/netrelay-runner/config.yml`, shared with NetRelay). Under heavy load a dist build can hit the cap (WP-116 run 1040): run it again when the machine is quieter.
- The Windows VM rebooted on its own during release run 1045 (2026-12-09). After a reboot, PDF through Word needs the user to log on once over RDP and then disconnect (see below).

- ONLYOFFICE Desktop Editors 10.0.0 is installed for tests (2026-12-11):
  - on the Mac in `/Applications/ONLYOFFICE.app` (Homebrew cask `onlyoffice`);
  - on the Windows VM with winget (`ONLYOFFICE.DesktopEditors`);
  - on vm-agents in `~/.local/opt/onlyoffice`, from the `.deb` unpacked with `dpkg -x` (no sudo).

  Starting the app on vm-agents needs `LD_LIBRARY_PATH` set to its folder, and `DISPLAY=:0` with `XAUTHORITY` set to `/run/user/<uid>/.mutter-Xwaylandauth.*`. On the Windows VM, start it in the agent's disconnected session through a scheduled task with an interactive token.

  Euro-Office 9.3.8 is installed the same way:
  - on the Mac, Nextcloud's signed build (`/Applications/Nextcloud Office.app`, cask `nextcloud-office`);
  - on the Windows VM in `C:\Program Files\Euro-Office`;
  - on vm-agents in `~/.local/opt/euro-office`, from the `.tar.xz`. It starts with `libxcb-cursor0` unpacked in `~/.local/opt/euro-office-libs`, added to `LD_LIBRARY_PATH`.

  On the Mac, the static Inter 4.1 fonts are in `~/Library/Fonts` beside the variable ones, so that ONLYOFFICE prints bold.
- A LibreOffice save of a marked template sets `w15:appearance hidden` on every control (TPL-27). Formwork never changes other tools' controls (R6).
- Word PDF export on the VM works through a scheduled task with an interactive token (`-LogonType Interactive`) in the user's disconnected logon session (CHECK-106a, script `run-interactive.ps1`). After a VM reboot, the user must log on once over RDP and disconnect without signing out.
- Word through COM in the VM's session 0 needs `C:\Windows\System32\config\systemprofile\Desktop` (and the SysWOW64 one) to open files. `ExportAsFixedFormat` and `SaveAs2` still hang there; `Save` works. Create the folders for a check and remove them after.
- A failed or cancelled Linux CI job can leave its container and its work volume in the home server's CI Docker (`<ci-docker>`, the Linux runner's Docker-in-Docker container; `docker ps` on the home server names it, see the fleet inventory): on 2026-12-07, two jobs from 2026-12-04 still held 29 GB. Their volumes are mounted at `/workspace/<owner>/<repo>`.
