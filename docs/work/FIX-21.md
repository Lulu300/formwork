# FIX-21 — TOC entries of numbered headings and the proofing language (3.0.3)

Goal: a DOCX opened in Word or LibreOffice before any TOC update shows clean TOC entries for numbered headings, and the spell checker uses the document's language even when the template's Normal style sets another one.

Read: AGENTS.md (with Disk hygiene and Private files) · `docs/work/V4-layout-proposal.md` §6 (both findings, with causes) · `docs/PITFALLS.md` (TPL-10, TPL-14, PDF-03, QUO-05) · SPEC §6.1 and §10 · `crates/docx/src/write.rs` (`toc_paragraphs`) · `crates/docx/src/template/props.rs` (`set_language`) · `crates/docx/src/reuse.rs` (`unmatch_lost_text`) · the FIX-17 round 5 verification `<scratchpad>/fix17-verify-r5.md` (R5-1)
Owns: `crates/docx/**`, `tests/fixtures/**` (new synthetic fixtures), `docs/PITFALLS.md`, SPEC §6.1 and §10, one line under `[Unreleased]` in `CHANGELOG.md`

## Context

Patch release 3.0.3, in parallel with FIX-19 and FIX-20 (app only).

## Deliver

1. **Pre-filled TOC entries of numbered headings.**
   - The defect: `toc_paragraphs` writes `1.<w:tab/>Introduction<w:tab/>PAGEREF`, but the paragraph only has the right-aligned dot-leader tab. The dots then run between the number and the title, and the page number wraps, until the TOC is updated.
   - Add a left tab stop after the number, as Word writes it.
   - Check both pre-filled TOCs: the body TOC and the template TOC.
   - Render in Word and in LibreOffice without a TOC update.
2. **Proofing language (TPL-14).**
   - The defect: `set_language` sets only `w:docDefaults`, and only when the document has `lang`. A template whose `Normal` style has its own `w:lang` wins, so an English document from a French template stays French for the spell checker.
   - Set the language on `Normal` too.
   - Fall back to the variant's language when the document has no `lang`.
   - Do not touch styles that set a language on purpose for code, if any. Explain your rule in PITFALLS.
3. **QUO-05 hardening (FIX-17 verifier R5-1, low).** A paragraph typed in Word right after a quote that ends with a remote image, and starting with that exact URL, makes the quote lose its image markup.
   - Harden `unmatch_lost_text` if it stays simple: compare whole blocks, so that the source container's lost blocks must emit exactly as the unmatched read blocks.
   - Otherwise leave it as is and say why.
4. Tests for each item, and fixtures where useful.

## Acceptance

- The "Done means" checks in AGENTS.md pass, plus `cargo test --workspace`, `scripts/libreoffice-check.sh` and `scripts/schema-check.sh`.
- Renders (PNG) prove item 1 in Word and LibreOffice.
  - Word is allowed only through Formwork's granted `~/Library/Application Support/Formwork/word-export` folder.
  - Quit Word only if it was not running before, and never close a document you did not open.
  - Leave `word-export` empty.
- The fixture DOCX diff against main shows only the expected changes, and the unchanged round trip of every fixture is byte-identical to main.
- The CI pushed for your branch is green on Linux. Quote the run.
- Synthetic files only. Never read `samples/`. Never write the user's real organization name anywhere.

## Out of scope

- Any app change.
- V4 layout rules.
