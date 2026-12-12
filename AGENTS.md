# AGENTS.md

Formwork converts Markdown to Office documents that follow company templates. What to build: `docs/spec/` (start with its README). Conversion traps: `docs/pitfalls/`. How work is split: `docs/work/PLAN.md`.

## Language

- Chat with the user: French.
- Everything else: English. This covers code, comments, docs, briefs, commit messages and messages between agents.

## Principles

1. Pick the simplest solution that works. Prefer a proven crate over custom code.
2. Readability first. Keep code short, but when short and readable conflict, choose readable.
3. Before writing a function, search for an existing one. Never duplicate logic: extract it and call it from each place.
4. Leave no dead code: no unused functions, imports, files or commented-out code. Check this after every refactor.
5. Comments state the purpose of the code, not how it works. Every public item gets a doc comment. Add inline comments only where the intent is not obvious.
6. When you change code, update its comments and docs in the same commit.
7. Test what matters: each pitfall ID, the main paths of each public function, and each fixed bug. Do not test trivial code. Keep tests fast and light: add tests to the crate's existing test binary, not a new `tests/*.rs` file, and share setup and fixtures.
8. Never lose content silently. Every drop or fallback emits a warning with its pitfall ID.
9. No network calls at runtime. The one exception is the app's update check (SPEC §14, Updates), which the user can turn off; nothing else may call the network.

## Done means

```sh
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
cd app && npm run check        # only if app/ changed
```

- All four commands pass.
- Every acceptance criterion of your brief is met.
- You changed only the paths your brief lists under "Owns". To change anything else, ask the coordinator first.
- Your report has at most 15 lines: what changed, test results, open points, and what you cleaned up (see Disk hygiene).

## Work packages

- Your brief is `docs/work/WP-xx.md`. If it is unclear, ask. Do not guess.
- One work package = one branch `wp/xx-<slug>`, in its own git worktree.
- Public types and function signatures defined in WP-00 are contracts. Change them only with the coordinator's approval.
- Commit messages: `<scope>: <imperative summary>`, e.g. `docx: restart numbering for each list`.

## Context budget

Your whole context is re-read at every step, so keep it small.

- Read only the spec sections and pitfall categories your brief cites. `docs/spec/README.md` says which file holds each §; pitfall `TPL-07` is in `docs/pitfalls/TPL.md`.
- Take screenshots only for a visual check your brief asks for, and resize them first (`sips -Z 1000`).
- Do not wait more than 4 minutes for CI, the Mac runner or the Word VM. Report what is left to check, then stop.
- If the work turns out larger than the brief, stop at a clean commit. Your report then says what is done, what is left and what traps you found.

Coordinator:

- A brief fits on one page and names the SPEC sections and pitfall IDs to read. Split larger work into WP-xxa, WP-xxb.
- Pass the model on every spawn: `opus` for WPs marked Opus in `PLAN.md`, `sonnet` for all others and for verifiers.
- A verifier runs "Done means", reads the diff and checks the acceptance criteria. It does not re-explore the code.
- A brief that builds on a user decision quotes it word for word, with its date, under "User decisions". The verifier checks the result against that section.
- The coordinator commits only briefs, docs and `STATUS.md` on `main`. Code and tests go through a WP or FIX branch and a verifier, even for a one-line fix.
- After merging a package that touches `app/`, run `cargo clippy -p formwork-app --all-targets -- -D warnings` and `cargo test -p formwork-app` on `main`: the workspace default members leave the app out, so a cross-package break there passes the plain `cargo clippy`.
- Verifiers run on the Mac only. After each wave of merges that touches Rust, dispatch the Windows lint (`windows.yml`, `jobs: lint`), so that Windows-only breakage shows before the release.
- Timings and memory figures for a release come from a quiet machine. Note the load average with them, and measure again when it is above the number of cores.
- One coordinator session covers one phase. When the phase ends (gate or release):
  - bring the repository docs up to date: `STATUS.md` names the next phase and its packages, so a new session can start it from the docs alone;
  - clean up (see Disk hygiene);
  - end with an explicit message telling the user to start a new session for the next phase;
  - never start the next phase in the same session.

## Disk hygiene

These rules cover this project only. Agents must clean up after themselves so that the user's disk does not fill up.

- **Name what you create.** Anything you create outside the repo starts with `formwork-`:
  - Docker images, containers, volumes and networks;
  - temporary folders (`mktemp -d -t formwork-XXXX`);
  - CI artifacts.

  Never touch a resource without this prefix: it belongs to another project.
- **Keep temporary files in known places.**
  - Use your session scratchpad, or a `mktemp` folder that the script removes on exit (`trap 'rm -rf "$work"' EXIT`).
  - Tests use `tempfile`.
  - Build in the `target/` of your own worktree, never in an extra `CARGO_TARGET_DIR`. Each crate has one integration test binary (`tests/all/main.rs`), so `target/` stays small.
  - The one exception is the CI sccache on the Mac and Windows runners: its default folder, capped at 10 GB (Mac) and 20 GB (Windows).
- **Clean up when your task ends**, whether it is a work package, a verification or a check. Remove what you created and no longer need:
  - your worktree, with its `target/`;
  - merged branches, local and remote;
  - copies, downloads and unpacked archives;
  - Docker resources;
  - test installs.
- **Report it.** Your report lists what you removed and what you kept, with the path and size of each kept item.
- **At the end of each phase**, the coordinator:
  - runs `cargo clean` in the main checkout;
  - deletes CI artifacts that are no longer needed;
  - removes merged worktrees and branches;
  - removes Formwork job containers and volumes left in the home server's CI Docker (`<ci-docker>`: the Docker-in-Docker container of the Linux runner; `docker ps` on the home server names it, see the fleet inventory for access). A failed or cancelled job can leave them; their volumes are mounted at `/workspace/<owner>/<repo>`.
- **Never delete:**
  - the user's installs and profiles (`/Applications/Formwork.app`, `/usr/local/bin/formwork`, the Formwork config folder);
  - `samples/`;
  - shared caches (`~/.cargo`, npm);
  - anything that belongs to another project, such as other jobs' folders on the Mac CI runner.

## Private files

`samples/` holds real company files. Never commit them. Never copy their content into code, tests, docs or commits. Test fixtures are synthetic.
