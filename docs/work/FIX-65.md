# FIX-65: Linux app clippy red on main after wave 1 (Sonnet)

Goal: the `app` job of `ci.yml` (`cargo clippy -p formwork-app --all-targets -- -D warnings` on Linux) passes again on `main`.

Read:
- AGENTS.md (Done means, principles 4 and 5; Disk hygiene);
- `.forgejo/workflows/ci.yml`, job `app` (lines ~85-100);
- `git log --oneline 37580d2b..main`: wave 1 merged WP-142, WP-143 (`app/src-tauri/src/watch.rs`, `watch_windows.rs`, `#[cfg]` code), WP-144, WP-145 (`app/src-tauri/src/settings.rs`), FIX-63, FIX-64. CI run #1136 (`76a0ceb2`) failed the `app` job; macOS clippy passes.

Owns: the `app/src-tauri/src/` lines the Linux error points at, and any test they need.

## User decisions

- 2026-12-12, approving the phase: "Dis-moi, peux-tu lancer la nouvelle phase? Je veux qu'on prenne tous les points qui sont encore dans les sujets ouverts, s'il te plaît"

## Deliver

1. Reproduce on Linux: on vm-agents (`ssh vm-agents`; fleet skill), clone or fetch the repository into a `mktemp -d -t formwork-XXXX` folder, `mkdir -p app/build && touch app/build/index.html`, then the job's clippy command. Or read the run's log through the Forgejo API (never print a token).
2. Fix the cause the smallest readable way (a `cfg` on an item only one OS uses, not a blanket `allow`). Check the fix on Linux and on the Mac (`cargo clippy -p formwork-app --all-targets -- -D warnings`), and that the Windows target is not broken by it (reason from the `cfg`s; the coordinator dispatches the Windows lint).

## Acceptance

- "Done means" passes on the Mac; the job's clippy command passes on vm-agents (give the output tail).
- Branch `fix/65-linux-app-clippy` from `main`, worktree `../md2docx-fix65`. Report in at most 15 lines to the file the coordinator names. Remove the vm-agents clone; keep the Mac worktree for the verifier.
