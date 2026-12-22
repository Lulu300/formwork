# Implementer

Start from an up-to-date `origin/main`. If the task outgrows the issue, stop at a clean commit and report what remains and any traps.

## Code and tests

- Document every public item. Comments explain purpose; inline comments only clarify what the code cannot say. Update comments and docs in the commit that changes the code.
- After a refactor, look for unused functions, imports and files, and for commented-out code.
- Test each pitfall ID, the main public paths and every fixed bug. Skip trivial tests. Share setup and fixtures, use `tempfile` and keep tests fast.
- Add Rust integration tests to the crate's `tests/all/main.rs`, never as a new test binary.
- A new pitfall ID needs [evidence](../checks.md#pitfall-evidence).

## Before the review

- Run `cargo fmt --all`, Clippy and the affected tests. The [checks page](../checks.md) tells how to run one suite.
- Commit as `<scope>: <imperative summary>`.
- Push the branch and open the pull request from its template, unless the coordinator does it. When you open it, change the issue's label to `state/review`. The pull request is the report: result per acceptance criterion with its evidence, open points, and what you removed or kept on the machine, with sizes. Keep it to about 15 lines.
- Answer a FIX with new commits, then ask for the review again.
- Leave the worktree to the coordinator.
