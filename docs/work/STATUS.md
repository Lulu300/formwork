# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Current phase: **4.4 fixes**, approved by the user on 2026-12-07 as release 4.4.0. Its packages are below; every brief is written (`docs/work/FIX-38.md` to `FIX-42b.md`). Previous release: 4.3.0 on 2026-12-07 (tag `v4.3.0`, Forgejo release 53). Finished work and the phase log: `docs/work/archive/STATUS-history.md`.

## Current work

Waves: FIX-38 and FIX-41 in parallel, then FIX-39 and FIX-40, then FIX-42a, then FIX-42b (FIX-42 split in two: engine, then app). Then the 4.4 validation, docs and version package (as WP-102 for 4.3), and the release.

| WP | Status | Branch | Notes |
|---|---|---|---|
| FIX-38 | in progress | `fix/38-robustness` | Brief `FIX-38.md`. Opus. Robustness. (1) `Package::open` (`crates/docx/src/package.rs`, `read_part`) reads every zip entry whole, with no cap: a small crafted `.docx` (zip bomb) can fill memory. Cap each entry and the total, with a clear error, as the profile bundles already do (PRF-07, `MAX_ENTRY_BYTES`); the same for the styles read in `crates/core/src/family.rs`. (2) LibreOffice 7.3.7 (Ubuntu 22.04) cannot load the synthetic `marks-output.docx` (`cargo run -p formwork-docx --example marks`): "source file could not be loaded"; 24.2 opens it. Find the part 7.3 rejects in the `formwork-ci:*-22.04` image (it has LibreOffice 7.3) by removing parts and elements in turn. Then either write a form 7.3 accepts (Word check on the VM), or add a pitfall and a clear message for LibreOffice older than the minimum |
| FIX-39 | ready | | Brief `FIX-39.md`. Opus. App memory, after WP-100. The same WebKit cache setting on Linux (WebKitGTK public cache model) and on Windows (WebView2 memory target level). About 20 MB WebKit still held after browsing: Settings sections stay mounted, the font list stays loaded. Add a `respondsToSelector:` check to `keep_drawing` (tour only). Measure with `scripts/app-memory.sh --tour` |
| FIX-40 | in progress | `fix/40-round-trips` | Brief `FIX-40.md`. Opus. Round trips. A heading inside a list item comes back as a separate heading before the list after DOCX→MD (same in 4.2.0). Tables inside a quote leave the quote after a Word save, with no warning (noted at the 4.1 gate as LAY-04 by mistake: LAY-04 is table widths); reproduce on the Windows VM first. `--pdf-engine theme` on a request with no PDF is accepted silently: warn |
| FIX-41 | done | merged | Sonnet. Verifier PASS. Kept: read-back parses each part once (perf --full −9 % instructions), `check` shares the conversion's lint tree (−4.7 %); `perf --full` gains a 100-page check. Dropped: typography and `find_style_id` were already single; `scan` changes its own package; `read_range` already ends at the body end; front matter and variant YAML passes too small to measure. Changelog (Changed): "DOCX to Markdown reads each part of the document once for all fields (about 10 % less work on a 100-page document)." "`formwork check` parses the Markdown once (about 5 % less work)." |
| FIX-42 | ready | | Opus. Split: `FIX-42a.md` (proofing language, `info --lang`, theme word markers), then `FIX-42b.md` (app). Languages and app polish (from the 2026-12-07 backlog triage). `formwork info` reports the variant language, not the requested `--lang en-GB`. "Convert again" keeps `und` (`app/src/lib/work.svelte.ts`). One rule for the parts when the pinned language is missing: `ConvertScreen.svelte` uses `variantParts`, `home/home.ts` `folderParts` falls back to `familyParts`. D15: the place lists keep an inner scroll box in short windows (`PlacePicker.svelte`). An inherited theme text shows as a "Comme FR : …" placeholder, not a separate tag. A re-mark inside a field save gives no "previews stale" line. No component test for `ThemeWordsDialog`. An app screenshot script for visual checks (WP-99 and WP-101 each built their own). A visual pass at the minimum window size (900 × 600), with the language row of a built-in theme's work screen. Remove the "review" markers of the de, es, it, nl and pt theme words (`crates/docx/src/theme/words.rs`): the coordinator reviewed them on 2026-12-07 and the user accepted that review. The proofing-language warning and option below |

Decision for FIX-42, approved by the user on 2026-12-07 ("oui on l'ajoute à FIX-42"): one proofing language across the template's styles. Some templates set another language on heading or quote styles; TPL-14 keeps it on purpose, so Word checks those headings in that language.
- Formwork warns when a style of the template has a proofing language other than the profile variant's.
- A profile option aligns those styles to the document language. It leaves "do not check" styles (such as code) untouched.
- The option is off by default, so existing profiles do not change.

## Needs the user or Word, not a package

- The native file and folder dialogs, and drag and drop: they need the app in the foreground.
- Once in 9 launches at the 3.0.2 gate, the window stayed blank; it has not been reproduced since.
- WP-58: Word may stay open after a failed first export to a folder with no access grant yet. Checking it needs Word on the Mac.

## Accepted, not fixed

- A remembered language filter comes back when the organization filter changes back (FIX-18 verifier F2).
- In a plain Word file without the `_Formwork*` bookmarks, a bold paragraph whose whole text is an alert type, right after code in an alert, is read as a new alert's label. This is the QUO-05 rule.
- 4.0.x reading a 4.1 profile can leave `originals/<lang>.docx` stale or orphaned (`docs/spec/profile.md`).

## Later, with the user's go-ahead

- Copy another language's Word template and edit its texts from the app.
- Template override rules per profile (V4 idea).
- The GitHub mirror and automatic updates, after a full audit of the repository and its history that the user approves.
- An environment variable that keeps agents from starting Word on the Mac. The user does not mind Word opening now and then, so it is optional.
- Gate review note: public API changes since v4.0.4 (`Option` templates, `PdfEngine::Theme`, `read_bundle`, `replace_template` returning `Replaced`).

## Notes

- A LibreOffice save of a marked template sets `w15:appearance hidden` on every control (TPL-27). Formwork never changes other tools' controls (R6).
- Word through COM in the VM's session 0 needs `C:\Windows\System32\config\systemprofile\Desktop` (and the SysWOW64 one) to open files. `ExportAsFixedFormat` and `SaveAs2` still hang there; `Save` works. Create the folders for a check and remove them after.
- A failed or cancelled Linux CI job can leave its container and its work volume in the home server's CI Docker (`<ci-docker>` on <home-server>): on 2026-12-07, two jobs from 2026-12-04 still held 29 GB. Their volumes are mounted at `/workspace/<owner>/<repo>`.
