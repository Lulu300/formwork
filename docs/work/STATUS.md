# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Current phase: **4.4 fixes**, approved by the user on 2026-12-07 as release 4.4.0. Its packages are below; every brief is written (`docs/work/FIX-38.md` to `FIX-42b.md`). Previous release: 4.3.0 on 2026-12-07 (tag `v4.3.0`, Forgejo release 53). Finished work and the phase log: `docs/work/archive/STATUS-history.md`.

## Current work

Waves: FIX-38 and FIX-41 in parallel, then FIX-39 and FIX-40, then FIX-42a, then FIX-42b (FIX-42 split in two: engine, then app). Then WP-103 (`WP-103.md`: 4.4 validation, docs and version, Sonnet), and the release.

| WP | Status | Branch | Notes |
|---|---|---|---|
| FIX-38 | done | merged | Opus. Verifier PASS. One bounded zip read (`formwork_core::archive::read_limited`) for DOCX parts (256 MB each, 1 GB in all), `template_lang`, profile bundles, `summary.rs`. LibreOffice 7.3: the synthetic SharePoint binding used an undeclared `ns3` XPath prefix (fixture fixed, Word reads it the same; all 288 test documents open in 7.3). Changelog (Fixed): "A crafted `.docx` can no longer fill the memory: each part is capped at 256 MB unpacked and the whole file at 1 GB, with an error naming the part." Cosmetic leftover: `MEGABYTE` defined in three places |
| FIX-39 | done | merged | Opus. Verifier PASS; Windows lint and Linux app/package CI pass on the branch. `webkit.rs` became `webview.rs` (`save_memory`) with one file per engine: WebKitGTK document-viewer cache model on Linux; WebView2 memory target low while minimized, normal when restored, on Windows (runtime 1.0.1823+, not run on Windows). `keep_drawing` checks `respondsToSelector:`. Settings unmount and font-list release were built, saved nothing measurable (the ~15 MB kept after a tour is WebKit's own heap) and cost ~3 ms per reopen: reverted (coordinator decision). 4.4 figures (SPEC §15): 94.4–99.2 MB idle, 137–138 MB after the tour. Changelog (Changed): "On Linux, the app's web view frees pictures no screen shows; on Windows it uses less memory while the window is minimized." |
| FIX-40 | done | merged | Opus. Verifier PASS round 2 (round 1: an empty numbered paragraph left in Word read as an item; now only when what follows is inside it, else dropped per TXT-11). LST-04: an item that starts with a heading or a table started with an empty numbered paragraph the reader dropped; now read as the item. QUO-02: Word moves the start bookmark of a quote that starts with a table into its first cell (VM check); now kept in the quote. New PDF-10: `--pdf-engine` with no PDF output warns (CLI, MCP; not the app, which always sends its engine). Changelog: Fixed "A list item that starts with a heading or a table no longer comes back twice or before its list; one that starts with code or a sublist keeps it after an edit (LST-04)." Fixed "A quote that starts with a table keeps it after a Word save (QUO-02)." Added "PDF-10: `--pdf-engine` (MCP `pdf_engine`) without a PDF output warns that it has no effect." |
| FIX-41 | done | merged | Sonnet. Verifier PASS. Kept: read-back parses each part once (perf --full −9 % instructions), `check` shares the conversion's lint tree (−4.7 %); `perf --full` gains a 100-page check. Dropped: typography and `find_style_id` were already single; `scan` changes its own package; `read_range` already ends at the body end; front matter and variant YAML passes too small to measure. Changelog (Changed): "DOCX to Markdown reads each part of the document once for all fields (about 10 % less work on a 100-page document)." "`formwork check` parses the Markdown once (about 5 % less work)." |
| FIX-42a | done | merged | Opus. Verifier PASS (round 1: fmt and a comment, rechecked by the coordinator). Variant key `align_proofing` (not under `options:`, which older versions drop, PRF-06), off by default, aligns every style's proofing language except code and `w:noProof` styles (bake's `align_languages`, `Align::All`). Warning `TPL-14.other-languages` at inspect, `profile new`, save with a template, `check_template` and replace; not at conversion. `info`/`document_info` give the region (`en-GB`). Theme word review markers removed. Changelog: Added "The variant option `align_proofing` checks every template style in the document language, except code and no-proof styles; Formwork warns when a template's styles use another proofing language (TPL-14)." Fixed "`info` reports the language a document was made in, region included (`en-GB`)." Changed "The de, es, it, nl and pt theme words are reviewed." |
| FIX-42b | done | merged | Opus. Verifier PASS. Convert again: a built-in theme keeps the conversion's language, re-detects only after `und`, never sends `und`. One `languageParts` rule (work screen, pinned folders). D15 place lists scroll with the page under 800 px. Inherited theme text placeholder tested (`textPlaceholder`). Stale-preview line after a re-mark. ThemeWordsDialog tests. `scripts/app-screenshots.sh` (reuses `app-memory.sh` helpers; the tour's profiles step no longer clicks Import). `align_proofing` switch per language in Pages, and a "Tout vérifier en …" action on the TPL-14 problem. 900 × 600 pass: drop zone and theme gallery fixed; a built-in theme's work screen gains a language list. Changelog: "A built-in theme's work screen lets you pick the document language; Convert again keeps it." "New 'One proofing language' switch per language, offered from the template check." "The preview note says when a save moved the field marks." "Small windows: field places, the drop zone and the theme gallery are no longer cut." |
| WP-103 | done | merged | Sonnet. Verifier PASS (round 1: changelog tab name; README LST-04 note added; rechecked by the coordinator). Version 4.4.0, CHANGELOG, README, GUIDE, RELEASE. perf 0.15 / 0.11 s; libreoffice-check 288/288; schema 0/1348; upgrade 4.3.0 ⇄ 4.4 OK (profile byte for byte, `align_proofing` kept by 4.3.0, 4.4 DOCX back in 4.3.0). App memory: release check (empty folder, `--tour`, load 5–8) 99–100 MB idle, 132–138 after the tour; plain idle A/B with 8 profiles, 30 history entries (load < 4, 5 runs each): median 93.0 MB for 4.4.0 vs 93.2 before FIX-42b |
| GATE-4.4 | done | — | Opus gate review on main b2c921e: GO, no blocker. Fixed by the coordinator: GUIDE `info` sources (the region comes with `variant`, not `proofing`) and the CHANGELOG `info` line. Notes for later: see "Gate 4.4 notes" below |
| 4.4.0 | ready to tag | — | CI green on b2c921e (2026-12-08): ci.yml 3302, macos.yml all 3305, windows.yml all 3303, linux.yml package 3304, all with `release: true`. Word check on the VM: 15 DOCX open clean (fixtures, LST-04, QUO-02 saved by Word and read back inside the quote, `align_proofing` headings in French, an edited equation back as LaTeX); not done: PDF through Word (session 0), a diagram picture edit, a layout-rules profile. Waits for the user's go to date the changelog, tag and publish (RELEASE.md step 6) |

