# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Current phase: **4.8.0, update experience and Linux updates** (approved 2026-12-09). Last release: **4.7.0 on 2026-12-09** (tag `v4.7.0`, GitHub Releases), the first one installed through the app's updater. Releases up to 4.5.0 stay on Forgejo. The GitHub repository is public and fed by the Forgejo push mirror. Finished work and the phase log: `docs/work/archive/STATUS-history.md`.

## Phase 4.8.0: update experience and Linux updates

The user ran the update from 4.6.0 to 4.7.0 on 2026-12-09: it works on the Mac (the `.pkg` install owned by root asked for the administrator password) and on the Windows VM. Their feedback, word for word:

> "Alors ça marche, par contre le bandeau c'est pas très ergonomique, tu vois le texte à gauche n'est pas aligné en hauteur par rapport au bouton à droite. Par contre ça marche, c'est dommage qu'il n'y ait pas une barre de progression quand on lance l'installation, parce qu'on ne sait pas ce qui se passe. Ensuite ça nous réduit l'app, ça nous ouvre la pop-up de Mac classiquement pour mettre le mot de passe, pour confirmer l'installation, ça c'est très bien. Par contre derrière on ne sait pas ce qui se passe parce qu'en fait la fenêtre ne se remet pas au premier plan, on n'a rien, ça serait Ce serait intéressant peut-être qu'on ait un petit pop-up pour nous dire que ça a bien été mis à jour. Ça ça nous remet l'app en premier plan, ça nous met un petit pop-up sur l'app qui nous dit votre app a bien été mis à jour en blablabla avec un texte court du changelog. Si on ne l'a pas déjà fait, faudrait un texte très court et très simple pour les utilisateurs. Pour le changelog avec un petit bouton. Si vous voulez voir le change log complet, cliquez ici et là ça les redirige vers le change log complet de la release sur GitHub.Sur Windows, ça marche. Il semblerait que l'app se remet au premier plan, mais je ne suis pas sûr, mais il semblerait. Parce que j'ai réduit une fenêtre en même temps, donc peut-être que c'était dû à mon action, je ne sais pas, mais en tout cas ça marche bien.Pour Linux, je ne vais pas essayer, mais on n'a pas moyen de packager l'application sous un autre format pour pouvoir proposer des mises à jour automatiques comme ça."

Their follow-up on 2026-12-09, word for word:

> "Parfait, merci. J'aime bien que tu précises aussi pour la prochaine phase, que pour le petit changelog. Il faut vraiment que ce soit un changelog qui définisse d'un point de vue utilisateur, ce qui a changé, donc les trucs ultra techniques, pas besoin de les afficher, c'est plutôt ce que lui va percevoir en utilisant l'application s'il y a des changements, des choses comme ça, ou des améliorations. Et je veux bien qu'on fasse aussi la version pour que sur Linux ça puisse installer automatiquement depuis l'application, s'il te plaît. Et peut-être aussi fournir, si on ne l'a pas déjà fait, un package App Image qui lui aussi peut se mettre à jour automatiquement si possible."

Their answer to the plan on 2026-12-09, word for word:

> "Oui, il faut qu'on ait le changelog qui s'affiche. Alors sur le serveur Git, ça ne peut toujours être qu'en anglais, le changelog complet. Par contre, il faut forcément qu'on ait un changelog qui soit stocké dans l'application ou quelque part sur Git. Peut-être qu'on maintient à jour un fichier changelog dans toutes les langues que l'application gère, pour avoir ce qui sera affiché par l'application dans la langue de l'utilisateur. Enfin, je te laisse voir comment le faire, mais en tout cas il faut baler bien une langue par utilisateur pour ce résumé qui s'affiche sur l'application. Le change log complet sur le GitHub, qui est dans la partie release, peut être uniquement en anglais. Et ce plan de la version 4.8.0 me convient, comme ça on a tout ce que j'ai listé pour cette nouvelle version?"

The plan they approved: version 4.8.0; WP-124 and WP-125 in parallel, then WP-126; a what's-new file per app language embedded in the app; the full CHANGELOG stays English. App idle memory is measured, not fixed, in this phase. Publishing 4.8.0 is **not** pre-approved.

