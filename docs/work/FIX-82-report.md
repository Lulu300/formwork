# FIX-82 report

- Changes: `phaseOf(base)` in scope.mjs reads the phase file from the base, or from committed HEAD if the base lacks it (missing or malformed at both fails closed). `verify` and `gate` use it. Briefs, ownership and package plans still come from the base.
- Integrated run accepts main or a detached HEAD; the result JSON records `branch` (null when detached) and the tip SHA. Package runs still need the assigned branch.
- Tests: two new synthetic-repo tests in evidence.test.mjs (old base on main and detached, gate, package at old base, feature branch, missing phase file, detached package). `node --test scripts/fw/*.test.mjs`: 53 pass.
- FW.md updated (phase file paragraph, Verification paragraph).
- Evidence: `fw check` ok before and after, also from the base archive. Full `fw verify FIX-82` from the base archive (3 threads): complete, 513 s, cargo 1906 passed/0 failed/9 unavailable, tooling 53 passed.
- Open: none. Cleanup: archive and scratch removed. Retained: worktree target/ and /tmp/formwork-fix82-evidence (JSON, txt).

## Independent review

# FIX-82 review: PASS

Base d380f09dcb60d269becbd5d054820997989442ad, tip 3fc6a9d0572642ea1aa77750d7c477857af575cb, tree e400a756594e160441c63d0c762d22112c5a99f3. Clean worktree on fix/82-fw-limits. Load average 12-17 on the shared machine.

## Evidence
- Diff read first: scope.mjs, evidence.mjs, evidence.test.mjs, FW.md only (all inside Owns).
- `node --test scripts/fw/*.test.mjs` on the candidate: 53 pass, 0 fail, 0 skipped.
- `./fw context` and `./fw check FIX-82 --base <base>` from the candidate and from the base archive: "scope OK (4 changed paths)", identical context output.
- `fw verify FIX-82` from the base archive, CARGO_BUILD_JOBS=3 and RUST_TEST_THREADS=3: complete in 213.7 s. cargo 1906 passed, 0 failed, 0 ignored, 9 unavailable. tooling 53 passed. Selection rust+tooling. Files in this folder: FIX-82.json, .txt, .log, verify.out.
- Scripts suite not run: fw did not select it, the brief does not require it, and no workflow or shell file changed.
- The package JSON has no `branch` field because the base archive runs the old evidence.mjs. That is expected, not a defect.

## Acceptance
1. scope.mjs phaseOf: reads the phase file from the base when `ls-tree` finds it there. Otherwise it reads it from HEAD. A malformed file at the base is not overridden. A missing file at both fails closed (`cat-file` throws). verify and gate use it. Briefs, ownership and plan() still read the base (`read` is bound to the base). Tests: "integrated run reads the phase from HEAD for a base that predates it", "...still fails closed without a phase file...".
2. evidence.mjs: the integrated run accepts main or a detached HEAD. A feature branch is refused ("on main or a detached checkout" test). Result JSON records `branch` (null when detached) and tip (asserted in the test). Package runs still go through assignment(), which requires the assigned branch (scope.mjs:65-71, unchanged). The detached package case is tested.
3. Two synthetic-repo tests, unchanged fail-closed paths covered, FW.md updated in two places and consistent with the code.

## Non-blocking notes
- evidence.test.mjs: the two package-failure assertions are loose regexes (`/Missing or malformed|Unknown package/`, `/assigned worktree|clean/`). They pass, but they would accept several unrelated causes. The scope.mjs branch check is unchanged and covered by earlier tests.
- Hand test on a throwaway repo: skipped. The new tests already build synthetic repos with the old base on main and detached, and I judged them adequate.

No FIX findings. Temporary archive and scratch removed.
