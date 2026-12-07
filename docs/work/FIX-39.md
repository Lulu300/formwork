# FIX-39: app memory after WP-100 (Opus)

Goal: bring the WP-100 cache setting to Linux and Windows, and release the WebKit memory still held after a visit of every screen.

Read:
- AGENTS.md, including Disk hygiene;
- SPEC §15 (`docs/spec/README.md`, the app memory paragraph) and `docs/spec/app.md` for what each screen shows;
- `docs/work/WP-100.md` and the WP-100 row of `docs/work/archive/STATUS-history.md`;
- `app/src-tauri/src/webkit.rs`, `app/src-tauri/src/lib.rs` (`setup`), `scripts/app-memory.sh`;
- `app/src/lib/screens/SettingsScreen.svelte` and the settings sections, and where the font list is loaded.

Owns:
- `app/src/**` and `app/src-tauri/src/**`, with their tests;
- `app/src-tauri/Cargo.toml` (owning it includes `Cargo.lock`), only if a platform crate is needed for item 1;
- the app memory paragraph of SPEC §15 in `docs/spec/README.md`.

## Deliver

1. **The same cache setting on Linux and Windows.**
   - Linux: WebKitGTK has a public cache model (`webkit_web_context_set_cache_model`, `WEBKIT_CACHE_MODEL_DOCUMENT_VIEWER`). Reach it through `with_webview` and the `webkit2gtk` crate Tauri already depends on, if it is in the tree; do not add a heavy crate.
   - Windows: set the WebView2 memory usage target level to low (`ICoreWebView2_19::SetMemoryUsageTargetLevel`) when the window is hidden or minimized, and back to normal when shown, if that is what the API is for; read its documentation first and say what you chose. Use the `webview2-com` crate Tauri already depends on.
   - Each call is skipped quietly when the platform lacks it, as the macOS one is.
   - Rename or split `webkit.rs` so its name and doc comment match what it holds.
2. **`keep_drawing` safety.** It sends a private selector without checking it exists. Check with `respondsToSelector:` first, and skip it when missing.
3. **The ~20 MB WebKit still held after browsing.**
   - Settings sections stay mounted once shown. Unmount the sections that are hidden, if reopening one stays fast (time it).
   - The font list stays loaded after the font picker closes. Release it when no screen needs it, and load it again on demand.
   - Measure with `scripts/app-memory.sh --tour convert,profiles,settings`, at least 3 runs before and after, idle and after the tour, WebContent separately.
4. Update the SPEC §15 paragraph with the new figures and the Linux and Windows settings.

## Checks on Linux and Windows

- The Rust must build on both. Push your branch and say so in the report: the coordinator runs the Windows `lint` job and the Linux CI.
- Measuring there is not required. If you can run the app on the Windows VM in a desktop session, do; else say it was not measured.

## Tests

- vitest for the font list release and the Settings unmount, in the existing test files.
- `cargo test -p formwork-app` for any Rust change.

## Acceptance

- "Done means" passes, with `cargo test -p formwork-app`, `cd app && npm run check` and vitest.
- Idle stays under 100 MB on the Mac; the after-tour figure goes down, with numbers.
- No visual change and no screen slower to reopen (timings).
- Never touch `/Applications/Formwork.app`, `/usr/local/bin/formwork` or the real Formwork folder. Use a temporary `FORMWORK_HOME`; build previews with `--pdf-engine libreoffice` or a theme only, since `auto` starts the user's Word.
- Never start Word on the Mac. Never take over the screen: the app runs in the background (`open -g -n`), as `app-memory.sh` does.
- A `tauri build` bundle lacks the CLI: copy `target/release/formwork` into `Contents/MacOS/formwork`.
- Branch `fix/39-app-memory` from `main`, in `../md2docx-fix39`.
- Report in at most 15 lines plus the memory table, with the changelog lines and what you cleaned up.
