# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Current phase: **4.7.0, layout settings and template texts**, approved by the user on 2026-12-09. **4.7.0 published on GitHub Releases on 2026-12-09** (tag `v4.7.0` on 7dc96c12, packages from runs 1059–1061 on ee6e8f83, the three update signatures checked, PDF through Word checked on the VM in the user's RDP session: same page count as LibreOffice). Left in the phase: the real update from 4.6.0 with the user. Last release before it: 4.6.0 on 2026-12-09, the first public release. Releases up to 4.5.0 stay on Forgejo. The GitHub repository is public and fed by the Forgejo push mirror. Finished work and the phase log: `docs/work/archive/STATUS-history.md`.

## User decisions on the phase

2026-12-09, word for word:

> "pour la première version 4.6.1, pour en même temps essayer que les mises à jour fonctionnent, pourquoi ne pas faire le réglage des mises en page qui n'ont jamais été faits pour l'instant, et regarder comment on pourrait faire la copie du modèle d'une langue à un autre et de d'une langue à l'autre et de tout faire directement depuis l'application."

On the coordinator's plan (version 4.7.0 rather than 4.6.1; all seven layout settings, captions included; "texts" means the fixed texts of the Word template: cover, headers, footers, version table and TOC titles, edited line by line in an app window with the original text alongside), 2026-12-09: "Je valide, tu peux lancer".

On publishing, 2026-12-09, word for word: "Pour les décisions à prendre, oui, on publie la version 4.7.0 sur GitHub. Juste avant, tu vas pouvoir faire ton test d'export PDF par Word sur la VM Windows, car je viens de lancer une session en RDP dessus."

## Phase packages

Order: WP-117, then WP-118, WP-119 and WP-121 in parallel, then WP-120 and WP-122 in parallel (WP-122 owns only `app/`), then WP-123, then the real update from 4.6.0 with the user (Mac including an app owned by root after a `.pkg` install, Windows VM, Linux notice). Each package gets a verifier.

| WP | Status | Model | Content |
|---|---|---|---|
| WP-117 | done | Opus | Contract: SPEC, pitfalls and `core` records for the new layout settings and the template texts. Verifier PASS, merged 2026-12-09. The layout report fields of the new rules come with WP-118 to WP-120 |
| WP-118 | done | Sonnet | Image width and alignment, table cell padding, default table borders. Verifier PASS, merged 2026-12-09 |
| WP-119 | done | Opus | Body paragraphs (indent, justification, line spacing) on a body style of their own; heading numbering on or off. Verifier PASS after one FIX round (doc comments), merged 2026-12-09. For WP-123: check in Word that `w:firstLine` with `w:hanging="0"` indents |
| WP-120 | done | Opus | Figure captions, dropped on the way back. Verifier PASS, one extra round (a caption without its number keeps its text, LAY-19), merged 2026-12-09. For WP-123: add a captioned document to the Word check |
| WP-121 | done | Opus | Template texts: list and edit, copy a language's Word template onto another; CLI and MCP. Verifier PASS, merged 2026-12-09. Open for WP-122: the text list has no flag for the texts that also rename a profile place (TPL-35) |
| WP-122 | done | Opus | App: new Layout rows, "copy the template from…", the template texts window. Verifier PASS, merged 2026-12-09. Idle memory 94.3–94.4 MB (load 7.7–8.1) |
| FIX-47 | done | Sonnet | The text listing flags TPL-35 renames, the app uses it and stops guessing the original's language, the TPL-36 warning names no CLI command, the CLI layout report shows the caption style. Verifier PASS after one FIX round (one group lookup for flag and edit), merged 2026-12-09 |
| FIX-48 | done | Sonnet | Body first-line indent over a hanging indent: write `w:firstLine` alone (found by WP-123 in Word; LibreOffice also indents). Verifier PASS, merged 2026-12-09 |
| WP-123 | done | Sonnet | Word and LibreOffice checks of the new settings, docs, version 4.7.0. Verifier PASS, merged 2026-12-09. Word checks pass on the VM except the PDF through Word (blocked: no logged-on session). App idle 101.0–104.5 MB (load 3–4), over the 100 MB target |

Also open, not in the phase: app idle memory is 100.0–100.4 MB at 4.6.0, just over the 100 MB target (the same at 4.4, so the updater did not cause it). The user may run `../formwork-update-check.sh` with `sudo` (root-owned macOS update; its inputs are in `../formwork-update-check/`, 161 MB, removed after).

## Accepted, not fixed

- A remembered language filter comes back when the organization filter changes back (FIX-18 verifier F2).
- In a plain Word file without the `_Formwork*` bookmarks, a bold paragraph whose whole text is an alert type, right after code in an alert, is read as a new alert's label. This is the QUO-05 rule.
- An empty bullet typed in Word before a sub-item reads back as an item that starts with a sublist (`-` then the nested item): Word shows the two the same, and FIX-40 keeps the latter (LST-04, coordinator decision 2026-12-08).
- 4.0.x reading a 4.1 profile can leave `originals/<lang>.docx` stale or orphaned (`docs/spec/profile.md`).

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
