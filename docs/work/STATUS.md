# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Current phase: **none approved.** Last release: **4.6.0 on 2026-12-09**, the first public release (tag `v4.6.0`, published on GitHub Releases, `https://github.com/Lulu300/formwork/releases`). Releases up to 4.5.0 stay on Forgejo. The GitHub repository is public and fed by the Forgejo push mirror. Finished work and the phase log: `docs/work/archive/STATUS-history.md`.

## Next phase, chosen by the user, plan not yet approved

User decision (2026-12-09), word for word:

> "pour la première version 4.6.1, pour en même temps essayer que les mises à jour fonctionnent, pourquoi ne pas faire le réglage des mises en page qui n'ont jamais été faits pour l'instant, et regarder comment on pourrait faire la copie du modèle d'une langue à un autre et de d'une langue à l'autre et de tout faire directement depuis l'application."

What this means for the next coordinator session:

1. **Layout settings never built** (CHECK-105, "Later" below): image width and alignment, cell padding, table borders, body indent, justification or line spacing, heading numbering on or off, captions. Each needs its own pitfall. They are set from the app.
2. **Copy a language's Word template to another language** and edit its texts, all from the app.
3. **The release is also the first real update** from 4.6.0, through the updater: the Mac (including an app owned by root after a `.pkg` install), the Windows VM, and the Linux notice.
4. **Version.** These are new features, so the coordinator suggests **4.7.0** rather than 4.6.1, as 4.4.2 became 4.5.0. Confirm with the user.

The new session proposes the packages (contract first, then one package per setting group, the template copy, the app screens, and validation with the real update). It writes no brief before the user approves the plan.

Also open, not chosen: app idle memory is 100.0–100.4 MB at 4.6.0, just over the 100 MB target (the same at 4.4, so the updater did not cause it). The user may run `../formwork-update-check.sh` with `sudo` (root-owned macOS update; its inputs are in `../formwork-update-check/`, 161 MB, removed after).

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
- The user's SSH key is held by the Bitwarden SSH agent, which asks the user to approve its first use after Bitwarden or the Mac restarts. Until the user approves, SSH to Forgejo fails with "agent refused operation". This happened overnight on 2026-12-09, and the user then approved it. If it happens again, ask the user to approve the key in Bitwarden, or push over HTTPS with the API token in an `Authorization` header (never printed).
- The Mac runner caps jobs at 30 minutes (`~/.local/share/netrelay-runner/config.yml`, shared with NetRelay). Under heavy load a dist build can hit the cap (WP-116 run 1040): run it again when the machine is quieter.
- The Windows VM rebooted on its own during release run 1045 (2026-12-09). After a reboot, PDF through Word needs the user to log on once over RDP and then disconnect (see below).

- A LibreOffice save of a marked template sets `w15:appearance hidden` on every control (TPL-27). Formwork never changes other tools' controls (R6).
- Word PDF export on the VM works through a scheduled task with an interactive token (`-LogonType Interactive`) in the user's disconnected logon session (CHECK-106a, script `run-interactive.ps1`). After a VM reboot, the user must log on once over RDP and disconnect without signing out.
- Word through COM in the VM's session 0 needs `C:\Windows\System32\config\systemprofile\Desktop` (and the SysWOW64 one) to open files. `ExportAsFixedFormat` and `SaveAs2` still hang there; `Save` works. Create the folders for a check and remove them after.
- A failed or cancelled Linux CI job can leave its container and its work volume in the home server's CI Docker (`<ci-docker>`, the Linux runner's Docker-in-Docker container; `docker ps` on the home server names it, see the fleet inventory): on 2026-12-07, two jobs from 2026-12-04 still held 29 GB. Their volumes are mounted at `/workspace/<owner>/<repo>`.
