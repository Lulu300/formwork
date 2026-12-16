# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Last release: **4.13.0 on 2026-12-15** (tag `v4.13.0`, GitHub Releases). Releases up to 4.5.0 stay on Forgejo. The GitHub repository is public and fed by the Forgejo push mirror. Finished work and the phase log: `docs/work/archive/STATUS-history.md`.

## Next phase

Not chosen by name, but the user set its direction on 2026-12-16: start with a **parity audit**, then fix its gaps. User request of 2026-12-16 (translated): every surface (CLI, MCP, app, the generated Markdown starter, and a DOCX edited in Word then converted back) must offer the same possibilities, easily, so that someone who never fills the Markdown starter loses nothing. The audit lists each capability, where it can be done, and how easily.

[AUDIT-182](AUDIT-182.md) (parity audit, Opus): in progress, started 2026-12-16 at `5e27483f` at the user's request before the phase starts.

Gaps the user named on 2026-12-16, to include:
- **The key a field reads (`source`) from the app.** The profile editor keeps `source` but cannot set it, so linking a property field to a cover page field (TPL-40) needs YAML or renaming the cover field's key. The user: this choice must be possible from the app.
- **The conversion form shows what a property field copies.** Today a property field that reads another field's key is left out of "Document properties" (`splitProperties` in `app/src/lib/convert.ts`), and nothing says the cover field also fills the property. Wanted: the field in the main part says it also fills that property; the opened "Document properties" group lists every property field, and one that copies another field shows that field's value, greyed out and read-only, with "takes its value from the field {cover field label}". Updating that greyed value live while the user types is wanted if possible; the minimum is the visibility and the read-only state.

Other candidates: the open points below; WP-177 (convert and preview through the CLI, carried forward from 4.13 because its Gate 1 was not met); the reserved engineering extensions WP-163a/b, WP-164a/b and WP-165; the `fw` limits from the 4.13 gate review (`fw verify` and `fw gate` cannot use a phase base without `phase.json` and refuse a detached checkout; per-package evidence and review records were replaced by the review reports). No brief is written before the user approves a phase. Phase 4.13 and WORKFLOW are summarized in `docs/work/archive/STATUS-history.md`.

## Open points

- Remaining file-safety limits after FIX-73 (ENC-06): an external editor that saves between the comparison and the rename can still race; a target with other hard links is written in place, which is not atomic; Windows cannot detect hard links and always replaces the file.
- Remaining `join: comma` limit after FIX-74 (TPL-41): a value newly typed in Word with ", " inside reads as two values. The 4.11 editor drops non-`choice:` field `options` when it saves a 4.12 profile, with no trace to repair (PRF-06).
- MCP after WP-173: a cancel does not stop a Word, LibreOffice or ONLYOFFICE PDF export (an ops/pdf limit, documented in `docs/spec/mcp.md`); the macOS heap trim (`malloc_zone_pressure_relief`) frees nothing on macOS 27.2.1.
- Selective `block_hashes` after WP-178: a template whose Normal style is numbered, or whose list definitions disagree with the bullet or ordered kind, is not covered by the equality tests; a wrong hash only loses reuse of an unchanged block.
- The 4.12 Appearance gap did not reproduce in CHECK-167: five visits vary by 23 MB between runs on the same build.
- Previews do not name a damaged stored template (4.13 gate review).
- The bake window was captured on screen only in its disabled state, and no Windows GUI check ran for 4.12.
- Drive ejection on Windows (WP-143) is untested: no removable drive can be attached to the VM.
- 4.9.0 and 4.10.0 reading 4.11 settings was checked with hand-written 4.11-format files (the 4.11 app migrates without rewriting until a save).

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
- The Mac runner caps jobs at 30 minutes (`~/.local/share/netrelay-runner/config.yml`, shared with NetRelay). Under heavy load a dist build can hit the cap (WP-116 run 1040): run it again when the machine is quieter. A macOS `package` job also uploads a large artifact: on a lossy Internet link the upload alone can pass the cap (4.13.0 runs 1236, 1242, 1243). Check packet loss before dispatching it, and publish from vm-agents when the Mac link is poor.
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
