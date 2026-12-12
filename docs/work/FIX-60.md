# FIX-60: the no-language highlight test is flaky (Sonnet)

Goal: `highlighting_without_a_language_loads_no_syntaxes` (FIX-58) passes on every run, without losing what it proves.

Read:
- AGENTS.md (Done means, principle 7: tests fast and light);
- `crates/docx/src/write/code.rs`: the `LOADS` counter, `release_syntaxes`, the shared syntax cache, and the test.

Owns: `crates/docx/src/write/code.rs`.

## The failure

The WP-134 verifier saw the test fail once in a full `cargo test`, then pass four times. Likely cause: the last assertion (`LOADS` grows after highlighting with "rust") races with other tests. Between `release_syntaxes()` and the "rust" call, another test thread can fill the shared cache, so this thread finds it loaded and its own counter does not grow. Confirm the cause before fixing.

## Deliver

- A deterministic test that still proves that highlighting with no language loads no syntaxes. Keep the "a language does load" half only if it can be made race-free without slowing the suite or adding a global lock to production code.

## Acceptance

- "Done means" passes.
- `cargo test -p formwork-docx --lib` passes 30 times in a row while another `cargo test -p formwork-docx` runs at the same time (give the command you used).
- Branch `fix/60-highlight-test` from `main`, worktree `../md2docx-fix60`. Report in at most 10 lines to the file the coordinator names. Keep the worktree for the verifier; clean up anything else.
