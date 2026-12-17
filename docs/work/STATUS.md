# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Last release: **4.13.0 on 2026-12-15** (tag `v4.13.0`, GitHub Releases). Releases up to 4.5.0 stay on Forgejo. The GitHub repository is public and fed by the Forgejo push mirror. Finished work and the phase log: `docs/work/archive/STATUS-history.md`.

## Active phase: 4.14

Parity across surfaces and every open point closed, leading to 4.14.0 (publishing not pre-approved). Started on 2026-12-16 from `8cae4333`; schedule and user decisions in [PHASE-4.14](PHASE-4.14.md), gaps in the [AUDIT-182 report](AUDIT-182-report.md). [AUDIT-182](AUDIT-182.md): done.

| Package | Model | Wave | State |
|---|---|---|---|
| [WP-183](WP-183.md) | Opus | 1 (app) | done (PASS at `43d4378f`, [report](WP-183-report.md)) |
| [FIX-78](FIX-78.md) | Sonnet | 1 | done (PASS at `8475c237` after one FIX round, [report](FIX-78-report.md)) |
| [WP-185](WP-185.md) | Sonnet | 1 | done (PASS at `a38efbe9`, [report](WP-185-report.md)) |
| [FIX-82](FIX-82.md) | Sonnet | 1 | done (PASS at `3fc6a9d0`, [report](FIX-82-report.md)) |
| [FIX-80](FIX-80.md) | Opus | 1b | done (PASS at `e2d553c2`, Windows tests 3793, [report](FIX-80-report.md)) |
| [FIX-81](FIX-81.md) | Sonnet | 1b | done (PASS at `c3c9ba0d` after one FIX round, [report](FIX-81-report.md)) |
| [FIX-79](FIX-79.md) | Opus | 1b | done (PASS at `e12eee17` after one FIX round, Windows tests 3815 and lint 3816, [report](FIX-79-report.md)) |
| [WP-184](WP-184.md) | Sonnet | 2 (app) | done (PASS at `9bcfb397`, [report](WP-184-report.md)) |
| [WP-163b](WP-163b.md) | Sonnet | 2 | done (PASS at `e90f2819`, [report](WP-163b-report.md)) |
| [WP-164a](WP-164a.md) | Sonnet | 2 | done (PASS at `9383f4e5`, Linux manifest equal in run 3797, [report](WP-164a-report.md)) |
| [WP-165](WP-165.md) | Opus | 2 | done (PASS at `193af372`, [report](WP-165-report.md)) |
| [WP-190](WP-190.md) | Opus | 2 | done (PASS at `5e06bd9e`, [report](WP-190-report.md)) |
| [WP-186](WP-186.md) | Opus | 2 | done (PASS at `f5cda4c3` after one FIX round, [report](WP-186-report.md)) |
| [WP-188](WP-188.md) | Sonnet | 3 (app) | done (PASS at `390d71cf`, [report](WP-188-report.md)) |
| [WP-164b](WP-164b.md) | Opus | 3 | done (PASS at `ca2a62bc`, shared corpus default, CI 3814, [report](WP-164b-report.md)) |
| [WP-189](WP-189.md) | Sonnet | 3 | done (PASS at `bda3b8f2` after one FIX round, [report](WP-189-report.md)) |
| [WP-187b](WP-187b.md) | Opus | 4 (app) | done (PASS at `7d539cfe`, [report](WP-187b-report.md)) |
| [WP-187a](WP-187a.md) | Sonnet | 5 (app) | done (PASS at `7a93a981` after one FIX round, [report](WP-187a-report.md); screenshot pending, CHECK-191) |
| [WP-163a](WP-163a.md) | Sonnet | 5 | done (PASS at `dbbf4bae`, [report](WP-163a-report.md)) |
| [WP-194](WP-194.md) | Sonnet | 5b (app) | done (PASS at `c5831fda`, [report](WP-194-report.md); inspect window and card check on screen pending, CHECK-191) |
| [WP-177](WP-177.md) | Opus | 6 (app) | done (PASS at `73a0d795` after one FIX round, Windows 3850/3851, merged on the user's decision, [report](WP-177-report.md)) |
| [CHECK-191](CHECK-191.md) | Sonnet | 7 | done (report only, screenshots reviewed by the coordinator; SMB defect → FIX-84, [report](CHECK-191-report.md)) |
| [FIX-83](FIX-83.md) | Sonnet | 7 | done (PASS at `cc105258`, CI 3857 six jobs, [report](FIX-83-report.md)) |
| [FIX-84](FIX-84.md) | Sonnet | 7 | done (PASS at `69eb6774`, [report](FIX-84-report.md)) |
| [FIX-85](FIX-85.md) | Sonnet | 7 | done (PASS at `cc02a285` after one FIX round, [report](FIX-85-report.md)) |
| Gate integration review | Opus | 7 | FAIL on push run 3853 (D1, test only); rerun after FIX-83 |
| [WP-192](WP-192.md) | Sonnet | 8 | done (PASS at `ebdc879e`, release commit `ce25fcf8`, [report](WP-192-report.md)) |
| [CHECK-193](CHECK-193.md) | Sonnet | 8 | done (PASS at `1cfaf1cd`, [report](CHECK-193-report.md); macOS package from run 3890) |
| [CHECK-195](CHECK-195.md) | Sonnet | 8 | running (installs on Windows and Linux, 4.7 settings in Word) |
| [CHECK-196](CHECK-196.md) | Sonnet | 8 | running (Mac install, cross-version checks, CLI round trips, Word) |

Every open point below is scheduled in this phase (see the schedule for which package closes it).

## Open points

- Remaining file-safety limits after FIX-73 (ENC-06): an external editor that saves between the comparison and the rename can still race; a target with other hard links is written in place, which is not atomic; Windows cannot detect hard links and always replaces the file.
- `join: comma` (TPL-41): a value newly typed in Word with ", " inside still reads as two values, but since FIX-78 a `WRD-11.split` warning quotes the text read.
- The 4.12 Appearance gap did not reproduce in CHECK-167: five visits vary by 23 MB between runs on the same build.
- The bake window was captured on screen only in its disabled state, and no Windows GUI check ran for 4.12.
- Drive ejection on Windows (WP-143) is untested: no removable drive can be attached to the VM.
- 4.9.0 and 4.10.0 reading 4.11 settings was checked with hand-written 4.11-format files (the 4.11 app migrates without rewriting until a save).

## Accepted, not fixed

- 4.9.0 saving settings written by 4.11 or later drops `watch_fonts`, `font_folders` and `newer_pdf_engine` (CHECK-191; an old-version limit, noted in the README and the 4.14.0 CHANGELOG). 4.10.0 keeps them.
- The 4.11 editor drops non-`choice:` field `options` when it saves a 4.12 profile, with no trace to repair (PRF-06; a released-version limit, noted in the README "Upgrading from 4.11").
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
