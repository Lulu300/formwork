# WP-82a: lighter and faster tests

Goal: the same tests cover the same behaviour, but they build into fewer and smaller binaries and run faster, locally and in CI.

User decision (2026-12-05): do all the measures below. More generally, keep tests fast and light on disk while testing the same things. WP-82b (shared sccache on the CI machines) follows.

Read:
- AGENTS.md;
- the workspace `Cargo.toml` and each crate's `Cargo.toml` (`[[test]]` sections, dev-dependencies);
- `crates/*/tests/` and `app/src-tauri/tests/`: their layout and shared helpers, not each test body;
- the three workflow files in `.forgejo/workflows/`.

Owns:
- the test layout and the test helpers of every crate and the app;
- the `[[test]]` and `[profile.*]` sections of the `Cargo.toml` files;
- dependency versions and features in `Cargo.toml` and `Cargo.lock`, for item 4 only;
- the `env` blocks of the workflow files;
- in AGENTS.md: principle 7, and the "build in `target/`" line of Disk hygiene.

## Facts from the coordinator (2026-12-05)

- On the Mac, `target/` held 29 GB. Most of it was `target/debug/build/formwork-*`, with one ~60 MB executable per integration test file. There are 45 such files, and old builds pile up.
- `target/debug/incremental` holds 5.2 GB. CI never reuses it.
- `Cargo.lock` has 823 packages, and 86 crate names appear in several versions.
- Windows CI already sets `CARGO_PROFILE_DEV_DEBUG=0` and `CARGO_PROFILE_TEST_DEBUG=0`.

## Deliver

1. **One integration test binary per crate.** Move each crate's `tests/*.rs` files into modules of one test target, for example `tests/all/main.rs` with `mod cli;`, `mod torture;`. Shared helpers become one module, not copies. Keep every test name readable, so `cargo test <name>` still finds it. Before and after, count the tests that run (`cargo test 2>&1 | grep 'test result'`) and make sure no test is lost. Keep tests that need their own process (a different stack size, global state, a `harness = false` target) as separate targets, and say why.
2. **CI flags.** Every CI job sets `CARGO_INCREMENTAL=0` and builds dev and test without debug info, as Windows already does. Put this once at workflow level where the format allows it. Local builds keep their debug info.
3. **Speed.** Time each test binary before and after. For any test above 5 s, find why. Shorten it without losing what it checks, for example by sharing a setup, using a smaller fixture, or running one conversion instead of several. Leave alone the corpus tests whose length is their purpose, and say so.
4. **Dependencies.**
   - Run `cargo build --timings` and list the 10 crates that take the longest to build.
   - Turn off the default features of heavy dependencies that Formwork does not use, for example image codecs, Tokio features, or optional features of Typst and Tauri. Do this only when the tests still pass.
   - Look at `cargo tree -d`. Remove a duplicate only when it takes a version bump or a feature change of a few lines.
   - List the rest with their cause, at most 10 lines.
5. **AGENTS.md.** Add to principle 7 one sentence: "Keep tests fast and light: add tests to the crate's existing test binary, not a new `tests/*.rs` file, and share setup and fixtures."

## Acceptance

- "Done means" passes, along with `cargo test -p formwork-app`, `cd app && npm run check`, and vitest if `app/` changed.
- The same number of tests runs, or the report explains each difference.
- The report gives these figures before and after: the number of test binaries, the size of `target/debug` after a clean `cargo test`, and the wall time of `cargo test` on the Mac.
- `ci.yml` (push) and the `app` job of `linux.yml` are green on the branch. Do not dispatch `windows.yml` or the macOS jobs: the coordinator runs them.
- Hard rules:
  - never read `samples/`;
  - never touch the installed app or the real Formwork folder;
  - never start Word;
  - no window or browser tab;
  - no VMs, no `docker`, no `rustup`;
  - never write a real organization name.
- Branch `wp/82a-light-tests` from `main`, in `../md2docx-wp82a`. Report in at most 15 lines. Clean up per Disk hygiene, including `target/` of your worktree.
