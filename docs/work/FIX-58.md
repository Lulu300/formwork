# FIX-58: Linux app build on `main`, the no-language highlight test, two long lines (Sonnet)

Goal: `main` catches a Linux-only `formwork-app` compile error at push time, a test proves that highlighting without a language loads no syntaxes, and the FIX-53 nit is gone.

Read:
- AGENTS.md (Done means, Disk hygiene);
- `docs/work/V4.10.md` points 1, 2 and 3;
- `docs/work/FIX-57.md` (why the Linux build broke unnoticed);
- `.forgejo/workflows/ci.yml` and `linux.yml` (its `app` job: image, system packages, how it builds the front end);
- `crates/docx/src/write/code.rs` (the `SYNTAXES` cache, `release_syntaxes`, the early return for code without a language, its tests and `TEST_LOCK`);
- `app/src-tauri/src/update_note.rs`.

No SPEC section or pitfall applies.

Owns: `.forgejo/workflows/ci.yml`, `crates/docx/src/write/code.rs`, `app/src-tauri/src/update_note.rs`.

## User decisions

- 2026-12-11, approving the phase: "Dis-moi, il y a pas mal de choses qui ont été mises dans le dans des choses à faire pour la prochaine phase. Est-ce que tu peux me préparer tout pour qu'on puisse démarrer ça dès maintenant, s'il te plaît?"

## Deliver

1. **Linux app job in `ci.yml`**: on every push (and pull request) that `ci.yml` already runs on, run `cargo clippy -p formwork-app --all-targets -- -D warnings` on Linux, with the system packages `linux.yml`'s `app` job installs. Keep it cheap: no bundle, no installer, and build the front end only if `tauri::generate_context!` needs it (then the smallest build that satisfies it). Reuse what `linux.yml` does rather than copying it when the workflow syntax allows; otherwise keep the two in step with a comment naming the other. Note the job's time on a warm run.
2. **Load counter test**: a test proves that highlighting code without a language does not load the syntaxes, without reading a global that other tests in the binary can fill (FIX-57). A counter of syntax loads, visible only to tests, is the expected shape; pick the simplest one that stays deterministic.
3. **Nit**: wrap the two over-long doc comment lines in `update_note.rs`.

## Acceptance

- "Done means" passes, with `cargo clippy -p formwork-app --all-targets -- -D warnings`.
- The new `ci.yml` job is green on the branch: push it and give the run number. To show it builds the app, quote the log line where clippy checks `formwork-app`.
- `cargo test -p formwork-docx --lib` passes 20 times in a row.
- Branch `fix/58-linux-app-ci` from `main`, worktree `../md2docx-fix58`. Report in at most 15 lines to the file the coordinator names. Do not wait more than 4 minutes for CI. Keep the worktree for the verifier; clean up anything else.

Out of scope: `linux.yml`'s own triggers; the Windows and macOS workflows.
