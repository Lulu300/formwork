# FIX-8 — Word for Mac asks for folder access on every PDF export

Goal: Word for Mac asks for access to the export folder once, not on every export.

Read: AGENTS.md · SPEC §11 (macOS) · PITFALLS PDF-01, PDF-04, PDF-05 · `crates/pdf/src/{word_macos.rs,workspace.rs,lib.rs}` and the engine lock · `crates/pdf/tests/`
Owns: `crates/pdf/src/word_macos.rs`, `crates/pdf/src/workspace.rs`, their tests, PITFALLS PDF-01 (and PDF-04 if its rule changes), SPEC §11 macOS paragraph, one line under "Fixed" in the `[2.0.0]` entry of `CHANGELOG.md`

## Defect

Found at the phase 10 gate on the user's Mac (Word 16, macOS 27).

- Each Word export creates a new random folder `word-export/formwork-pdf-word-XXXXXX` (`Workspace::new`, through `tempfile`).
- Word is sandboxed and asks access to the folder of the file it opens. Its "Grant File Access" panel accepts only that exact folder: "Grant Access" stays disabled when a parent folder such as `word-export` is selected.
- So the grant never covers the next export's new random folder. Every export waits on the dialog, which may be hidden behind other windows, then fails after 120 s with the timeout error. SPEC §11 and PDF-01 promise one prompt, on the first export only.
- LibreOffice and Word on Windows are not sandboxed and are not affected.

## Deliver

- **A fixed folder for Word on macOS.** Word opens and writes in one fixed folder, so the grant Word stores for it stays valid. Use `word-export` itself, with fixed file names inside.
  - The engine lock already allows one Word export at a time. At the start of an export, remove what a killed run left in that folder (the PDF-04 cleanup). Keep everything else in the Formwork folder untouched.
  - After the export, nothing stays in the folder but the folder itself.
- **Share, don't duplicate.** If `Workspace` can take this as an option, extend it: copy in, input, output, log and deliver stay one implementation. LibreOffice and Word on Windows keep their random temp folders.
- **The timeout message** still names the folder to grant, which is now the folder Word actually asks for.
- **Docs.** PDF-01 and SPEC §11 say that Word asks for `word-export` once. Add the CHANGELOG "Fixed" line.

## Acceptance

- The "Done means" checks in AGENTS.md pass.
- Unit tests:
  - the Word workspace path is the same on two exports;
  - leftovers of a killed run are removed;
  - the folder is empty after delivery and after a failed export;
  - LibreOffice still gets a new random folder.
- Do not drive Word and do not run the Word tests. The coordinator checks it on the user's Mac after the merge: the first export asks once, and the second does not ask.

## Out of scope

- Word on Windows; LibreOffice.
- Moving the folder out of the Formwork folder.
