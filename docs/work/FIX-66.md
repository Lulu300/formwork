# FIX-66: gate 4.11 code findings (Sonnet)

Goal: fix the two code findings of the 4.11 gate review before the release.

Read:
- AGENTS.md (Done means, principles 3, 4, 8; Disk hygiene);
- the gate findings 2 and 3 below; SPEC §10 field results and "Bound copies out of sync" (`docs/spec/template-fields.md`), SPEC §11 ONLYOFFICE (`docs/spec/pdf.md`); PITFALLS FLD-04, TPL-38, PDF-16;
- `crates/docx/src/template/convert.rs` (about lines 300 and 405), `crates/docx/src/template/field_results.rs`, `crates/docx/src/template/bound_copies.rs`, `crates/pdf/src/onlyoffice/fonts.rs` (`PrivateDisplay::start`, about line 295).

Owns: those four files, their tests in the crates' existing test binaries and synthetic fixtures, a SPEC sentence if behaviour changes.

## User decisions

- 2026-12-12, approving the phase: "Dis-moi, peux-tu lancer la nouvelle phase? Je veux qu'on prenne tous les points qui sont encore dans les sujets ouverts, s'il te plaît"

## Findings (gate review of 2026-12-12)

2. `convert.rs`: the field results (`field_results::write_results`, about line 303) are written before FIX-63's bound-copy sync (about line 408). A `STYLEREF` or `REF` that reads text inside an unnamed bound copy keeps the template's sample text in the DOCX, so ONLYOFFICE and preview tools show a stale result. Order the steps so the results read the synced copies (sync first, or results after the sync), without running either step twice. Test with a synthetic template: a `STYLEREF` in a header reading a cover paragraph whose text is an unnamed bound copy gets the front matter value as its stored result.
3. `fonts.rs`: `PrivateDisplay::start` reads Xvfb's display number with `read_line` and no time limit; an Xvfb that stays up without printing would hang the PDF export. Bound the wait (e.g. read on a thread, `recv_timeout` within the refresh's time limit); on timeout stop the server and fall back as when Xvfb is missing, with the PDF-16 warning. Test the timeout with a fake `Xvfb` script on `PATH` that sleeps (unix only).

## Acceptance

- "Done means" passes; `cargo clippy -p formwork-app --all-targets -- -D warnings` too (the workspace default members leave the app out).
- The two tests above; each fails without its fix.
- Branch `fix/66-gate-findings` from `main`, worktree `../md2docx-fix66`. Report in at most 15 lines to the file the coordinator names. Keep the worktree for the verifier; clean up anything else.
