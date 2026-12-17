# CHECK-195 — 4.14.0 installs on Windows and Linux, 4.7 settings in Word (Sonnet)

Install the 4.14.0 packages as `docs/RELEASE.md` step 5 asks, on Windows and Linux. The release evidence needs one install record for each package. Also run the step 3 "Word on Windows, 4.7 settings" checks, which CHECK-193 left out. Release source: `7e28a1ab8b6d6fd927ff8e60ff23a405e0139c23`. Packages: the artifacts of run 3884 (`formwork-windows-package`) and run 3885 (Linux). Download them on the Mac through the Forgejo API (token in the keychain, `formwork-forgejo-api`, never printed). Copy them to the machines with `scp`. A parallel package, CHECK-196, does the Mac side. Do not touch the Mac's own Formwork, Word or apps.

## Owns and dependencies

```json
{
  "id": "CHECK-195",
  "branch": "check/195-installs-windows-linux",
  "dependsOn": ["CHECK-193"],
  "spec": ["§11", "§14", "§15"],
  "pitfalls": ["ENC-06", "MER-01", "MTH-01", "LAY-07", "TPL-41"],
  "owns": ["docs/work/CHECK-195-report.md"]
}
```

## User decisions

- 2026-12-16: "Pourquoi tu exclues encore des tâches qui sont dans les tâches non? Faudrait pas en profiter pour tout faire, pour une bonne fois pour toutes, ne plus rien avoir à faire sur l'application, parce que ça fait plusieurs fois qu'en démarrant une phase, je demande à faire tous les points qui sont ouverts Et il y en a toujours qui sont mis de côté."

## Acceptance

1. **Windows, step 5** (`ssh vm-windows`, `pwsh`). Use a local account that never had Formwork: create a standard user named `formwork-clean`. Generate its password into a file only the agent account can read, and never print it. Drive the account through scheduled tasks that run as that user. Delete the account and its profile at the end. If such an account cannot run the GUI checks, use the agent account after you show it has no Formwork leftovers (CHECK-193 observation 2: the NSIS registry key, `%LOCALAPPDATA%\Formwork`, the `PATH` entry), and say so. Check every bullet of RELEASE.md step 5 "Windows":
   - `PATH` and `--version`;
   - the app from the Start menu converts a Markdown file with a formula and a Mermaid diagram to DOCX and back, in the logged-on session through a scheduled task, as CHECK-193 did;
   - Installed apps lists the new version, and a reinstall leaves one `PATH` entry;
   - uninstall removes and keeps what the step says;
   - the update path from 4.13.0 (`/S`, then the new setup with `/P /UPDATE`);
   - upgrades over 3.0.4, 4.0.4, 4.1.1, 4.2.0 and 4.3.0, using setup files from the project's public GitHub releases, downloaded into a `formwork-` folder: one `PATH` entry, the new version, and their profiles still listed and converting.
2. **Word on Windows, 4.7 settings** (RELEASE.md step 3, the five bullets: pictures and tables, body text, heading numbering, captions in English and French, template texts and a copied template). Use the 4.14.0 CLI, Word through COM with `DisplayAlerts` on and a timeout on every open, and synthetic files in a temporary `FORMWORK_HOME`. Read each value by property.
3. **Linux, step 5**, in Docker on `vm-agents`. Name containers and images `formwork-c195-…`. Never use `--privileged`. Remove the containers and images at the end. Show the app windows with Xvfb in the container, and prove a window by its title (`xdotool` or `xwininfo`). Check every bullet of RELEASE.md step 5 "Linux":
   - the `.deb` on Ubuntu 22.04 and on Debian 12: install, `--version`, the app opens, Markdown to DOCX and back, `apt remove` removes `/usr/bin/formwork`;
   - the `.tar.gz` CLI on its own;
   - the AppImage on Debian 13 and Ubuntu 24.04 without `libfuse2`: the app opens, and a link named `formwork` on the `PATH` answers `--version` and converts;
   - upgrades over the 3.0.4, 4.0.4, 4.1.1, 4.2.0 and 4.3.0 `.deb` files from the public GitHub releases: the new version, and the old profiles listed and converting.
   - The `.deb` and AppImage update path (dev.1 to dev.2): CHECK-129 ran it on 2026-12-11. Compare the updater and Linux packaging files between CHECK-129's base and the release source with `git log`. If they changed, run it as RELEASE.md describes, with a throwaway key; if not, say so and cite CHECK-129.
4. For each installed file (`Formwork-4.14.0-windows-x64-setup.exe`, `formwork_4.14.0_amd64.deb`, `Formwork-4.14.0-linux-x86_64.AppImage`, `formwork-4.14.0-linux-x64.tar.gz`), record its `shasum -a 256` and show it equals the artifact's.
5. Write `docs/work/CHECK-195-report.md`:
   - a table (check, OS, result, evidence);
   - one line per package in the form "install record: pass or fail, sha256, what was checked", which the coordinator copies into the release evidence;
   - at most 15 lines of observations;
   - product bugs with steps to reproduce, not fixed.

   Remove the VM installs and account, the containers, the downloads and the temporary folders. Report retained sizes. Commit on the branch and do not push.

Out of scope: tagging, publishing, any product change, the Mac, and `samples/`.
