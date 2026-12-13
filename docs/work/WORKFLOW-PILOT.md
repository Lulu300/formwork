# Role guidance pilot

The original root remains authoritative until the discovery test and parity review. The only CLAUDE instruction stays `@AGENTS.md`. A tool result alone never establishes parity.

## Safeguard map

Each row identifies who still has to exercise judgment, including where a command supplies evidence. The root below refers to the proposed short instructions. Use the [author](roles/implementer.md), [verifier](roles/verifier.md) and [coordinator](roles/coordinator.md) pages by role.

| Original obligation | Destination and test of preservation |
|---|---|
| Product and references, language | Root and role links. Address the user in French. Write agent mail, reports, briefs, docs, comments, commits and code in English. Locate scope in the brief, cited sections through the SPEC index and only cited pitfall IDs. |
| Principles 1–4 | Root and author code review rules. Verifier checks simplicity, proven crates, readability, search and reuse, and dead functions, imports, files and commented code after refactoring. |
| Principles 5–7 | Author code review rules, also required of verifier. Public docs, purpose comments, same-commit updates, substantive tests for each pitfall, main public paths and fixes, shared setup and fixtures, tempfile and existing test binary. Metadata checks targets including the two exceptions. Clippy alone cannot judge coverage. |
| Principles 8–9 | Root. Verifier checks every drop and fallback for a warning with the pitfall ID. Reject runtime network except the switchable §14 app update check. |
| Private files | Root and trusted scope check. Synthetic fixtures only. Keep real samples local and out of Git, code, tests, docs and commits. Review contents even on allowed paths. |
| Done means | Author formats. Both roles use [FW](FW.md#package-run) for strict locked Clippy, tests, formatting check, tooling and affected CLI and app suites. Verify every acceptance item, including additional checks. Review actual executions and skips. Reports to named files, ≤15 lines with changes, results, open points and cleanup. |
| Work packages | Root, author and PLAN flow. Ask on ambiguity, scope expansion or contract changes. One branch and worktree per package. Use scoped imperative commits. Check original Owns through history and working state. Coordinator approves WP-00 changes and checks dependency integration, overlap and narrower prose. |
| Context limits | Root and author. Requested visual checks only, resize with `sips -Z 1000`. After four minutes waiting on CI, Mac runner or Word VM report outstanding checks and stop. If too large stop at a clean commit with remaining work and traps. |
| Briefs and decisions | Coordinator writes one-page briefs with sections, IDs, dated verbatim decisions and splits oversized work. Independent verifier checks the quotes and behavior. |
| Dispatch and review | Coordinator and [PLAN models](PLAN.md#models). Explicit model on each spawn, Opus by designation, otherwise Sonnet, fresh Sonnet Mac verifiers, documented Astra exception. Review only the relevant diff, checks and criteria without author chat. Two FIX rounds trigger user escalation. |
| Merge | Coordinator keeps main edits to briefs, docs and STATUS. Even a one-line code or test fix needs its own branch and Mac PASS. Review conflicts and any changed tip. Repeat explicit native app checks on main after each app merge. Dispatch Windows lint after each Rust wave. |
| Gate and release | Coordinator enforces quiet release measurements, load and repeats above core count. Separate integration and contract review, user approval per phase, no implied release authorization. Keep platform, corpus, manual and packaging obligations. Update docs and next packages in STATUS, clean up, request a new session and stop. |
| Disk ownership and placement | Root, code review rules and coordinator. Prefix external resources including Docker images, containers, volumes, networks, temp folders and artifacts. Session scratch or self-cleaning directories, test tempfile, worktree target only, CI sccache exception with Mac and Windows caps. |
| Disposal | Each role clears its own disposable work and reports removals plus retained paths and sizes. Preserve evidence until collected. Coordinator finishes merged worktree, target, local and remote branch cleanup, main cargo clean, obsolete artifacts and project jobs and volumes in CI Docker. Protect user installs and profiles, samples, shared caches and unrelated jobs. |

## Activation and recovery

The root size, routine reading reduction and warm scope latency are tuning targets. Every safeguard above is mandatory. Missing parity keeps the original instructions and requires FIX. Activate only in a final root-only commit. For regression follow [manual recovery](FW.md#manual-recovery) with the full checks.
