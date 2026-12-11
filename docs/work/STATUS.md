# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Current phase: **maintenance and repeating version table** (approved 2026-12-10). Last release: **4.8.0 on 2026-12-09** (tag `v4.8.0`, GitHub Releases). Releases up to 4.5.0 stay on Forgejo. The GitHub repository is public and fed by the Forgejo push mirror. Finished work and the phase log: `docs/work/archive/STATUS-history.md`. A release ends this phase (user, 2026-12-11), after the user's separate app memory work; publishing needs the user's go.

## User decisions

- 2026-12-10, on the list of open points offered (1 version table in a repeating section, 2 `.deb` update through `pkexec`, 3 app idle memory, 4 unpinned linuxdeploy, 5 `app-memory.sh` empty `FORMWORK_HOME`): "Parfait, peux-tu lancer les taches 1,2,4 et 5, je vais demander à un autre agent de faire le point 3". Point 3 (app idle memory over 100 MB at times, CHECK-127) is handled by another agent, outside this phase.
- 2026-12-10, on point 1: "Oui ajoute dans la liste des choses a faire sur formwork cette partie stp" (the proposal to support it in Formwork before putting it in the template). Details in `WP-128.md`.
- 2026-12-10, on WP-128 with an empty history (question: Word needs at least one item in a repeating section, so keeping the + button means keeping a row), the user chose: "Garder une ligne vide (Recommended)" — the option read: "Une ligne vide avec son sélecteur de date reste dans la section : le bouton + marche toujours. La ligne vide s'imprime (sans texte de remplissage) et la relecture l'ignore."
- 2026-12-11: "je veux bien que tu fasses le fix du 12 septembre. Et oui à la fin de la phase on fera une nouvelle version, j'attends ton fix puis je lance un agent sur la conso de ram". So: FIX-54 (French "1er", WP-128 open point) joins the phase; a release ends the phase, after the user's separate app memory work; publishing still needs the user's go.

## Phase packages

