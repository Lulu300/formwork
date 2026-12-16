# WP-164b report
Base 504d2a3c57dba50a1084c3186186ff47f8cac2c3; tip a6d2973a2c8655a4735d43686e3e4f499575455e; tree b30d27b5. Branch wp/164b-corpus-reuse, 4 commits, not pushed.
1. `convert-fixtures.sh --corpus <dir>` writes the corpus once and seals it: revision (HEAD + tracked-change digest), cargo profile, SHA-256 of every file. The seal is written last and the folder made read-only. With FORMWORK_CORPUS, the LibreOffice, schema and PDF checks verify it before and after use. They reject a missing seal, another revision or profile, and changed, missing, added or linked files. Outputs and Office profiles stay in each check's own mktemp folder; pdf-check copies its 6 docs. Standalone mode unchanged and still the default. FORMWORK_DOCX_FOLDER replaced by FORMWORK_CORPUS.
2. ci.yml: new dispatch input `corpus` [standalone|shared], default standalone; push/PR always standalone. Shared adds the steps `Shared corpus folder` and `Shared corpus`, plus `Remove the shared corpus` with if: always(). The folder is in the container's /tmp, so cancellation removes it with the container.
3. corpus.test.mjs: 11 tests (3 new). Covered: seal/tamper/revision/profile/link, partial generation (stand-in cargo), used folder, a check failing halfway with a stand-in soffice (work removed, corpus intact), and a check tampering mid-run.
Evidence: fw check OK before/after; fw verify exit 0 (cargo 1919 pass/8 unavailable, node 74, npm 535, app 134/2 unavailable) in verify/; scripts suite ok (ShellCheck 0.12.0, actionlint 1.7.12) in scripts-suite/; corpus tests 11/11 as root on Debian trixie (GNU coreutils, bash 5.2) in linux-rehearsal.log.
macOS rehearsal (dev profile, loaded host, rehearsal/): parity complete (selection, 292/292 LibreOffice opens, 1368 parts with 0 failures, manifest = baseline, 6/6 PDFs, warnings). Time 341 s -> 330 s; peak temp disk 18952 -> 18984 KiB. The gain is about 2 conversions (~60 s); LibreOffice noise is of the same size.
Pending: Linux CI comparison (acceptance 2-3), dispatched by the coordinator. Reuse stays off until it proves parity and a gain.
Cleanup: removed src.tar, fw archive, rehearsal corpora (exact mktemp paths), container (--rm). Kept this scratch (~0.6 MB) and worktree target/ (13 GB, incl. target/ecma-376).

## CI comparison for the coordinator
Push wp/164b-corpus-reuse at a6d2973a, then dispatch workflow CI (ci.yml) on that branch twice in a row: A = jobs=linux, corpus=standalone; B = jobs=linux, corpus=shared. Both runs queue on formwork-home-server, use the same image and run all six jobs. If the time gap is under ~2 min, run a second pair in reverse order (B then A).
In the linux job of A and B, compare:
- Checkout SHA: both a6d2973a.
- Wall time: sum of the step durations (A: LibreOffice + Schema + PDF check; B: those plus Shared corpus folder/Shared corpus) and the job total. Also the lines `<check>: <s> s, <KiB> KiB in its work folder.` and, in B, `Shared corpus: 292 documents sealed at a6d2973a…; <s> s, <KiB> KiB.`
- Peak temporary disk: A = max of the three check KiB; B = corpus KiB + max of the three.
- Selection: `Excluded by an expected failure: torture-fm-toml-{default,torture}`, `Torture selection: 78 … 154 exported, 2 excluded`, `Fixture selection: 119`, `Corpus: 292 documents, 0 failures.` (A prints them in each check, B once in Shared corpus).
- Office opens: `LibreOffice opened 292 of 292 documents; 0 failures.` in both.
- Schema: the 292 `manifest` lines equal between A and B and the CORPUS-CHECKS.md baseline; `Schema check: 0 of 1368 parts in 292 documents fail.`
- PDF: same six `ok …` lines and `6 of 6 PDFs passed.`
- Warnings: same set of `warning`/`FAIL` lines (B prints the build warnings once).
- B only: each check prints `Shared corpus: 292 sealed documents in …`, no `changed during the check`, and `Remove the shared corpus` succeeds. In both runs the tooling job shows the 11 corpus tests passing and none skipped.
Rule: if any item differs, or the gain is not worth keeping, leave the default at standalone. Making shared the default is a separate change: set CORPUS_MODE for push/PR and the input default, and keep standalone as the input value for rollback.

## Follow-up: shared corpus on by default (coordinator, after runs 3811/3812)
Tip ca2a62bc4bd10f88a94310b3be3bca2677d2fc24 (tree 6b0b0b1a). ci.yml: CORPUS_MODE is shared on push, PR and manual jobs=linux runs; the dispatch input is corpus [shared, standalone] with default shared; standalone is the rollback; lint runs build no corpus. CORPUS-CHECKS.md records the Linux figures: corpus steps 287 s -> 216 s, linux job 11:54 -> 9:14, peak disk 24 604 vs 24 632 KiB, full parity.
Evidence: fw check OK; scripts suite ok (scripts-suite-2/); fw verify exit 0 (verify-2/: cargo 1919/8 unavailable, node 74, npm 535, app 134/2 unavailable), 3 threads, load ~6. Pending: the coordinator's push-equivalent CI run on ca2a62bc.

