# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Last release: **4.12.0 on 2026-12-13** (tag `v4.12.0`, GitHub Releases). Releases up to 4.5.0 stay on Forgejo. The GitHub repository is public and fed by the Forgejo push mirror. Finished work and the phase log: `docs/work/archive/STATUS-history.md`.

## Active phase — 4.13

Started on 2026-12-14 at the user's request. The [schedule](PHASE-4.13.md) quotes the user's decisions, and [V4.13](V4.13.md) holds the audit notes. Models: Opus and Sonnet per the schedule, no Astra 6.3. Publishing 4.13.0 is not pre-approved. The engineering extensions WP-163a/b, WP-164a/b and WP-165 stay reserved.

| Package | Deliverable | Model | Wave | Requires | State |
|---|---|---|---|---|---|
| [WP-166](WP-166.md) | Checks read the active phase's packages | Sonnet | 0 | — | done (`45038996`, Mac PASS) |
| [CHECK-167](CHECK-167.md) | Baseline memory, speed and MCP measures | Sonnet | 0 | — | done (`793f0927`, Mac PASS) |
| [WP-168](WP-168.md) | Profile store without needless decompression | Opus | 1 | CHECK-167 | done (`846f3c7f`, Mac PASS) |
| [WP-170](WP-170.md) | Front-end memory and keystroke work | Sonnet | 1 | CHECK-167 | done (`c27c3433`, Mac PASS) |
| [WP-171](WP-171.md) | MD → DOCX copies, re-parses and hot paths | Opus | 1 | CHECK-167 | done (`6784e6e3`, Mac PASS) |
| [WP-172](WP-172.md) | DOCX → MD comrak fast path | Opus | 1 | CHECK-167 | done (`65b603aa`, Mac PASS) |
| [FIX-73](FIX-73.md) | File safety: locked bump, reservations, guarded-write metadata | Sonnet | 1 | CHECK-167 | done (`6fb57a05`, Mac PASS after 2 FIX rounds, Windows lint PASS run 6296) |
| [WP-169](WP-169.md) | App host: blocking pool, system font names, WebView and heap trim | Opus | 2 | WP-168 | in progress |
| [WP-173](WP-173.md) | Responsive and lean MCP | Opus | 2 | WP-169 | ready |
| [WP-175](WP-175.md) | Multi-format overlap, PDF copy, `render-theme` IPC, convert `load_variant` | Opus | 2 | WP-168, WP-171, FIX-73 | done (`d2fcb76c`, Mac PASS) |
| [FIX-74](FIX-74.md) | Output consistency | Sonnet | 2 | WP-170, WP-171 | in progress |
| WP-174 | Focus storm, gallery and theme page caching | Sonnet | 3 | WP-169, WP-170 | todo |
| CHECK-176 | Gates 1 and 2 measures | Sonnet | 3 | WP-173, WP-174, WP-175 | todo |
| WP-177 | Reserve: convert and preview through the CLI | Opus | 3b | CHECK-176 | reserve |
| WP-178 | Reserve: selective `block_hashes` read-back | Opus | 3b | CHECK-176 | reserve |
| WP-179 | Version 4.13.0, docs, packages | Sonnet | 4 | gate | todo |

## Closed phase — WORKFLOW

[GATE-WORKFLOW](GATE-WORKFLOW.md) received user GO on 2026-12-13. The [schedule](WORKFLOW.md), [pilot](WORKFLOW-PILOT.md) and [review log](archive/STATUS-history.md#workflow-engineering-phase) record the decisions, checks and limitations. The tested integration is `4086ebc9`. All 31 required CI entries passed, including push #1190. The gate report at `46be6b81` and this handoff only change documentation. The application remains at 4.12.0.

| Package | Deliverable | Model | Wave | Requires | State |
|---|---|---|---|---|---|
| [WP-156](WP-156.md) | Read the brief and check the actual scope | Astra 6.3 | 1 | 4.12 closed | done (`4903c984`) |
| [WP-157](WP-157.md) | Run checks and collect evidence | Astra 6.3 | 2 | WP-156 | done (`dc2c62e3`) |
| [WP-158](WP-158.md) | Enforce high-signal Rust lints | Astra 6.3 | 2 | WP-156 | done (`7bb13b84`, Windows PASS) |
| [WP-159](WP-159.md) | Catch unused UI code and translation drift | Astra 6.3 | 2 | WP-156 | done (`8bf6eeb8`) |
| [WP-159b](WP-159b.md) | Report new or worsened code quality findings | Astra 6.3 | 2b | WP-157, WP-158, WP-159 | done (`1662c118`) |
| [WP-160](WP-160.md) | Check the actual integrated app on pushes and PRs | Astra 6.3 | 3 | WP-157, WP-158, WP-159 | done (`1aac3636`, PR PASS) |
| [WP-161](WP-161.md) | Check shell scripts and Forgejo workflows | Astra 6.3 | 4 | WP-160 | done (`9a624e11`, Forgejo PASS) |
| [WP-162](WP-162.md) | Pilot the smaller root instructions and adopt them last | Astra 6.3 | 5 | WP-161 | done (`ec9102a5`) |
| [WP-162a](WP-162a.md) | Portable PDF-16 timestamp fixture | Astra 6.3 | gate FIX | WP-162 | done (`c2176fbc`, Windows PASS) |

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
