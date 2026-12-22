# 14. Desktop app: updates

The update check is the app's only network call (§3, principle 1). The user decided its form on 2026-12-08: a notice and a button.

## Check

With `check_updates` on (the default), the app asks `https://github.com/Lulu300/formwork/releases/latest/download/latest.json` once, about 5 s after start, but not during a tour. Settings › Advanced › Formwork › "Check" asks again.

- The check at start says nothing when it fails, and never retries. After "Check", a message says that the check failed or that the version is the latest.
- A newer version (semantic versioning) shows a banner above the screens with the version, "What's new" (the release page in the browser), "Later" and "Install and restart". Nothing installs without that click.
- Each request builds its own HTTP client and drops it when done.
- Debug builds may ask another endpoint, set at build time in `FORMWORK_UPDATE_ENDPOINT`, to test an update end to end. Release builds ignore it.

## Install

The app downloads the update file, checks its signature against the public key in `tauri.conf.json` (bound to the announced version), installs it and restarts. The banner shows the download's progress (a moving bar while the size is unknown), then "Installing…", with its buttons disabled.

| System | What happens |
|---|---|
| macOS | Replaces the whole `Formwork.app`, CLI inside, so `/usr/local/bin/formwork` still leads to it. The `.pkg` installs the app as root, so macOS asks for an administrator password. A refused password leaves the old app and says so in the banner |
| Windows | The NSIS setup runs in passive mode and starts the app again |
| Linux, `.deb` | `dpkg -i` with administrator rights (`pkexec`, else a password dialog of the updater). A refused prompt leaves the old version, with the failure in the banner |
| Linux, AppImage | Replaces its own file without a password and starts again from the same path |
| Other Linux build | The banner says to download the new version, and its button opens the release page |

On Linux the bundler marks the format in the app binary. `latest.json` names a file per format: `linux-x86_64-deb`, `linux-x86_64-appimage`, and `linux-x86_64`, the `.deb`, for 4.7 apps.

## After an update

The first start of the new version brings the window to the front. When macOS keeps the user in another app, the Dock icon bounces; on Windows the taskbar button flashes. A window "Formwork has been updated to <version>" shows what is new since the version that ran before, in the interface language, and "Full changelog", which opens the release page.

- The app keeps the version that ran last in `app-state.json` in the Formwork folder. It is not in the settings, because export, import and reset change them, and older versions rewrite them without the keys they do not know.
- No version there while the folder holds files of 4.7.0 (settings, history, pinned folders or profiles) means an update from 4.7.0: the window shows this version's text.
- A first install (no folder, an empty one, or one without such files), the same version, an older one and a tour show nothing.
- The texts are one Markdown file per app language in `app/src/lib/whats-new/`, embedded in the app: a `## <version>` section per release, of at most five short lines, for the people who use the app (what they see or can now do; never crates, CI or APIs). The full CHANGELOG stays in English on the GitHub release page.