| WP | Status | Model | Content |
|---|---|---|---|
| WP-124 | done | Opus | Update experience in the app: banner alignment, progress, "updated" dialog with the window in front, what's-new files per language, RELEASE.md step | Verifier PASS, merged (conflicts with WP-125 resolved by the coordinator: CHANGELOG, `updates.rs`, SPEC Updates). Mac end-to-end dev.1 → dev.2 with the install click automated; window in front 3 of 5 runs (macOS keeps the user in another app: Dock bounce). Last version run in `app-state.json`. What's-new files `app/src/lib/whats-new/{en,fr}.md` hold a `- TODO` for 4.8.0 that a test catches at the version bump. Memory: debug builds, no growth (load 30–150). `scripts/app-screenshots.sh` lacks the screens `update`, `update-progress`, `updated` (WP-126 may add them) |
| WP-125 | done | Opus | Linux updates from the app (`.deb`, AppImage), AppImage package and `latest.json` per-installer entries, proof on a Linux VM | Verifier PASS (its one item, a technical clause in the full CHANGELOG, overruled: the user-facing rule covers the what's-new files, not the CHANGELOG); merged. CI linux.yml 3386 green, VM proof dev.1 → dev.2 for both formats). Approved outside Owns: 3 lines in `lib.rs` (AppImage CLI) and the SPEC "Command line and AI" clause. Open: the `pkexec` prompt not exercised (needs a person with an admin account on a GNOME desktop); AppImage 128 MiB vs `.deb` 57 MiB; the bundler downloads linuxdeploy tools unpinned at each build. The implementer ran `docker builder prune -f` on vm-agents, which cleared other projects' build cache (no images or containers) |
| FIX-49 | done | Opus | Verifier PASS, merged. One helper `formwork_core::appimage` (new pitfall PDF-11) for LibreOffice, `ps`/`kill`, the CLI and `xdg-open` (files, folders, URLs) in an AppImage; AppRun keeps no original values, so the AppImage's entries are removed. VM proof from an AppImage: PDF through the system LibreOffice, What's new, a folder and a PDF opened, a diagram. CI linux.yml 3390 green |
| FIX-50 | done | Coordinator | Windows lint 3396 failed after FIX-49 (an `appimage` import used only in `#[cfg(unix)]` code of `crates/pdf/src/process.rs`); fixed by path, Windows lint 3397 green, verifier PASS, merged |
| WP-126 | in progress | Sonnet | 4.8.0 validation, what's-new texts, docs, version | Items 1–3, 5, 6 done (branch tip bf987487, `release: 4.8.0` c98483ba + FIX-50 merged): checks green, upgrade from 4.7.0 PASS, what's-new EN/FR written. Waits for the package runs (item 4) and CHECK-127: app footprint 122.6–124.4 MB with the tour (load 53/29/10) against 101.0–104.5 at 4.7.0 |
| CHECK-127 | in progress | Opus | A/B memory 4.7.0 vs 4.8.0, cause and fix on `fix/51-app-memory` if real |

Note: the "updated" dialog shows from 4.7.0 → 4.8.0 (the new version shows it); the progress bar and Linux installs only from 4.8.0 onwards (the installed version runs the update).

The requests, as analysed before the plan:

1. **Banner:** the text and the buttons are not centred on the same line (screenshot of 2026-12-09: the text sits higher than the buttons).
2. **Progress:** a progress bar from "Install and restart" until the installer takes over (download, then install).
3. **After the update:** the app comes back to the front and shows a small window "Formwork has been updated to <version>" with a very short text of what changed and a button to the full changelog of the GitHub release.
4. **User changelog:** the short text is written from the user's point of view: only what they will notice when using the app (changes, improvements, fixed problems), never technical items (crates, CI, internal APIs). It needs a place in each release (for example a "For users" summary per version in `CHANGELOG.md`, copied into `latest.json` `notes` by `scripts/write-latest-json.sh`), and RELEASE.md must say who writes it and when.
5. **Linux, `.deb`:** requested. The updater plugin in use (`tauri-plugin-updater` 2.12.0) installs a `.deb` itself (`dpkg -i` with an administrator prompt), and 4.7.0 already publishes a signed `.deb` in `latest.json`. Only the app's choice (WP-115: a notice with a link on Linux) stops it. Test on a Linux VM.
6. **Linux, AppImage:** requested "if possible"; not built today (Linux ships the `.deb` and a CLI `.tar.gz`). The plugin replaces an AppImage in place without a password. To check before proposing: `latest.json` can hold one entry per installer (`linux-x86_64-deb`, `linux-x86_64-appimage`) so each install updates from its own format; how the AppImage gets the `formwork` CLI (the `.deb` puts it on the `PATH`); the FUSE need on recent distributions; its size; and signing it in `linux.yml`.
7. Facts from the test: after the update the Mac app belongs to the user (`lulu:staff`), so the next update will not ask for a password; `/usr/local/bin/formwork` still leads into the app and says 4.7.0. Windows: 4.7.0, one `PATH` entry, profiles kept.

Also open: app idle memory is 101.0–104.5 MB at 4.7.0 (WP-123, load 3–4), over the 100 MB target (4.6.0: 100.0–100.4).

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
