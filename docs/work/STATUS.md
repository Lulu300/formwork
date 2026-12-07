# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Current phase: **Efficiency, nesting and memory** (`docs/work/EFFICIENCY.md`, approved by the user on 2026-12-06, WP-91 to WP-98 ready; WP-92, 93, 96 and 97 split into a/b). Previous release: 4.3.0 on 2026-12-07 (tag `v4.3.0` on e25a7c2, Forgejo release 53: efficiency, nesting, app memory, Settings help layout). Before it, 4.2.0 on 2026-12-06 (release 52; de, es, it, nl and pt theme words shipped as new translations, to be reviewed by native speakers).

## Current work

| WP | Status | Branch | Notes |
|---|---|---|---|
| WP-91 | done | `wp/91-profile-store-perf` | Wave 1 (Sonnet). Verifier PASS after one FIX (PRF-01 on corrupt template at listing). `resolve()` keeps `hash()`; variant and theme YAML still multi-pass |
| WP-92a | done | `wp/92a-mermaid-typst-perf` | Wave 1 (Opus). Verifier PASS after one FIX (helper wait bounded). Mermaid batch -20 %, Typst CJK fallback -60 %; parallel PNG pages reverted (+33 % memory) |
| WP-93a | done | `wp/93a-markdown-nesting-safety` | Wave 1 (Opus). Verifier PASS. New warnings HTM-01.too-deep, FTN-01.cut, FTN-02.duplicate, INL-09.dropped; quote cap (QUO-01) and non-recursive inline walk beyond the brief |
| WP-94a | done | `wp/94a-theme-svg-syntect` | Wave 1 (Sonnet). Verifier PASS. WebP/TIFF logos now refused (SMP-16, as SPEC says) |
| WP-92b | done | `wp/92b-fonts-pdf-perf` | Wave 2 (Opus). Verifier PASS. LibreOffice export -0.2 s (one `soffice` start, skeleton in `$TMPDIR/formwork-libreoffice-profile`); html-fonts gain within noise. Minor: a cached "Word installed" is not rechecked until `available()` |
| WP-93b | done | `wp/93b-markdown-linear` | Wave 2 (Opus). Verifier PASS. perf 100 p: MD→DOCX 0.233–0.250 s, DOCX→MD 0.124–0.129 s; quadratic cases now linear; `aho-corasick` and `entities` direct deps (already in the tree); `Typographer::apply` in place |
| WP-97a | done | `wp/97a-app-front-memory` | Wave 2 (Sonnet). Verifier PASS after one FIX (theme preview stuck busy). No visual check yet: WP-98 |
| WP-94b | done | `wp/94b-writers-nesting` | Wave 3 (Opus). Verifier PASS. Nested links split and reopened in DOCX, HTML and Typst (no URL lost); new FTN-03; TOC inside a container no longer breaks the report/spec theme PDF. Backlog: `find_style_id` hoist in `toc_entries_xml` (WP-95 style map now available) |
| WP-95 | done | `wp/95-docx-package-pipeline` | Wave 3 (Opus). Verifier PASS. perf 100 p MD→DOCX 0.147–0.152 s (-30 %); prepared API (`PreparedMarkdown`, `OpenedDocx`); HDG-04 strips numbers in quotes, alerts, lists, footnotes. Backlog: typography still runs twice (`write.rs`), `read_back.rs` parses once per field, `inspect::scan` reopens the package, `read_range` parses the whole document |
| WP-96b | done | `wp/96b-preview-cache` | Wave 3 (Opus). Verifier PASS after one FIX (SPEC, tests). Theme preview cache hit 23 → 13 ms; flaky `theme_texts…` CLI test fixed (clock). `summary.rs` single open moved to WP-96a |
| WP-96a | done | `wp/96a-shared-pipeline` | Wave 4 (Opus). Verifier PASS. `--to docx,pdf,html` 565 → 481 ms, `check` 80 → 43 ms and 71 → 37 MB; render-page protocol 2 (faces only); theme PDF compiles in parallel, cancelled when another output fails. Backlog: `check` 2 parses (lint tree not shared), front matter YAML parsed twice |
| WP-97b | done | `wp/97b-app-backend-previews` | Wave 4 (Sonnet). Verifier PASS after one FIX (supersede bug, explicit cancel). `formwork_ops::Cancel` in `helper.rs`; `ConvertRequest` gained a `#[serde(skip)] cancel` field (wire unchanged, approved by the coordinator) |
| WP-98 | done | `wp/98-efficiency-gate` | Wave 5 (Sonnet). perf 100 p (main, Apple M5 Pro): MD→DOCX 0.149–0.154 s (baseline 0.256–0.264), DOCX→MD 0.119–0.128 s (0.141–0.154), peak 116 MiB (117.7); `--full`: rich document DOCX + Theme PDF + HTML 0.134 s warm (1.09 s cold), 20-profile listing 1.8 ms, nesting stress 2.5 / 16 / 2 ms with no panic. App idle footprint 99.4 / 97.7 / 95.0 MB (RSS 221–224). fmt, clippy, cargo test (1688 + 97 app), `npm run check`, vitest 351, LibreOffice 288/288, schema 0/1348 parts, samples 0 failed commands: all pass. Not done: screenshots (WP-97a visual check) and `--browse`: the Mac screen was locked. Word was started once by a `profile preview` with the auto engine in the setup, stopped at once: previews for the check must use `--pdf-engine libreoffice` |
| WP-99 | done | (proposal, scratchpad) | Opus: mock-ups approved by the user on 2026-12-07 with the 3 recommended decisions (one card per row also at 1800 px and more, after a 1920 px comparison). Result: `WP-101-design.md` |
| WP-100 | done | `wp/100-app-memory-browse` | Opus. Verifier PASS. Footprint idle 91.9–95.1 MB (was 103–114), after the full tour 122–129 MB (was 203–241), WebContent 57–61 MB. Preview images release their source when hidden; macOS WebKit document-viewer cache model (private call, user approved); Profiles covers reappear in ~20 ms instead of ~5 ms (user approved). `scripts/app-memory.sh --tour` measures unattended. cargo test 1688, app 97, vitest 353. Backlog: same cache setting on Linux (WebKitGTK public cache model) and Windows; `keep_drawing` (tour only) lacks a `respondsToSelector:` check; ~20 MB WebKit left after browsing (Settings sections stay mounted, font list stays loaded) |
| WP-101 | done | `wp/101-settings-help-layout` | Opus. Verifier PASS. "CLI et IA" and "Champs" rebuilt from the approved WP-99 mock-ups: one card per row at every width (full Settings width from 1800 px, user choice), 2fr/3fr rows with aligned code boxes and Copy buttons, commands wrap only between arguments (`commandArgs`), paths/JSON/TOML scroll. vitest 355, app 97, cargo test 1688. Checked in headless Chrome with a stubbed backend, not yet in the real app window |
| WP-102 | done | `wp/102-release-4-3` | Sonnet. Verifier PASS. Version 4.3.0, CHANGELOG, README, GUIDE, RELEASE. Word check on the VM: 32 DOCX open clean, an edited equation comes back as LaTeX. Validation on a loaded Mac (load avg up to 95): perf 0.21 / 0.19 s, app memory idle ~101 MB, after tour 126–147 MB. Backlog: a heading inside a list item comes back as a separate heading before the list after DOCX→MD (same in 4.2.0) |


