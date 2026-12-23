# Machines

How to use the runners, the test machines and the tokens. The fleet inventory, outside this repository, says how to reach each machine. [CI](ci.md#ci-machines) covers the CI image and sccache.

## Tokens and keys

Read a keychain item with `security find-generic-password -s <name> -w` and never print its value.

| Keychain item | Use |
|---|---|
| `formwork-forgejo-api` | Forgejo API: issues, pull requests, workflow dispatch, artifacts |
| `formwork-github-mirror` | Push mirror to GitHub, also stored in the mirror's settings. Contents read and write on this repository. Renew it before 2027-12-08 |
| `formwork-updater-key`, `formwork-updater-key-password` | Backup of the [update signing key](release/signing-key.md) |

The GitHub repository is public and receives every push. The Bitwarden SSH agent holds the user's SSH key and asks the user to approve its first use after a restart. When SSH to Forgejo fails with "agent refused operation", ask the user to approve it, or push over HTTPS with the API token in an `Authorization` header.

## Runners

- **Mac.** The user's laptop. Start its runner when a macOS job is ready and stop it afterwards. A job may last 90 minutes, a limit in the runner's `config.yml` shared with other projects. Start the `package` job on a calm Mac: under a load of 50 to 90, its first cargo call took 41 minutes. It uses almost no network until it uploads its files at the end, 185 MB in about 4 minutes on tethering: check for packet loss before you start it, and publish the release from `vm-agents` when the link is poor.
- **Linux.** Its jobs run in a Docker-in-Docker container on the home server. A failed or cancelled job can leave its container and a volume of several GB there. Find the CI container with `docker ps` on the home server. Inside it, remove only containers and volumes whose mount is `/workspace/<owner>/formwork`.
- **Windows.** A virtual machine on the same home server.

## Word on the Windows VM

Word LTSC 2024 is licensed there.

- PDF export needs an interactive session. Start it from a scheduled task with an interactive token (`-LogonType Interactive`) in the user's disconnected session. After a restart of the VM, the user must log on once over RDP, then disconnect without signing out.
- Word through COM in session 0 opens files only when the folder `C:\Windows\System32\config\systemprofile\Desktop` exists, and the same one under `SysWOW64`. Create them for the check and remove them after it. `Save` works there; `ExportAsFixedFormat` and `SaveAs2` hang.

## Other office editors

| Machine | ONLYOFFICE 10.0.0 | Euro-Office 9.3.8 |
|---|---|---|
| Mac | `/Applications/ONLYOFFICE.app` | `/Applications/Nextcloud Office.app` |
| Windows VM | winget `ONLYOFFICE.DesktopEditors` | `C:\Program Files\Euro-Office` |
| `vm-agents` | `~/.local/opt/onlyoffice` | `~/.local/opt/euro-office` |

- On `vm-agents`, set `LD_LIBRARY_PATH` to the application's folder, `DISPLAY=:0`, and `XAUTHORITY` to `/run/user/<uid>/.mutter-Xwaylandauth.*`. Euro-Office also needs `~/.local/opt/euro-office-libs` in `LD_LIBRARY_PATH`.
- On the Windows VM, start an editor from a scheduled task, as for Word.
- On the Mac, the static Inter 4.1 fonts in `~/Library/Fonts` let ONLYOFFICE print bold. Keep them.
- A LibreOffice save of a marked template hides every content control (`w15:appearance hidden`, TPL-27). Formwork does not change the controls of other tools.
