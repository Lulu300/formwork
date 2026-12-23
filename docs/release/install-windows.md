# Release §5: install on Windows

Log in to a Windows 10 or 11 account that never had Formwork, without the Visual C++ runtime if you can. Copy the setup file there and open it. SmartScreen blocks the unsigned file: click "More info", then "Run anyway". The installer follows the Windows language (English or French).

## After the install

- A new terminal finds `formwork` in `%LOCALAPPDATA%\Formwork\bin`, and `formwork --version` prints `formwork <version>`.
- Formwork opens from the Start menu and converts a Markdown file with a formula and a Mermaid diagram to DOCX and back.
- Settings → Apps → Installed apps (Windows 11) or Apps & features (Windows 10) lists Formwork with the new version.
- Installing the same file again leaves one `Formwork\bin` entry in the user `PATH` (`[Environment]::GetEnvironmentVariable('Path', 'User')`).
- Uninstalling from there removes `%LOCALAPPDATA%\Formwork` and the `PATH` entry, and keeps `%APPDATA%\Formwork\config\profiles`.

## Update and upgrade

- **Update path.** With the previous release installed (its setup file run with `/S`), run the new setup file with the arguments the updater passes for a passive install, `/P /UPDATE` (`installMode: passive` in `tauri.conf.json`; the updater adds `/R /ARGS …` only to restart the app). Then `formwork --version` prints the new version, the user `PATH` holds one `Formwork\bin` entry, the profile folder's files are unchanged, Installed apps lists the new version and `formwork-app.exe` starts (start it with a temporary `FORMWORK_HOME`, then stop it).
- **Older releases.** Installed over Formwork 3.0.4, 4.0.4, 4.1.1, 4.2.0 and 4.3.0, the setup file leaves one `Formwork\bin` entry in the user `PATH`, `formwork --version` prints the new version, and the old profiles are still listed and convert.
- The setup file installs without a window with `/S`, and so does `uninstall.exe /S`.

## File replacement (ENC-06)

- Write-back with the Markdown open in Notepad succeeds.
- With the file held by a program that shares only reads, the conversion keeps its outputs, leaves the Markdown as it was and warns with ENC-06 (exit code 2). `version bump` stops (exit code 1), with a message that says which of the two cases it is.
- An edit made while a conversion runs is kept with ENC-06 (exit code 2), also on an SMB share (`New-SmbShare` on the VM, used as `\\localhost\<share>`). There, two conversions to one output give one success and one refusal under `fail`, and two files under `keep-both`.

## Watched folders

With the window minimized, renaming the parent of a watched pinned folder succeeds. With the window shown it may still be refused. Minimize the main window found by its class `Tauri Window` (`FindWindow` or `EnumWindows`), never through `Process.MainWindowHandle`: early in a run that returns tao's hidden event window, and minimizing it leaves the watch on.
