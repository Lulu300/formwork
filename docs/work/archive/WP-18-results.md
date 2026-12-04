# WP-18 results — Windows CI

Measured on 2026-11-04 on the Forgejo runner `windows`.

## Runner probe

The `probe` job of `.forgejo/workflows/windows.yml` (manual runs only) prints these.

| Item | Value |
|---|---|
| OS | Windows 11 Pro, NT 10.0.26300 (not activated) |
| Runner | forgejo-runner v13.2.1, host mode, user `forgejo-runner` |
| Shells | Windows PowerShell 5.1, PowerShell 7.6 (`pwsh`), `cmd`. No `bash` on `PATH` |
| `rustup`, `cargo` | `C:\tools\cargo\bin`, toolchain `stable-x86_64-pc-windows-msvc` |
| C++ linker | Visual Studio Build Tools 2026 (found by rustc, not on `PATH`) |
| `node`, `npm` | `C:\tools\fnm\aliases\default` |
| `git` | 2.56 (Git for Windows), system `core.autocrlf=true` |
| `soffice` | missing |
| Node actions | work (`actions/checkout@v4`) |

Notes on the VM setup:
- Windows PowerShell's execution policy blocks scripts, and the runner runs each step as a script. The workflow sets `PSExecutionPolicyPreference: Bypass`, which applies to the job's processes only.
- The all-users `pwsh` profile runs `fnm env`, and `fnm.exe` cannot start as `forgejo-runner` (access denied under `C:\Program Files\WinGet\Links`). Each `pwsh` step prints that error, then runs normally. Fixing the profile or the file rights on the VM would remove the noise.

## Windows job

`windows` runs on pull requests and manual runs: `cargo test --no-fail-fast`, `cargo clippy --all-targets -- -D warnings`, then in `app/` `npm ci`, `npm run check`, `npx vitest run`, then `cargo clippy -p formwork-app --all-targets -- -D warnings` and `cargo test -p formwork-app`. Steps use `pwsh`: no `bash` is on `PATH`, and `bash.exe` in System32 is WSL. Each step runs one command, so its exit code decides the step. A run takes about 20 minutes, all builds cold.

## Portability fixes

No product code changed: each failure was in tests or in the build setup.

| Failure on Windows | Cause | Fix |
|---|---|---|
| Fixture round trips (`fixtures`, `docx_round_trip`, `default_profile`): code blocks, lists, quotes, hard breaks… | Git for Windows checks text files out with CRLF (`core.autocrlf=true`); tests compare fixtures byte for byte | `.gitattributes`: `* text=auto eol=lf`. Every text file was already stored with LF, so no file changed |
| `image_placement_follows_the_manifest_and_never_overwrites` | The test compared written file paths as strings with `/`; the paths use the OS separator (the Markdown links do use `/`) | Compare as `PathBuf` |
| `committed_files_match_the_generator` | The zip crate marks entries as made on the current OS: DOS on Windows, Unix elsewhere | The template generator sets `System::Unix` |
| `formwork-app` test binary exits with `STATUS_ENTRYPOINT_NOT_FOUND` | tauri-build embeds its Windows manifest (Common Controls v6) in the app binary only; a test binary that opens a window needs it too | `build.rs` on Windows MSVC: no manifest from tauri-build, the linker embeds the same manifest (`windows-app-manifest.xml`) in every binary |
| App command tests: "not allowed. Plugin not found" | On Windows, Tauri serves the app from `http://tauri.localhost`, not `tauri://localhost`, and the ACL rejects other origins | The tests use the origin of the platform |

The profile store (SPEC §12) uses `directories`, which gives `%APPDATA%\Formwork\config` on Windows (the Roaming AppData known folder), as SPEC §12 says. No test covers it: it would write into the runner's real AppData.

## Left for later

- The LibreOffice check on Windows: `soffice` is not installed on the VM.
- Markdown with CRLF line endings converts cleanly end to end (the DOCX writer drops CR), but the Markdown model keeps CR in code blocks, so a model round trip of a CRLF file is not stable. No test covers CRLF Markdown input yet (see PITFALLS ENC-02 on line endings).
- The Windows installer (phase 10); Word on the VM (the user installs it later).
- Run time: a cache of `target/` between runs would cut the 20 minutes.
