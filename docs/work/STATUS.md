# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Last release: **4.10.0 on 2026-12-12** (tag `v4.10.0`, GitHub Releases). Releases up to 4.5.0 stay on Forgejo. The GitHub repository is public and fed by the Forgejo push mirror. Finished work and the phase log: `docs/work/archive/STATUS-history.md`.

Current phase: **none**. Phase 4.10 ended with the 4.10.0 release; the next phase is not chosen yet. A new coordinator session asks the user which of the open points below to take (or something else), writes `docs/work/V4.11.md` and the briefs, and starts from there.

## Open points for the next phase

From the 4.10 packages, their verifiers and the gate review (2026-12-12). None blocks 4.10.0.

1. **Markdown→Word bound copies** (WP-133): a Word document made from Markdown leaves unnamed bound copies with the template's text (fill only writes the store and named controls, `fill.rs`); Word and LibreOffice redraw them on open, and the PDF copy syncs them since FIX-62, but the DOCX itself still holds the sample text.
2. **TPL-39 check without an app fix** (WP-133): `check_template` lists a broken SharePoint part with `fix: None`; every output is repaired anyway.
3. **Windows folder watch** (WP-131a): a watched folder may block renaming or deleting its parent or ejecting a USB drive while the app runs (documented as a known limit). Possible mitigation: unwatch when the window loses focus.
4. **Outside changes during a long own write** (WP-131a) are dropped until the next window focus; a CLI change of the profile folder in `config.json` is followed only after a restart or a change in Settings.
5. **ONLYOFFICE**: a DOCX given directly to the engine keeps its stored field results (WP-134); the first PDF after an unchanged font refresh still warns PDF-16 once; Linux needs `xvfb-run` for the refresh.
6. **CLI and MCP font folders** (WP-137): they use the default folders only; extra folders added in the app's Settings are app-only.
7. **Load-sensitive tests**: `a_helper_that_does_not_exit_after_its_results_is_stopped` (formwork-ops) and `theme_previews_and_page_come_from_the_cache_without_a_helper` (cli, 60 s limit) each failed once at load 43–47 and pass alone.
8. **Checks not run for 4.10.0** (WP-141, `screencapture` fails on the Mac): the "updated" window shown once, and on screen that a 4.9 app keeps language and theme with a 4.10 `settings.json` naming ONLYOFFICE (the app started and left the file untouched; a test covers its shape).
9. **App idle memory**: 4.10.0 is within noise of 4.9.0 measured the same day (+0 to 3 MB idle); re-measure both on a quiet machine.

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
