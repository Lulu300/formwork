# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Current phase: **none approved.** Last release: **4.8.0 on 2026-12-09** (tag `v4.8.0`, GitHub Releases): update progress and "updated" dialog, Linux updates and the AppImage. Releases up to 4.5.0 stay on Forgejo. The GitHub repository is public and fed by the Forgejo push mirror. Finished work and the phase log: `docs/work/archive/STATUS-history.md`.

## Next phase: not chosen

The 4.8.0 phase is closed (log in `docs/work/archive/STATUS-history.md`). A new coordinator session asks the user what comes next; write no brief before the user approves. Open points to offer:

- The `.deb` update through `pkexec` was never run by a person: a user with an administrator account on a GNOME desktop runs dev.1 → dev.2 once (RELEASE.md §5 Linux).
- App idle memory still crosses the 100 MB target at times (CHECK-127: 90–106 MB idle for both 4.7.0 and 4.8.0).
- The AppImage bundler downloads linuxdeploy and its plugins unpinned at each build (WP-125): builds are not fully reproducible.
- `scripts/app-memory.sh`: an existing empty `FORMWORK_HOME` reads as an upgrade from 4.7.0 and shows the "updated" dialog (+6–10 MB); measure with a folder that does not exist yet.
- **Version table in a repeating section** (user request, 2026-12-10: "Oui ajoute dans la liste des choses a faire sur formwork cette partie stp", answering the proposal to support it in Formwork before putting it in the template). Goal: a row added in Word to the version table (the repeating section's + button) gets its own date picker, in a template filled by hand and in a document Formwork wrote. Today Formwork finds version table rows only as direct `w:tr` children of the table: with the sample rows inside a `w15:repeatingSection` (one `w15:repeatingSectionItem` per row, a date picker in the date cell), `inspect` sees no sample row, conversion warns TPL-08, writes the history rows in the header row's format and leaves the empty section rows in place (TPL-24 leaves repeating sections untouched). To do: detect sample rows inside a repeating section; at conversion write one item per history entry, the date in the row's date picker (its text in the table date format, `w:fullDate` set, placeholder state removed, appearance kept), then remove the sample items; read those rows back (DOCX → MD, a date picked in Word included); `inspect` takes the table date format from the picker. Check in Word (Windows and Mac): no repair prompt, + adds a row with a working date picker, also in Formwork's output. Related: TPL-28 marks a date picker hidden, so Word shows no calendar button; a date field's mark may need `boundingBox` with its sample as placeholder text (`w:showingPlcHdr`), which Formwork already fills and reads back correctly.

## Accepted, not fixed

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

- A LibreOffice save of a marked template sets `w15:appearance hidden` on every control (TPL-27). Formwork never changes other tools' controls (R6).
- Word PDF export on the VM works through a scheduled task with an interactive token (`-LogonType Interactive`) in the user's disconnected logon session (CHECK-106a, script `run-interactive.ps1`). After a VM reboot, the user must log on once over RDP and disconnect without signing out.
- Word through COM in the VM's session 0 needs `C:\Windows\System32\config\systemprofile\Desktop` (and the SysWOW64 one) to open files. `ExportAsFixedFormat` and `SaveAs2` still hang there; `Save` works. Create the folders for a check and remove them after.
- A failed or cancelled Linux CI job can leave its container and its work volume in the home server's CI Docker (`<ci-docker>`, the Linux runner's Docker-in-Docker container; `docker ps` on the home server names it, see the fleet inventory): on 2026-12-07, two jobs from 2026-12-04 still held 29 GB. Their volumes are mounted at `/workspace/<owner>/<repo>`.
