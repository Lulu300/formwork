# GATE-WORKFLOW — Engineering phase review

**GO on 2026-12-13.** The eight scheduled packages and the separate PDF-16 correction passed independent Mac review. The final gate command accepted all 31 required CI entries with no pending, failed or stale proof. No open blocking FIX. See the [schedule and decisions](WORKFLOW.md), [pilot](WORKFLOW-PILOT.md) and [status](STATUS.md).

## User decisions

- 2026-12-13: "Parfait, tu as mon GO pour clôturer cette phase stp."
- 2026-12-13: "Je suis d'accord avec toi, peux-tu preparer cette phase intermediaire, comme ça on peut la commencer des que possible"
- 2026-12-13: "Par exemple avoir le plus de verifications statiques pour eviter de surcharger les agnts de regles a lire et a suivre dans les ficheirs AGENTS.md pour ne pas polluer leur contexte."
- 2026-12-13: "Oui, conserver WP-161 tel que vérifié" in response to "PLAN.md demande de te consulter après deux cycles de correction. J’ai intégré WP-161 après le PASS de la troisième revue sans te consulter à ce moment-là. Les deux corrections protègent la lecture des scripts et des tests contre les chemins privés. Les 69 essais de refus ont réussi. Valides-tu le maintien de WP-161 dans WORKFLOW ?"

## Integrated revision

The engineering review covers `4086ebc93d0d5d238ec95de0af0c43a5fbcd2922` from `e188ff0784333a2bbd884b4fabb7b9824ad9d607`. The integrated tree is `f3c2b3f38be2c8bcf7f6b52e9419d36d2e49385b`. Subsequent gate and handoff documentation is separate from the tested code.

| Package | Approved base | Independent Mac PASS | Merge |
|---|---|---|---|
| WP-156 | `72d608aa` | `e162f3e2` | `4903c984` |
| WP-157 | `b2799bf9` | `9ab3a056` | `dc2c62e3` |
| WP-158 | `04165910` | `d855ee21` | `7bb13b84` |
| WP-159 | `b2799bf9` | `a49b6ad0` | `8bf6eeb8` |
| WP-159b | `88cfe775` | `b214328b` | `1662c118` |
| WP-160 | `8cd5ab77` | `f81ef64e` | `1aac3636` |
| WP-161 | `1865c1c5` | `2036d1c1` | `9a624e11` |
| WP-162 | `bcf154d0` | `72dc774b` | `ec9102a5` |
| WP-162a (gate FIX) | `e1dde58c` | `33fef60a` | `c2176fbc` |

### Gate correction

PR #1 exposed a pre-existing Windows fixture failure at `60a4c672`. Run #1181 failed at `crates/pdf/src/onlyoffice/fonts.rs:469` with OS error 5 when the PDF-16 test opened a directory as a file. WP-162a backdated only the synthetic font list, asserted that the file and directory were newer, and retained all eight original assertions. Both Mac reviewers of the integration and the correction found no product behavior change.

`fw verify WP-162a` rejected the additional ID before execution. The package list in `scripts/fw/evidence.mjs` is fixed at eight. The coordinator and the independent reviewer checked the ninth entry separately. Trusted scope checks passed before and after the runs. Author and verifier each ran the regression by name (1/1) and the named Rust, tooling and app suites including CLI. All 11 commands and counts in both sets of partial evidence matched a full 546 s WORKFLOW run on an isolated local main at the exact correction tip. The full runs on integrated main follow below. No evidence was relabelled. The tooling maintainer should address registration before expanding the fixed gate list.

### Independent integration review

A separate Astra 6.3 reviewer on the Mac matched all eight assignments to the approved bases, trees, actual scopes, executions, distinct reviews and merges. No blocking local defect or WP-00 contract change. The work preserves conversion behavior, the offline policy and the application version. No release or product phase started.

Both integrated runs passed formatting, strict default and native Clippy, standalone CLI build, locked front-end preparation, Svelte, production build and the separate scripts suite. The cold run took 575 s. The independent warm run took 260 s after about 497 s in the local build queue. Treat these as correctness runs. Each executed 1,866 Rust, 47 Node, 485 Vitest and 119 native cases with zero failed or ignored. The 11 unavailable cases were schemas (1), render inputs (1), interactive Word (2), ONLYOFFICE (4) and tests requiring Word to be absent (3). Headless LibreOffice ran. ENC-06, TPL-41, PDF-16 and MTH-01 ran. The 78-document corpus had four known failures and zero new ones. The Mac linker warning and three existing npm advisories remain visible.

### Safeguards and reading

The scope and evidence tests rejected altered approvals, private and linked inputs, case-only renames, unowned paths, omitted app or CLI checks, stale or dirty tips, missing tools, cancellations and empty selections. The WP-161 reviewer exercised 69 unsafe inputs without reading their content. ShellCheck and actionlint covered 15 scripts, five workflows, 41 inline steps and five Mac eval bodies. The tooling maintainer owns the documented Forgejo exceptions, Mac syntax limits and remaining PowerShell gap.

