GO. Nothing blocks any more. Publishing still needs Windows lint run 3630 green, WP-155's doc findings 1, 2, 3 and 5, its release checks, and the brief correction in new finding 3.

# Re-review (main cffe2c59: FIX-69 merge 35a21767, FIX-70 merge b72d3cd2; read-only, 2026-12-13)

## Earlier findings

| Finding | Status | Where |
|---|---|---|
| Code 1 (multi-value field with options becomes a drop-down when marked) | Resolved | `mark.rs`: a list or date picker only for one value, a multiple field gets `w:text` (`w:multiLine` with `join: line`), and `retype` switches both ways on save and re-mark. `isDropDown` leaves out `cc:formwork:` marks and reads `Place::drop_down`. Tests in `marks.rs` and `marking.rs`; Word VM per STATUS. |
| Code 2 (Layout hint read from sample tables) | Resolved | `layout_report.rs` reports from `TableStyleFacts` alone; `tableChip` and MCP `guide.md:39` follow. |
| Code 3 (bake changes the template's own tables) | Resolved | Behaviour kept by design, now said in the bake window (`bake.tableStyle`), LAY-09 and `profile.md`. |
| Code 4 (repeated `--set` joined for every key) | Resolved | Refused unless the form's effective `multiple` is set (`main.rs` `several_values`); `cli.md` says so. |
| Code 5 (one edit could fail the whole read) | Resolved | `WRD-11.several-values` warns and keeps the old value (`read_back.rs`). |
| Code 6 (UI text) | Resolved | ’ in `fr.json:374` and `:408`; "Table Grid" shows as "Grille du tableau". |
| Doc 4 (comma ambiguity) | Resolved | TPL-41, `profile.md` and the `fields.joinCommaHint` hint in fr and en. |
| Doc 6 (stale table sentences) | Resolved | `md-to-docx.md:40`, LAY-09, `profile.md`. |
| Docs 1, 2, 3, 5 | Assigned to WP-155 | Doc 2 is partly done: `RuleSource::SampleTable` and `Place::drop_down` are now in CHANGELOG "Library API". |

## New findings from FIX-69 and FIX-70

1. **Marking reads the raw `multiple` flag; the rest of the app reads the effective one.** `mark.rs` (`spec`, around line 187) uses `field.multiple` as written. The form, the repeated `--set` check and the editor use `multiple && holds_several(source)`. So a hand-written `multiple: true` on a field that reads `date` or `version` turns its date picker or list into text at the next save or re-mark, even though the conversion refuses several values there. The editor cannot set this, and it comes back when the flag is turned off. Severity: later. Fix: apply the same `holds_several` rule in `spec`.
2. **A no-op table rule is still not marked "no effect".** Since the report now says what an unset rule writes, a rule equal to it changes nothing (the same direct width is written either way; bake `redundant()` agrees and removes it). The core `LayoutReport` doc, `profile.md:144` and the chips still say a table rule is "never a no-op", so it is never marked "no effect". This is consistent and harmless, just less informative. Severity: none.
3. **The WP-155 brief and CHANGELOG need corrections.** Severity: fix before release (brief and CHANGELOG).
   - The brief's upgrade check expects 4.11.0 to drop `multiple` and `join` "and nothing else". Per doc 1, 4.11 also drops `options.toc_update_on_open`, `tables.align_numbers` and `lists.keep_with_intro`, and the 4.11 app drops `options` on fields other than `choice:`. The brief should expect those losses.
   - `CHANGELOG.md:31` is an empty line that splits the "Fixed" list before the FIX-69 entry.

Cross-package checks that passed:
- Marking kinds vs the editor's `drop_down` flag vs the FIX-412c refusals: reserved keys are checked before drop-downs; another tool's real drop-down still disables the switch; a field with no places loaded only falls back to the TPL-41 first-value warning, never a silent loss.
- The style-only report vs WP-152's "Comme le modèle" chips and WP-153's `redundant()`: all three use the same `full_width` / `cant_split`.
- Removing `RuleSource::SampleTable`: no reader is left in Rust, TypeScript, the CLI or MCP. Its i18n strings are gone. Only reports are serialized, never profile files.

# Earlier review (main 1cb2d037): NO-GO, turned GO above
# Gate 4.12 review (main 1cb2d037, read-only, 2026-12-13)

## Code findings

1. **Multi-select with options cannot be set on any content-control field, and that covers every field of a marked profile.** Severity: blocker.
   - Cause: `crates/docx/src/template/mark.rs:191` makes a field with `options` a `w:dropDownList` and ignores `multiple`. `remark` runs on every save that changes fields (`crates/ops/src/profiles.rs:277`), so adding values to a `cc:formwork:<key>` field turns its text control into a Word drop-down list, and TPL-41 then writes only the first value. The app expects this: `isDropDown` (`app/src/lib/profiles.ts:348`) treats any `cc:` target with options as a drop-down, and `multipleSwitch` (`:505`) disables "Plusieurs valeurs".
   - Effect: in a marked profile a field takes a single-choice list or free lines, never several values picked from a list. The user's example for point 2 ("exemple dans le profil <company> pour le périmètres") is such a field: the installed profile targets `cc:formwork:perimetre-applicabilite`, checked read-only. Point 2 is not delivered.
   - Fix: `Kind::List` only when `!field.multiple`, so a multiple field keeps a plain multi-line text control and `retype` turns an existing list back into text. `isDropDown` should leave out `cc:formwork:` marks and judge other tools' controls by their real kind. Tests: mark/remark keeps `w:text` with `w:multiLine`; the switch is enabled for a `cc:formwork:` field with options. Word VM: two picked values show on two lines.
2. **The "Modèle :" hint contradicts "Comme le modèle" for table width and split rows.** Severity: fix before release.
   - The hint reads only the sample tables (`crates/docx/src/template/layout_report.rs:50-60`), while an unset width or split now follows the table style (WP-153, LAY-09). A template whose samples fit their content but whose style is 100 % wide shows "Modèle : ajusté au contenu" and gives full-width tables: the confusion of point 10.
   - `table_facts` (`full_width`, `cant_split`) is already computed at line 45: report from it first. Also update `crates/cli/src/mcp/guide.md:39` ("a hint only... setting them always applies").
3. **Baking into the table style also changes the template's own tables that use it.** `bake_table_style` (`crates/docx/src/template/bake.rs:528`) writes padding, `cantSplit` and borders into the style, so cover, header and version tables with that style change in every later output. `redundant()` checks only body rules, so "the documents you convert stay the same" (GUIDE) no longer holds there. Severity: later; document it now (doc 6).
4. **A repeated `--set` now joins with a newline for every key, not only `multiple` fields** (`crates/cli/src/main.rs:1786`); before, the last value won. `--set date=A --set date=B` now warns of a bad date, and a title gets two lines. Severity: later. Refuse a repeated single-value key, or document it.
5. **One DOCX → MD edit can fail the whole read** (`crates/docx/src/template/read_back.rs:432`). A leftover incompatible `multiple` on a single-value key (`version`), plus an extra ", " part typed in Word, makes `set_list` return a usage error. Elsewhere a bad reading warns WRD-11 and keeps the old value; do the same here. Severity: later.
6. **Small UI text issues.** New French strings use a straight apostrophe where the catalog uses ’ (`app/src/lib/i18n/fr.json:373`, `:407`; `:406` quotes the user and can stay). "Table Grid" is shown untranslated (`layout.ts`, STATUS gate note). Severity: later.

## Doc findings

1. **PRF-06 and Compatibility are incomplete.** Severity: fix before release.
   - `options.toc_update_on_open` is a new key inside the `options` record. `docs/spec/profile.md:221` allows that only for `layout:` keys "(4.5, 4.7)" and `multiple`/`join`: add the option and the 4.12 layout keys there.
   - `CHANGELOG.md:31` names only `multiple`/`join`. Add: 4.11 drops `toc_update_on_open`, `tables.align_numbers` and `lists.keep_with_intro` on save; the 4.11 app drops `options` of fields other than `choice:`; a 4.12 bake removes `tables.width: page` from the profile, so a 4.11 user gets content-width tables (4.11 writes a direct width; Word ignores a style width, LAY-09).
2. **"Library API" (`CHANGELOG.md:35`) misses breaking or visible changes.** Severity: fix before release.
   - Struct literals now break on `Options::toc_update_on_open`, `Layout::lists` / `ListLayout`, `TableLayout::align_numbers` and `LayoutRules::{align_numbers, keep_list_intro}`; exhaustive matches on `LayoutKey::{AlignNumbers, KeepWithIntro}` and `KeptReason::Lists`.
   - Also unlisted: `KeptReason::Tables` now means only the number columns; new `front_matter::holds_several`; `FrontMatter::set_list` now joins `title`/`subtitle`/`status` with `\n` and refuses extra values.
3. **`docs/GUIDE.md` was not updated for 4.12 (only the TOC option row is new).** Severity: fix before release.
   - Now wrong: `:960` and `:965` ("tables fit their content", "content (default)"), `:1041` ("the table rules always" stay), `:463` (cell padding stays); `:344` does not say a repeated key gives several values.
   - Missing: `align_numbers`, `keep_with_intro`, `multiple`/`join`/`options`, the form defaults, calendar and multi-select (`:587`), delete from the card (`:607`); the warnings table (around `:1110`) lacks TPL-41, ENC-06, LAY-20 and LAY-21.
4. **The comma ambiguity is documented nowhere.** In a `join: comma` field, a value holding ", " ("Paris, France") comes back as two values after an edit in Word, with no warning; only `1,5` is protected. TPL-41 (`docs/pitfalls/TPL.md:47`), `docs/spec/profile.md:252` and the hint `fields.joinComma` (`app/src/lib/i18n/en.json:270`, fr) should say so and advise "one per line". Severity: fix before release.
5. **Two FIX-412b limits are in the spec but not the user guide:** an external save between the comparison and the rename goes unseen (ENC-06 at `docs/pitfalls/ENC.md:10`, `docs/spec/cli.md:87`), and a killed process leaves empty reserved files (`docs/spec/cli.md:81`), after which the next `fail` conversion stops on "exists". Add both to the GUIDE's existing-files and write-back text. Severity: later.
6. **Stale or missing table sentences.** `docs/spec/md-to-docx.md:40` still calls `width: content` "the default" right before "Unset follows the table style". LAY-09, the bake part of `docs/spec/profile.md` and the bake window should say that baking also changes the template's own tables that use the style (code 3). Severity: fix before release (one line each).

## Release checks WP-155 must run (not run here: no GUI, Word or VM)

- Windows lint on the integrated revision.
- Word VM: after the code 1 fix, a marked multi-value field with options; Word save, then a second conversion (date, decimal comma, repeated status); TOC fill on open (two questions, then numbers); a baked full-width table style, also in LibreOffice and ONLYOFFICE.
- On screen (Mac app): form default, calendar and multi-select; the bake window in both states; the Layout tab with "Comme le modèle"; delete from the card.
- Write-back and reservations: on Windows with the Markdown open in an editor (an atomic rename can fail where the in-place write worked); on the user's SMB share, where `same_file` identity drives `Claim::untouched` and unstable file IDs would fail every `fail`/`keep-both` conversion.
- 4.11 opening and saving a 4.12 profile, to confirm doc 1.
- Release build tab test on a quiet machine; the normal gate (schema, PDF engines, installers); the in-app changelog in every app language. Publication stays on hold for any missing evidence (user, 2026-12-13).

## Checked and fine

- Interactions: WP-147 resolve/fill/read-back with FIX-412c (lists, lines for `title`/`subtitle`/`status`, refusal on single-value keys before writing, per-item dates, `1,5` kept). WP-148's form with FIX-412c (`FormField.multiple` false on single-value keys; an unedited default is neither sent nor written back). WP-149 with FIX-412c2 (`valueShape` mirrors `holds_several`, YAML examples match the key). FIX-68 with WP-149 (links computed on the edited rows, "Add the field" label fixed).
- Tables and TOC: `table_width: Option` is resolved against the style in `write.rs`, with `LayoutRules::OFF` still `page`; bake `redundant()` matches what the writer does for width, split and padding; `toLayout` writes `content` only when chosen, so an unset 4.11 width stays unset; `toc_update_on_open` is tracked in unsaved changes and marked dirty in written and template TOCs.
- FIX-412b: names are reserved only after rendering succeeds; review files are held under `fail`/`keep-both`; PDFs go through the held handle; empty reservations are cleaned on drop; `version bump` retries; an image taken by a concurrent job is reused only when identical.
- Compatibility: a 4.11 profile loads and saves byte for byte, since every new key is skipped when unset. Outputs of an unchanged 4.11 profile change only where the table style is 100 % wide or keeps rows whole (the stated LAY-09 change), and where a field value contains a newline (now a `w:br`).
- User decisions: "Réglage par champ" (`join` line or comma, line by default); "Option dans le profil" (off by default, the user's words as label); the 2026-12-13 publishing hold is recorded in STATUS.
- Hygiene: every new warning carries its pitfall ID (TPL-41, ENC-06, LAY-20, LAY-21, WRD-11); no dead code (TagInput removed, new helpers used); clippy covers the Rust side.
