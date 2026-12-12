# FIX-62: gate 4.10 findings before the release (Sonnet)

Goal: fix the gate review's code findings that users or the release would hit, so WP-141 starts from a clean `main`.

Read:
- AGENTS.md (Done means, principles 3, 4, 8);
- SPEC §11 (`docs/spec/pdf.md`); PITFALLS PDF-15, TPL-38, FLD-04;
- `crates/ops/src/convert.rs` (`export_to`, `export_docx`, `add_once`), `crates/ops/src/previews.rs`, `crates/pdf/src/lib.rs` (`export`, `engine_for`), `crates/pdf/src/onlyoffice/toc.rs`;
- the `dependencies` job in `.forgejo/workflows/ci.yml` and `scripts/notices.mjs` (header).

Owns: `crates/ops/src/convert.rs`, `crates/ops/src/previews.rs`, `crates/pdf/src/lib.rs`, `crates/pdf/src/onlyoffice/toc.rs`, their tests, `THIRD_PARTY.md`, `THIRD_PARTY_NOTICES.txt`, a SPEC §11 sentence if behaviour changes, a CHANGELOG `[Unreleased]` line if users notice.

## Findings (gate review of 2026-12-12)

1. **ONLYOFFICE PDF from Markdown**: header or footer copies of a bound field without a tag or title keep the template's sample text; the Markdown→PDF path never calls `pdf_copy` (`convert.rs` about 1137-1142), and ONLYOFFICE, unlike Word and LibreOffice, does not apply the binding when it opens the file. Send the Markdown-made DOCX through the same copy step as DOCX→PDF (`export_docx` or its shared part), so the TPL-38 sync updates those copies; a sync of Formwork's own fill must stay silent (no TPL-38 warning). Test with a synthetic template.
2. **Profile previews** (`previews.rs` about 115) call `formwork_pdf::export` directly, so they skip the LibreOffice copy (FLD-04) and duplicate `export_to`. Make previews use the shared export path. Test: a preview of a template with a nested `IF` header shows one label.
3. **Duplicated dedup**: `convert.rs` about 694 and 724 repeat `add_once` (about 1210). Use `add_once`.
4. **Double engine search**: `export_to` and `formwork_pdf::export` each search for the engine. Search once per export.
5. **TOC part name**: `onlyoffice/toc.rs` assumes `word/document.xml`. Read the main part from the package relationships (reuse the existing helper if one exists), or fall back to one export with the PDF-15 warning; never silently.
6. **`dependencies` job red on `main`** since WP-138 made `lopdf` a normal dependency of `formwork-pdf` (run 1118). Confirm the cause (`node scripts/notices.mjs --check`, cargo-about 0.9.3 installed in a `mktemp -d -t formwork-XXXX` folder and removed after, `--features cli` as FIX-61's verifier found), regenerate `THIRD_PARTY_NOTICES.txt`, and add `lopdf` to `THIRD_PARTY.md` if its licence needs an entry there.

## Acceptance

- "Done means" passes; `cargo deny --workspace check advisories licenses` and `node scripts/notices.mjs --check` pass.
- A test for findings 1, 2 and 5; 3 and 4 leave no dead code.
- Opt-in ONLYOFFICE tests (`FORMWORK_TEST_ONLYOFFICE=1`) still pass on the Mac.
- Dispatch `ci.yml` with `jobs: linux` on the branch and give the run number; do not wait more than 4 minutes.
- Branch `fix/62-gate-findings` from `main`, worktree `../md2docx-fix62`. Report in at most 15 lines. Keep the worktree for the verifier; clean up anything else.
