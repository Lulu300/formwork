# FIX-49: programs started from the AppImage get the user's environment (Opus)

Goal: every program Formwork starts from the AppImage (LibreOffice, the browser or file manager, the CLI) runs with the user's environment, not the AppImage's bundled libraries and paths.

Read:
- AGENTS.md, including Disk hygiene and Private files;
- `docs/work/STATUS.md`: "Phase 4.8.0", the WP-125 row;
- `docs/work/WP-125.md` and its report item 7 (below);
- `app/src-tauri/src/command_line.rs` (`without_appdir` and the AppImage CLI, WP-125), `crates/pdf/src/libreoffice.rs`, `crates/pdf/src/process.rs`, `crates/ops/src/diagram.rs`, the `tauri_plugin_opener` calls in `app/src-tauri/src/` (`updates.rs`, `commands.rs`) and the opener calls in `app/src/`;
- the AppRun and linuxdeploy GTK plugin hook the AppImage holds (extract the WP-125 AppImage with `--appimage-extract` in a `formwork-` temp folder): which variables they set, and whether they keep the original values.

Owns: the spawn sites above, one shared helper in the lowest crate that every spawn site already depends on (no duplicated logic: `without_appdir` moves there), the opener calls in `app/` on Linux, tests, `docs/pitfalls/` if a new ID fits, a CHANGELOG `[Unreleased]` line.

WP-125 report, item 7, word for word: "AppRun sets LD_LIBRARY_PATH, PATH, GTK_*/GIO_* to the AppImage and chdirs into it; every program the app starts inherits this. Seen: LibreOffice fails (`libssl.so.3: version OPENSSL_3.2.0 not found`). Fixed for the CLI path only. The GUI app's PDF export through LibreOffice (crates/pdf) and opening files/URLs (opener -> xdg-open) will inherit the same env."

## Deliver

1. One helper that, when `APPDIR` is set, gives a `Command` the environment the user had before AppRun: variables AppRun set to paths inside `APPDIR` are restored (from the original values when AppRun keeps them) or have those entries removed; the working folder is the user's (`OWD`) where that matters. A no-op outside an AppImage and on macOS and Windows.
2. Apply it to every external program Formwork starts: LibreOffice, the CLI the app calls (diagrams, version), and opening URLs, files and folders on Linux (if the opener plugin cannot take an environment, open through `xdg-open` with the clean environment on Linux in an AppImage only). The app's own WebKit processes keep the AppImage environment.
3. Proof on the Linux VM (the one WP-125 used; `fleet` skill), from an AppImage built from this branch: PDF export from the app window through LibreOffice, "What's new" and a folder open from the app, and a diagram conversion; each works with the system LibreOffice.

## Acceptance

- "Done means" passes; unit tests for the helper (restored, removed, untouched variables; no-op without `APPDIR`).
- No new network call. Never print a key, password or token; never write the Forgejo host into the repo.
- Do not wait more than 4 minutes for CI or the VM: report what is left. Remove test installs from the VM. Never run `docker builder prune` or any cleanup that is not limited to `formwork-` resources.
- Branch `fix/49-appimage-env` from `main` (after WP-125 is merged), in `../md2docx-fix49`. Report in at most 15 lines. Clean up per Disk hygiene.
