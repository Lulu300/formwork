# WP-164a report
Base 961a41f1544297207f2faa88af47d9362a82bc00; tip 9383f4e59cf342001e594392ed768fbdf2407571 (code at 398302e7, docs-only commit on top); tree ce80e619.
1. convert-fixtures.sh: stage per producer, duplicate-name, zero-test filter, missing output, empty corpus, ZIP + word/document.xml checks; selections printed (78 torture docs, 154 exported, 2 excluded fm-toml convert-error; 119 fixtures). Functions sourceable; standalone use unchanged.
2. schema-check.sh: archive check before schema download; manifest + part counts printed; FORMWORK_DOCX_FOLDER for tests; xsltproc failures named.
3. scripts/fw/corpus.test.mjs: 8 tests (corrupt archive mixed with valid, missing main part, duplicate name, zero-test log, torture exclusions, empty corpus, usage, schema-check end to end).
4. docs/work/CORPUS-CHECKS.md: checks table and 292-document / 1368-part manifest baseline (two identical local runs, macOS, dev profile).
Evidence: fw verify exit 0 (cargo 1911 pass, node 61, npm 513, app 134), scripts suite ran (ShellCheck 0.12.0, actionlint 1.7.12), fw check OK before/after. Logs in $TMPDIR/formwork-164a-XXXX.Bdq6jMftEQ/verify, $TMPDIR/formwork-164a-XXXX.Bdq6jMftEQ/scripts-suite, run1/run2.out.
Open: CI Linux must run Schema check (and LibreOffice check) at tip and its manifest lines must equal the baseline in CORPUS-CHECKS.md (acceptance 3); Mac baseline not Linux.
Cleanup: removed fw archive and a stale stage dir; kept scratch $TMPDIR/formwork-164a-XXXX.Bdq6jMftEQ and worktree target/.

## Independent review

# WP-164a review: PASS
Base 961a41f1544297207f2faa88af47d9362a82bc00, tip 9383f4e59cf342001e594392ed768fbdf2407571 (tree ce80e619), clean worktree before and after. fw archived from the base.
Evidence
- fw context and check: scope OK (4 paths).
- fw verify (exit 0, 295 s, 3 jobs/threads): cargo 1911 pass (8 unavailable), node 61, npm 513, app 134 (2 unavailable), CLI build ok. Logs: WP-164a.json/.log/.txt here.
- fw suite scripts: ShellCheck 0.12.0 on all tracked scripts and actionlint ran, no findings (CI-scripts.*).
- corpus.test.mjs 8/8 pass, 0 skipped. Acceptance 1: tests "torture filter that selects no test", "torture exports ... missing output", "empty corpus", "invalid archive among valid", "without its main part". Acceptance 2: "invalid archive among valid documents", "without its main part", "duplicate synthetic output name" (nonzero + fixture name), "schema check stops on an incomplete corpus", "keeps its standalone usage"; stage dir cleaned by the EXIT trap (no formwork-stage left after my full run).
- Acceptance 3: I ran FORMWORK_CARGO_PROFILE=dev scripts/schema-check.sh at the tip on macOS: 292 documents, 1368 parts, 0 failures; 78 torture docs, 154 exported, 2 excluded; 119 fixtures. My manifest equals the manifest block in CORPUS-CHECKS.md exactly (diff clean). The baseline is at 398302e7; the tip differs only by that docs file. Manifest lines are LC_ALL=C sorted and independent of the platform, so the Linux comparison is deterministic.
CI use
- ci.yml calls schema-check.sh, libreoffice-check.sh and pdf-check.sh with no arguments; all convert via convert-fixtures.sh standalone, unchanged usage. New env var FORMWORK_DOCX_FOLDER is opt-in only. Intentional exclusions (known/convert-error in .expect) are accepted and printed. Network is needed only for the schema download, now after the archive check.
Unavailable: Linux CI run (pending, coordinator); Windows.
No findings.

## Linux comparison (coordinator)

ci.yml run 3797 (jobs=linux) on 9383f4e5: all six jobs passed; the 292 `manifest` lines of the linux job equal the Mac baseline in CORPUS-CHECKS.md line for line.
