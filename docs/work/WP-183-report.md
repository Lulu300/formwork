# WP-183 report: field editor parity

1. `source`: FieldEditor's "Markdown key read" picker offers its own key (the default), the key another field reads ("Same value as Title"), or a typed key. Saving writes `source` only when it differs from the key. An empty typed key and fields that read each other's key in a loop are refused with a message. The twin hint is now this control. A `prop:Title` field pointed at `title` saves `{source: title, target: prop:Title}`, the same as the YAML route, and keeps its TPL-40 link.
2. Formats: any field except one reading `date` or `version` gets Text, Date (`dd/MM/yyyy`) or Version (`x.yz`), in FieldEditor and in "Add a field". Leaving Date drops a date default.
3. Targets: PlacePicker always offers a typed name ("Or a name not in the list"), including `#n`. `targetError` mirrors `Target::from_str`. Save refuses a bad target.
4. Order: each row has up and down arrows, and Alt+↑ or Alt+↓ moves it. Rows save in that order, and `IndexMap` keeps it, so no Rust change was needed. A new order is listed as an unsaved change.
5. `option_aliases`: "Other names of the values" lists the aliases of each value, with remove and add. Names that are already values or already aliases are refused, and stray aliases are listed apart. Aliases now follow a field key renamed before save.
6. Vitest covers each item. Both translations, spec §14 Fields and the GUIDE Fields bullet are updated. AUDIT-182 rows closed: B "Field `source`", "Date/version format of a field added by hand", "Target not in the detected list", "Field order", "option_aliases" (App now D).
Open: `typography.enabled` was in the AUDIT split for WP-183 but not in the brief, so it was left out. JS objects put integer-like keys (`"2024"`) first, so such field keys cannot be reordered. Missing key means an empty typed key, since free keys are allowed. No GUI check was run because none was requested.
Cleanup: removed the fw archive and temp scripts. Kept the evidence scratch (376 KB) and the worktree `target/` (11 GB) for review.

## Evidence

- Base `d380f09dcb60d269becbd5d054820997989442ad`, verified tip `43d4378f947fb44cecff6ad7d6fab6bc21baa302`, tree `3a436b650dee30b12cb3818c5ca3c8f14a53df1b`. This report is a later commit with no code change.
- `fw verify WP-183` from the base archive, with `RUST_TEST_THREADS=3`: complete in 460 s. fmt, clippy, rust tests 1906 passed and 0 failed (9 unavailable: Word, ONLYOFFICE, Typst and schema skips), tooling 51, CLI build, npm ci/check/test 513/build, app clippy, app tests 134 (2 unavailable).
- Logs: `$TMPDIR/formwork-wp183-verify-XXXX.9ui8StKvIe/WP-183.{json,txt,log}`.
- `fw check`: scope OK at the code tip (15 paths). This report is outside Owns, so `fw check` flags this commit.

## Independent review

# WP-183 review: PASS

Revision: tip 43d4378f947fb44cecff6ad7d6fab6bc21baa302 (clean worktree, HEAD matches), base d380f09dcb60d269becbd5d054820997989442ad, tree 3a436b65. fw taken from the base archive.

## Done means evidence
- fw context / fw check: scope OK (15 changed paths, all inside Owns).
- fw verify WP-183 (RUST_TEST_THREADS=3, fresh scratch): complete, 216 s. fmt, clippy, cargo test 1906 passed / 0 failed / 9 unavailable (Word, ONLYOFFICE, Typst, ECMA schema skips), tooling 51, CLI build, npm ci/check, npm test 513 passed / 0 failed, build, app clippy, formwork-app 134 passed / 2 unavailable. Native record has cliPresent: true (WP-183.json:122). No ignored tests.
- Logs: /tmp/formwork-review-wp183/WP-183.{json,txt,log}, verify.log.

## Acceptance by test name
1. source: profiles.test "reads another field's key, picked by name, once per key and never its own"; "writes source when it is another key and removes it when it is the key"; "refuses a key still to type and fields that read each other's key" (empty key and cycle); "tpl_40 gives a property field the same profile as the YAML route"; profile-editor.test "tpl_40 saves a property field that reads the cover field's key as the YAML route writes it"; property-fields.test "shows the key a field reads as a choice, another field's by its name". Free key: FieldEditor.svelte:229-235 input; own key = null.
2. Formats: "gives any field a date, a version or text, a field reading date or version keeping its kind"; "offers a kind of value for any key but date and version"; AddFieldDialog has the SegmentedControl and passes format.
3. Targets: "checks a typed target as the profile reader does"; "takes a typed name even when the template lists places of that kind"; "says why a typed target cannot be read". I compared targetError (profiles.ts) with Target::from_str (crates/core/src/profile.rs:992): same accepted set (kind prefix, non-empty value, text# occurrence >= 1, "+n" accepted as usize parse does, empty placeholder refused). Only the error category differs for "foo:". Save refuses a bad target (toFields).
4. Order: "saves the fields in the order of the rows and names a new order as a change"; profile-editor.test "saves the fields in the order the rows were moved to, which the form and the starter follow". Up/down IconButtons (real buttons, labelled, disabled at ends) plus Alt+Up/Down on the row, focus kept (FieldsTab.svelte:261-276, 337-353). No Rust change. Integer-like keys cannot be reordered: documented in the report as a known limit (accepted by the coordinator).
5. option_aliases: "tpl_22 shows the aliases of each option, ..."; "tpl_22 keeps the aliases of a field whose key is renamed"; "tpl_22 names an alias edit as a change of its field"; profile-editor.test "tpl_22 adds and removes the aliases of an option, ..."; property-fields.test "tpl_22 shows the other names of each value, and those of no value".
6. en.json and fr.json both changed (35 lines each); docs/spec/app.md Fields bullet and docs/GUIDE.md Fields bullet updated. Report lists the AUDIT-182 rows closed.
typography.enabled: moved to WP-188 per coordinator, not required.

## Regression review
- Untouched save: row.source = field.source ?? null, toField writes source only when non-empty and different from the key, key order comes from the rows (IndexMap order), option_aliases are rewritten only through rekeyedAliases/renamedAliases, which leave an unrenamed map unchanged. No spurious source and no reordering on an untouched profile by reading the code. No dedicated test asserts byte-identical save of an untouched profile (non-blocking, see note).
- toField now trims source and drops a source equal to the key; a hand-written `source: <same as key>` would be normalized away on the first save (cosmetic, semantically identical).
- Empty option_aliases is now deleted on save instead of kept (profile-editor.svelte.ts:199-200); harmless.

## Findings
No blocking finding.
Notes (non-blocking):
- N1. No test pins "load then save untouched gives the identical profile" with a source, aliases and mixed key orders. Worth adding in a later WP.
- N2. sourceChoices (profiles.ts) offers the key each other field reads, not the key each field has; a field whose own key differs from its source cannot be picked from the list, only typed. Matches the author's wording, free key covers it.

## Unavailable checks
No GUI check (not requested). Word, ONLYOFFICE, Typst and ECMA schema tests unavailable on this machine (counted as unavailable above).
