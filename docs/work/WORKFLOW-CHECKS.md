# Engineering phase acceptance cases

Read only the section linked from the assigned brief. These are proposed checks for development tooling. None is installed by the planning commit. Keep technical decisions here until the implemented commands have their own documentation.

## Baseline

Recheck at dispatch. Record the base commit, tool versions, core count, one-minute load, available disk, root instruction bytes, current checks and a recent representative integration. Use local Git history, synthetic data and throwaway Formwork homes. Record an unavailable metric as unknown. Do not fetch, print or copy private documents.

| Existing evidence | Use in this phase |
|---|---|
| At `2f845126` the root was 7,041 bytes and 1,177 words. The spec for the app alone was 62,400 bytes. | Measure the entire required reading for each role, including references. A smaller root cannot compensate for a larger compulsory brief. |
| Cargo has 13 members, with `app/src-tauri` outside the 12 defaults. GATE-4.11 item 1 records a real WP-142 × WP-143 integration failure. | Reproduce the class of missing-symbol failure with a disposable example. Verify the app on the integrated revision. |
| In the 80 first-parent changes ending at `2f845126`, 52 matched docs/Markdown only, 21 touched Rust and 19 touched app. Categories overlap. | Replay path routing and check the decisions against the diff. This is a risk sample, not a count of bugs. |
| The initial 4.12 rehearsal reached a one-minute load above 80 on an 18-core Mac. A timing assertion passed alone and on a second full run. | Keep timings separate from parallel correctness runs. Repeat release measurements above core count. Log queue time, elapsed time and peak disk independently. |

## Brief format

The second-level `Owns and dependencies` heading introduces exactly one fenced JSON object. Take this object and the dated quotes from the coordinator-approved base. Read the goal, acceptance and exclusions from the same Markdown file. The package table in WORKFLOW.md controls dispatch. `docs/work/phase.json` lists the active phase's package IDs (`phase`, `schedule`, `packages`). Only listed briefs are read, and an ID without a valid brief fails closed. IDs are `WP-nnn[a-z]`, `FIX-nn[n][a-z]` and `CHECK-nnn`. Use these fields.

| Field | Rule |
|---|---|
| `id`, `branch` | Match file stem and `<wp|fix|check>/<number-and-optional-letter>-<slug>` for the ID's kind. Confirm actual branch and worktree. |
| `dependsOn` | List of existing IDs with no cycle. The coordinator confirms verified integration, not just file existence. |
| `spec`, `pitfalls` | Resolve the named sections via docs/spec/README.md and IDs via docs/pitfalls. Empty lists are explicit. Show only the specified references and rows. |
| `owns` | Repo-relative files. A single `*` stays in a path component, `**/` means zero or more directories. Reject absolute paths, parent traversal and symlink escapes. A manifest includes the lockfile under the existing PLAN convention. Human restrictions in the brief can narrow a path further. |

**Entry points to build.** `./fw context <id> --base <sha>` and `./fw check <id> --base <sha>` share a Node implementation with `node scripts/fw.mjs` on Windows. The coordinator supplies a full immutable base. Validate the assignment before running tasks. A changed brief cannot expand its own permissions. WP-156 first tests the new code on synthetic repositories. In normal verification the policy must come from the trusted base. Never run shell text from a brief.

**Negative cases.** Include a staged deletion, unstaged change, untracked source, both paths of a rename, Unicode and spaces, a mode change, case aliases, a deceptive symlink, an outside path, an overlapping assignment and a newly committed private path removed later. Use Git name records with NUL separators. Test private-path detection with synthetic names only. A scope check must not open private files, follow links, stage changes or delete resources. Prefix checks alone cannot prove ownership.

## Verification

- `verify <id> --base <sha>` starts from a clean branch. Record the assigned base, tip, tree, suite, tool versions, status, duration, passed, failed, ignored and unavailable cases. Keep detailed logs in the named scratch area. Verify HEAD and tracked state again on exit. The coordinator stores the small result and verifier decision before cleanup. A changed tip requires a new review.
- Preserve the current Rust checks. The author formats. The verifier uses `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked`. Keep the standalone CLI and desktop checks independent so feature unification cannot mask a break. Check `cargo build --locked -p formwork` for CLI or shared engine changes.
- For app or shared dependency changes, prepare the locked front end. Run `npm ci`, `npm run check`, `npm test` and `npm run build` from app. Run `cargo clippy --locked -p formwork-app --all-targets -- -D warnings` and `cargo test --locked -p formwork-app` from the repository. Keep the integrated app obligation on main. Run the actual new tooling tests on every workflow change.
- Check integration test targets with Cargo metadata. Preserve the existing isolated `crates/ops/tests/store.rs` and `crates/pdf/tests/libreoffice.rs` binaries. Flag a new binary for review. Keep WP-00 contract review against docs/work/archive/WP-00.md with the coordinator.
- `gate <phase>` checks the phase file's listed packages, proofs and the required integrated suites of that phase on main. It reports pending checks, failures and stale results separately. An absent runner, empty filter, skipped engine, cancellation or stale artifact cannot count as success. The verifier judges behavior and user intent. Only the coordinator records the gate decision.

