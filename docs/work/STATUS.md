# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Current phase: **4.4.1 fixes, proposed, waiting for the user's approval**. Ask the user first; once approved, write the brief `docs/work/FIX-43.md` from "Gate 4.4 notes" below, then run it like any FIX package (Opus implementer, Sonnet verifier), then a release package and the release as in RELEASE.md. Previous release: 4.4.0 on 2026-12-08 (tag `v4.4.0`, Forgejo release 56). Finished work and the phase log: `docs/work/archive/STATUS-history.md`.

## Current work

Proposed packages: FIX-43 (the seven gate 4.4 notes below; small, one package), then WP-104 (4.4.1 validation, docs and version, Sonnet), and the release. Ask the user at the same time about the XPath prefix item under "Later, with the user's go-ahead": it could join FIX-43.

| WP | Status | Branch | Notes |
|---|---|---|---|
| FIX-43 | todo | — | Gate 4.4 notes; brief to write after the user's approval |
| WP-104 | todo | — | 4.4.1 validation, docs and version (Sonnet), modelled on `WP-103.md` |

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
