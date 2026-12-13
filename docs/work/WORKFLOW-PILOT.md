# Role guidance pilot

The original root governed the pilot through discovery and clarification. The only CLAUDE instruction stays `@AGENTS.md`. A tool result alone never establishes parity.

## Safeguard map

Each row identifies who still has to exercise judgment, including where a command supplies evidence. The root below refers to the proposed short instructions. Use the [author](roles/implementer.md), [verifier](roles/verifier.md) and [coordinator](roles/coordinator.md) pages by role.

| Original obligation | Destination and test of preservation |
|---|---|
| Product and references, language | Root and role links. Address the user in French. Write agent mail, reports, briefs, docs, comments, commits and code in English. Locate scope in the brief, cited sections through the SPEC index and only cited pitfall IDs. |
| Principles 1–4 | Root and author code review rules. Verifier checks simplicity, proven crates, readability, search and reuse, and dead functions, imports, files and commented code after refactoring. |
| Principles 5–7 | Author code review rules, also required of verifier. Public docs, purpose comments, same-commit updates, substantive tests for each pitfall, main public paths and fixes, shared setup and fixtures, tempfile and existing test binary. Metadata checks targets including the two exceptions. Clippy alone cannot judge coverage. |
| Principles 8–9 | Root. Verifier checks every drop and fallback for a warning with the pitfall ID. Reject runtime network except the switchable §14 app update check. |
| Private files | Root and trusted scope check. Synthetic fixtures only. Keep real samples local and out of Git, code, tests, docs and commits. Review contents even on allowed paths. |
| Done means | Author formats. Both roles use [FW](FW.md#done-means) for strict locked Clippy, tests, formatting check, tooling and affected CLI and app suites. Verify every acceptance item, including additional checks. Review actual executions and skips. Reports to named files, ≤15 lines with changes, results, open points and cleanup. |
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

## Local replay on 2026-12-13

The author used three fresh local clones without initial checkout, removed their remotes and switched to each exact assigned branch. Git, Node and the launcher came from outside the candidates. The reviewed launcher and modules were archived from integrated WP-161 at `9a624e118cb8b59b2e4f4ffdb0941bed00151c8b`. Both historical tips predate the verification command. The archived tool read each original assignment and executed the candidate's tests. The docs case used a separate synthetic base derived from `bcf154d09175710da13895507eb5e47ea0af2459`, then added only the implementer guide from `e258e28530eae9ee39b25f0ad59a24f20612a4b0`.

| Case and branch | Immutable base | Candidate |
|---|---|---|
| Rust `wp/158-rust-lints` | `04165910fae4e6071ad71d3b12fc0d53b6529f11` | `d855ee214ad2bdaa91231c874efb7a63254d4c2b` |
| UI `wp/159-web-checks` | `b2799bf9964dc5de923d31a632612712b70c0aa6` | `a49b6ad06002efa73968deb8899ebb5868eb906d` |
| Synthetic docs `wp/162-role-guidance` | `27f94e7f562fcbc40ad9c750e4eb7e21d6855683` | `ad7383330f183977a7198991e30519daa3fac4ac` |

### Reading cost

UTF-8 bytes read once per listed input, before (approved WP-162 base) → after (clarified guides and tested draft). This is a fixed reading set for comparison, independent of chat history, caching or tokenization. Count the 11-byte CLAUDE import and root in both columns. Add each new role page and the code review section for verifiers. For both workers include FW through Verification and the Brief format and Verification sections of WORKFLOW-CHECKS. Include the PLAN verifier checklist for review. Charge the coordinator full PLAN, STATUS, WORKFLOW, GATE-WORKFLOW, WORKFLOW-CHECKS and FW for phase startup. Count actual brief and context output even when text repeats.

| Reading set | Implementer | Verifier | Coordinator |
|---|---:|---:|---:|
| Routine guidance with references | 17,429 → 15,193 | 17,993 → 16,135 | 72,709 → 74,318 |
| Rust including guidance | 73,498 → 71,262 | 74,062 → 72,204 | 128,778 → 130,387 |
| UI including guidance | 108,850 → 106,614 | 109,414 → 107,556 | 164,130 → 165,739 |
| Synthetic docs including guidance | 19,838 → 24,643 | 20,402 → 25,585 | 75,118 → 83,768 |

The three brief, context and source bundles add 31,123 / 85,529 / 810 bytes respectively. Both historical runs include the SPEC file index, §15 and Static checks. Rust includes §5, all manifests and the toolchain. UI includes all of §14 (including Fields), TPL-41 in context, translator and tests. Add the reviewed diffs (24,946 / 5,892 / 1,599). The synthetic assignment explicitly asks for the original root, so charge its 7,041 bytes again only after replacement. These are instructions and inputs, excluding generated evidence, conditional recovery, release references and any independent reports. The root falls from 7,041 to 1,855 bytes. The target of halving routine reading is **missed** for every role. Keep required references visible.

### Execution

One run per case on an 18-core Mac with separate cold targets, two Rust test threads, three build jobs, offline caches and disposable Formwork homes. Git 2.54.0, Node 24.14.0, npm 11.9.0 where selected, Cargo and Rust 1.100.1. Times are local wall seconds. Queue measures the shared build lock separately. Check columns show first, immediate repeat and clean post-verification calls. Peak is the largest observed clone allocation in KiB sampled about every ten seconds including queue. The one-minute load range shows contention. These are pilot observations, unsuitable for release claims or percentiles.

| Case | Context | Check / warm / post | Queue | Verify | Gate | Peak KiB (samples) | Load |
|---|---:|---|---:|---:|---:|---:|---:|
| Rust | 0.245 | 0.367 / 0.364 / 0.282 | 86.536 | 586.006 | 0.513 | 11,685,668 (65) | 11.5–99.2 |
| UI | 0.246 | 0.583 / 0.883 / 0.337 | 409.589 | 492.858 | 0.540 | 11,717,440 (88) | 11.7–75.7 |
| Docs | 0.532 | 0.646 / 0.698 / 0.307 | 494.624 | 414.212 | 0.520 | 7,220,952 (89) | 13.5–95.5 |

All three warm checks met the ten-second target. No false scope alarms on 27 / 5 / 1 changed paths. Three complete verifications, no retries, zero failed or ignored tests. All passed format and strict locked Clippy. Both historical runs built the standalone CLI, prepared the locked app, ran Svelte (zero warnings or errors), Vitest, production build and separate strict native Clippy and tests with CLI presence confirmed.

| Case | Rust passed / unavailable | Node passed | Vitest passed | Native passed / unavailable | JSON / summary / log bytes |
|---|---:|---:|---:|---:|---:|
| Rust | 1,866 / 9 | 22 | 484 | 119 / 2 | 3,664 / 555 / 306,881 |
| UI | 1,866 / 9 | 22 | 485 | 119 / 2 | 3,663 / 555 / 306,876 |
| Docs | 1,866 / 9 | 47 | Outside plan | Outside plan | 2,126 / 360 / 253,587 |

Each Rust run lacked local schemas (1) and render inputs (1), skipped a Word-absent case (1), interactive Word (2) and ONLYOFFICE (4). Each app run skipped two Word-absent cases. LibreOffice ran headlessly. The linker warned about `__eh_frame` size during tests and standalone builds. The 78-document corpus reported four known failures and zero new failures. The 47 tooling tests also exercised altered approvals, private paths, empty selections and cancellations. Preserve the outstanding platform, corpus and engine requirements.

For each gate probe a local main branch pointed at the exact candidate. A private partial ledger contained just that assignment and real execution proof. All three returned 1 with the independent report, other assignments, FIX register, integrated proof and CI selection pending. No failed or stale entries. No external CI, review, merge or phase decision occurred in this pilot.

### Faults and recovery

- Each untracked `formwork-unowned.txt` stopped scope checking with exit 1. Removing that synthetic file restored clean input. The first docs clone inherited the desired branch name. Recreated the empty clone with its inherited branch renamed locally before creating the fixture branch. No assignment changed.
- Hiding Node from PATH stopped docs context with exit 127. Checked the original brief, branch, ancestry, tree, commit paths, diff, index and working state by hand, then ran offline Cargo metadata. Restoring PATH recovered context and allowed the same trusted checks. No manual result substitutes for required proof.
- The archived gate test in a disposable synthetic repository supplied all eight fake package records, integration and CI fixtures. With complete inputs the command returned 0 for coordinator consideration. Changing only the tip in the synthetic WP-158 PASS returned 1 and named the stale review. This exercises the decision logic only. No human or CI approval is inferred.
- In a separate disposable clone, activating only the proposed root preserved the single import and all role paths. Restoring just AGENTS.md from the activation parent on a new branch reproduced tree `5a904621fb533f12b64a4b2220ddf5a52751b71d` exactly. No shared checkout was reset.

### Evidence and discovery

The local session scratch area retains `formwork-162-pilot/`. Each of `158/`, `159/` and `162/` contains the brief, context, checks, gate output and `proof/WP-<id>.{json,txt,log}` with the exact tree, tools and command records. See `replay.log`, `docs.log`, `bytes.json`, `summary.log`, `synthetic-gate.log`, `rollback.log` and `cleanup.log`. All disposable clones and their targets were removed. The author's link check resolved all three role paths and immediate references. The independent check below used a separate Mac session.

On 2026-12-13 the fresh Mac reader (`ctx_a5e23765c3bf`, report `162-discovery.md`) started at `40ae5b6e7a2a1eed32771817d28339c6e1647338` with the proposed 1,855-byte root overlaid. The session supplied that same text automatically. No earlier root, history, author chat, safeguard map or pilot report was used. Following the verifier link and repository references recovered the mandatory rules, Rust and UI commands, negative probes, manual recovery, gate and release limits. This was discovery only, without builds or approval.

The reader flagged the missing Done means heading, abbreviated assignment IDs, npm order in historical probes, local script selection and gate job selection. The table above gives both full historical pairs. The role links now lead to [Done means](FW.md#done-means) and the required checks. FW clarifies CLI first, separate script coverage and coordinator ownership of immutable SHAs and the independent job list. Reading counts include those clarifications. Discovery covered the earlier guides with the identical root.

The coordinator reported Forgejo push #1179 at `bcf154d09175710da13895507eb5e47ea0af2459` successful on all six jobs, including both named commands in tooling (14 s). The reported integrated Mac run took 198.089 s with 1,866 Rust, 47 Node, 485 Vitest and 119 native passes and 11 unavailable. This is prior integrated evidence. The authorized validation PR remains reserved for final integration.

The coordinator cleared activation after clarification for exactly SHA-256 `1fecd1b5c5504b1f7a08fa98a3e0c2e46db5b564f885c393b1e982eca2d419fe`. Use a separate root-only commit. Verification and independent review remain required at the resulting tip.
