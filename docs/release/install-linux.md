# Release §5: install on Linux

On an Ubuntu 22.04 or Debian 12 machine that never had Formwork, run `sudo apt install ./formwork_<version>_amd64.deb`.

## After the install

- `formwork --version` prints `formwork <version>`.
- Formwork opens from the application menu and converts a Markdown file to DOCX and back.
- The `.tar.gz` holds a `formwork` that runs on its own.
- The AppImage, made executable, opens the app on Debian 13 or Ubuntu 24.04 without `libfuse2`. A link to it named `formwork` on the `PATH` answers `formwork --version` and converts a file.
- `sudo apt remove formwork` removes `/usr/bin/formwork`.
- Installed over `formwork_3.0.4_amd64.deb`, `4.0.4`, `4.1.1`, `4.2.0` and `4.3.0`, `formwork --version` prints the new version, and the old profiles are still listed and convert.

## Update path

A person runs it. Make two debug builds, `<version>-dev.1` and `.2`, with `FORMWORK_UPDATE_ENDPOINT`, a throwaway key and a local `latest.json`, as for the [macOS root-owned app](install-macos.md#update-of-an-app-that-belongs-to-root), with `--bundles deb,appimage` and each file signed. In `latest.json`, `linux-x86_64-deb` and `linux-x86_64` name the dev.2 `.deb`, and `linux-x86_64-appimage` the dev.2 AppImage.

- With dev.1 installed from its `.deb`, "Install and restart" asks for the administrator password (`pkexec`) and the app opens again as dev.2.
- dev.1's AppImage replaces its own file with the dev.2 AppImage without a password and opens again.

## Windows on a machine without a screen

On `vm-agents`:

- Start the app under `Xvfb` with `GDK_BACKEND=x11`: GTK picks Wayland when its socket exists.
- Run an AppImage from its `--appimage-extract` folder, through `AppRun`.
- `FORMWORK_TOUR=show:<screen>` opens a screen. The machine has no capture tool: capture the X root window with a small Python `ctypes` script.
- An `app-state.json` of `{"last_version":"<previous version>"}` shows the "updated" window at the first start, and not at the second.
- A new font is picked up for ONLYOFFICE with `Xvfb` and no `xvfb-run`, and the CLI uses the `font_folders` of `config.json`.
