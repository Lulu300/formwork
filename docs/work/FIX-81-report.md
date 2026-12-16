# FIX-81 report (implementer)
Base 696dc85420bc0893b72fd33aa71531693c79447b. Verified tip 157066f6 (before test rename); current tip 13e09dc693bc86909a01884abe9a9d5495fa449f.
- Acceptance 2: reuse.rs reads the whole body back when the Normal style is numbered (wrong hashes in 186 documents before); wrong-kind list definitions were already correct. Two equality tests added.
- Acceptance 1: shared convert::damaged_template names profile, language, template (Error::Usage, key PRF-13.template-damaged, EN+FR); used by convert and by render_preview, preview reads and theme variant load. PRF-13 row, spec sentence, message tests, two prf_13 tests.
- fw verify at 157066f6: cargo 1921 passed/0 failed/9 unavailable; tooling 62 passed/1 failed (565 s). Failure: pitfalls evidence index needs PRF-13 in docs/work/pitfall-evidence.json (not in Owns). Logs: $TMPDIR/formwork-fix81-XXXX.U9bguraWj3/FIX-81.log, FIX-81.txt, FIX-81.json.
- Open: widen Owns by docs/work/pitfall-evidence.json (add PRF-13 tests: outputs.rs and previews.rs prf_13_*), then rerun verify.
- Note: Error::Usage doc in core/error.rs says usage.* entries; not in Owns, left as is.
- Cleanup: temp fw archive in $TMPDIR/formwork-fw-*, scratch kept.

## Update (base 7203e60b, tip 8e5f99f9b1644e9f88cceb18b9bc5537a3ca38d3)
- Added PRF-13 to docs/work/pitfall-evidence.json (two prf_13_ tests); fixed Error::Usage doc in crates/core/src/error.rs. fw check: scope OK (11 paths).
- fw verify at the exact tip, 3 threads: cargo 1921 passed/0 failed/9 unavailable; tooling 63 passed/0 failed; npm 535 passed; app 134 passed/2 unavailable. First attempt was killed at my 10 min background limit (no result); rerun complete. Logs: $TMPDIR/formwork-fix81-XXXX.U9bguraWj3/FIX-81.log, FIX-81.txt, FIX-81.json; earlier failed run in run1/.

## Round 1 FIX (tip c3c9ba0d14baf0d4a4a616b727076a83f7a96188, base 7203e60b)
- Note 1: reuse.rs now finds the default style by name through Package::find_style_id("Normal"), the lookup behind write/styles.rs added_style_base, so any style id works; test the_selective_read_back_agrees_with_a_numbered_default_style_of_another_id (id Standard). Not shared via added_style_base itself: re-exporting it needs write.rs, outside Owns.
- Note 2: left as a note in the code comment: the second Styles::read parse is not avoidable without changing write.rs (outside Owns).
- fw check: scope OK (11 paths). fw verify (3 threads) complete, 214 s: cargo 1922 passed/0 failed/9 unavailable; tooling 63; npm 535; app 134/2 unavailable. An earlier run (run3/) failed once on npm run build (ENOENT .svelte-kit/types/route_meta_data.json, a SvelteKit sync race, not related to the change); its log is kept. Logs: FIX-81.log/txt/json here.

## Independent review

# FIX-81 review: PASS

Base 7203e60b31c7145d9d2770f30b3ecfc708812396, tip 8e5f99f9b1644e9f88cceb18b9bc5537a3ca38d3 (clean worktree, tree 1e94a767).
Checks run with fw archived from the base.

## Evidence
- fw context: brief, §6.1, §8 and PRF-04 printed. fw check: "FIX-81 scope OK (11 changed paths)".
- fw verify (3 threads, fresh scratch, 381 s): cargo 1921 passed/0 failed/9 unavailable; node tooling 63/0 (includes the pitfall evidence index test); formwork build ok; npm 535/0; app 134 passed/2 unavailable. Log: verify.log (JSON copied here if the tool wrote one).
- Acceptance 1: `convert::damaged_template` (crates/ops/src/convert.rs:1547) returns `Error::Usage(prf_13_template_damaged(id, lang, path))`, key `PRF-13.template-damaged`. Convert (load_chosen) and the three preview paths (previews.rs render_preview x2, installed_previews, ThemeSample::variant) use it. CLI/MCP/app share the ops error. Messages EN and FR exist (message.rs, English text pinned in message/tests.rs). `assert_damaged_template_error` checks key, profile, path and both languages' wording. Tests `prf_13_a_damaged_template_is_named_in_the_conversion_error` (outputs.rs) and `prf_13_a_damaged_template_is_named_in_the_preview_errors` (previews.rs, render and read) are real. Evidence index lists both under PRF-13; PRF.md row and profile.md sentence added; Error::Usage doc updated.
- Acceptance 2: reuse.rs:73 reads the whole body when Normal carries numbering, otherwise the selective path as before. Two equality tests (numbered Normal; wrong-kind list definitions) compare selective against full read-back. Author states the wrong-kind case was already correct and numbered Normal was a real bug; I did not re-run the tests against the base reuse.rs (no worktree edits allowed).
- Synthetic fixtures only.

## Findings (advisory, not blocking)
1. crates/docx/src/reuse.rs:73: `Styles::read` is parsed on every conversion that reaches block_hashes, even for ordinary templates (extra styles.xml and numbering parse; write.rs:224 already does the same). The cost is small but not strictly zero, contrary to the "no cost on ordinary templates" expectation. The read-back saving is kept.
2. crates/docx/src/reuse.rs:73: `numbering_of("Normal")` takes the style id "Normal". A template whose default style has another id (e.g. a localized styleId) would keep the old wrong hashes, while write/styles.rs:198 finds Normal by name (`find_style_id`). Consider using the same lookup; no test or brief criterion requires it.
3. convert.rs:1550: the match now also accepts `Error::Profile`. It only turns into PRF-13 when a template entry read really fails with Io, so other profile errors pass through. Fine.

## Unavailable checks
cargo 9 and app 2 tests report unavailable (tools or platform not present), same as the author's run. No Word/LibreOffice check was needed.

Temporary archives and scratch removed.

# Round 2: PASS

Tip c3c9ba0d14baf0d4a4a616b727076a83f7a96188 (same base, clean worktree, tree ecc993a6).
- Diff 8e5f99f9..c3c9ba0d touches only crates/docx/src/reuse.rs. The default style is now found by name (`docx.find_style_id("Normal")`, as the writer does), then `numbering_of(id)`. This resolves advisory 2. New test `the_selective_read_back_agrees_with_a_numbered_default_style_of_another_id` renames the style id to `Standard` (and its basedOn/next references) and numbers it. Advisory 1 is kept as an accepted code comment.
- Minor: the new comment at reuse.rs:75 has one line over the usual width (cosmetic only, no rustfmt failure seen in verify).
- fw check: scope OK (11 paths). fw verify (3 threads, 200 s): cargo 1922 passed/0 failed/9 unavailable; tooling 63/0; build ok; npm 535/0; app 134 passed/2 unavailable. Logs: verify2.log, FIX-81-round2.json.
- Not re-run against the old code: that the new test fails without the fix. Temporary archive and scratch removed.