## Found during the WP-76 Word check (2026-12-04)

- A LibreOffice save of a marked template sets `w15:appearance hidden` on every control, a SharePoint-bound one included (a LibreOffice save of the plain template does not). Documented in TPL-27 by WP-77; Formwork itself never changes other tools' controls (R6).
- Word through COM in the VM's session 0 needs `C:\Windows\System32\config\systemprofile\Desktop` (and the SysWOW64 one) to open files; `ExportAsFixedFormat` and `SaveAs2` still hang there, `Save` works. The coordinator created the folders for the check and removed them after.

## Open after WP-77 and WP-78 (2026-12-05)

- A re-mark inside a field save leaves the previews stale like any edit, with no "why stale" line in the report; only `profile template mark` keeps current previews current (brief item 5, minor).
- 4.0.x reading a 4.1 profile: a 4.0.x replace leaves `originals/<lang>.docx` stale, and a 4.0.x variant removal leaves it orphaned (docs/spec/profile.md).
- (Fixed in FIX-33.) Optional guard (WP-78 verifier): `remark` in `crates/docx/src/template/mark.rs` numbers every `w:sdt` with a tag, while the places listing numbers only text controls, so `cc:formwork:<key>#n` could point at another control if one key tags both text controls and a checkbox or a body control (only a hand-tagged template). Reuse the places filter when counting.
- The WP-78 screenshot harness used playwright-core borrowed read-only from another project's tools; the app has no screenshot script of its own yet.