## Static checks

**Rust.** The extra Clippy probe with all workspace members and targets counted primary file/line locations once per lint. It found 8 `missing_docs`, 5 `clippy::undocumented_unsafe_blocks` and 5 `clippy::allow_attributes_without_reason`. No `dbg_macro`, `todo` or `unimplemented`. Probe again before setting policy and on the target OS for platform-specific code. A global `unwrap_used` rule would report 3,145 locations, including 2,145 in obvious test paths. Keep it advisory.

**Web.** An extended Svelte check over the WP-153 rehearsal found unused `row` in profiles.test.ts and `switchValues` in ConvertWork.svelte. Try `noUnusedLocals`, `noUnusedParameters`, `noFallthroughCasesInSwitch` and separately `noImplicitReturns`. The latter also flags three valid optional cleanups in Select, MultiSelect and DatePicker. Keep key checks, both translations and placeholder names aligned with actual interpolation.

**Scripts.** ShellCheck 0.12.0 reported three diagnostics in the sourced package-paths.sh. actionlint 1.7.12 gave seven findings on five Forgejo workflows. Investigate Linux filename quoting and `ldd | grep -q` under pipefail. Two runner-label and three GitHub action-version diagnostics require Forgejo-aware configuration. Keep a documented reason for each narrow exception. Do not upgrade an action to an unsupported artifact protocol.

## CI routing

| Input or event | Expected evidence |
|---|---|
| Ordinary prose-only change | Lightweight checks still run. Expensive checks can be skipped only with a proven base and valid classifier. Route a changed capability table to the CLI tests and the registry check once WP-163a lands. |
| Embedded MCP guide, localized release note, fixture change or deletion | Required product or corpus suite even when every path ends in .md. |
| App, shared engine, generated input, import or lockfile change | Real app job plus relevant engine, standalone and notices checks. Preserve dependency and MSRV checks. |
| Cancelled code push followed by docs | Test the earlier code. Use the last successful ancestor per suite or conservatively run all. |
| Unknown path, missing base, force push, routing change | Full applicable suites. No stale evidence. |
| Manual Linux lint, Windows lint, packaging-only dispatch | Preserve the existing job selection and shared runner policy. A packaging result cannot supply missing test evidence. |

Replay the first-parent sample using each revision against its first parent, plus synthetic changes. Keep both sides of renames. Require zero missed required suites. Record false positives before enabling selective skips. The first implementation may choose full product coverage. Preserve availability of an explicit full run and leave release workflows independent of shortcuts.

## Pilot

1. Replay one Rust brief (WP-158), one app brief (WP-159) and one docs-only assignment (a synthetic copy of the role-page change) with their approved bases. Use the trusted tool entry point from the integrated WP-161 tree with the working directory set to each disposable candidate checkout. Read each assignment from its original immutable base, including cases before WP-157 existed. Create the synthetic docs assignment in a separate fixture base commit before editing a role page. Never execute the candidate’s copy of the verifier. Simulate an out-of-scope edit, a missing tool, a stale PASS and one accepted run. Ensure another agent can find every applicable rule without chat history.
2. Compare bytes loaded by role, check wall time, queue time, peak disk, failures, retries and skipped checks. Record sample counts. Use medians and p95 only when enough comparable samples exist. Pilot targets are a root ≤2,000 bytes, half the routine reading removed and a warm scope check under ten seconds. These are tuning targets. Missing a safeguard is a blocker.
3. Move role-specific text before enabling the shorter root. Test user language, English work products, safety and privacy, no silent loss, the update exception, isolated worktrees, user decisions, model selection, independent review, after-merge checks, four-minute waits, the one-phase rule, release authority and disk hygiene. Preserve the existing single CLAUDE import.
4. Keep a manual fallback using the same checks from a fresh clone. Isolate root activation in its own commit. On regression restore that commit’s predecessor through a reviewed change, keep full suites enabled and report the gap. Never use an automated reset of a shared checkout.