Decision for FIX-42, approved by the user on 2026-12-07 ("oui on l'ajoute à FIX-42"): one proofing language across the template's styles. Some templates set another language on heading or quote styles; TPL-14 keeps it on purpose, so Word checks those headings in that language.
- Formwork warns when a style of the template has a proofing language other than the profile variant's.
- A profile option aligns those styles to the document language. It leaves "do not check" styles (such as code) untouched.
- The option is off by default, so existing profiles do not change.

## Gate 4.4 notes (for a later fix package)

- `variant add --template` (MCP `add_variant`, the app's add language with a file) does not run the TPL-14 check; the warning shows only at a later template check (`crates/ops/src/variants.rs`).
- A stray empty bullet typed in Word before a sub-item, in a Formwork DOCX, comes back as an empty `-` item (cosmetic, nothing lost; `crates/docx/src/read/inline.rs`).
- `PreparedMarkdown::check` panics unless built with `prepare_markdown_for_check`: return an error instead (`crates/docx/src/template/convert.rs`).
- The "sets nothing" variant error does not list `align_proofing` (`crates/core/src/family.rs`).
- The MCP `check_template` description does not mention the TPL-14 problem.
- `MEGABYTE` is defined in `core/archive.rs` and `core/family.rs`, and in two test modules; `1024 * 1024` is written out in `docx/package.rs` and `ops/bundles.rs`: one shared constant.
- Every Formwork DOCX now reports its language with a region in `info` and MCP `document_info` (`fr-FR`); MCP clients comparing with variant keys must take the primary subtag.

## Needs the user or Word, not a package

- The native file and folder dialogs, and drag and drop: they need the app in the foreground.
- Once in 9 launches at the 3.0.2 gate, the window stayed blank; it has not been reproduced since.
- WP-58: Word may stay open after a failed first export to a folder with no access grant yet. Checking it needs Word on the Mac.

## Accepted, not fixed

- A remembered language filter comes back when the organization filter changes back (FIX-18 verifier F2).
- In a plain Word file without the `_Formwork*` bookmarks, a bold paragraph whose whole text is an alert type, right after code in an alert, is read as a new alert's label. This is the QUO-05 rule.
- 4.0.x reading a 4.1 profile can leave `originals/<lang>.docx` stale or orphaned (`docs/spec/profile.md`).

## Later, with the user's go-ahead

- A template whose content-control binding uses an XPath prefix it does not declare (`w:prefixMappings`) gives documents that LibreOffice before 24.2 cannot open (found in FIX-38 on a synthetic file; real SharePoint files declare their prefixes). Warn at inspect, or declare the prefix in the output?

- Copy another language's Word template and edit its texts from the app.
- Template override rules per profile (V4 idea).
- The GitHub mirror and automatic updates, after a full audit of the repository and its history that the user approves.
- An environment variable that keeps agents from starting Word on the Mac. The user does not mind Word opening now and then, so it is optional.
- Gate review note: public API changes since v4.0.4 (`Option` templates, `PdfEngine::Theme`, `read_bundle`, `replace_template` returning `Replaced`).

## Notes

- A LibreOffice save of a marked template sets `w15:appearance hidden` on every control (TPL-27). Formwork never changes other tools' controls (R6).
- Word through COM in the VM's session 0 needs `C:\Windows\System32\config\systemprofile\Desktop` (and the SysWOW64 one) to open files. `ExportAsFixedFormat` and `SaveAs2` still hang there; `Save` works. Create the folders for a check and remove them after.
- A failed or cancelled Linux CI job can leave its container and its work volume in the home server's CI Docker (`<ci-docker>` on <home-server>): on 2026-12-07, two jobs from 2026-12-04 still held 29 GB. Their volumes are mounted at `/workspace/<owner>/<repo>`.