## 4.1 gate notes (2026-12-05)

- Word LTSC 2024 on the VM (session 0, no PDF): 17 synthetic outputs (marks, page numbers, bake, layout, formulas, diagrams, French typography, `.dotx`, no-styles) open with and without repair; marks, equations (OMath), diagram pictures, TOC and footers as expected; Word-saved copies read back identically, except LAY-04: tables inside a quote come out of the quote after a Word save, with no warning. Pre-existing (4.0.2 gives the same); later pass.
- App idle memory 113.5 MB footprint (4.0: 99–105 MB; target 100 MB): backlog. WP-98 (2026-12-07, release bundle, 6 profiles with previews, 30 history entries, 2 pinned folders): 99.4 / 97.7 / 95.0 MB, under target but with little margin; the app process is 32–38 MB and WebContent 38 MB. Coordinator check with the user (2026-12-07, same setup plus one themed profile, test bundle without the CLI inside, so theme previews and gallery covers failed): idle 104.3 MB (app 39.6, WebContent 37.5, GPU 22.4); after browsing every screen then 10 s idle: 348.7 MB footprint (WebContent 261.8, app 49.7, GPU 31.4). No earlier post-browse figure to compare: investigate what WebContent retains (font Select with system fonts, Settings sections kept mounted, theme gallery, preview iframe).
- Settings › "CLI et IA" layout is poor (user, 2026-12-07): the 3-column command grid has ragged rows, commands wrap mid-option in narrow code boxes, Copy buttons squeeze the code. Redesign (mock-up first). Visual check of Convert, Appearance (font Select) and Settings after WP-97a: no regression seen. Second run with the CLI inside the bundle (gallery covers and theme preview rendered): idle 97.5 MB (app 33.4, WebContent 38.0, GPU 21.4); after browsing then 10 s idle 236.4 MB (WebContent 158.9, app 43.1, GPU 28.8). Post-browse retention varies with what was opened (236–349 MB): next WP should measure screen by screen.
- Settings › "Champs" layout is poor too (user, 2026-12-07): redesign it with "CLI et IA".
- Gate review notes for later: `Package::open` reads zip entries with no cap (since 1.0); public API changes since v4.0.4 listed in the review (`Option` templates, `PdfEngine::Theme`, `read_bundle`, `replace_template` returning `Replaced`).

## Left by 4.2 (2026-12-06)

- WP-89: an inherited theme text shows as a "Comme FR : …" placeholder, not a separate tag; no screenshot of the words dialog for a language without built-in words (SMP-19), and that dialog has no component test.
- Later, not 4.2: copy another language's Word template and edit its texts from the app.

## Found during WP-82b (2026-12-06)