| Package | Status | Model | What | Notes |
|---|---|---|---|---|
| WP-128 | done | Opus | Version table rows in a repeating section: detect, write (one item per entry, date picker filled), read back, inspect; Word check | Verifier PASS round 2 (round 1 FIX: history copies kept control titles/tags and were filled as fields; copies now lose alias, tag, dataBinding). Empty history keeps one empty item (user decision). New pitfall TPL-37. Word checks: VM (COM: no repair, + adds a row with a picker) and Mac (background, `word-export`). Approved outside Owns: TPL-37 messages in `core::message`. Open: French Word writes day 1 as "1er septembre", Formwork "1 septembre": Word drops that picker's `w:fullDate` at its next save (text still reads back); fix in core `format_date` (FMT-07), not briefed |
| CHECK-129 | done | Sonnet | `.deb` update dev.1 → dev.2 through `pkexec`, prepared on `vm-agents`, run once by the user over RDP | The user ran it on 2026-12-11: "Pour le test sur la VM Linux tout a fonctionné correctement" (dev.1 installed with `pkexec apt install`, "Install and restart" asked for the administrator password, the app reopened as dev.2). Debug `.deb` built from 17638348 with a throwaway key and a local `latest.json`. Kit removed from the VM after the run |
| FIX-52 | done | Sonnet | Pin linuxdeploy and its plugins with checksums | Verifier PASS; merged. `package-linux.sh` fetches AppRun, linuxdeploy `07333c6` and the AppImage plugin `1-alpha-20250213-1` (was the moving `continuous` tag) by SHA-256 into the bundler's cache; the GTK plugin is embedded in the bundler. linux.yml 3418 green, no bundler download. The script sets `XDG_CACHE_HOME` for the whole build (harmless today: no sccache on Linux) |
| FIX-53 | done | Sonnet | An empty Formwork folder is a first start (no "updated" window); `app-memory.sh` then measures right | Verifier PASS; merged. `had_home` (`update_note.rs`) looks for `settings.json`, `config.json`, `history.json`, `pinned.json` or `profiles`; a 4.7.0 user who never saved anything gets no "updated" note (same as an empty folder). Nit left: two over-long doc comment lines in `update_note.rs` |
| FIX-54 | done | Sonnet | French dates write the first of the month `1er` where Word does, so a filled date picker keeps `w:fullDate` | Verifier PASS; merged. French Word writes `1er` only for a one-letter `d` with `MMMM` (`d MMMM yyyy`, `dddd d MMMM yyyy`); not `dd`, `MMM` or numeric. Verifier: a Formwork output saved by Word (VM) keeps both pickers' `w:fullDate` |
| FIX-55 | done | — | Lower desktop app idle memory (lazy frontend chunks & locales, bounded Tokio pool, streaming profile list, ephemeral web view, host heap trim) | Verifier PASS round 2 (round 1 FIX: `SettingsScreen` anchor wait, startup error fallback before locale load, `AppearanceSection` i18n import, `appearance.svelte.ts` value guard, `home.ts` doc comment, `ConvertWork` dead guard, `Modal` close on unmount); merged; pushed with main 0bd34a9f. Measurements on macOS: startup JS chunk 374 → 34 KB, startup CSS 109 → 12 KB, Tokio threads 19 → 4; idle footprint on realistic synthetic home 90.0 → 80.6–81.7 MB (empty home 82.1 → 76.9 MB on quiet machine, load 6) |
| FIX-56 | done | — | Lower desktop app active and post-browse memory (280 px preview thumbnails, Dark/OLED dim overlay without CSS `filter`, releasable `syntect`/`fontdb` caches, streaming single-entry/theme reads, unmounting hidden Settings & Profiles list, Windows WebView2 `TrySuspend`) | Verifier PASS round 2 (round 1 FIX: removed ineffective WebKitGTK `MemoryPressureSettings` call after `WebContext` init, added `SetIsVisible(false)` before WebView2 `TrySuspend`, sticky `RELEASE_PENDING` for overlapping jobs, serialized `code.rs` cache tests, added `THUMB_LOCK` for cold thumbnail resizes); merged; pushed with main 0bd34a9f. Dark mode post-tour `WebKit.GPU`: 19.0–20.0 MB (matches Light mode 19.7 MB); idle remains 81.5–82.2 MB on realistic synthetic home (load 34–70 during tour runs) |
| WP-130 | in progress | Sonnet | 4.9.0 validation, what's new (en, fr), docs and version | Brief `WP-130.md`. Publishing needs the user's go |

After the merges of FIX-52, FIX-53 and WP-128 (main 08570f70): `ci.yml` 3422 (linux, dependencies, msrv) and `windows.yml` 3421 (`lint`) green.
After FIX-54 (main d816fcf6): `ci.yml` 3428 and `windows.yml` 3427 (`lint`) green.
After FIX-55 and FIX-56 (main 0bd34a9f): `ci.yml` 3438 and `windows.yml` 3439 (`lint`) running.

## Accepted, not fixed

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

- A LibreOffice save of a marked template sets `w15:appearance hidden` on every control (TPL-27). Formwork never changes other tools' controls (R6).
- Word PDF export on the VM works through a scheduled task with an interactive token (`-LogonType Interactive`) in the user's disconnected logon session (CHECK-106a, script `run-interactive.ps1`). After a VM reboot, the user must log on once over RDP and disconnect without signing out.
- Word through COM in the VM's session 0 needs `C:\Windows\System32\config\systemprofile\Desktop` (and the SysWOW64 one) to open files. `ExportAsFixedFormat` and `SaveAs2` still hang there; `Save` works. Create the folders for a check and remove them after.
- A failed or cancelled Linux CI job can leave its container and its work volume in the home server's CI Docker (`<ci-docker>`, the Linux runner's Docker-in-Docker container; `docker ps` on the home server names it, see the fleet inventory): on 2026-12-07, two jobs from 2026-12-04 still held 29 GB. Their volumes are mounted at `/workspace/<owner>/<repo>`.
