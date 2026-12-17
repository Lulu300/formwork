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
