# Study 74: fields marked in the template

Date: 2026-12-04. Code: `origin/main` f7f20da (4.1 with WP-52), plus `origin/integrate/4.0.4` aba19a6 (WP-70 to WP-73) for the cross-language runs. Every template was synthetic (Acme, Orbis, Globex), built with python `zipfile`. CLI debug builds ran with a temporary `FORMWORK_HOME`. LibreOffice **26.8.3.1**, headless, with a temporary user profile. Word was not started.

## 1. Findings

### 1.1 What the engine reads today (main)

One template held every control type (`controls.docx`). It went through `inspect`, `profile new`, `convert` with a value for every key, DOCX → MD on the output, and DOCX → MD again after Word-like edits to every value (text, date with `w:fullDate`, list, ticked boxes, header, footer).

| Control / text | `inspect` proposes | `convert` fills | DOCX → MD |
|---|---|---|---|
| Plain text `w:text`, tag `title` | `title: cc:title` | yes, keeps the first run's look | yes (WRD-11) |
| Rich text, block level | `summary: cc:summary` | yes | yes |
| Date picker (`w:date`, `dateFormat dd/MM/yyyy`, `lid fr-FR`) | `cc:issued`, `format: dd/MM/yyyy`. **`lid` ignored** | text written as `04/03/2026`. **`w:fullDate` left at the template's date** | yes, from the shown text |
| Date picker with a Word-only format (`M/d/yyyy`, `dddd d MMMM yyyy`) | format copied raw | **FMT-07, the value stays `2026-03-04`**: `M` and `dddd` are not LDML letters Formwork knows | yes (as ISO) |
| Drop-down list (`w:dropDownList`) | `cc:status`. **No `options`** | any text, **including a value not in the list (`Banana`), with no warning** | yes |
| Combo box (`w:comboBox`) | `cc:audience`. **No `options`** | yes | yes |
| Checkbox controls `w14:checkbox` next to a label | `choice:Access`, options from the text after each box, default from the ticked box | yes, ticks the boxes | yes |
| Tag + title (`w:tag`, `w:alias`) | key from the tag. **The alias is not used as the field `label`** | n/a | n/a |
| Title only (`w:alias Owner`) | `owner: cc:Owner` | yes | yes |
| `w:showingPlcHdr` | `cc:reviewer` | yes: drops `showingPlcHdr` and the placeholder run style. The `PlaceholderText` style stays in `sdtPr/rPr` (minor) | empty while the placeholder shows |
| Control in a header / footer | yes (`part: header/footer`) | yes | yes |
| Inline control in a table cell | yes | yes | yes |
| Cell-level control (`w:sdt` around a `w:tc`) | yes | yes, keeps the cell | yes |
| Repeating section (`w15:repeatingSection`) holding a tagged item | **both `items` and `item` proposed** | **bug: filling `items` puts a `w:r` straight into the block-level `sdtContent`. The document fails schema validation, and `item` is gone (TPL-01)** | reads the broken text |
| Data binding (`w:dataBinding` to custom XML) | yes | yes, writes the custom XML node too (TPL-19) | yes |
| Tag `formwork:author` | **key `formwork-author`**, target `cc:formwork:author` | yes | yes |
| `{{project}}` | `project: text:{{project}}` | yes | yes |
| `{{formwork:code}}` | **key `formwork-code`** | yes | yes |
| `formwork:body` block control | `body.start: marker` | body goes there | yes |

How the engine reads controls today:
- Filling and reading back go by the control's displayed text.
- Date pickers give only their format.
- List items and aliases are never read.
- `inspect` sees the `formwork:` namespace as part of the name.

### 1.2 LibreOffice 26.8.3.1: open and save as DOCX

