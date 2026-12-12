# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Last release: **4.9.0 on 2026-12-11** (tag `v4.9.0`, GitHub Releases). Releases up to 4.5.0 stay on Forgejo. The GitHub repository is public and fed by the Forgejo push mirror. Finished work and the phase log: `docs/work/archive/STATUS-history.md`.

Current phase: **4.10** (approved 2026-12-11): the ten open points of 2026-12-11. Their measurements, design and the user's words are in `docs/work/V4.10.md`; each brief cites its point. A release 4.10.0 ends the phase; publishing needs the user's go.

## User decisions

- 2026-12-11, approving the phase (all ten open points then listed): "Dis-moi, il y a pas mal de choses qui ont été mises dans le dans des choses à faire pour la prochaine phase. Est-ce que tu peux me préparer tout pour qu'on puisse démarrer ça dès maintenant, s'il te plaît?"
- The decisions taken while the points were studied (2026-12-11) are quoted word for word in `docs/work/V4.10.md` and in the briefs that build on them.
- 2026-12-11, WP-136 and the 4.9 reading of `pdf_engine: onlyoffice` (asked: profile or front matter naming the engine unreadable by 4.9), chosen option: "Hors profil (Recommandé)" — "ONLYOFFICE se choisit dans la CLI, le MCP et les réglages de l'app. Un profil ou un front matter qui le nomme est refusé avec un message clair (comme `theme` aujourd'hui). Le réglage de l'app est stocké de sorte qu'une 4.9 garde les autres réglages. Simple, aucune casse."
- 2026-12-11, after STUDY-135, the method for WP-138, chosen option: "Deux passes (Recommandé)" — "x2t exporte une première fois avec des numéros provisoires de la bonne largeur, Formwork lit les pages réelles dans le PDF, écrit les vrais numéros et réexporte. Environ 150–200 lignes, aucune dépendance nouvelle."
- 2026-12-12, leaving the coordinator to run the phase: "Je dois m'absenter, continue jusqu'au moment au la release est prete a etre publiée". The coordinator runs the remaining packages, the gate review and WP-141, and stops before publishing.
- 2026-12-12, after the coordinator showed the what's-new texts and the two checks not run: "Parfait, si tout se passe comme prevu tu peux publier quand c'est fini". Publishing 4.10.0 is approved once the rebuilt packages pass their checks.

## Phase packages

Waves: packages of one wave run in parallel; a wave starts when the packages it needs are merged. Dispatch the Windows `lint` after each wave of merges that touches Rust, and `linux.yml` after merges that touch `app/src-tauri` (until FIX-58 is merged).

| Package | Wave | Status | Model | Point | What | Needs |
|---|---|---|---|---|---|---|
| FIX-58 | 1 | done | Sonnet | 1, 2, 3 | Linux app clippy job in `ci.yml`, no-language highlight load counter, two long lines | — |
| FIX-59 | 1 | done | Sonnet | 4 | LibreOffice on macOS uses the Mac's fonts (`FONTCONFIG_FILE`) | — |
| WP-131a | 1 | done | Opus | 6 | Live refresh: `notify` watcher, events contract, profile list, previews, picker, default profile | — |
| WP-132 | 1 | done | Sonnet | 7 | Option aliases for drop-down fields | — |
| WP-133 | 1 | done | Opus | 9 | Bound fields out of sync (TPL-38), SharePoint part repair (TPL-39) | — |
| STUDY-135 | 1 | done | Opus | 8 | ONLYOFFICE TOC page numbers: running app (debugging port) or two-pass export; the user then chooses | — |
| WP-131b | 2 | done | Sonnet | 6 | Live refresh: profile editor (changed elsewhere, Reload), work screen and Markdown file, pinned folders | WP-131a |
| WP-134 | 2 | done | Opus | 5 | Evaluate `IF`, `STYLEREF`, `REF`, `DOCPROPERTY`: cached results, flattened in the LibreOffice copy (FLD-04) | WP-133 |
| WP-136 | 2 | done | Opus | 8 | ONLYOFFICE and Euro-Office PDF engine through `x2t` (PDF-13 to PDF-15) | FIX-59 |
| WP-139a | 2 | done | Opus | 10 | Document property fields, template defaults, fields linked to a property (TPL-40) | WP-132, WP-133 |
| WP-137 | 3 | done | Sonnet | 8 | ONLYOFFICE font watch: stale font list, refresh by starting the app hidden (PDF-16) | WP-136 |
| WP-138 | 3 | done | Opus | 8 | ONLYOFFICE TOC page numbers by two-pass export (user's choice after STUDY-135), PDF-17 | WP-136 |
| WP-139b | 3 | done | Sonnet | 10 | Document property fields in the app: form group, link switch, starter | WP-139a |
| FIX-60 | 3 | done | Sonnet | — | The FIX-58 no-language highlight test is flaky (seen by the WP-134 verifier) | — |
| FIX-61 | 3 | done | Sonnet | — | `dependencies` CI job: allow the ISC and CC0-1.0 licences of `notify` (WP-131a) | — |
| Gate review | 4 | done | Opus | — | GO on 2026-12-12 (main 2b6914f5, 1825 tests): no blocker; code findings go to FIX-62, CHANGELOG grouping and Library API gaps to WP-141 | all above |
| FIX-62 | 4 | done | Sonnet | — | Gate findings: ONLYOFFICE Markdown→PDF bound copies, previews through the shared export, dedup, one engine search, TOC main part, notices for `lopdf` | gate |
| WP-141 | 4 | in progress | Sonnet | — | 4.10.0 validation, what's new (en, fr), docs and version | FIX-62 |

Pitfall IDs are assigned up front so parallel packages do not collide: PDF-12 (FIX-59), TPL-38 and TPL-39 (WP-133), FLD-04 (WP-134), PDF-13 to PDF-15 (WP-136), PDF-16 (WP-137), PDF-17 (WP-138), TPL-40 (WP-139a). Several packages add messages to `core::message`; the coordinator resolves those conflicts at merge.

Approved contract changes: `Engine::OnlyOffice` and its `PdfEngine` value (WP-136); the field link key and the extended and cover page `prop:` names (WP-139a).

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