- LibreOffice 7.3.7 (Ubuntu 22.04's) cannot load the torture fixture `marks-output.docx` ("source file could not be loaded"); 24.2 opens it. A user on 22.04 with a marked document may hit it. The CI checks stay on 24.04; find which part 7.3 rejects and whether it needs a pitfall.
- The Windows installer with the `dist` profile (`windows.yml` `release: true`) has not run yet: it first runs at the next release.
- Old Docker images from the CI image builds stay in the home server's Docker (the runner builds there); removing them needs the user's go-ahead.

## Left by FIX-33 (2026-12-05)

- WP-58 grant dialog: Word left running after a failed first export to an ungranted `word-export` folder (needs Word on the Mac).
- WP-62 N10 (links of a nested `data:` SVG, IMG-04), N11 (SMP-08 script names in French), the CJK fallback face from `lang`: renderer or font design choices.
- FIX-29: nested theme records listed in three places (needs a trait or macro); "Convert again" keeps `und` (needs language detection); the work screen of a built-in theme shows no language (design); parts worked out twice: when the pinned language is missing, `ConvertScreen.svelte` uses `variantParts(family, "")` but `folderParts` falls back to `familyParts` (decide which rule is right).
- FIX-29: `pdf_engine: theme` on a Word-only request (harmless).

## Backlog from the phase 13 gate (2026-11-18), for a later pass

- An engine message stays in English in the French UI: "the engine stopped without a message" (`crates/pdf/src/lib.rs:93`, also `:171` and `word_macos.rs:373`).
- Settings › Conversion › default profile row: no "Revenir au profil intégré" button and no language pills (design README).
- A failed PDF is forgotten after a restart: the recent entry says "Word à jour" and "Réessayer le PDF" is gone.
- File statuses refresh on window focus or a column click, not on a tab switch.
- The chevron of an expanded subfolder in the pinned-folder tree may keep pointing right (possibly a capture artefact).
- After "Reconvertir" from the recents, the output card says "Revenir au choix par défaut" and lists the old names instead of the `_2` ones.
- French: "les profils de Acme" should elide to "d'Acme"; the last bullet of the cancel summary ends with ";".
- Not tried at the gate (needs the foreground): native file and folder dialogs, drag and drop.
- App idle memory 105–112 MB, above the 100 MB target (2.0.0: 91 MB); reduce in a later version.
- After a failed first Word export in a new Formwork folder (no access grant yet), Word stays open.
- `profile save --mapping` with one variant's settings needs `body`, even for a small change.
- Word for Mac writes some internal PDF links without a destination (TOC entries, body links to headings); seen with a document made in Word alone, so not a Formwork defect: add a PDF pitfall note.
- The built-in profile's table style does not set the header row apart visually.

## Backlog from the 3.0.1 gate (2026-11-19)

- LibreOffice draws an extra accent rule between the two rows of a two-row table header (Word draws one rule under the block).
- Two consecutive code blocks render as one continuous grey block.
- Profiles list: search and grouping reset after leaving the editor (the list is unmounted while the editor is open; already so before 3.0.1).
- A PDF retry from the file detail reports a failure only as a toast, with no way to read its technical detail.
- Not tried at the gate (needs the foreground): native file and folder dialogs, drag and drop.

## Backlog from the 3.0.2 gate (2026-11-22)

- In a plain Word file without Formwork bookmarks, a bold paragraph whose whole text is the alert type, right after code in an alert, is read as a new alert's label (FIX-17 verifier R4-2).
- A paragraph typed in Word right after a quote that ends with a remote image, starting with that exact URL, makes the quote lose the image markup, with a QUO-05 warning (FIX-17 verifier R5-1; contrived).
- A file dropped while a Settings dialog is open switches to Convert and leaves that dialog open in the hidden panel.
- A remembered language filter comes back when the organization filter changes back (accepted, FIX-18 verifier F2).
- Once in 9 launches during the gate, the window stayed blank; closing and relaunching fixed it; not reproduced.

## Reported by the user on 2026-11-23 (narrow window)

- Profile editor, narrow window: the side menu shrinks its icons, but the "Typographie" label stays too wide and overflows the menu. User suggestion: a shorter label ("Typo").
- Profile editor › file name, narrow window: the right-hand "Donnera <name>.docx" part grows with the example name and squeezes the pattern field on the left until it can hardly be edited. The example must wrap or truncate, never shrink the field.
- Gap: no gate so far checked the screens at the minimum window size; do one before the next release.
- From the V4 layout exploration (`docs/work/V4-layout-proposal.md` §6), for 3.0.3: pre-filled TOC entries of numbered headings lack a left tab stop after the number (dots between number and title, page number wraps) until the TOC is updated; the proofing language (TPL-14) is set only in `w:docDefaults`, so a `Normal` style with its own `w:lang` wins.

## Backlog from the 3.0.3 gate (2026-11-23)

- D15 (partly open): the add-field dialog's place list and the field editor's place picker keep an inner scroll box in short windows.
- `formwork info` on a document converted with `--lang en-GB` reports the variant language: the requested language is not stored in the document.
- Templates may set a language on heading or quote styles (seen: en-US headings in a French template); TPL-14 keeps them on purpose. Candidate V4 layout rule: one proofing language for all styles.
