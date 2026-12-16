# WP-187b report: document tools in the app

1. **New version.** "New version…" in a new "Document" group of 03 Document fields opens a window with the note (required), the author (newest history entry by version, else the first front matter author) and Minor/Major; Tauri `bump_version` runs `formwork_ops::bump_version` (ENC-06), then the form and summary are read again, so the version field shows the new version.
2. **History editor.** A small button beside it opens the whole `history` as a table (add, edit, move, remove; calendar per date; the profile's version table columns, version and date always, every key without a table; hidden keys kept, TPL-37). Saving calls the new `formwork_ops::edit_document` (approved 2026-12-16): `history`, `author`, `toc` set through the same guarded write and layout-keeping patch as `bump_version`, which now shares `rewrite_front_matter` with it.
3. **Check.** "Check" under 01 File (Markdown only): Tauri `check_file` → `formwork_ops::check_file` with the app's CLI for diagrams; `ID: message (line n)` in the UI language through the existing WarningList.
4. **Info.** Under 01 File, the language with its source and the profile the file names; "Info" opens the whole `document_summary` (the lines `formwork info` prints, then the front matter keys).
5. **Keys outside fields.** The Document group shows authors (one per line, only when no profile field is keyed `author` and no shown field reads it), `toc` (yes/no, "as the document has it" while unset) and `lang` read-only; changed ones join the conversion values and the write-back. Ops `Form` gains `author`, `toc`, `lang`, `history` and `hash`; core `apply_values` turns a multi-line `author` into a YAML list (`resolve_fields` shows it joined, FMT-06).
6. EN and FR texts; Vitest (`document-tools.test.ts`, `fields-section.test.ts`), core `fmt_06_an_explicit_author_of_several_lines_sets_a_list`, `fmt_06_an_empty_author_removes_the_key_unless_a_field_reads_it`, ops `edit_document_sets_history_author_and_toc_and_the_form_reads_them`, `enc_06_an_edit_from_an_older_reading_is_refused`, app `commands::tests::a_markdown_file_is_checked_bumped_and_its_history_and_keys_edited` (in-crate, accepted); spec §14, §6.2 and the GUIDE updated. `removeTag` made generic to reuse it for rows.

Coordinator points (2026-12-16), fixed in `5a31d304`: (c) no hidden drop: "No" writes `toc: false`, and an empty explicit value of a key no profile field is keyed by removes the key, so cleared authors remove `author` (an empty field value still means its default; `history`/`formwork` refuse any value). This also applies to CLI `--set key=` and MCP values (accepted for parity, kept in §6.2). (d) the history editor sends `expected` (SHA-256 of the text its form read); a file saved meanwhile is left as it is, the save fails with `ENC-06.source-changed` and the window shows the file's new history. That reused message says "during the conversion"; a wording for edits needs `message.rs` (not owned).

Open points: built-in theme Markdown gets Check and Info only (accepted). CHANGELOG "Library API" (`edit_document`, `DocumentEdit`, `Form` keys, `HistoryEntry` serde, the empty-value rule) is for WP-192. Rebased onto `e1eed17d` without conflict (old tips `3bf6ca59`, `b92ba36f`, `8e47844d` are now `796f27c3`, `96b2ba44`, `5a31d304`); the FIX-79 GUIDE overlap is gone. No screenshot was taken.

Cleanup: retained the worktree `target/` (17 GB), `app/node_modules` (107 MB) and the three scratch folders below (under 1.5 MB); the fw archives, the backup branch and `/tmp/formwork-187b*` files are removed.

## Evidence

- Base `e1eed17dd2ddf986f76e4ff3d871e0b2b813498f`; code tip `5a31d304352d6e4fb0bb41204e331970b96a3b25`, tree `c06b8847c9f687fb6540989b23a738c4fdb1f0f6`, branch `wp/187b-document-tools`; `fw` archived from the base; `RUST_TEST_THREADS=3`; 1-minute load 18.8 a minute before start, 21.7 at start.
- `fw verify WP-187b` at `5a31d304`: complete, 419 s: fmt, clippy ok; `cargo test` 1926 passed, 0 failed, 9 unavailable (Word, ONLYOFFICE, Typst, ECMA schemas not set up); tooling 71 passed; CLI build ok; npm ci/check/build ok; Vitest 549 passed; app clippy ok; app tests 135 passed, 2 unavailable; `cliPresent: true`.
- Earlier runs on base `9cd171a3`: `3bf6ca59` failed `npm run check` (readonly tuple in a test), fixed by `b92ba36f` (complete, 622 s); `8e47844d` passed every suite in 231 s but was stale from the FIX-79 overlap.
- Logs: `$TMPDIR/formwork-187b-verify3-XXXX.IkMwKjCcWv/WP-187b.{json,txt,log}` (this tip); `$TMPDIR/formwork-187b-verify2-XXXX.SfZO3QDBZW/` (`8e47844d`); `$TMPDIR/formwork-187b-verify-XXXX.7uleYYTSYY/` (`b92ba36f`) and its `run1-failed/` (`3bf6ca59`).

## Independent review

# WP-187b verification: PASS

Revision: tip 7d539cfe8f446ad554f0e48da81c15797850b60a (code 5a31d304), tree 081557481840932f0b3b493a939872140b0cf64e, base e1eed17dd2ddf986f76e4ff3d871e0b2b813498f, clean worktree before and after.

## Evidence
- fw archived from the base: `fw context` ok, `fw check` "scope OK (24 changed paths)".
- `fw verify WP-187b` (RUST_TEST_THREADS=3), complete in 293 s: fmt, clippy ok; cargo test 1926 passed / 0 failed / 0 ignored / 9 unavailable (Word, ONLYOFFICE, Typst, ECMA schemas); tooling 71 passed; CLI build ok; npm check/build ok; Vitest 549 passed; app clippy ok; app tests 135 passed / 2 unavailable; cliPresent: true. Files: WP-187b.{json,txt,log}, verify.out here.
- Criteria by test:
  1 New version, ENC-06: app `commands::tests::a_markdown_file_is_checked_bumped_and_its_history_and_keys_edited` (bump to 2.00, form shows it), shared `rewrite_front_matter` with the loop on concurrent change.
  2 History editor, TPL-37, FMT-10: ops `edit_document_sets_history_author_and_toc_and_the_form_reads_them` (comments, key order, unchanged entries byte-identical, version field reads 1.2 after edit), `enc_06_an_edit_from_an_older_reading_is_refused`, Vitest `document-tools.test.ts` (columns, kept keys, afterRefusal).
  3 Check: same app test (FMT-03 with line 1); `CheckDialog`, `check_file` via ops `check_file`.
  4 Info: `FileSection` summary + `InfoDialog` (document_summary).
  5 author/toc/lang: core `fmt_06_an_explicit_author_of_several_lines_sets_a_list`, `fmt_06_an_empty_author_removes_the_key_unless_a_field_reads_it`, Vitest `fields-section.test.ts`, app test (author list, `toc: false`, cleared author removed).
  6 EN and FR texts (48 keys each), spec §14/front-matter/app, GUIDE, report as last commit. No ignored tests added.
- Probe with built CLI, synthetic Markdown (comments, flow history, custom key): `version bump -m Fix --author Zed` appended one flow entry in the same style, kept the `# v` comment and key order, set `date` at the end. `convert --set author= --set toc=false --write-back`: author kept (default profile has an author field, so empty = default), `toc: false` appended, nothing else touched. `--set site= --set title=`: custom `site` removed, `title` kept (profile field). Front matter stayed tidy.

## Core change review
- Empty value removes a key only when no profile field has that field name; a profile field (with or without default) is skipped as before, so `title`, `version`, `date` etc. keyed by fields are safe. `history` and `formwork` with an empty value now error instead of being ignored (documented; a profile field of that name is still skipped). `remove` handles reserved keys by typed slot and custom keys by name; unknown keys are removed only when explicitly named with an empty value (accepted parity decision, §6.2 updated). The app only sends empty values for profile fields or for `author` when no field reads it.
- Author list: one line stays a scalar (`author: Eve` in the ops test; render uses the scalar form for a single item); several lines become a YAML list; FMT-06 read-back equal (the core test re-applies the same value and gets "no change"; resolve_fields joins with the separator).
- `edit_document`: same `rewrite_front_matter` (guarded `Source::replace`, `front_matter::update` patch) as `bump_version`; comments and order kept (ops test byte comparison); `HistoryEntry` has exactly the four known keys and the editor resends unseen columns as read (TPL-37); FMT-10 applied (form version follows the newest history entry).

## Findings
None blocking.
Minor notes (no fix required): ENC-06 reuse message says "during the conversion" for an edit (acknowledged in the report, needs message.rs); an empty value for a field of the form variant that the converting variant lacks would now remove that key (edge case, the app keeps both variants aligned).

## Unavailable checks
Word, ONLYOFFICE, Typst, ECMA schema tests (9) and 2 app tests are unavailable on this machine (counted by verify). No GUI check or screenshot was run.