| Item | After the LibreOffice save |
|---|---|
| `w:tag`, `w:alias`, `w:id` | kept on every control |
| Date picker | `dateFormat` and `lid` kept, `fullDate` kept. `storeMappedDataAs` and `calendar` dropped |
| Drop-down list and combo box | `listItem`s kept (displayText and value) |
| `w14:checkbox` | kept, with its tag and checked state |
| `w:dataBinding` and the custom XML part | kept |
| `w:showingPlcHdr` | kept |
| `w15:appearance hidden` | kept. LibreOffice writes it **first** in `sdtPr`, before `w:alias` |
| Rich text control | becomes **plain text** (`w:text` added) |
| Block-level and cell-level controls | moved **inside a paragraph** (run level) |
| Nested controls (a container around checkbox controls) | **flattened**: the container is gone, and its alias and appearance move onto the first box |
| Repeating section | **lost**: the section and its item become plain text controls, and the item's label text is cut |
| `{{project}}`, `{{formwork:code}}` | kept as text |
| Headers and footers | one header became three (`even`, `default`, `first`), with the control copied into two of them |

Consequences found with the CLI on the LibreOffice-saved template:
- **Pre-existing bug:** `formwork:body`, now inside a paragraph, is no longer a body marker. `marker()` only looks at body-level blocks. `inspect` falls back to `first-heading`, and a profile saved with `marker` loses its body start.
- The copied header changes how `text:…#n` occurrences count in headers. A tag fills every copy.
- Every other control still inspects, fills and reads back the same way.

### 1.3 Writing marks: prototype

a prototype script (`mark.py`, not kept in the repo) wraps each detected place in a run-level content control with this `sdtPr`:
- the run's `rPr`;
- `w:alias` set to the field label;
- `w:tag` set to `formwork:<key>`;
- `w:id`;
- `w15:appearance w15:val="hidden"`;
- one of: `w:text`, a `w:date` (`dateFormat` + `lid` + `storeMappedDataAs` + `calendar`), or a `w:dropDownList` holding the options.

It also declares `xmlns:w15` and adds `w15` to `mc:Ignorable` on the part root (`write/xml.rs declare_w14` can do this once extended to w15).

| Case | How it is marked | Result |
|---|---|---|
| Text run inside a paragraph (`Version : x.yz`, placeholder split over 2 runs, bold label) | control around the placeholder runs only; runs split at the edges; each run keeps its `rPr` | label untouched; fills and reads back |
| Whole cell paragraph (`Prénom NOM et rôle` ×2) | run-level control inside the cell paragraph; paragraph and cell properties untouched | `#1` and `#2` become two tags; LibreOffice keeps it |
| Date with format and language (`JJ/MM/AAAA`, `XX juin 2026`) | `w:date` with `dateFormat` `dd/MM/yyyy` / `d MMMM yyyy` and `lid fr-FR`; no `fullDate`; sample text kept | kept by LibreOffice |
| Drop-down list (`[Statut]`, options Brouillon/Final) | `w:dropDownList` with the options, sample text kept | kept by LibreOffice |
| Checkbox group, legacy `[ ]` text | one control (no type) around the boxes and their option texts | kept by LibreOffice; `choice:` still fills inside it |
| Checkbox group, `w14:checkbox` controls | a container around them | **LibreOffice flattens it**. Tag each box `formwork:<key>` instead (LibreOffice keeps box tags) |
| Invisible frame | `w15:appearance hidden` (Word 2013+; Word 2010 ignores it through `mc:Ignorable` and shows the usual frame on hover) | kept by LibreOffice |

Checks on the prototype:
- **Schema:** the marked FR and EN templates, the outputs made from them, the LibreOffice-saved copies and `controls.docx` all pass the `schema-check.sh` pipeline (`strip-ignorable.xsl`, then `wml.xsd`). Only the repeating-section output fails. The check strips `w14`/`w15` markup, so it cannot judge where `w15:appearance` sits: only Word can.
- **Look:** LibreOffice PDFs of plain and marked templates (FR and EN) have the same text layout (`pdftotext -layout`). The 60 dpi page images differ in 0.045 % of bytes (anti-aliasing), with no visible change.
- **Engine compatibility, no code change:** an existing profile with `text:` targets converts with the marked copy and reads back. Its values land inside the controls, so the output keeps the tags. A profile with `cc:formwork:<key>` targets converts and reads back too, so a 4.0.x reader handles a marked copy.
- **Gaps to fix:** on a marked copy, `inspect` still proposes the placeholder text inside each inline control. `Paragraph.scope.control` is only set inside block-level tagged controls. The result is duplicate proposals (`formwork-title` and `title`), and on replace, suggestions such as `title-2` and `written-by`.

