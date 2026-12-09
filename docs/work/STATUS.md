# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Current phase: **none approved.** Last release: **4.6.0 on 2026-12-09**, the first public release (tag `v4.6.0`, published on GitHub Releases, `https://github.com/Lulu300/formwork/releases`). Releases up to 4.5.0 stay on Forgejo. The GitHub repository is public and fed by the Forgejo push mirror. Finished work and the phase log: `docs/work/archive/STATUS-history.md`.

## Next phase, proposed, not approved

A new coordinator session asks the user which of these to start, and writes no brief before the user approves:

- **First real update, 4.6.0 → 4.6.1.** No installed app has updated itself from GitHub yet. Run a small patch release and update real installs to it: the Mac (also when the app belongs to root, after a `.pkg` install), the Windows VM, and the Linux notice. The root-owned macOS case was never run. The user may run `../formwork-update-check.sh` with `sudo` before this phase (inputs in `../formwork-update-check/`, 161 MB, removed after).
- **App idle memory**: 100.0–100.4 MB at 4.6.0 (WP-116, load 4.3), just over the 100 MB target. It was the same at 4.4, so the updater did not cause it.
- Items under "Later, with the user's go-ahead" below.

## Accepted, not fixed

- A remembered language filter comes back when the organization filter changes back (FIX-18 verifier F2).
- In a plain Word file without the `_Formwork*` bookmarks, a bold paragraph whose whole text is an alert type, right after code in an alert, is read as a new alert's label. This is the QUO-05 rule.
- An empty bullet typed in Word before a sub-item reads back as an item that starts with a sublist (`-` then the nested item): Word shows the two the same, and FIX-40 keeps the latter (LST-04, coordinator decision 2026-12-08).
- 4.0.x reading a 4.1 profile can leave `originals/<lang>.docx` stale or orphaned (`docs/spec/profile.md`).

## Later, with the user's go-ahead

- Layout settings never built (CHECK-105): image width and alignment, cell padding, table borders, body indent, justification or line spacing, heading numbering on or off, captions. Each needs its own pitfall.
- Copy another language's Word template and edit its texts from the app.

## Notes

- **Releases** go to GitHub Releases through `scripts/write-latest-json.sh` and `scripts/publish-github-release.sh` (RELEASE.md §6), after the tag reaches GitHub through the push mirror. The apps read `latest.json` from the latest GitHub release, so publish only when its files are complete.
- **Update signing key**: the private half and its password are only in the Forgejo secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, and backed up in the user's keychain (`formwork-updater-key`, `formwork-updater-key-password`). If the key is lost, installed apps can never update again.
- **Push mirror token**: a fine-grained GitHub token with Contents read and write on `Lulu300/formwork`, made on 2026-12-08 for one year. It is in the keychain (`formwork-github-mirror`) and in the Forgejo push mirror. Renew it before 2027-12-08.
- **Private rewrite material**: `../formwork-rewrite/` (23 MB) holds the replacement lists and the two backups taken before the history rewrite. They contain the original values, so they are kept outside the repository. Delete the folder when the user agrees.
- SSH pushes to Forgejo have failed on the Mac since 2026-12-09, because the SSH agent refuses to sign with the user's key. Agents push over HTTPS with the API token in an `Authorization` header, and never print the token.
- The Mac runner caps jobs at 30 minutes (`~/.local/share/netrelay-runner/config.yml`, shared with NetRelay). Under heavy load a dist build can hit the cap (WP-116 run 1040): run it again when the machine is quieter.
- The Windows VM rebooted on its own during release run 1045 (2026-12-09). After a reboot, PDF through Word needs the user to log on once over RDP and then disconnect (see below).

- A LibreOffice save of a marked template sets `w15:appearance hidden` on every control (TPL-27). Formwork never changes other tools' controls (R6).
- Word PDF export on the VM works through a scheduled task with an interactive token (`-LogonType Interactive`) in the user's disconnected logon session (CHECK-106a, script `run-interactive.ps1`). After a VM reboot, the user must log on once over RDP and disconnect without signing out.
- Word through COM in the VM's session 0 needs `C:\Windows\System32\config\systemprofile\Desktop` (and the SysWOW64 one) to open files. `ExportAsFixedFormat` and `SaveAs2` still hang there; `Save` works. Create the folders for a check and remove them after.
- A failed or cancelled Linux CI job can leave its container and its work volume in the home server's CI Docker (`<ci-docker>`, the Linux runner's Docker-in-Docker container; `docker ps` on the home server names it, see the fleet inventory): on 2026-12-07, two jobs from 2026-12-04 still held 29 GB. Their volumes are mounted at `/workspace/<owner>/<repo>`.
