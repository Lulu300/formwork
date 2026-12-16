WP-163b report (tip e90f2819b8b9987a03c230ed27a6211d44a0c7d0, base 961a41f1)
Changes: scripts/fw/pitfalls.mjs (inventory active/moved/retired, fixture name match, test discovery, checks), pitfalls.test.mjs (synthetic invalid refs, one manual-only example, repo index passes), docs/work/pitfall-evidence.json (4 seeded IDs: ENC-06, TPL-41, WRD-11, FMT-07 with 5/7/4/5 real test names; baseline of 256 IDs), docs/pitfalls/README.md, docs/work/FW.md. checks.mjs unchanged: the check runs in the tooling suite via pitfalls.test.mjs.
Rules: errors for unresolved ID, missing file, test name mismatch, expired/future manual check, expired exception, new ID (not in baseline) without passing test or manual check. Skipped (#[ignore], skipped: print) = warning, no evidence. Historical IDs advisory.
Inventory: 255 active, 1 moved (ENC-05), 0 retired. Active evidence: 4 test, 0 manual, 89 fixture-name-only, 162 unknown; advisory backlog 251.
Vs SPEC section 15 (one fixture per ID): fixture folder names match 90 of 255 active IDs. The pitfalls README line claiming fixtures use the same ID was reworded. Proposed policy change (needs your approval, not made): replace the section 15 fixture-per-ID wording by the evidence index rule.
Verify: ./fw verify from archive at base, load 19-30, 3 threads: full pass in 618 s; cargo 1910 pass/9 unavailable, node 59 pass, npm 513, app 134 pass/2 unavailable. Log: $TMPDIR/formwork-wp163b-XXXX.xSKAttELr7/WP-163b.json, .log. fw check OK before and after.
Open: ENC-06 read-only test returns silently as root and is not detected as skipped; no manual-only seed in the real index.
Cleanup: removed the fw archive temp dir; scratch kept (formwork-home-* inside).

## Independent review

# WP-163b review: PASS

Revision: tip e90f2819b8b9987a03c230ed27a6211d44a0c7d0, base 961a41f1544297207f2faa88af47d9362a82bc00, clean tree. fw archived from the base.

## Evidence
- fw context / check: "WP-163b scope OK (5 changed paths)", all paths inside Owns.
- fw verify WP-163b (RUST_TEST_THREADS=3, CARGO_BUILD_JOBS=3, fresh scratch): complete. cargo 1910 pass / 0 fail / 9 unavailable; node 59 pass; cli build ok; npm 513 pass; app cargo 134 pass / 2 unavailable. Files: WP-163b.json, .log, .txt, verify.log in this folder.
- `node scripts/fw/pitfalls.mjs` (inventory.txt): 255 active, 1 moved (ENC-05 to PDF-01), 0 retired (matches 256 rows in docs/pitfalls). Classes: 4 test, 0 manual, 89 fixture name only, 162 unknown; advisory 251. §15 comparison: fixture names match 90 of 255.
- Acceptance 1: inventory and class separation present; fixture names never counted as coverage. The 4 seeded IDs list 5/7/4/5 tests. All 21 exist, none ignored, each has real assertions (spot-read the ENC-06 read-only, PDF, CLI, guarded-write and FMT-07 starter tests).
- Acceptance 2: errors for unresolved ID, missing file, name mismatch, expired/future manual check, expired exception, new ID without evidence; skipped gives a warning and no evidence; baseline (256 IDs) advisory with size printed. Covered by "invalid references are explained" (9 errors asserted) and "a new ID without evidence is rejected...".
- Acceptance 3: synthetic invalid refs and a manual-only valid example in pitfalls.test.mjs. The §15 comparison is printed. README wording changed (descriptive: "use the same ID" claim removed); no SPEC or policy change made, the proposal is only in the report.
- Cost: pitfalls tests run in 0.11 s; the script alone in 0.04 s. No noticeable slowdown of the tooling suite.
- Date logic: `today` defaults to the real date but is injectable; unit tests fix it at 2026-12-16. The repo index has no manual checks or exceptions, so nothing expires today. A future `until` date will fail CI after it passes. That is the intended "expired" rule, not a defect.

## Observations (not blocking)
1. scripts/fw/pitfalls.mjs discoverTests: `#[cfg(unix)]`/`#[cfg(windows)]` gates are not read, so on a Windows run the evidence for the cfg(unix) ENC-06 tests counts although they do not run. The index check reads source, not results.
2. crates/ops/tests/all/ops.rs:637-640: the ENC-06 read-only test returns silently as root, and the checker cannot detect it (author reported this).
3. No manual-only seed in the real index (the brief asked for one only in synthetic examples; satisfied).

Unavailable checks: 9 cargo and 2 app tests reported unavailable by verify (native or engine absent), same as the author's run. Temporary archive and scratch removed.