### 1.4 Cross-language and replace

Replace dry run of the FR variant with the EN template. "Marked" means the prototype's tags. `text`/`cc` is the profile's target form.

| Profile targets | New template | main (4.1, no WP-70) | integrate/4.0.4 (WP-70) |
|---|---|---|---|
| `text:` (plain FR) | EN plain | 2 found, 5 lost | 2 found, **5 matched by position** |
| `text:` (marked FR copy) | EN marked | 2 found, 5 lost | 2 found, 5 matched; 7 noise suggestions (`formwork-title`…) |
| `cc:formwork:<key>` | EN marked | **6 found by tag**, `choice:Accessibilité` lost | 6 found by tag, the choice matched by position; 7 noise suggestions |
| `cc:formwork:<key>` | EN plain | not run | **6 lost**: WP-70 only handles `text:` and `choice:`. Only the choice matched |

What follows:
- With tagged templates, matching is exact by tag, whatever the language or the template version.
- WP-70 position matching becomes the fallback for templates without marks: a new company version, or a translation the user brings.
- WP-70 already works on a marked old copy: the text inside an inline control keeps its paragraph position.
- **How replace gives the new marks:**
  1. For each `formwork:<key>` control of the old marked copy, take its shown sample text as a `text:` target, numbered as filling numbers it.
  2. Run `match_targets(old, new, …)`: same text, moved occurrence, or same position (TPL-22).
  3. Mark the new copy at the matched places with the same tags and the profile's format and options.
  4. A place not found leaves its field disabled (TPL-20), as today.
  5. A new template that already carries `formwork:` tags is used as it is.
- `choice:` fields need their group found by its mark first. The `choice:<label>` target is lost as soon as the label is translated.

### 1.5 Profile model (minimal, SPEC §6.1-safe)

