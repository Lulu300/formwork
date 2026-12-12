# FIX-64: two load-sensitive tests (Sonnet)

Goal: the two tests that failed once under heavy load pass at any load, and still prove what they prove.

Read:
- AGENTS.md (Done means, principle 7, `docs/work/V4.11.md` point 7; Disk hygiene);
- `crates/ops/src/diagram.rs`: `a_helper_that_does_not_exit_after_its_results_is_stopped` and `helper::TIME_TO_EXIT`;
- `crates/cli/tests/all/cli.rs`: `theme_previews_and_page_come_from_the_cache_without_a_helper` and where its 60 s limit comes from.

Owns: those two tests, their shared test helpers, and the time limits they read if a limit belongs in a test-only setting.

## User decisions

- 2026-12-12, approving the phase: "Dis-moi, peux-tu lancer la nouvelle phase? Je veux qu'on prenne tous les points qui sont encore dans les sujets ouverts, s'il te plaît"
- Memory `tests-fast-and-light`: tests stay fast and light, without losing coverage.

## Deliver

1. For each test, find what makes it depend on load (a wall-clock bound, a time limit inside the code under test) and remove that dependence: assert the behaviour (the helper was stopped; the cache hit ran no helper) rather than an elapsed time, or give the time limit a test-only value with a wide margin. Do not slow the tests down.
2. Show it: run each test under load (e.g. `cargo test` of the whole workspace in parallel with itself, or `stress`-like busy loops on every core, stopped after) and give the load average and the result.

## Acceptance

- "Done means" passes.
- Each test passes alone and under a load above the number of cores (give the load average); neither is slower alone than before (give both times).
- Branch `fix/64-load-tests` from `main`, worktree `../md2docx-fix64`. Report in at most 15 lines to the file the coordinator names. Keep the worktree for the verifier; clean up anything else (stop every load process you started).

Out of scope: other tests.
