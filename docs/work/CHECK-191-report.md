# CHECK-191 report: platform and screen checks

Base `78a822432814a04996a04b553278bed4af2edde4` (main), branch `check/191-platforms`. Nothing in the product changed. Mac: Apple M5 Pro, 18 cores, macOS 27.2.1. Windows: the VM of the fleet inventory (Windows 11 Pro), app installed from the `windows.yml` `package` artifact of run 3855 on the base (`Formwork-4.13.0-windows-x64-setup.exe`, sha256 `2b1a73ba...a8c1`, checked on the VM). The Mac app and CLI are release builds of the worktree, the CLI copied into the bundle and both re-signed ad hoc as `package-macos.sh` lays it out. Every run used a temporary `FORMWORK_HOME` with synthetic profiles (a Word profile with a report theme in EN and FR, a theme-only profile); no `samples/`, no real Formwork folder, no installed app.

## Observations (at most 15 lines)

1. **DEFECT, SMB (macOS client).** On an SMB share (`mount_smbfs`, Samba 4 in an `alpine` container), `convert --force`, `convert --write-back` and `version bump` on an existing file all fail with `Operation not supported (os error 45)`. Cause: the staging step calls `sync_all()` on the temporary file (`crates/core/src/home.rs`, `stage`, line 190). On macOS Rust's `sync_all` issues `F_FULLFSYNC`, which smbfs refuses (`fcntl(fd, F_FULLFSYNC)` gives ENOTSUP while `fsync` works; reproduced from Python). Scenario: `formwork convert doc.md --force` where `doc.docx` already exists on the share. A first conversion to a new name works, a second one that replaces the file fails, and the Markdown is left unchanged. No `.formwork-*.tmp` is left behind. A fix is a FIX package: fall back to `fsync` when `F_FULLFSYNC` is unsupported.
2. The SMB second comparison (no false "changed") could not be confirmed, because the write stops before it. It stays untested on SMB (see item 5).
3. NFS (OrbStack mount of a container's `/tmp`, in a `formwork-` container): four `--write-back --force` conversions in a row and one `version bump` gave `input_updated: true`, no warning, the new bytes in the file and no temporary file left. No false "changed" on NFS.
4. 4.9.0 reading a 4.11 settings file shows the saved theme, OLED variant and interface size, but the PDF engine as Automatic (the ONLYOFFICE choice is `newer_pdf_engine`, which it ignores). After its first save it drops `watch_fonts`, `font_folders` and `newer_pdf_engine` from `settings.json`; `config.json` keeps the font settings.
5. 4.10.0 and the base read every setting (theme, variant, size, ONLYOFFICE, font watch off) and after a save change only the key saved. `config.json` is unchanged. The base app writes `app-state.json` with `last_version: 4.13.0`; the 4.11.0 one wrote `4.11.0`. Settings live in `FORMWORK_HOME` for all four apps, so the user's real settings were never in play.
6. Appearance: five visits, three runs, load 7.6 to 10.3 before each run (under 18 cores). Footprint after the visits: 203.2, 139.0 and 226.5 MB (RSS 308.9, 269.5, 302.8). CHECK-167 had 110.4 to 133.9. The 4.11.0 control on the same machine, same home and tour, gave 174.2, 173.7 and 171.8 (RSS 464 to 499, load 4.4 to 11.5). So the base uses less RSS than 4.11.0 and the same order of footprint, with a larger spread (87 MB); the CHECK-167 figures are not reproduced by either build today, so the machine state moved, not the code.
7. Windows GUI: the app starts, walks Convert, Profiles and Settings with `FORMWORK_TOUR=convert,profiles,settings` and stays up. Through UI Automation: opened the pinned folder, a file, picked the profile, clicked Convert; `review.docx` (9.8 KB) was written and the "Conversion done" card showed Open and Show in Explorer. The bake window opens with its rule enabled (screenshot 4). Cosmetic: the what's-new text of 4.13.0 says "Finder tags" on Windows.
8. Ejection (WP-143), closest test: a 64 MB VHDX attached with `diskpart` as `V:`, the app pinned `V:\parent\docs` (a rename of `V:\parent` was refused, so the watch holds the folder). `pnputil /remove-device` on the volume (orderly PnP removal, which queries the handle notifications) removed it with exit 0 while the app watched; the same call with only a plain open file gave exit 3010 (reboot needed, vetoed). Minimizing the window released the folder (rename allowed) and restoring it held it again. A removal vetoed by an unrelated open file left the folder watched again. Not tested: a real USB drive and Explorer's Eject (the VHD volume is not ejectable: `CM_Request_Device_Eject` gives veto 8), surprise removal, and the "watch again on focus" path (a UI Automation focus on a disconnected session gave no focus event; the restore path did resume the watch).
9. Mac screens, all dark theme, 1200x680 window, 1000 px wide pictures: the work screen options area opens cleanly under the planned files and matches the cards around it; the template check view shows a green "Check of the EN template" banner with its close button and link; the bake window (a Justify rule saved first, so it lists the rule and the copy option) matches the other dialogs; the Windows bake window (light theme) matches too. Judged against the design: no misalignment or clipping seen.
10. "Inspect a Word template" window (done in a second pass, with the user's approval to take the screen once): the base build on a temporary home and a synthetic template (the default template exported) opened the window after the native file picker. It shows the file name and language, the line that nothing is saved before a profile is created, the 21 proposed fields as a table (label, key, target) and "Fermer" / "Créer un profil à partir de lui" in the footer. Matches the other dialogs; no clipping. The app was stopped and the temporary home removed right after.

## Screenshots (retained)

- `/tmp/formwork-c191-shots/1-work-options.png` (work screen, options area opened; the window is scrolled to the output card, the output-name field is below the fold)
- `/tmp/formwork-c191-shots/2-template-check.png` (profile card, template check view)
- `/tmp/formwork-c191-shots/3-bake-window.png` (Mac bake window, enabled)
- `/tmp/formwork-c191-shots/5-inspect-window.png` (Inspect a Word template window, French UI)
- `/tmp/formwork-c191-shots/4-windows-bake.png` (Windows bake window; taken through the WebView2 debugging port, since a disconnected session has no screen to copy)
- Appearance logs: `/tmp/formwork-c191-shots/app1.log` to `app3.log` (base), `ctl1.log` to `ctl3.log` (4.11.0). Columns are RSS then footprint in MB.

Working views of the screen (to find controls) were taken while driving and deleted; only the four above are kept.

## Items

| Item | Result | What stays |
|---|---|---|
| 1 Mac screens | All four screens seen and judged (Inspect window in a second pass) | Nothing |
| 2 Windows GUI | Install, walk, convert, bake window, ejection through PnP removal | Real removable drive, surprise removal, focus re-watch |
| 3 Old versions | 4.9.0 drops three keys on save, 4.10.0 and base keep all (observations 4, 5) | Only 4.11.0 exists as a 4.11 release; no 4.11.x patch |
| 4 Appearance | Gap against CHECK-167 not reproduced, nor against the 4.11.0 control | The spread (139 to 227 MB) is machine noise or a WebKit effect; a verdict needs more runs |
| 5 Network share | NFS fine; SMB write fails on macOS (observation 1) | SMB second comparison, SMB from a Windows or Linux client |

## Removed and retained

Removed: all downloads (4.9.0, 4.10.0, 4.11.0 apps and the Windows artifact), temporary homes, the Docker containers and volume (`formwork-c191-*`), the SMB mount, and on the VM the install (uninstaller run; the PATH entry and the uninstall key are gone), the VHDX, `V:`, the scheduled task, the WebView2 folder `AppData\Local\io.github.lulu300.formwork` and `C:\Users\agent\formwork-c191`. Left on the VM, not mine: `AppData\Roaming\Formwork` (created 2026-12-09).
Retained: `/tmp/formwork-c191-shots` (852 KB); the worktree `target/` (4.5 GB) for the reviewer. One slip: early on the accessibility tree of the user's installed Formwork app was read once (read-only, nothing kept) before the right process was targeted; it was never clicked.
