# Status

Values: `todo` · `ready` (brief written) · `in progress` · `review` · `done`

Current phase: **none approved**. Previous release: 4.4.1 on 2026-12-08 (tag `v4.4.1`, Forgejo release 57). A new session asks the user which phase comes next; the candidates are under "Later, with the user's go-ahead" below. Finished work and the phase log: `docs/work/archive/STATUS-history.md`.

## Current work

None.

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
