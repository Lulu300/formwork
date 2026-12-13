# GATE-WORKFLOW — Engineering phase review (Opus)

**Template — pending.** This gate closes the intermediate phase. No product publishing, tagging or version change.

Read [the schedule](WORKFLOW.md), the verified diffs, the [pilot](WORKFLOW-CHECKS.md#pilot), actual reports and the roles in PLAN.md. SPEC §§5, 14 and 15 apply. Check ENC-06, TPL-41 and MTH-01 as representative evidence.

Owns: the reviewer reports findings only. The coordinator records the outcome here and updates STATUS.md. Remediation goes through a scoped WP or FIX with independent verification.

## User decisions

- 2026-12-13: "Je suis d'accord avec toi, peux-tu preparer cette phase intermediaire, comme ça on peut la commencer des que possible"
- 2026-12-13: "Par exemple avoir le plus de verifications statiques pour eviter de surcharger les agnts de regles a lire et a suivre dans les ficheirs AGENTS.md pour ne pas polluer leur contexte."

## Required evidence

| Check | Evidence to record | State |
|---|---|---|
| Scope | Final integrated code revision, selected extensions, verified tips, independent PASS per selected package, no open blocking FIX | pending |
| Local checks | Formatting, strict Clippy for default members and app, CLI build, Rust and app tests, Svelte, Vitest, production web build and tooling tests on the integrated revision | pending |
| CI | Required push and PR jobs, coverage of embedded Markdown, Windows lint after Rust waves, existing platform and corpus obligations, skips and unavailable runners | pending |
| Agent safeguards | Scope violations, changed approvals, private paths, stale proof, empty selection, tool failure, cancelled work and rollback all exercised | pending |
| Usability | Clean start without chat history for three pilot tasks. Compare required reading by role, timings, disk, false positives and manual recovery | pending |
| Handoff | Restored or adopted root instructions, retained exceptions with owners, deferred packages, cleanup list, next phase and dated user decision | pending |

## Decision

Record **PASS** only when required proof matches the integrated code and the independent review is complete. A later report-only commit may be recorded separately. A failed requirement means **FIX**. An unavailable check stays **PENDING**. Report pending CI, Mac runner or Word VM checks within the project's four-minute limit.

Ask for the user's gate decision. The earlier conditional publication approval applied to 4.12 only. Follow phase-end cleanup and status instructions. End the session without starting 4.13.
