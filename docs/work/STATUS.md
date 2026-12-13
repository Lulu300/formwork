# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Last release: **4.12.0 on 2026-12-13** (tag `v4.12.0`, GitHub Releases). Releases up to 4.5.0 stay on Forgejo. The GitHub repository is public and fed by the Forgejo push mirror. Finished work and the phase log: `docs/work/archive/STATUS-history.md`.

## Active phase — WORKFLOW

Started 2026-12-13 on the local Mac. [Schedule and decisions](WORKFLOW.md) · [Checks](WORKFLOW-CHECKS.md) · [GATE-WORKFLOW](GATE-WORKFLOW.md) technical PASS, awaiting user decision. GATE-4.12 GO, WP-155 complete, v4.12.0 published at `04e57da4`, phase closed at `6908c520`. Plan `dd58307b` integrated by `a7b06e94`. No release or product phase here.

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

One coordinator owns this table. Use `gpt-6.3-astra` for implementation and fresh independent Mac reviews. WP-157 and WP-159 use `b2799bf9`. WP-158 uses `04165910` after the read-only probe at `b2799bf9`. WP-159b is advisory. WP-163a/b, WP-164a/b and WP-165 stay reserved. After user approval, 4.13 is proposed separately for output consistency, file safety, responsive MCP and measured resource use.

### Review log

- WP-156 at `618165a9` from `72d608aa` received FIX on the Mac. An unstaged case-only rename of a tracked ignored file escaped detection, and the header test rejected a valid thirteenth brief.
- Fresh Mac PASS at `e162f3e2`, merged in `4903c984`. Both regressions closed, 13/13 header mutations caught, scope checks 0.42–0.78 s over ten runs under load. Formatting, strict Clippy and 22 Node tests passed. Rust reported 1,875 successes with no ignored tests. Early returns were not measured in this bootstrap run. Nonfatal macOS linker warning for `__eh_frame`. Removed the merged branch and worktree including 6.8 GiB of build files.
- WP-157 at `8cfea499` received FIX. The gate accepted a missing app or CLI suite when both the plan and the results omitted it. Native app tests also need a built CLI to avoid silent early returns. Isolating Office during review made 19 additional LibreOffice cases unavailable.
- Fresh Mac PASS at `9ab3a056`. The gate derives suites independently from historical Git and Cargo inputs. Every app suite builds and checks the CLI. Verified with 48 synthetic runs, 30 Node passes and 1,866 Rust passes with 9 unavailable. LibreOffice ran. Removed the merged branch and worktree.
- WP-158 Mac PASS at `d855ee21`. Metadata and lint parity confirmed across 13 members. All seven unsafe bans retained. Six negative probes and a deliberate manifest mismatch failed as intended. Formatting, strict workspace, default and native Clippy, CLI build, web checks, Node 22/22 and Vitest 484/484 passed. Rust default 1,866 passed and 9 unavailable, native 119 passed and 2 unavailable. Windows lint must pass on the merged Rust wave before WP-160.
- WP-159 Mac PASS at `a49b6ad0`. Five catalog defects detected, valid reordered or repeated names accepted, 1,351 keys per language. Node 22/22, Vitest 485/485, Svelte, production build, formatting, CLI build and both strict Clippy runs passed. Rust default 1,866 passed and 9 unavailable, native 119 passed and 2 unavailable. All three CLI-dependent cases ran. npm reported three pre-existing advisories, one each at low, moderate and high severity.

- Wave 2 integrated in order through `8bf6eeb8`. After each app merge on main, Svelte, production build, standalone CLI build, strict native Clippy and native tests passed. Each native run exercised all three CLI cases and reported 119 passes plus two cases requiring Word to be absent.
- At `88cfe775`, Forgejo Windows lint #1175 and push #1176 (Linux, app, dependencies, MSRV) passed. Local integrated verification completed in 408 s under load. Formatting, both Clippy runs, CLI build, Svelte and production build passed. Node 30/30, Vitest 485/485, Rust 1,866 passed and 9 unavailable, native 119 passed and 2 unavailable. The push app job still uses a placeholder page until WP-160.
- Stored exact-tip execution evidence and independent reports for WP-156 through WP-159. Historical replays with the approved WP-157 tool confirmed 1,866 Rust passes and 9 unavailable on all three earlier assignments. Removed the replay and merged worktrees and branches. WP-159b uses `88cfe775`. WP-160 starts from this scheduling commit after the verified wave 2 merges and Windows PASS. The assignments are independent. Merge WP-159b first and keep WP-161 behind WP-160.

- WP-159b at `d2620c73` received FIX. Stacked attributes hid the actual item and a sibling lint's reason could improve a `dead_code` score. Fresh Mac PASS at `b214328b` after both regressions were fixed. Node 36/36, Rust 1,866 passed and 9 unavailable. The [historical report](QUALITY.md) reproduces the 13-line `has_footnote` pair. The report's own code adds three complexity findings and no new duplicates, export candidates or suppressions.
- WP-160 Mac PASS at `f81ef64e` with 1,866 Rust, 33 Node, 485 Vitest and 119 native passes, 11 unavailable. The 98 routing cases missed no required jobs. Full coverage selects 263 extra jobs relative to the replay minimum. Integrated `./fw ci tooling` passed 39/39 including WP-159b. Removed both merged branches and worktrees. Actual push, PR and manual job evidence remains with the coordinator.