## Independent review

### Round 1 at a6d2973a (opt-in shared corpus)

Verdict: PASS.

Base 504d2a3c57dba50a1084c3186186ff47f8cac2c3, tip a6d2973a2c8655a4735d43686e3e4f499575455e, tree b30d27b5b9174e2347b4ae04ffe29c88bcbf425f. Worktree clean, branch wp/164b-corpus-reuse, fw archived from the base.

#### Evidence (this session)
- fw context / fw check: scope OK (7 paths, all in Owns).
- fw verify WP-164b (226 s, <=3 threads not needed to override): cargo 1919 pass / 0 fail / 8 unavailable; node 74/0; CLI build ok; npm 535/0; app 134/0 / 2 unavailable. Files: WP-164b.json/.txt/.log.
- Scripts suite (ShellCheck 0.12.0, actionlint 1.7.12): exit 0, CI-scripts.json/.txt/.log.
- node --test scripts/fw/corpus.test.mjs: 11/11, 0 skipped.
- Local shared mode (macOS, dev profile, temp dirs): --corpus sealed 292 documents in 30 s, 3836 KiB; pdf-check 6/6 PDFs (15 s, 332 KiB); libreoffice-check 292/292 opened, 0 failures (227 s); an unsealed folder is rejected with "has no seal" and nothing is checked. Logs: local-corpus.log.
- grep FORMWORK_DOCX_FOLDER: only in the historical docs/work/WP-164a-report.md; no code, test or doc user remains.

#### Review against acceptance
- Default standalone: CORPUS_MODE is shared only for workflow_dispatch with jobs==linux and corpus==shared; push, PR and other dispatches evaluate to standalone. Input default standalone. The standalone invocation of the three checks and `convert-fixtures.sh <folder>` is unchanged (tested by "keeps its standalone usage").
- Seal: written last under a .partial name; revision (HEAD + digest of tracked changes), profile and sha256 of every file. Verified before use (open_corpus, exits 1 before reading) and again in the exit trap (finish_check). Tests cover wrong revision, wrong profile, changed/missing/added file, symlink, missing seal (partial generation), failed generation, used folder, check failing halfway, check tampering mid-run.
- Isolation: each check has its own mktemp work, LibreOffice -env:UserInstallation under work, pdf-check copies its 6 documents; corpus a-w. Work removed by the exit trap on success and failure; CI step "Remove the shared corpus" uses if: always(); cancellation relies on container removal (not observable locally).
- Linux CI comparison (acceptance 2-3): pending, coordinator step. The report's instructions are decisive: same SHA, A then B (reverse pair if gap <2 min), concrete log lines per check, selection/open/part/PDF/warning parity items, wall time and peak disk formulas, and a stated rule that standalone stays default on any difference. Math corpus schema test and PDF engine tests untouched.

#### Findings
None blocking. Notes, no change required:
1. scripts/convert-fixtures.sh corpus_digests excludes any file named formwork-corpus.seal.partial, and the seal file itself is not digest-protected; a planted .partial file or an edited seal is not detected. Acceptable (seal edit needs intent; tests edit it to prove revision rejection).
2. corpus_revision ignores untracked files (documented); fine on a clean CI checkout.
3. Cancellation cleanup and the Forgejo behaviour of `env.CORPUS_MODE` in step `if:` and of GITHUB_ENV are not locally verifiable (actionlint accepts them); the first shared dispatch will show them.

#### Unavailable
Linux CI runs, real cancellation; 8 cargo and 2 app cases unavailable as in the base environment (see JSON).
Cleanup: archive fw, verify scratches, corpus removed; only this folder retained.

### Round 2 at ca2a62bc (shared by default)

- WP-164b delta a6d2973a..ca2a62bc: PASS
- CORPUS_MODE: push/PR -> shared; dispatch linux no input/shared -> shared; linux+standalone -> standalone; lint -> standalone (false&&..||'standalone'). && binds tighter than ||, operands returned; empty/null input falsy -> 'shared'.
- Create/use/remove steps all gate on env.CORPUS_MODE == 'shared'; lint builds no corpus.
- Figures: 219+41+27=287; 71+119+23+3=216; 71/287=24.7%; 3976+20656=24632. All match.
- check WP-164b exit 0 (7 paths); suite scripts exit 0.

### CI

- Run 3814 (ci.yml, jobs=linux, no corpus input) at ca2a62bc: all six jobs success. The linux job sealed 292 documents in 73 s (3980 KiB); the LibreOffice, schema and PDF checks each read the sealed corpus; schema 0 of 1368 parts fail; 6 of 6 PDFs passed.