The [pilot](WORKFLOW-PILOT.md) records real Rust, UI and docs replays, original assignments, queue time, disk use, negative cases and manual recovery. Partial gate inputs correctly stayed pending. Only the synthetic complete fixture passed during the pilot. Fresh discovery preceded root-only activation. Rollback reproduced the activation parent. The root fell from 7,041 to 1,855 bytes. Warm scope took 0.364–0.883 s. Reading including references changed from 17,429 to 15,193 bytes for authors, 17,993 to 16,135 for verifiers and 72,709 to 74,318 for coordinators. No role met the 50% reduction target. Keep the checks and review in force.

### Advisory quality check

Reproduce with `node scripts/fw/quality.mjs e188ff0784333a2bbd884b4fabb7b9824ad9d607 4086ebc93d0d5d238ec95de0af0c43a5fbcd2922`. The independent result matched byte for byte.

| Signal | Base | Integrated | Added | Worsened | Improved |
|---|---:|---:|---:|---:|---:|
| Duplicate groups | 22 | 22 | 0 | 0 | 0 |
| Functions at or above 10 branch tokens | 216 | 231 | 15 | 0 | 0 |
| Possible unused exports | 62 | 62 | 0 | 0 | 0 |
| Rust dead-code suppressions | 33 | 33 | 0 | 0 | 4 |

The unchanged 13-line `has_footnote` match spans `crates/docx/src/html_table.rs:200–212` and `crates/html-writer/src/writer.rs:1115–1127`. All 15 new complexity flags are in the tooling. Nested `visit` branches also count toward `intersects`. These counts are advisory. Synthetic histories exercised Tauri, public APIs, re-exports, conditional platform code and Svelte. Maintainers still need to review apparent unused entry points manually. The [coverage limits](QUALITY.md#coverage) include two unsupported formats and eleven declarations without recognized bodies. No automatic deletions or new blockers. Keep the Rust lint and UI checks enforced.

### Forgejo checks

Windows lint #1175 passed after the Rust wave on `88cfe775`. Push #1177 and manual Linux lint #1178 exercised the changed app workflow on `36258449`. All six jobs including the pinned linters passed on `bcf154d0` in #1179. The final gate uses separate evidence at `4086ebc9`. The 80 historical and 18 synthetic routing cases missed no required jobs. Conservative full coverage retained 263 extra selections, including product checks on embedded Markdown changes.

| Event | Run and evidence |
|---|---|
| PR #1, CI | #1188 passed tooling (47 Node and scripts), CLI, Linux, app (485 Vitest and 121 native with CLI present), dependencies and MSRV. Linux logged 1,860 Rust passes and 9 unavailable. The later steps opened 292/292 documents with LibreOffice, validated 1,368 parts in 292 documents, passed 11 math corpus tests and the PDF engine test and checked 6/6 PDFs. Performance probe 0.451 s and 0.226 s. |
| Manual tests | #1186 passed macOS tests including 485 Vitest and 6/6 PDFs. The runner fetched the workflow SHA directly via the quiet checkout step. Raw libtest successes include conditional returns. |
| Manual lint | #1187 passed Linux and app lint. #1185 passed Windows lint. Packaging stayed outside the selected jobs. |
| PR #1, Windows | #1189 passed in 27 min 18 s, including the exact PDF-16 regression, 485 Vitest cases, the native app and 6/6 PDFs. Job 8639 explicitly recorded the repaired case as successful. |
| Push, CI | Push #1190 passed all six jobs on 2026-12-13 at 23:28 CET. Tooling passed 47 Node tests and script checks. App passed 485 Vitest and 121 native cases with the CLI present. Linux reported 1,860 Rust passes and 9 unavailable. Dedicated steps passed 292 LibreOffice documents, 1,368 XML parts, 11 math tests, the PDF engine test and 6/6 PDFs. Performance probe 0.249 s and 0.156 s. |

### Handoff

The coordinator missed the two-FIX consultation before merging WP-161. The user subsequently approved retaining the verified change on 2026-12-13. The short root and all three role guides are active. The coordinator closed PR #1 without merging, commenting or requesting review, deleted its temporary branch and verified the same main SHA on Forgejo and the public GitHub mirror. All package worktrees and their local branches, the disposable discovery checkout, clones and build targets were removed. The final main cleanup freed 11.6 GiB. No phase artifacts or residual Formwork containers or volumes were found in the final CI inventory. The coordinator removed the 16 MiB temporary evidence directory after recording the results and receiving GO. Existing app directories and shared caches were retained. No release, installer or tag was created.

WP-163a/b, WP-164a/b and WP-165 remain reserved. On request, a separate session can plan 4.13 for output consistency, file safety, responsive MCP and measured resource use. This gate authorizes no product work.

## Decision

The user approved closure on 2026-12-13 after the technical PASS recorded in `46be6b81`. WORKFLOW is closed. No application release or work on 4.13 was authorized by this decision.
