# Implementer

Start clean at the assigned full base on `wp/xx-<slug>`. Follow [the trusted run](../FW.md#package-run) for `docs/work/WP-xx.md`. Stop on an assignment mismatch. Ask before guessing. If the task outgrows the brief, stop at a clean commit and report what remains and any traps.

## Code review rules

Prefer readability over brevity. After each refactor check for unused functions, imports, files and commented-out code. Document every public item. Comments explain purpose. Use inline comments only for unclear intent. Update comments and docs with code in the same commit.

Test each pitfall ID, main public paths and each fixed bug. Avoid trivial tests. Share setup and synthetic fixtures, use `tempfile` and keep tests fast. Extend the crate's existing `tests/all/main.rs` binary. Preserve the isolated ops store and PDF LibreOffice binaries. Add no new `tests/*.rs`.

## Handoff

Run `cargo fmt --all`, commit as `<scope>: <imperative summary>` and complete the trusted checks. Meet every acceptance criterion. Write the report to the assigned file with evidence and log paths. Return numbered FIX items to verification after repair. Keep the worktree and evidence needed for review. Remove your temporary copies, downloads, archives, Docker resources and test installs when done. Coordinate removal of your worktree including target and merged branches with the coordinator.
