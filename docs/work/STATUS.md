# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Current phase: **4.4.1 fixes**, approved by the user on 2026-12-08 ("Peux-tu s'il te plaît lancer la prochaine phase, qui normalement doit mener une version 4.4.1"). FIX-43 (Opus implementer, Sonnet verifier), then WP-104, then the release as in RELEASE.md. The user also chose on 2026-12-08: the XPath prefix item joins FIX-43 as a warning at template inspection ("Avertir à l'inspection"), and 4.4.1 may be published as soon as CI on three systems and the installers are green ("Publier directement"). Previous release: 4.4.0 on 2026-12-08 (tag `v4.4.0`, Forgejo release 56). Finished work and the phase log: `docs/work/archive/STATUS-history.md`.

## Current work

Packages: FIX-43 (the seven gate 4.4 notes and the XPath prefix warning; one package), then WP-104 (4.4.1 validation, docs and version, Sonnet), and the release.

| WP | Status | Branch | Notes |
|---|---|---|---|
| FIX-43 | done | merged | Opus. Verifier PASS (1708 tests). `template_warnings` shared by inspect, profile new, check, replace and now `variant add` (TPL-14, TPL-30). New TPL-30: a binding XPath prefix not declared in `w:prefixMappings` warns at inspection, binding untouched. `PreparedMarkdown::check` returns `Error::Usage`. "sets nothing" lists the keys from serde. MCP descriptions name TPL-14/TPL-30; `document_info` says to compare the primary subtag. One `formwork_core::archive::MEGABYTE`. Coordinator decision 2026-12-08: the stray empty bullet is not fixed (Word shows it as an item that starts with a sublist, which FIX-40 keeps); LST-04 explains it. Changelog: Added "TPL-30: a template with a content control bound to data by an XPath prefix its binding does not declare now warns at inspect, profile new, template check, replace and variant add, naming the control and the prefix (LibreOffice before 24.2 cannot open such documents); the binding is left unchanged." Changed "Adding a language with its own template (`variant add --template`, MCP `add_variant`, the app's add language with a file) now warns about styles in another proofing language (TPL-14), as profile new does." Fixed "The 'sets nothing' error of `profile save` now lists every variant setting, `align_proofing` included." |
| WP-104 | done | merged | Sonnet. Verifier PASS (1708 tests). Version 4.4.1 (release commit 6f50d47), CHANGELOG `[4.4.1] - unreleased` from the FIX-43 lines, README (Upgrading from 4.4.0), GUIDE (TPL-14 at `variant add`, TPL-30), RELEASE.md. Validation: libreoffice-check 288/288, schema 0/1348, samples-check 0 failed (round trip 90/90), perf 0.18 / 0.12 s (load 6–16), TPL-14 at `variant add` and TPL-30 at `profile new` and `variant add` with the CLI, upgrade 4.4.0 ⇄ 4.4.1 OK (profile byte for byte, 4.4.1 DOCX back in 4.4.0) |

## Needs the user or Word, not a package

- The native file and folder dialogs, and drag and drop: they need the app in the foreground.
- Once in 9 launches at the 3.0.2 gate, the window stayed blank; it has not been reproduced since.
- WP-58: Word may stay open after a failed first export to a folder with no access grant yet. Checking it needs Word on the Mac.

## Accepted, not fixed

- A remembered language filter comes back when the organization filter changes back (FIX-18 verifier F2).
- In a plain Word file without the `_Formwork*` bookmarks, a bold paragraph whose whole text is an alert type, right after code in an alert, is read as a new alert's label. This is the QUO-05 rule.
- An empty bullet typed in Word before a sub-item reads back as an item that starts with a sublist (`-` then the nested item): Word shows the two the same, and FIX-40 keeps the latter (LST-04, coordinator decision 2026-12-08).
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
