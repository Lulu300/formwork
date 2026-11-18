# FIX-14 — PDF engine messages and Word left open (3.0.1)

Goal: PDF engine failures read fully in the UI language, Word is never left open by a failed export, and the known Word PDF link defect is documented.

Read: AGENTS.md (with Disk hygiene) · SPEC §11, §14 (French engine messages) · PITFALLS PDF-* · `docs/work/STATUS.md` (backlog) · `crates/pdf/src/{lib.rs,word_macos.rs,word_windows.rs,libreoffice.rs}` · `crates/core/src/message.rs` and the catalog · the Word checks report `<scratchpad>/word-checks-3.0.0.md` (finding 1)
Owns: `crates/pdf/**`; the catalog entries you add in `crates/core/src/message.rs` and its tests; the place where the app shows an error's technical detail, if needed; `docs/PITFALLS.md` PDF rows; SPEC §11; one line under `[Unreleased]` in `CHANGELOG.md`

## Context

Patch release 3.0.1, wave 1, in parallel with FIX-12, FIX-13 and FIX-15.

## Deliver

1. **Engine texts through the catalog.** The fixed English texts the engines build, such as "the engine stopped without a message" (`crates/pdf/src/lib.rs:93`, `:171`, `word_macos.rs:373`) and the others like it, become catalog messages with French and English text.
2. **Technical details from libraries.** Details coming from libraries (YAML, zip, I/O, OS errors) stay as they are, but the UI shows them apart, as "Détail technique", never in the middle of a French sentence. Map the common I/O kinds (not found, permission denied, disk full, file in use) to catalog texts first.
3. **Word not left running.** When Formwork started Word for an export and the export fails (e.g. -2700, no folder grant yet in a new Formwork folder), Formwork quits Word if Word has no documents of its own open, as after a success. Never close a document Formwork did not open. Test with a fake script layer, as the existing Word tests do; do not drive Word in CI.
4. **PITFALLS:** a PDF row for Word for Mac writing internal PDF links without a destination (TOC entries, links to headings). It is seen with a document made in Word alone, so the rule is: known Word defect, nothing to fix in Formwork, LibreOffice is not affected.

## Acceptance

- The "Done means" checks in AGENTS.md pass.
- **Tests:**
  - every new catalog message, in both languages;
  - the I/O kind mapping;
  - the quit-after-failure rule with a fake runner (Word started by us and failed → quit; Word with its own documents → left open).
- **Word:** you may run the opt-in Word tests (`FORMWORK_TEST_WORD=1`) once on this Mac if Word has no documents open; quit Word only if it was not running before.
- **CI:** the Linux CI passes on push. Quote the run.
