# FIX-57: the Linux app build and a racy cache test (Sonnet)

Goal: the 4.9.0 release runs build and test again on Linux and macOS. Both failures come from the app memory work (FIX-55, FIX-56), merged without a Linux app build.

Read: AGENTS.md (Done means, Disk hygiene); `docs/work/STATUS.md`, rows FIX-55 and FIX-56; the two files below. No SPEC section or pitfall applies.

Owns: `app/src-tauri/src/webview/webkitgtk.rs`, `crates/docx/src/write/code.rs` (its tests), and the test lock or helper they need elsewhere in `crates/docx/src` if any.

## The failures (release runs on `wp/130-release-4-9` d6271437)

1. **Linux app does not compile** (linux.yml 3443, jobs `app` and `package`), from 895cba25 (FIX-55):
   ```
   error[E0308]: mismatched types
     --> app/src-tauri/src/webview/webkitgtk.rs:15:54
   15 |         if let Some(settings) = WebViewExt::settings(view) {
      |                                                      ^^^^ expected `&_`, found `WebView`
   help: consider borrowing here: WebViewExt::settings(&view)
   ```
   `ci.yml` does not build `formwork-app`, and `linux.yml`'s `app` job runs only on pull requests and manual runs, so `main` never built it on Linux.
2. **Racy test** (macos.yml 3442, job `macos`; it passed on Linux and Windows): `write::code::tests::the_web_page_and_the_docx_share_one_set_of_syntaxes_and_themes` panicked at `crates/docx/src/write/code.rs:172` on `assert!(SYNTAXES.lock()...is_none())`. Its `TEST_LOCK` only serializes the two tests in `code.rs`; other `formwork-docx` lib tests that highlight code fill the global `SYNTAXES` cache at the same time.

## Deliver

1. Fix the borrow in `webkitgtk.rs`.
2. Make the cache test deterministic while it still checks what it means to check: syntaxes and themes are shared, `release_syntaxes` drops the syntaxes, and highlighting without a language does not load them again. Do not assert on a global that other tests in the same binary can fill: for example, check the no-language path without reading the global, or serialize every test that touches the cache. Pick the simplest one.
3. Prove the Linux build: push the branch and dispatch `linux.yml` on it (`POST /repos/Lulu300/formwork/actions/workflows/linux.yml/dispatches` with `{"ref":"fix/57-linux-app-build","inputs":{"release":"false"}}`; the Forgejo API token is in the keychain item `formwork-forgejo-api`, never print it). The `app` job must pass; `package` passing is a bonus. Wait at most 4 minutes at a time and report the run number if it is still running.
4. Run the `formwork-docx` lib tests 20 times in a row (`cargo test -p formwork-docx --lib`): no failure.

## Acceptance

- "Done means" passes, with `cargo clippy -p formwork-app --all-targets -- -D warnings` and `cargo test -p formwork-app`.
- linux.yml `app` job green on the branch (run number in the report).
- Branch `fix/57-linux-app-build` from `main`, in `../md2docx-fix57`. Report in at most 15 lines. Keep the worktree for the verifier; clean up anything else.
