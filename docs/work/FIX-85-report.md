# FIX-85 report

Base `4bb58de9e690e772e51bfeeae5f6a82bcabcdbdd` (rebased from `4f848cbd`), branch `fix/85-gate-cleanup`, code tip `143426a64d0a81953ec945c99c27b02e79cd4e1c`.

1. **Name.** `files::attributes_warning` is now `files::replaced_warnings`, in all callers (`convert.rs`, `document.rs`, `files/claim.rs`, `files/source.rs`). No behaviour change.
2. **Wording.** New `ENC-06.edit-refused` (EN, FR) for a history or document edit made from an older reading; `rewrite_front_matter` uses it, the conversion keeps `ENC-06.source-changed`. The text still starts "`{path}` changed since it was read" because the app test `commands::tests::a_markdown_file_is_checked_bumped_and_its_history_and_keys_edited` (outside Owns) asserts "doc.md changed". ENC-06 row gets one sentence.
3. **Other-variant keys.** `markdown_job` (`convert.rs`) now has the whole family (`load_chosen` returns the `VariantPackage`) and drops an empty explicit value whose key a field of any variant reads, before `apply_values` (`crates/core/src/front_matter.rs` is not in Owns, so the rule sits in ops). Review FIX: the kept key now warns, `FMT-06.other-variant-key` (EN, FR), naming the key and saying another variant reads it; FMT-06 row in `docs/pitfalls/FMT.md` and §6.2 in `docs/spec/front-matter.md` state the rule. Test `an_empty_value_keeps_a_key_that_another_variant_reads` covers both cases and asserts the single warning (fails without the filter).
4. **Evidence.** ENC-06 gains FIX-79's four tests, FIX-84's two home tests and WP-187b's `enc_06_an_edit_from_an_older_reading_is_refused`.
5. **Flush warning.** Wired through `profiles::save_with_flush_warning` / `flush_warning` (no second helper): `bundles.rs` (`install_flushed`), `marking.rs`, `templates.rs` (replace, edit texts, bake), `template_check.rs` (restore), `themes.rs`, `variants.rs` (add, remove, set default). **Test not added**: an injected unsupported flush needs a hook in `crates/core/src/home.rs` (not in Owns; `flush` is private and local disks never refuse). Open point for the coordinator: widen Owns with `home.rs` for a hidden test switch, or accept the unit coverage of `flush_with`.
   Updated FIX-84 silent-caller list: still silent are `Config::save`, `pending.rs`, `save_blank_profile`, `template_check::repair_template` (returns a bool), `previews.rs`, `copy_checked`, `store.install_file`/`keep_previous` in the restore and replace paths, and the app saves in `app/src-tauri/src/themes.rs`.

## Checks

`fw check FIX-85` ok (16 paths). `fw verify FIX-85 --base 4bb58de9...` (fw archived from the new base, 3 test threads, temporary FORMWORK_HOME) at `143426a6`: cargo test 1972 passed, 9 unavailable; tooling 74; npm 578; app 142 passed, 2 unavailable; none failed. An earlier run failed the app test above (old text), fixed in the second commit. Evidence: `$TMPDIR/formwork-fix85-ev.XXXX.djEX34jmHx`.

## Retained

Worktree and `target/`, the evidence folder above; the temporary home and fw archive are removed.

## Independent review

## FIX-85 review

Base 4f848cbd263cea4af03a81f0a225cf5e86a57e31, tip b7334e15cecc37f2b861eccfd726a3afc3795e43 (clean, tree 9ba59f97).
Verdict: FIX (one finding; everything else passes).

### Evidence
- fw check FIX-85: scope OK (17 paths). fw verify FIX-85 (fw archived from base, 3 threads, temp FORMWORK_HOME): cargo 1972 passed/0 failed/9 unavailable; tooling 74; npm 578; app 142 passed/2 unavailable.
- node scripts/fw/pitfalls.mjs passes. All 7 new ENC-06 evidence entries name existing tests (ops.rs:659, outputs.rs:635, files/source.rs:232 and :265, home.rs:467, :348, :364).

### Findings
1. crates/ops/src/convert.rs:947 (`keeping_family_keys`, :1112): the new drop of an empty explicit value is silent. Scenario: profile `corp` has `reference` only in variant `fr`; `formwork convert doc.md --lang en --set reference= --write-back` (or MCP `values`, or the app metadata form) now keeps `reference: R-1` in the file with no warning, where before it was removed. The user's explicit clear is ignored without a message. AGENTS.md: every drop warns with its pitfall ID. No docs/spec or pitfall text states the rule either (docs diff has only ENC.md and evidence). Fix: emit a warning (FMT-xx or another fitting ID, EN+FR text) naming the key and that another variant reads it, and document the rule. Same-variant empty values are already silent in `apply_values` (core, pre-existing), so only the new drop is in scope.

### Checks passed
1. Rename: `replaced_warnings` only renames; callers in convert.rs, document.rs, files/claim.rs, files/source.rs; no `attributes_warning` left in code.
2. `ENC-06.edit-refused` is used only in document.rs `rewrite_front_matter` (refused edit); convert.rs keeps `enc_06_source_changed`. EN/FR read well, catalog test updated; ENC.md row has one added sentence.
3. Rule: `load_chosen` now returns the VariantPackage so the whole family is known; theme path also covered. Test `an_empty_value_keeps_a_key_that_another_variant_reads` covers keep and remove. `edit_document` (document.rs:276) does not use `apply_values` (history/author/toc only), so the rule does not touch it; the app edit_document command goes through it. `--set key=` (CLI/MCP) and the app form go through `markdown_job`, so they share the rule. naming.rs:22 calls apply_values unfiltered (filename only, harmless).
5. One helper (`profiles::save_with_flush_warning` / `flush_warning`) used in bundles, marking, templates (replace, texts, bake), template_check (restore), themes, variants (add, remove, default). No second helper. Silent-caller list matches grep: profiles.rs:218 (blank profile save), template_check.rs:189 (repair), previews.rs:155, install_file/keep_previous, copy_checked, Config::save, app themes.rs:163/760. Missing end-to-end test accepted by the coordinator.

### Round 2 (base 4bb58de9, tip cc02a285)
PASS. fw check FIX-85: scope OK (19 paths). Commits 3-5 of round 1 are identical after the rebase (range-diff `=`); only 143426a6 and cc02a285 are new.
- Finding 1 fixed: convert.rs `keeping_family_keys` warns `FMT-06.other-variant-key` (EN/FR name the key) only for an empty value whose key is not a chosen-variant field and is read by another variant; chosen-variant fields stay silent as apply_values skips them.
- FMT.md FMT-06 row and docs/spec/front-matter.md §6.2 state the rule.
- Test `an_empty_value_keeps_a_key_that_another_variant_reads` asserts exactly one FMT-06 warning with key `reference`, and `note` removed: passes. core message tests pass (11).
