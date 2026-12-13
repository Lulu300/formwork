# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Last release: **4.11.0 on 2026-12-12** (tag `v4.11.0`, GitHub Releases). Releases up to 4.5.0 stay on Forgejo. The GitHub repository is public and fed by the Forgejo push mirror. Finished work and the phase log: `docs/work/archive/STATUS-history.md`.

Current phase: **4.12**, the app feedback of 2026-12-12 (`docs/work/V4.12.md`), approved on 2026-12-12 ("Pour tout le reste je suis d'accord, il faut inscrire tout ça, ce sera pour la prochaine phase") and started on 2026-12-13 ("Peux-tu lancer la nouvelle session stp ? Il faut mettre dedans si ce n'est pas deja tous les retours notés").

User instruction of 2026-12-13: "Please keep the 4.12 gate open. I am starting three isolated fixes under fix/412a-*, fix/412b-* and fix/412c-* for the Appearance font loop, safe concurrent writes and multi-value round trips. Please continue WP-148/152/153/154, avoid duplicating these fixes and wait for their verification reports before publishing. You retain ownership of main, integration, the Windows lint and the release."

User instruction of 2026-12-13 (handoff of the four fixes): "Please integrate the local branches in order [...] add FIX-412c2 to STATUS, update the changelog and run the integrated app, Windows lint, Word and release gates on main. Keep publication on hold for any missing evidence or failed check. The engineering review and roadmap are proposals for later sessions."

User decision of 2026-12-13 before publishing (the TOC hint says two questions where the second VM run saw one; the Appearance tab footprint measured once under load): "Corriger puis publier (Recommandé)" — "Je corrige le texte d'aide (FIX-72), je refais les 3 installeurs, je revérifie signatures et latest.json, et je remesure l'onglet Apparence quand la machine est calme, puis je publie."

User decision of 2026-12-13, on the Appearance tab remeasure (load 30–45 from another project): "Tu peux skip le test de charge, le projet swift a plein de chose faire, et je pense pas qu'on est perdu des perfs sur ce projet" — the remeasure is skipped; the earlier single measure under load stays the evidence.

User decisions of 2026-12-13 (word for word in `V4.12.md`): several values in a text place "Réglage par champ (Recommandé)"; publishing "Publier si tout est vert" (pre-approved once the gate and the release checks pass).

## Phase 4.12 packages

