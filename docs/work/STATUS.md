# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Last release: **4.12.0 on 2026-12-13** (tag `v4.12.0`, GitHub Releases). Releases up to 4.5.0 stay on Forgejo. The GitHub repository is public and fed by the Forgejo push mirror. Finished work and the phase log: `docs/work/archive/STATUS-history.md`.

## Next phase

**WORKFLOW**, the engineering phase between 4.12 and 4.13, prepared by the user's session on 2026-12-13 and merged on main after the 4.12.0 release: [WORKFLOW.md](WORKFLOW.md) (entry steps, schedule, gate), [WORKFLOW-CHECKS.md](WORKFLOW-CHECKS.md) (baseline) and [GATE-WORKFLOW.md](GATE-WORKFLOW.md). No application release. User decisions (word for word in WORKFLOW.md): "Je suis d'accord avec toi, peux-tu preparer cette phase intermediaire, comme ça on peut la commencer des que possible"; static checks rather than more rules to read in AGENTS.md; Astra 6.3 agents allowed.

Core packages (all `ready` or `todo` per WORKFLOW.md): WP-156 (Opus, wave 1, first and alone), WP-157 (Opus), WP-158, WP-159 (wave 2), WP-160 (Opus, wave 3), WP-161 (wave 4), WP-162 (Opus, wave 5). Reserve extensions: WP-163a/b, WP-164a/b, WP-165. The new session follows WORKFLOW.md "Start in a fresh session": it makes WORKFLOW the active phase here and copies the core rows. 4.12 entry conditions are met: GATE-4.12 GO, WP-155 done, the user's handoff integrated, `v4.12.0` published. After the WORKFLOW gate, the proposed product phase is 4.13 (output consistency, file safety, responsive MCP, measured resource use), started only on request.

## Open points

- A hand-written `multiple: true` on a `date` or `version` field turns its date picker into a text box at the next save (GATE-4.12 note).
- `version bump` on a locked Markdown file still fails with the raw system error, not ENC-06 (FIX-71 covered conversion write-back only).
- FIX-412b/c limits (the user's handoff, outside the repo): an external editor that saves between Formwork's comparison and its atomic rename can still race; the guarded write replaces the underlying file (test Finder tags and hard links before relying on them); a killed process may leave empty reservation files; a comma followed by a space inside a free-text value is ambiguous with `join: comma`.
- The 4.11 app dropping a field's `options` when it saves a 4.12 profile was not tested (the 4.11.0 CLI was: it drops `multiple`, `join`, `options.toc_update_on_open`, `tables.align_numbers` and `lists.keep_with_intro`, PRF-06).
- The Appearance tab footprint of 4.12.0 (139.5 MB after five visits, against 129.3 MB for 4.11.0) was measured once under load 11–30; the user skipped a quiet remeasure.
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
