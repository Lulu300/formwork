# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Last release: **4.10.0 on 2026-12-12** (tag `v4.10.0`, GitHub Releases). Releases up to 4.5.0 stay on Forgejo. The GitHub repository is public and fed by the Forgejo push mirror. Finished work and the phase log: `docs/work/archive/STATUS-history.md`.

Current phase: **4.11** (approved 2026-12-12): the nine open points of 2026-12-12. Their findings, design and the user's words are in `docs/work/V4.11.md`; each brief cites its point. A release 4.11.0 ends the phase.

## User decisions

- 2026-12-12, approving the phase (all nine open points then listed): "Dis-moi, peux-tu lancer la nouvelle phase? Je veux qu'on prenne tous les points qui sont encore dans les sujets ouverts, s'il te plaît"
- 2026-12-12, the Windows watch (point 3), the Linux font refresh (point 5): quoted word for word in `docs/work/V4.11.md` and in WP-143 and WP-144.
- 2026-12-12, publishing, option chosen: "Publier si tout est vert" — "Je publie la 4.11.0 sans attendre ton feu vert si la validation et la revue de fin de phase passent." Publishing 4.11.0 is pre-approved once WP-146 and the gate review pass.

## Phase packages

Waves: packages of one wave run in parallel; a wave starts when the packages it needs are merged. Dispatch the Windows `lint` after each wave of merges that touches Rust.

| Package | Wave | Status | Model | Point | What | Needs |
|---|---|---|---|---|---|---|
| FIX-63 | 1 | done | Sonnet | 1 | Markdown→Word: every bound copy gets the filled value (silent sync) | — |
| WP-142 | 1 | done | Sonnet | 2 | Template check: "Repair" fix for a broken SharePoint part (TPL-39) | — |
| WP-143 | 1 | done | Opus | 3, 4 | Watcher: Windows release when minimized and on eject; own writes by name; `config.json` profile folder | — |
| WP-144 | 1 | done | Opus | 5 | ONLYOFFICE: field results in the copy for every input; stale font list by listed files; Linux refresh without `xvfb-run` if possible | — |
| WP-145 | 1 | done | Sonnet | 6 | Font watch settings in `config.json`, used by the CLI and MCP | — |
| FIX-64 | 1 | done | Sonnet | 7 | Two load-sensitive tests made independent of load | — |
| FIX-65 | 1 | done | Sonnet | — | Linux app clippy red on main after wave 1 (run #1136) | wave 1 |
| Gate review | 2 | done | Opus | — | NO-GO on 2026-12-12 (main 76a0ceb2, 1835 tests) only for the formwork-app build break FIX-65 fixed; GO once FIX-65 merged and the app checks passed on main (clippy, 119 app tests, npm check, 438 vitest). Code findings 2-3 go to FIX-66; doc findings 6-9 (pdf.md font folders sentence, Library API items, TPL-39 row, GUIDE font settings) to WP-146 | all above |
| FIX-66 | 2 | done | Sonnet | — | Gate findings: field results after the bound-copy sync; a time limit on Xvfb's display number | gate |
| FIX-67 | 3 | in progress | Opus | 3 | WP-146 found the Windows watch released on minimize in only about half the runs; fix, then repackage | — |
| WP-146 | 3 | in progress | Sonnet | 8, 9 | 4.11.0 validation (screen checks of the "updated" window and of older apps reading 4.11 settings; idle memory of 4.9.0, 4.10.0, 4.11.0 on a quiet machine; on the Windows VM, WP-143: renaming the parent of a watched folder with the window minimized, and ejecting a drive if one can be attached), what's new (en, fr), docs, version; brief written after the gate review, shaped like `WP-141.md` | FIX-66 |

No new pitfall ID is planned; a package that needs one asks the coordinator. Several packages change `crates/docx/src/lib.rs`, `crates/ops/src/convert.rs` and `core::message`; the coordinator resolves those conflicts at merge.

Approved contract changes: a new `CheckFix` variant (WP-142); `own_write` taking what it writes (WP-143); `Config` gains `watch_fonts` and `font_folders` (WP-145).

## Next phase (approved, not started)

**4.12: app feedback of 2026-12-12**, approved by the user the same day: "Pour tout le reste je suis d'accord, il faut inscrire tout ça, ce sera pour la prochaine phase". The eleven points, the user's words and the findings are in `docs/work/V4.12.md`. A new coordinator session starts it after the 4.11.0 release: it writes the briefs from `V4.12.md` and asks the user the design questions marked there (multi-select in Word, point 2; the TOC result in Word, point 11, if Word still asks) when it reaches them.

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
