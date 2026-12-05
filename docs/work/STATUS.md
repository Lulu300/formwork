# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Current phase: **4.1**, finishing (user go 2026-12-05: "terminer la 4.1"). FIX-33 and WP-80 merged (8f2861d, version 4.1.0). 4.1 gate in progress: 3-OS CI on 8f2861d, Opus integration review, app memory, Word checks on the Windows VM, the user's install check; tag 4.1.0 only after the user confirms. Finished work and the phase log: `docs/work/archive/STATUS-history.md`.

| WP | Status | Branch | Notes |
|---|---|---|---|
| WP-82a | ready | — | Brief `docs/work/WP-82a.md` (user decision 2026-12-05): one integration test binary per crate, no incremental or debug info in CI, slow tests shortened, easy duplicate dependencies removed, AGENTS.md principle 7. Starts after the 4.1.0 release run (it would slow the Mac runner). Sonnet. |
| WP-82b | ready | — | Brief `docs/work/WP-82b.md` (user decisions 2026-12-05): skip docs-only pushes and tags, cancel superseded runs, a ready Linux CI image (`formwork-ci`), sccache on the Mac (10 GB) and the Windows VM (20 GB), no cache on Linux for now (it needs a host volume), heavy Linux and Windows jobs never at the same time, fully optimized `dist` profile only for a final release, `rust-lld` trial on Windows. After WP-82a. Sonnet. |
| FIX-36 | planned (4.1.1) | — | User decision 2026-12-05: release 4.1.0 now, fix the Word PDF engine on Windows in 4.1.1. Drive Word through COM from Rust (`windows` crate) instead of `powershell.exe` 5.1, where `ExportAsFixedFormat` and `SaveAs2` hang with an empty PDF (PowerShell 7 works; 5.1 with `-MTA` or all arguments still hangs). Verify on the VM in a user session (RDP), then put Word back first in `auto` on Windows. |
| 4.2 | planned | — | User decisions 2026-12-05, `docs/work/V4.md` "4.2 plan": theme texts per language (fixed slots, editable theme words, more languages) and a clearer Word / Theme / language split on the profile page. A design proposal with mock-ups comes first. After 4.1.1. |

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
- App idle memory 113.5 MB footprint (4.0: 99–105 MB; target 100 MB): backlog.
- Gate review notes for later: `Package::open` reads zip entries with no cap (since 1.0); public API changes since v4.0.4 listed in the review (`Option` templates, `PdfEngine::Theme`, `read_bundle`, `replace_template` returning `Replaced`).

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