- **No new field keys or target kinds.** A marked field targets `cc:formwork:<key>`, a target kind every Formwork since V1 understands (4.0.x converts and reads back with it, as tested).
- **Checkbox groups keep `choice:<label>`.** The reason: 4.0's `fill_control` would overwrite a box container with text. 4.1+ finds the group by its `formwork:<key>` mark first, then by label.
- `format` and `options` stay in the field and are authoritative. The marks mirror them (date picker format with the variant's `lid`, drop-down items) for Word users.
- **Tag naming:** `formwork:<field key>`. A field shown in several places has one control per place, all with the same tag (fill and read-back already handle this).
- **Split:** "one field per place" retags one control `formwork:<new key>` and adds the field. No detection rule is involved.
- **The marked copy is the variant's `template`** (`templates/<lang>.docx`). Formwork owns that copy; the user's file is never touched.
- **The original copy:** not kept for good (decision D2). If it is kept anyway, it cannot go under `templates/`: 4.0/4.1 drop unused `templates/` entries when reading. It would go in a new folder (`originals/<lang>.docx`, kept by 4.0 as an unknown file within the 64 MB bound) with a new variant key `original:`.
- **Re-marking:** a profile save that changes fields rewrites the marks in the same save:
  - a renamed key retags the control;
  - a changed format rewrites `dateFormat`;
  - changed options rewrite the `listItem`s;
  - associate or retarget moves the mark;
  - disable keeps it.
  
  This changes the template bytes, so the profile hash changes (the previews show as stale).
- `{{formwork:<key>}}` and the tag `formwork:<key>` both give the key `<key>`. `{{key}}` is still read, undocumented.

### 1.6 Help outline: "Profiles and fields"

- **Where:**
  - Settings rail section `fields`, after `cli` ("Command line and AI", WP-73): `SECTIONS = [..., "cli", "fields"]`.
  - Links from the profile editor's Fields tab (`FieldsTab.svelte`), the place picker (`PlacePicker.svelte`), and the replace and add-language summaries (`replace.ts`). Each link opens Settings at `fields`, at its anchor (`#mark-word`, `#mark-libreoffice`, `#auto`).
- **Content:**
  1. *What a field is:* a front matter key and the place it fills in the template.
  2. *What Formwork does by itself:*
     - It detects placeholders such as `TITRE` and `JJ/MM/AAAA`.
     - It marks them in its own copy of the template: invisible Word controls tagged `formwork:<key>`, a date picker for dates, a list for choices. Your own file is never changed.
     - It re-marks after edits and on template replace.
  3. *Mark a field in Word:*
     1. File › Options › Customize Ribbon › tick Developer.
     2. Select the text, then Developer › Plain Text (or Date Picker, Drop-Down List, Check Box) Content Control.
     3. In Properties, set Tag to `formwork:<key>` and Title to the label. For a date, set its format. For a list, add the choices.
     4. Optional: Show as › None.
  4. *Mark a field in LibreOffice:* type `{{formwork:<key>}}` where the value goes, as in `Version : {{formwork:version}}`. LibreOffice keeps Word controls made in Word. It cannot set a control's tag, and it flattens controls nested inside each other.
  5. *Body start:* a paragraph holding only `{{body}}`, or a control tagged `formwork:body`.
  6. *Keys:* lower case, digits and `-`. The same tag in several places shows the same value.

## 2. Risks

- **R1 LibreOffice rewrites controls.**
  - It flattens nested controls and block-level and cell-level controls, turns rich text into plain text, and drops repeating sections.
  - It moves `w15:appearance` to the front of `sdtPr` (Word's tolerance of that order is unverified).
  - Mitigation: only run-level, single-level marks; boxes tagged one by one.
- **R2 Pre-existing bugs found** (fix in WP-A, each with a pitfall ID):
  - a LibreOffice save kills the `formwork:body` marker;
  - filling a repeating section produces an invalid DOCX;
  - Word date formats (`M`, `d/M`, `dddd`) give FMT-07;
  - a drop-down list takes values outside its list silently;
  - a date control's `w:fullDate` is not updated;
  - `formwork:` stays in keys.
- **R3 Old readers.**
  - 4.0.x converts a marked profile.
  - A 4.0.x template replace with an unmarked template loses every `cc:` field (TPL-20), since WP-70 does not cover `cc:`.
  - 3.x drops `option_aliases` and any new key when it saves (already true).
- **R4 Hash and previews.**
  - Each re-mark changes the template bytes: previews show as stale, and the replace-template path drops them.
  - Marking must not go through the preview-dropping path when only marks change, or the app must say why previews went stale.
- **R5 Users editing output in Word** can delete a control by typing over its selection. Read-back then warns WRD-11 "not found", as for a lost `text:` surrounding today. `w:lock sdtLocked` would prevent it; not proposed now.
- **R6 Templates with existing third-party controls** (SharePoint-bound): never retag or wrap them. They keep `cc:<their tag>`. Marks only wrap places Formwork found in text.
- **R7 Legacy `AUTOTEXTLIST` boxes inside a mark container:** not tested in LibreOffice or Word.

## 3. Decisions for the user

Answered on 2026-12-04 (see `docs/work/V4.md`): D1, D3, D4 and D5 as recommended; **D2: keep the unmarked original in the profile** (`originals/<lang>.docx`).

1. **D1 Target form of a marked field.** `cc:formwork:<key>` for text, date and list fields, while checkbox groups keep `choice:<label>` and are found by their mark first. *Recommended:* yes. It needs no new profile key, 4.0.x still converts, and matching becomes exact by tag.
2. **D2 Keep the unmarked original in the profile?** *Recommended:* no permanent copy.
   - Keep the previous template only until the user accepts a replace (the WP-68 pattern).
   - Offer "Export the template" in two forms: marked, so colleagues get the controls, or clean, with the marks removed (unwrapping should give back the same text and look, since marking only wraps runs; WP-B tests it).
   - Alternative: `originals/<lang>.docx` plus a variant key `original:`. It costs package size (64 MB bound in 4.0).
3. **D3 Existing installed profiles.** *Recommended:* mark automatically for new profiles, new languages and replaces. Existing profiles get a one-click "Marquer les champs" (CLI and MCP too), not a silent rewrite on upgrade: their previews would turn stale.
4. **D4 Marks in converted documents.** *Recommended:* keep them, hidden. Read-back then goes by tag, Word users can edit values in place, and nothing shows. The alternative is to strip them at conversion.
5. **D5 Legacy `[ ]` checkbox text.** *Recommended:* keep the template's look. The boxes stay text inside a hidden mark. Converting them to Word checkbox controls (☐ glyphs) is not proposed.

## 4. Proposed work split

The PORT of 4.0.x (WP-70 to WP-73) lands in main first. The WP numbers are placeholders for the coordinator.

### WP-A: Read marks and control settings (M)

- **Goal:** what is marked is read first and exactly, and Word's control settings become the field's settings. Fix the bugs of §1.1 and §1.2.
- **Deliverables:**
  - tag `formwork:<key>` and text `{{formwork:<key>}}` give key `<key>`;
  - `w:alias` gives the field `label`;
  - `dropDownList`/`comboBox` items (`displayText`) give `options`;
  - Word date formats map to LDML both ways (`M`, `d`, `ddd`, `dddd`↔`EEEE`, `MMM`…), and a `lid` other than the variant's language warns;
  - placeholder text inside a tagged inline control is not a separate place or proposal;
  - a checkbox group is found by its `formwork:<key>` mark (container or tagged boxes), then by label;
  - `formwork:body` inside a paragraph is a body marker;
  - repeating sections and controls holding other controls are never proposed or filled with text (warning);
  - filling a date control sets `w:fullDate`;
  - a value outside a drop-down list warns;
  - `{{key}}` is still read but leaves the GUIDE;
  - new pitfall IDs.
- **Owns:**
  - `crates/docx/src/template/{inspect,places,fill,read_back,checkbox,xml,mod}.rs`;
  - the date format mapping in `crates/core` (`front_matter` date code);
  - synthetic fixtures and tests;
  - `docs/PITFALLS.md`; SPEC §6.1 (targets) and §10; `docs/GUIDE.md` (fields).
- **Acceptance tests:**
  - one per control type of §1.1 (inspect, fill and read-back);
  - a LibreOffice-saved template keeps its body marker;
  - a repeating section yields a valid DOCX (schema check);
  - `M/d/yyyy` and `dddd d MMMM yyyy` format and parse;
  - no duplicate proposals on a marked copy;
  - existing fixture outputs unchanged;
  - `scripts/schema-check.sh` and `libreoffice-check.sh` pass.
- **Depends on:** PORT.

### WP-B: The marking engine (M)

- **Goal:** `formwork-docx` can mark, re-mark and unmark a template without changing its look.
- **Deliverables:**
  - `template/mark.rs`, reusing `Paragraph::replace` run splitting:
    - mark a `text:` place (in a run or a whole cell paragraph) as a run-level control with tag, alias, `w15:appearance hidden` and `w:text`;
    - a date as a `w:date` with `dateFormat` and `lid`;
    - a field with options on a text place as a `w:dropDownList`;
    - legacy boxes in one container; checkbox controls tagged box by box;
  - extend `declare_w14` to `w15`;
  - `remark` (retag, rewrite format and items, move a mark) and `unmark` (unwrap `formwork:` controls only);
  - never touch third-party controls.
- **Owns:** `crates/docx/src/template/mark.rs` (new), `crates/docx/src/write/xml.rs` (namespace helper), `template/mod.rs` exports, tests, PITFALLS (marking IDs).
- **Acceptance tests:**
  - each case of §1.3 marks and fills;
  - marked templates pass the schema check;
  - LibreOffice PDF pages of the marked and plain templates are equal (text layout and image diff under a threshold);
  - after a LibreOffice save, the marks are still found;
  - unmark gives back the original text and run properties;
  - a SharePoint-bound control is untouched.
- **Depends on:** WP-A (shared reading of marks).

### WP-C: Marking in profiles, CLI and MCP (L)

- **Goal:** the profile's copy is marked by itself and stays in step with the fields.
- **Deliverables:**
  - in ops, mark on `profile new`, add variant and replace; targets become `cc:formwork:<key>` (choice stays `choice:`);
  - on save, field edits are written to the marks (key rename, format, options, split one place into its own field, associate, disable);
  - replace with an unmarked new template: old marks → sample-text targets → WP-70 `match_targets` → new marks; an already marked new template is used by tag;
  - the replace report and the dry run list what was marked;
  - a re-mark that does not change rendering keeps the previews, or reports why they are stale (R4);
  - CLI `profile template mark|unmark <id> [--lang] [--dry-run] [-o file]` and the matching MCP tool or option;
  - export of the template, marked or clean;
  - SPEC and GUIDE.
- **Owns:** `crates/ops/src/{templates,variants,profiles}.rs` and what they need in ops, `crates/cli` (commands, MCP tool, guide and its test), SPEC §6.1 and §10, GUIDE, one CHANGELOG line.
- **Acceptance tests:**
  - FR/EN Acme pair: adding EN marked, adding EN plain, replace with a plain new version, replace with a marked version (all fields found or matched, no noise suggestions);
  - a key rename retags;
  - splitting `Prénom NOM et rôle` into two fields;
  - a profile written by this version reads in 4.0.x rules (no new keys) and converts with the 4.0 fill code;
  - `-o` and dry run; MCP.
- **Depends on:** WP-A, WP-B, PORT (WP-70, WP-68 if it lands first).

### WP-D: App: marks in the profile editor (M)

- **Goal:** the user sees and steers the marking.
- **Deliverables:**
  - a "Marquer les champs" action for existing profiles (D3);
  - "Séparer" (one field per place) and "Associer à…" written to the marks;
  - the add-language and replace summary shows marked, matched and lost fields;
  - "Exporter le modèle (marqué / sans marques)";
  - EN and FR strings.
- **Owns:** `app/src/lib/screens/profiles/**`, `app/src-tauri/src/**` (commands for mark, unmark and export), `app/src/lib/i18n/*.json`.
- **Acceptance tests:**
  - vitest for the new actions;
  - screenshots at 900×600 and 1280×800, light and dark, offscreen with an IPC mock;
  - `npm run check`.
- **Depends on:** WP-C.

### WP-E: Help "Profiles and fields" (S)

- **Goal:** the §1.6 help in Settings, linked from the profile pages.
- **Deliverables:**
  - the section in `SECTIONS` after `cli`, in FR and EN, with copyable examples (`{{formwork:version}}`, the tag form);
  - anchors, and links from the Fields tab, the place picker and the replace summary;
  - one GUIDE line.
- **Owns:** `app/src/lib/screens/settings/**`, `SettingsScreen.svelte`, the link spots in `app/src/lib/screens/profiles/` (coordinate with WP-D), i18n, `docs/GUIDE.md`.
- **Acceptance tests:** vitest for the section and the links; screenshots as for WP-73; no network call.
- **Depends on:** PORT (WP-73). It can run alongside WP-C once D1 is settled.

## 5. Word checks for the user (about 10 minutes)

The files are in the user's Downloads, `formwork-word-checks-study74/`.

1. Open `2-marked-fr.docx` and `3-marked-fr-saved-by-libreoffice.docx`: **no repair prompt**. Each looks the same as `1-plain-fr.docx`, with no control frames or handles visible (**hidden appearance**). Developer › Design Mode shows the controls, tagged `formwork:…`.
2. In `2-marked-fr.docx`, click `JJ/MM/AAAA`: **the date picker opens**. Picking a date writes it as `dd/MM/yyyy` (e.g. `04/12/2026`). In `4-date-dropdown-checkboxes.docx`, the `XX juin 2026` picker writes `4 décembre 2026` (format `d MMMM yyyy`, French).
3. In `4-date-dropdown-checkboxes.docx`:
   - **the drop-down** `[Statut]` lists Brouillon and Final, and choosing one replaces the text;
   - the two checkboxes inside the hidden container still tick.
4. Open `5-filled-output.docx` (a conversion output): no repair prompt. Values show normally, and clicking the date opens the picker. Note whether Word rewrites `07/05/2026` on open: `w:fullDate` is absent.
5. Open `6-repeating-section-bug.docx`: a repair prompt or an error is expected. It confirms bug R2 (repeating section).
6. Optional: save `2-marked-fr.docx` from Word under a new name. Formwork must still find every `formwork:` tag (run `formwork inspect` on it).

## 6. Cleanup

- Removed:
  - the worktrees `../md2docx-study74` (main) and `../md2docx-study74b` (integrate/4.0.4), each with its `target/`, which held the debug builds and the ECMA-376 schemas; then `git worktree prune`;
  - the `mktemp` folders (LibreOffice profiles, validation), removed by their traps;
  - the temporary `FORMWORK_HOME`s and the intermediate DOCX, PDF and PNG files in the scratchpad.
- No branch was created or committed; no soffice process is left.
- Kept in `scratchpad/s74/`:
  - the scripts (`docxgen.py`, `controls.py`, `pair.py`, `nested.py`, `mark.py`, `sdtdump.py`, `validate.sh`);
  - `word-check/` (6 synthetic DOCX files, about 31 KB).

## 7. Word results (2026-12-04, Word LTSC 2024 fr-fr on Windows)

Word 16.0.17932 (LTSC 2024, UI language fr-FR, Windows locale en-US), driven through COM, hidden, with alerts off. `Documents.Open` returns nothing in the SSH session (session 0, no desktop), so the script ran once through a scheduled task in the user's session. Same six synthetic files as §5. Each file was opened read-only twice, with `OpenAndRepair` off and on: both opens gave the same text length and control count. PDFs and Word-saved copies are in `scratchpad/s74/word-pdf/`.

| §5 check | Expected | Observed |
|---|---|---|
| 1. Open 2 and 3; hidden; same look as 1 | no repair prompt; no frames; controls tagged `formwork:…` | **Holds.** Both open with no error. Each control reads back with `Appearance` 2 (hidden), its tag and title. File 2: 6 controls plus `formwork:ref` in the header. File 3: the same, plus a second `formwork:ref` in the LibreOffice first-page header. The date control reads as `DateDisplayFormat dd/MM/yyyy`, locale 1036, and the text controls as type 1; the legacy box group is type 0. The PDF of 2 has the same `pdftotext -layout` text as 1, and 45 pixels differ at 60 dpi (0.013 %). The PDF of 3 has the same text but tighter table rows (2 % of pixels). The cause is LibreOffice's rewrite of the synthetic styles (explicit `sz 20`, `tblCellMar`, a `pPrDefault`), not the marks. A PDF never draws control frames, so the "no frame" evidence is `Appearance` 2. Design Mode on screen was not checked. |
| 2. Date pickers write the format | `04/12/2026` (`dd/MM/yyyy`) and `4 décembre 2026` (`d MMMM yyyy`, fr) | **Holds.** COM cannot click the picker. The closest equivalent is typing into the control, which Word parses, reformats and stores. Typing `2026-12-04` showed `04/12/2026` and `4 décembre 2026`, and Word wrote `w:fullDate="2026-12-04T00:00:00Z"`. Typing `04/12/2026` was parsed with the Windows locale (en-US, month first) and gave 12 April. That is a parsing quirk of typed text, not of the mark. |
| 3. Drop-down and boxes in file 4 | list Brouillon/Final, a choice replaces the text; boxes tick inside the hidden container | **Holds.** The entries read as `Brouillon|Brouillon` and `Final|Final`. `Item(2).Select()` shows `Final`, saved as `<w:t>Final</w:t>`. Toggling both boxes swaps ☒ U+2612 and ☐ U+2610 and saves as `w14:checked` 0/1. **New:** the two inner boxes have `Appearance` 0 (bounding box), because only the container is hidden. |
| 4. File 5, a conversion output | no repair prompt; values shown; is `07/05/2026` rewritten? | **Holds.** It opens with no error and the 7 controls show the filled values. The date control reads `07/05/2026` right after opening, and `Document.Saved` stays true. Word does not rewrite the text, and it does not mind the missing `w:fullDate`. |
| 5. File 6, repeating-section bug | repair prompt or error | **Worse than expected.** Both opens fail, including the repair: "Word a rencontré une erreur lors de l'ouverture du fichier … Ouvrir le fichier avec le convertisseur Récupération de texte". Word cannot open the output at all. |
| 6. File 2 saved by Word; `inspect` | every `formwork:` tag survives | **Holds.** The `SaveAs2` copy (compatibility mode 15) keeps all 7 `formwork:` tags, the aliases, `w15:appearance hidden`, and `w:date` with `dateFormat`, `lid fr-FR`, `storeMappedDataAs` and `calendar`. Edited copies keep `w:dropDownList` and its `listItem`s. Word keeps the prototype's `sdtPr` order (`alias`, `tag`, `id`, `w15:appearance`, then the type) and adds an empty `w:sdtEndPr`, rsids and more `mc:Ignorable` prefixes. `formwork inspect` (origin/main 647ce74) prints the same output for the original and for the Word-saved copy, including `format: dd/MM/yyyy`. |

What changes in the study:
- **R1:** the open question is closed. Word accepts `w15:appearance` first in `sdtPr` (the LibreOffice order) and reads it as hidden. Word itself writes it after `w:id`. WP-B can keep the prototype's order, and readers must accept either order. The rest of R1 (LibreOffice flattening) is unchanged.
- **R2, repeating section:** raise the severity. An output with a filled repeating section cannot be opened in Word even with repair, so it is a lost document, not a repair prompt. This bug exists today on main and in 4.0.x. The coordinator may want it as a FIX on `release/4.0`, ahead of WP-A.
- **R2, `fullDate`:** not needed for opening or display. Word shows the stored text and leaves it alone. Word writes `fullDate` whenever the user picks or types a date, so filling should still set it: a stale `fullDate` from a Word-made template would disagree with the shown text. This stays in WP-A at low priority.
- **D4 holds:** a filled output with hidden marks opens cleanly, shows plain values, and keeps its tags for read-back.
- **WP-B, new deliverable:** when it wraps `w14:checkbox` controls in a container, or tags them one by one, it sets `w15:appearance hidden` on each box too. Otherwise each box shows its own frame. Add it to the WP-B acceptance tests.
- **WP-A, test fixture:** a Word-saved marked template (with `sdtEndPr`, rsids and the wider `mc:Ignorable`) inspects the same as the original. Add one such synthetic fixture.
- The duplicate proposals on a marked copy (`formwork-title` next to `title`, §1.3 "Gaps to fix") show on the Word-saved copy too. WP-A already covers them.

Cleanup: the VM folder `formwork-word-*` and the scheduled task `formwork-word-check` were removed, and no WINWORD.EXE is left. The detached worktree `../md2docx-wordcheck` and its `target/` were removed, then `git worktree prune`. The temporary `FORMWORK_HOME`s were removed by their traps. Kept: `scratchpad/s74/word-pdf/` (188 KB: 3 PDFs, the Word-saved copy, 4 Word-edited copies) and `scratchpad/s74/vm/` (40 KB: the PowerShell scripts and the JSON results).
