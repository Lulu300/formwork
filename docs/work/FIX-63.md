# FIX-63: Markdown→Word bound copies get the filled value (Sonnet)

Goal: a DOCX made from Markdown holds the filled value in every data-bound copy, unnamed ones included, not the template's sample text.

Read:
- AGENTS.md (Done means, principles 3, 4, 8; Disk hygiene);
- `docs/work/V4.11.md` point 1;
- SPEC §10 "Bound copies out of sync" (`docs/spec/template-fields.md`); PITFALLS TPL-38, TPL-19;
- `crates/docx/src/template/bound_copies.rs` (`sync`), `fill.rs`, `convert.rs` (the Markdown→DOCX pipeline), `crates/docx/src/lib.rs` (`pdf_copy`), and how FIX-62 keeps the sync of Formwork's own fill silent (`git show 8e3c84f1 --stat`, then the relevant hunks only).

Owns: `crates/docx/src/template/bound_copies.rs`, `crates/docx/src/template/convert.rs`, `crates/docx/src/template/fill.rs` (only if needed), `crates/docx/src/lib.rs` and `crates/ops/src/convert.rs` (only to drop what becomes redundant; WP-142 and WP-144 also change these files, the coordinator resolves conflicts at merge), their tests in the crates' existing test binaries and synthetic fixtures (`crates/docx/src/template/synthetic/`), a SPEC §10 sentence, a CHANGELOG `[Unreleased]` "Fixed" line.

## User decisions

- 2026-12-12, approving the phase: "Dis-moi, peux-tu lancer la nouvelle phase? Je veux qu'on prenne tous les points qui sont encore dans les sujets ouverts, s'il te plaît"

## Deliver

1. After the fill, the Markdown→DOCX pipeline brings every bound copy (body, headers, footers; with or without tag or title) to its store's value, the store winning, with no TPL-38 warning: this is Formwork's own fill, not an edit. Reuse the silent mode FIX-62 built; do not duplicate the sync.
2. If the PDF path now syncs twice (once in the DOCX, once in the copy), keep only what is still needed, without dead code, and keep DOCX inputs (edited elsewhere) synced and warned as today.
3. SPEC §10: one sentence saying a DOCX Formwork makes holds the value in every bound copy.

## Acceptance

- "Done means" passes.
- Tests: a synthetic template with a bound header copy without tag or title, converted from Markdown, holds the front matter value in that copy and in the store, and the conversion gives no TPL-38 warning; an existing TPL-38 test on an edited DOCX still warns.
- `scripts/libreoffice-check.sh` passes.
- Branch `fix/63-bound-copies-docx` from `main`, worktree `../md2docx-fix63`. Report in at most 15 lines to the file the coordinator names. Keep the worktree for the verifier; clean up anything else.

Out of scope: changing what DOCX→MD or the PDF copy pick for edited files; fields that are not data-bound.
