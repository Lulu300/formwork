# FIX-78 report (round 2)

Changes: WRD-11.conflict (places or fields of one key edited differently: first wins, warning names both values; same edit gives none), WRD-11.toc-removed (toc: true dropped when the document has no TOC field, template TOC counts), WRD-11.split (punctuation-joined list reads more values than stored; narrower rule accepted). EN+FR messages, spec section 8, WRD-11 and TPL-41 rows updated.
Round 1 findings fixed (tests only): synthetic/read_back.rs one field with two places edited differently (conflict) and identically (none); field_read_back.rs template-held TOC keeps toc with no warning.
Evidence: base 0372b3750f15817c11e603267d87ece0377d06a8, tip 8475c2375c8ad6ba58d032f1674e14d69dde07db, tree b5eeb65c320c5832eb92450ad3eace7d8f72ae97. fw check OK (9 paths); fw verify PASS: cargo 1910 passed/0 failed/9 unavailable, node 51, npm 495, app 134 (2 unavailable). Log: $TMPDIR/formwork-fix78-scratch-XXXX.xXl9LAn3jr/verify.log
Open points: none (STATUS is the coordinator's).
Cleanup: archived fw $TMPDIR/formwork-fw-XXXX.etzNTTfcPB and this scratch kept for review; worktree target/ kept; earlier scratch folders formwork-fix78-scratch-* removable.

## Independent review

# FIX-78 review: FIX

Revision: tip e35a999f2d25833b11c183262ed434b1519ba1a4 (tree e26ba489...), base 0372b3750f15817c11e603267d87ece0377d06a8. Clean worktree. fw archived from the base.

## Evidence
- `fw context FIX-78`, `fw check FIX-78`: scope OK (9 changed paths, all inside Owns plus the 2026-12-16 widening).
- `fw verify FIX-78` (RUST_TEST_THREADS=3, CARGO_BUILD_JOBS=4): complete. cargo test 1908 passed/0 failed/0 ignored/9 unavailable; node 51; cargo build -p formwork ok; npm test 495; app 134 (2 unavailable). Same counts as the author. JSON and logs: verify.log, FIX-78.json/.log/.txt in this folder.
- Criteria by test:
  1. Conflict, key and both values: `wrd_11_two_fields_of_one_key_edited_differently_warn_and_the_first_wins` (controls.rs:1217); same edit gives none (same test, last block); `wrd_11_the_first_field_that_differs_wins_for_a_key` expects `WRD-11.conflict`.
  2. Deleted TOC: `wrd_11_a_deleted_table_of_contents_drops_toc` (field_read_back.rs:213), including the unedited round trip with `toc: true` giving no warning.
  3. Split: `tpl_41_a_value_holding_a_comma_or_a_reserved_key_keeps_its_values` (text read, count 3) and `tpl_41_a_comma_joined_value_holding_a_comma_survives_edits_of_its_neighbours` (2 read for 2 stored: no warning). Rule matches the coordinator decision (only when more come back than were stored; only punctuation separators).
  4. Both languages: message/tests.rs EN and FR for conflict, split, toc-removed. Spec §8 (docx-to-md.md), WRD-11 and TPL-41 rows updated; FMT-06 untouched (no change needed).
- False positives, by reading and probe:
  - Unchanged document: only readings that differ from the record text enter `differing`, so none; covered by the unedited TOC round trip and existing "unedited gives no warning" tests.
  - Bound copies (TPL-38): `OpenedDocx::open` syncs the copies in memory before read-back, so a drifted copy is already one value and gives only TPL-38. No double warning.
  - Whitespace only: comparison uses trimmed record text, and `applied` goes through `chosen`/`set` (trim, ISO dates), so equal edits in different shapes compare equal.
  - toc-removed: uses `toc::find` on the main part, the same complex-field detection used to place the TOC at generation; Block::Toc always writes a TOC field, so a Formwork document with `toc: true` always has one. Word and LibreOffice saves keep the TOC as a complex field (LibreOffice inside an sdt, which `fields()` walks). A `w:fldSimple` TOC would not be seen (not produced by either; same limit as the rest of the code). No false positive found.
  - Probe (temporary detached worktree, removed): a single cc place edited gives only `WRD-11.changed`, empty/identical gives none.

## Findings
1. crates/docx/src/template/read_back.rs:284-290 (the `differing[1..]` branch, several places of one field edited differently) has no test. Acceptance 1 names "two places or two fields" and criterion 4 asks a synthetic test for each case; the added test only covers two fields reading one key (controls.rs:1217). Add a synthetic case with one field read in two places (for example a `text:` field with two occurrences, or a cc tag in two parts) edited differently, plus an identical edit with no warning. I could not build one from the controls fixture: its summary control has a single place.
2. crates/docx/tests/all/field_read_back.rs:213 (or synthetic/read_back.rs): acceptance 2 says "keep a TOC that the template itself holds"; no test shows `toc: true` kept when the TOC comes from the template (and the body has none). The code appears right (`toc::find` searches the whole main part) but it is unproven. Add that case.

Not findings: no WP-00 changes; no ignored tests; no out-of-scope edits. STATUS `join: comma` limit is for the coordinator (author noted it).

## Unavailable
Checks reported unavailable by verify (9 cargo, 2 app) are the platform ones counted identically by the author; no Word/GUI check was needed.

Cleanup: archived fw, verify scratch and probe worktree removed. Retained: this folder.

# Round 2: PASS

Revision: tip 8475c2375c8ad6ba58d032f1674e14d69dde07db (tree b5eeb65c...), base 0372b375. Clean worktree; diff from e35a999f is tests only (2 files).
- Finding 1 fixed: `wrd_11_one_field_edited_differently_in_two_places_warns_and_the_first_wins` (synthetic/read_back.rs:~455): one field `approbateur` with two occurrences, different edits give changed + conflict with the exact message, the same edit gives only changed.
- Finding 2 fixed: `wrd_11_a_table_of_contents_held_by_the_template_keeps_toc` (field_read_back.rs:~240): `toc: true` kept, no toc-removed, unedited round trip identical. Note: the test relies on the built-in default document carrying a TOC with no body marker; it proves the kept-when-field-present behavior, which is the code path, so accepted.
- `fw check FIX-78`: scope OK (9 paths). `fw verify FIX-78` (3 test threads): cargo 1910 passed/0 failed/9 unavailable, node 51, build ok, npm 495, app 134 (2 unavailable). Logs: verify-round2.log, FIX-78-round2.json.
- Temporary archive and scratch removed.