- At `36258449` (WP-161 base), Forgejo push #1177 passed all six jobs including the real app job. Manual Linux lint #1178 passed both selected jobs. The PR event is still unobserved. Full integrated Mac verification passed with 1,866 Rust, 39 Node, 485 Vitest and 119 native cases, 11 unavailable. The standalone CLI was present for native tests.

- WP-161 at `24431fde` received FIX. Synthetic probes showed that the script suite could read private inputs via tracked paths, symlinks or external shell sources. It also truncated Mac scripts after blank lines and treated fenced shebang examples as launchers. No real private files were used. The coordinator amended WP-161 before further edits to reuse the existing tracked-index validator. Rebase the single local candidate commit onto the amendment and review the entire new diff.

- WP-161 at `cd60c288` from `4b7084dd` fixed all four script findings. Review found test-only workflow reads bypassing validation before the scripts suite ran. The same reader existed in route.test.mjs. The second amendment limits both test readers to shared validation and related regressions.

- WP-161 fresh Mac PASS at `2036d1c1` from `1865c1c5` after FIX 2. All 69 unsafe input probes refused access before reading content. Rust 1,866, Node 47, Vitest 485 and native 119 passed, 11 unavailable. On integrated main, 47 tooling tests and the script suite passed across 15 files, five workflows, 41 Bash steps and five Mac eval bodies. PowerShell remains outside lint coverage. Removed the merged branch and worktree including 11 GiB of build files.
- WP-162 uses `bcf154d0`. Keep the existing root until the three pilot assignments demonstrate parity and a fresh reader recovers the rules. At this base all six push jobs passed in Forgejo #1179, including tooling with both script linters in 14 s. Full integrated Mac verification took 198 s with 1,866 Rust, 47 Node, 485 Vitest and 119 native passes, 11 unavailable. The user authorized one validation PR on the verified integration. See [the limits](WORKFLOW.md#user-decisions).

- WP-162 Mac PASS at `72dc774b`. [The pilot](WORKFLOW-PILOT.md) records three real verified examples, negative tests, first-time discovery, clarified guidance and rollback. The 1,855-byte root preserves the safeguards. Reading including references missed the 50% reduction target for every role. Rust 1,866 and Node 47 passed with 9 unavailable. Removed the discovery and package worktrees and branches. All eight packages have independent Mac approval. The separate integration review, final CI and user decision remain open.

- At `60a4c672` the integrated Mac checks and independent integration review passed with 2,517 cases executed and 11 unavailable. Forgejo PR #1 passed all six CI jobs (#1180). macOS tests (#1182), Linux lint (#1183) and Windows lint (#1184) passed. Windows tests #1181 failed on the pre-existing PDF-16 timestamp fixture before the later app and PDF steps. GATE-WORKFLOW is FIX pending WP-162a, fresh integrated evidence and user decision. Use this scheduling commit as the immutable correction base.
- The coordinator consulted the user late on WP-161, after merging the independently approved second correction. The user confirmed retention on 2026-12-13 with "Oui, conserver WP-161 tel que vérifié". This resolves the escalation raised at integration review.

- WP-162a targeted regression passed on Mac. The fixed eight-package list rejects this extra ID in `verify`. Preserve the rejection and use trusted scope before and after each run, the three named partial records covering all four suites and a separate full integration run on a disposable clone at the exact candidate. The latter passed in 546 s with 2,517 executed and 11 unavailable. No tool or evidence ID changes. Repeat the integrated checks on main and real PR after independent approval.

- WP-162a independent Mac PASS at `33fef60a` from `e1dde58c`. The test backdates the synthetic list and checks both timestamps without opening a directory. All eight original assertions retained. Both sets of 11 command records match the full clone run. The named test passed 1/1. Removed the disposable clone, merged branch and worktree. Repeat integration review, Windows lint, PR, push and platform checks at the new revision. Record WP-162a separately from the eight built-in entries at the gate.

- Final integration at `4086ebc9` received a fresh independent Mac PASS. Both runs executed 2,517 tests with 11 unavailable. Windows #1189 passed the corrected PDF-16 case and all six PDFs. Manual runs #1185–1187, PR #1188–1189 and main push #1190 passed. All 31 required entries matched the tested revision. The coordinator closed PR #1 without merging and removed the branch. All package worktrees and branches were removed. The [gate report](GATE-WORKFLOW.md) records limits, cleanup and the pending user decision.

### Baseline

- Integrated base `e188ff0784333a2bbd884b4fabb7b9824ad9d607`. Clean main matched origin, with no competing branches, worktrees or active Formwork workers. Apple silicon, 18 logical cores, one-minute load 14.23, 176 GiB available. AGENTS.md measured 7,041 bytes and 1,177 words.
- Git 2.54.0 (Apple Git-157), Node 24.14.0, npm 11.9.0, rustc and Cargo 1.100.1, Clippy 0.1.100, rustfmt 1.11.0-stable.
- Keep formatting, strict all-target Clippy and Cargo tests, plus npm check for app changes and native app Clippy and tests on main. Locked metadata confirms 12 default members of 13, excluding formwork-app. Existing CI covers Linux, app Clippy, dependencies and MSRV. Keep Windows lint after Rust waves and manual review until parity.
- Recent integration `7542dacf` (FIX-72) changed both app translations and four Markdown files. Of 80 first-parent diffs ending at the base, 51 touched only docs/ or Markdown, 19 touched .rs and 23 touched app/ (overlap possible). The WP-142 × WP-143 failure in GATE-4.11 remains the app regression case.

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
