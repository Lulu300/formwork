# WP-185 report
- Base d380f09d, tip a38efbe9, tree df482579. Commits: 008c7c93, a38efbe9 (second moves the HDG-05 sentence to its own comment line, since crates/cli tests, outside Owns, expect "# Title (required)" alone).
- Changes: multiple fields as YAML lists (default lines, else one sample; TPL-41 comment); one comment above lang/profile; author list comment (FMT-06); title comment on first heading (HDG-05); "also fills the document property X" (TPL-40); commented toc and formwork block with 13 options + theme + pdf; FR and EN. Spec 6.2 updated.
- Proof: new tests failed on the old starter (4 failures: multiple, property, switches, FR/EN fixture), pass now. Built-in profile and synthetic multiple/source/property profiles convert with no warning.
- Verify (archived fw, scratch $TMPDIR/formwork-wp185-XXXX.s6JdTO13FW): full run complete 328.7 s; cargo test 1910 ok / 0 failed / 9 unavailable; tooling 51; npm 495; app 134 / 2 unavailable. First run failed 2 CLI/MCP tests (log in $TMPDIR/formwork-wp185-XXXX.s6JdTO13FW/first-failed), fixed by commit 2.
- Open: a single-name multiple author writes scalar (renderer limit); none else.
- Cleanup: scratch kept at $TMPDIR/formwork-wp185-XXXX.s6JdTO13FW, fw archive $TMPDIR/formwork-fw-XXXX.1qhsn7joFR to remove; worktree and target kept.

## Independent review

# WP-185 review: PASS

Revision: tip a38efbe959c6eff1e020e1fe5f5859380a4eb4b3, tree df4825790abb35075cc19c0380220e1c4d4d1fd5, base d380f09dcb60d269becbd5d054820997989442ad. Worktree clean at the tip.

## Evidence
- fw archived from the base: `fw context` OK; `fw check WP-185` "scope OK (3 changed paths)": crates/ops/src/starter.rs, crates/ops/tests/all/starter.rs, docs/spec/front-matter.md (all in Owns).
- `fw verify WP-185` (fresh scratch, 3 threads): complete 315 s. cargo test 1910 passed / 0 failed / 9 unavailable; tooling 51; cargo build -p formwork ok; npm test 495; app native 134 passed / 2 unavailable. Fmt and clippy ran inside the rust suite. JSON, txt, log: WP-185.json/.txt/.log and verify.log in this folder. Unavailable cases are the usual engine/platform skips (not inspected one by one).
- Criteria against tests (crates/ops/tests/all/starter.rs):
  1. multiple as list + TPL-41 comment, FR/EN, convert with no warning, "!related: Spec A": `tpl_41_a_multiple_field_is_a_list_with_a_comment_and_converts_without_a_warning`. Author reports 4 new tests failing on the old starter.
  2. `the_starter_shows_every_front_matter_option_and_it_parses_when_uncommented`: uncomments the block, parses with zero warnings, 13 options (equals OPTION_KEYS in front_matter.rs:798, all 13 in SWITCHES plus theme and pdf) and toc; FR/EN comments in the Help tables.
  3. profile/lang comment, author list (FMT-06) in the author comment, HDG-05 line under the title comment (existing FR/EN fixture updated), TPL-40 "also fills the property" in `tpl_40_...` (first field is not an "also").
  4. `the_starter_of_the_built_in_profile_converts_without_a_warning` (check + convert, no warnings); synthetic profile with multiple, source-shared line and property fields converts with `warnings == []`. Spec 6.2 paragraph in docs/spec/front-matter.md updated.
- Hand check: `formwork new --profile default` in a temp FORMWORK_HOME produces a clear starter (lang/profile comment, title comment with the HDG-05 sentence, author list comment, commented toc and formwork block with 15 commented lines each with a note); `formwork convert` on it printed no warning. I did not hand-build a synthetic profile; the synthetic cases rely on the tests above.

## Judgement on the one-name multiple author
Acceptable. `set_list("author", ...)` stores a Vec; a single name is written as a scalar, which FMT-06 accepts and reads back as one author. The author comment already says "One name, or a list". No fix needed.

## Findings
None blocking. Nits (no action required): `toc` comment says "leave it out (`false`)", slightly loose; the doc comment on `document_starter` in starter.rs has one over-long line (cosmetic; fmt passed).

Cleanup: temporary fw archive, scratch and FORMWORK_HOME removed. Unavailable checks: none beyond the suite's own skips.