| Package | Points | Model | Wave | Status | Notes |
|---|---|---|---|---|---|
| WP-147 multi-value fields in the engine | 2, 3 | Opus | 1 | done | Merged 2dc12c24 after verifier PASS; Word VM shows two lines |
| WP-150 delete from the profile list | 5 | Sonnet | 1 | done | Merged e86ad633 after verifier PASS; labels not seen in the real app yet |
| FIX-68 linked properties that look synced | 6 | Opus | 1 | done | Merged f0f01676 after verifier PASS; checked on vm-agents and in Word |
| WP-151 amounts right-aligned, lists kept with their intro | 7, 8 | Opus | 1 | done | Merged ad0dde7b after verifier PASS; Word VM checked |
| WP-154 Word TOC page numbers | 11 | Sonnet | 1 | done | Word asks with `w:dirty`; user chose "Option dans le profil" (2026-12-13); `options.toc_update_on_open` merged 88c50dfa after verifier PASS; Word asks twice, then fills the numbers |
| WP-148 conversion form widgets | 1–4 | Sonnet | 2 | done | Merged e055b5c1 after verifier PASS |
| WP-149 field editor: options, several values, date default | 2–4 | Sonnet | 2 | done | Merged 7e716ab3 after verifier FIX (dead TagInput) then fix |
| WP-152 "Comme le modèle" on every layout setting | 9 | Sonnet | 2 | done | Merged after verifier PASS; table width row included |
| WP-153 table layout baked into the table style, bake dialog | 10 | Opus | 2 | done | Merged 401cb99b after verifier PASS; unset width/split rows now follow the table style (LAY-09). Gate notes: baking changes the template's own tables using the style (as borders did); Layout tab "Modèle :" hint for width/split reads sample tables, not the style (`layout_report.rs`); "Table Grid" shown untranslated (`layout.ts`) |
| FIX-412a Appearance font loop | — | user's session | 2 | done | Merged f303805b (`fix/412a-fonts` c7b8b591) after independent Mac review PASS |
| FIX-412b safe concurrent writes | — | user's session | 2 | done | Merged 5555a15f (`fix/412b-writes` e732c04d) after independent Mac review PASS (after revision); 11 file-race checks |
| FIX-412c multi-value round trips | — | user's session | 2 | done | Merged a611df9b (`fix/412c-fields` 1378ac78) after independent Mac review PASS (after revision) |
| FIX-412c2 field editor follows the source key | — | user's session | 2 | done | Merged d57d21ca (`fix/412c2-field-editor` c51c299e) after independent Mac review PASS |
| GATE-4.12 | — | Opus | 3 | done: GO | Re-review GO on cffe2c59 (`docs/work/GATE-4.12.md`); later: a hand-written `multiple: true` on a `date`/`version` field turns its date picker into text at the next save. Windows lint 3630 green on b72d3cd2+. Earlier notes: | `docs/work/GATE-4.12.md`: blocker code 1 (multi-value field with options becomes a drop-down when marked) → FIX-69; code 2, 3, 6, doc 6 → FIX-70; docs 1–3, 5 → WP-155. Windows lint 3623 green on 1cb2d037. Earlier notes: | FIX-412a/b/c/c2 reports in (`~/Downloads/formwork-412-review/formwork-handoff.md`, outside the repo). Integrated main d57d21ca: fmt, both clippy, 1,871 + 121 Rust, 482 vitest, svelte check, production build pass. Still to run: Windows lint on the integrated revision, release build tab test (CPU, footprint, helpers on a quiet machine), Word save + second conversion (date, decimal, repeated status), source replacement on Windows with the file open and on a shared volume, then the normal gate (schema, LibreOffice, PDF, Word, installers). Publication on hold for any missing evidence or failed check (user, 2026-12-13) |
| FIX-69 several values picked from a list in a marked profile | 2 | Opus | 3 | done | Merged 35a21767 after verifier PASS; Word VM: two values on two lines (line) and one line (comma); repeated `--set` on a single-value key refused |
| FIX-70 Layout hints follow the table style, bake window, UI text | 9, 10 | Sonnet | 3 | done | Merged b72d3cd2 after verifier FIX (three spec lines) then fix; `RuleSource::SampleTable` removed |
| FIX-71 line breaks after a Word save, locked Markdown on write-back | — | Opus | 3 | done | Merged e7529d94 after verifier PASS; Word VM: no `\r`, no WRD-11; locked source exit 2 + ENC-06 |
| FIX-72 the Word TOC hint says what Word really asks | 11 | Sonnet | 3 | done (verifier PASS) | Repackaged on 0ee17e0a with the dist profile: windows.yml 3654, linux.yml 3655, macos.yml 3656, all green. Update files checked: the four `.sig` files verify against the app's pubkey and name `version:4.12.0`, every `.sha256` matches, `latest.json` has 4.12.0 and 6 platforms with matching signatures, the macOS update archive is universal (app and CLI) and prints 4.12.0. Appearance tab remeasure skipped by the user (decision above) |
| WP-155 release 4.12.0 | — | Sonnet | 3 | done (part 2 merged cd2f80af) | Part 1 merged 041295ff after verifier PASS (version 4.12.0, what's new, docs, gate docs 1–3, 5): docs, version, Mac checks, Word and SMB checks done. Package runs on 6d08ca79 with the dist profile: windows.yml 3643, linux.yml 3644, macos.yml 3645 (Windows lint 3642). Left: update files, release build tab test, screen checks, "updated" window, Word's two TOC prompts on screen, memory on a quiet machine (load never under 18) |

## Open points (not in 4.12)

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
