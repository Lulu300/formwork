# WP-190 report — Plain mode reads fields through template marks

Base `2051dd38078ed73e8397565fa3c420d63b1c496e`, implementation commit `67bfc01a`, branch `wp/190-plain-marks`.

## Changes

- `crates/docx/src/template/read_back.rs`: `plain_read_back` builds a field record from the profile for each `cc:`, `prop:` and `choice:` field (title fields left to `plain_title`). Its recorded text is what the field shows without a value (`resolve_fields` on an empty front matter), and the normal `read_back` runs on it. A value equal to the profile default therefore reads as unchanged and is not written. Lists, `multiple`, dates, choices, conflicts, the version table (found by its header, as for pre-4.0.4 files) and FMT-10 follow the normal rules. Dates are read in the proofing language of the document's styles, which conversion sets to the document language (TPL-14). `in_plain_mode` drops the warnings for values read, missing places and added rows. It maps each drop or guess to a WRD-09 message. `text:` fields are listed in one `WRD-09.text-fields` warning. `blank_record` is shared with `record`.
- `crates/docx/src/lib.rs`: the plain branch renders the front matter that was read, then places the title as before.
- `crates/core/src/message.rs`: 9 WRD-09 messages (text-fields, bad-date, no-option, several-options, several-values, conflict, split, history-row, history-date), EN and FR. No new pitfall ID.
- Docs: SPEC §6.3 and §8 (new "Plain mode reads the fields through their places" paragraph), WRD-09 row, and the WRD-11 sentence on files without a record.

## Acceptance

1. `cc:` (the `formwork:<key>` marks included), `prop:` and `choice:` fields are read, choices and `multiple` included. `text:` fields are unread, with one warning. The version table is read when the profile describes it. Evidence: `marks::wrd_09_plain_mode_reads_the_marked_fields` and `field_read_back::wrd_09_plain_mode_reads_the_content_controls_and_the_version_table`.
2. Defaults are not written, and drops or guesses warn with WRD-09. Evidence: `field_read_back::wrd_09_plain_mode_leaves_out_defaults_and_values_it_cannot_read`, the several-options case in the marks test, and `template::read_back::tests::wrd_09_plain_mode_warns_what_it_leaves_out_or_guesses`.
3. Synthetic marked DOCX without its part: tests above. LibreOffice: `marks_libreoffice::wrd_09_a_document_saved_by_libreoffice_reads_its_fields_through_the_marks` ran on this Mac with a private LibreOffice profile.

## Checks

- `fw check WP-190`: scope OK, 10 paths.
- `fw verify WP-190`, run from the base archive with `RUST_TEST_THREADS=3` and a temporary `FORMWORK_HOME`: complete. fmt and clippy OK. cargo test: 1943 passed, 0 failed, 9 unavailable (Word, ONLYOFFICE, Typst, ECMA schemas). node: 74 passed. CLI build OK. npm: 549 passed. app: 135 passed, 2 unavailable. Log: `$TMPDIR/formwork-wp190-scratch-XXXX.wpa59NHhIp/WP-190.{json,log,txt}`.

## Open points

- LibreOffice 26.8.3.1 keeps the Formwork custom XML part on a DOCX save. The LibreOffice test therefore strips the part after the save. The WRD-09 trigger ("Files saved by LibreOffice … lose the custom XML part") may hold only for older versions or Google Docs.
- `docs/GUIDE.md` (around line 116) still says a file without Formwork data "gives the front matter it had, without a warning". It needs an update, along with a CHANGELOG entry. Neither file is in Owns.
- Without the part there is no embedded profile id, so the profile is the requested one or the default, as `ops` already picks it.
- Two authors joined with `, ` always warn `WRD-09.split`, since they cannot be told apart from one author holding a comma.
- A `version` equal to the highest `history` version is not written (FMT-10 gives it back).
- Every `cc:` target is read, not only `formwork:` marks, so the default profile's `cc:title`-style controls are read too.

## Independent review

WP-190 review at 5e06bd9e: PASS. Notes: GUIDE.md ~116 and CHANGELOG stale (outside Owns, in report open points).

- Acceptance 1–3: `marks::wrd_09_plain_mode_reads_the_marked_fields`, `field_read_back::wrd_09_plain_mode_reads_the_content_controls_and_the_version_table`, `field_read_back::wrd_09_plain_mode_leaves_out_defaults_and_values_it_cannot_read` and `marks_libreoffice::wrd_09_a_document_saved_by_libreoffice_reads_its_fields_through_the_marks` pass; the LibreOffice test ran (not skipped) with `-env:UserInstallation` in a tempdir. §6.3, §8 and the WRD-09 row updated.
- Plain mode only: the new code sits in the `else if metadata.is_none()` branch of `crates/docx/src/lib.rs`; the marked path is unchanged. `read_back.rs` only factors `record` into a shared `blank_record`.
- Defaults not written: each reading is compared with the field's empty rendering; a fixed `status` default stays absent.
- WRD-09: `in_plain_mode` maps every drop or guess to WRD-09 with its arguments (unit test covers all 8 cases); values read give no warning. 9 EN/FR catalog texts read correctly. No new pitfall ID.
- Implementer claims hold: the LibreOffice test strips the part after the save; every `cc:` target is read; two authors joined with ", " warn `WRD-09.split`.
- Commands: `fw check WP-190` scope OK (11 paths); `fw verify WP-190` (3 threads, temporary FORMWORK_HOME): cargo 1943 passed, 0 failed, 9 unavailable; node 74; CLI build ok; npm 549; app 135 passed, 2 unavailable.
