# WP-49c — Formulas: Word equations back to Markdown (phase 16)

Goal: a Word equation reads back as LaTeX math in Markdown.
- An unchanged equation gives back its stored LaTeX, byte for byte.
- An equation edited or made in Word is converted from OMML, with a round-trip check, and warns when the check fails.
- Nothing is ever lost silently.

Read:
- AGENTS.md (with Disk hygiene and Private files);
- `docs/work/V4.md` (V4-D8: D3, D4);
- `docs/work/archive/WP-48-report.md` (Q3, the proposed rule);
- `crates/math` (`omml_to_latex`, `latex_to_omml`, `fingerprint`);
- the WP-49a review leftovers (L3, L5, open point c) in <scratchpad>/wp49a-leftovers.md;
- the WP-49b review notes (L-b, L-c) in <scratchpad>/wp49b-review-notes.md;
- `crates/docx/src/read/**` (including 3.0.4's `read/math.rs`, the MTH-03 text fallback), `crates/docx/src/reuse.rs` and `crates/core/src/metadata.rs`;
- `docs/PITFALLS.md` (MTH-*, QUO-05, the reuse rows);
- SPEC §8.

Owns:
- `crates/docx/src/read/**` and `crates/docx/src/reuse.rs`;
- `crates/math/**`, for reader fixes, with the Apache-2.0 headers and a `CHANGES.md` entry;
- `crates/core/src/message.rs` (MTH-03 updated, and a new warning for a failed check);
- the three test files with the temporary skips;
- `tests/fixtures/mth/**`;
- `docs/PITFALLS.md` (MTH rows);
- SPEC §8;
- one line under `[Unreleased]` in `CHANGELOG.md`.

## Context

V4 phase 16, in parallel with WP-49d (docs, app, `check`).
- WP-49b is merged: equations are written as OMML, and `EmbeddedMetadata.equations` holds `{latex, fingerprint, refused}` in document order.
- Today the reader still gives 3.0.4's text fallback (MTH-03).

## Deliver

1. **Pairing (D3, WP-48 Q3).**
   - For each equation read, compute its fingerprint.
   - Pair it with the stored entries by position and fingerprint together: walk both lists in order and match an equal fingerprint at or after the current position. Fingerprint alone is not enough, because the fingerprint ignores letter style (`\mathbf{F}` = `F`, WP-49b review L-b).
   - A match gives the stored LaTeX, so that the block's model equals the source and source reuse returns the block byte for byte.
2. **No match.** This covers an equation edited or new in Word, and 3.x files without entries.
   - Run `omml_to_latex`, then `latex_to_omml` again, and compare fingerprints.
   - Equal: use the LaTeX silently.
   - Different: use it anyway and warn with a new MTH warning that names the equation's Word text.
   - Refused by the converter: keep 3.0.4's readable text fallback (code span or `math` block), with MTH-03.
3. **Refused formulas** (`refused: true` entries, written as code by WP-49b): when the code run reads back unchanged, they come back as `$…$` / `$$…$$` math, as written.
4. **Tracked revisions inside an equation (L-c).** Decide and document. Recommended: an equation with revisions counts as edited, and text in a tracked `w:del` does not count as present for the fingerprint.
5. **Reader leftovers from the crate review:**
   - L3: text between children, and text in `m:r` outside `m:t`, is refused.
   - L5 and open point (c):
     - `m:nor` runs are upright text, so `\sin x` must not read back as `sinx`;
     - `\mathrm{d}x` must read back as itself;
     - `sin²θ` must give `\sin^{2}\theta`;
     - an n-ary without `m:limLoc` follows the OMML default;
     - eqArr and genfrac must read back in forms our writer gives back.

   Measure the share of the WP-48 corpus that reads back exactly with no stored entry. Report it.
6. **TOC copies** of heading equations are still skipped.
7. **Remove the three temporary skips** marked "until WP-49c reads equations back", in `docx_round_trip.rs`, `default_profile.rs` and `typography.rs`. All `mth` fixtures must round trip.
8. **Tests:**
   - an unchanged round trip, byte for byte, with and without metadata;
   - an edit in Word, simulated in XML and also done for real in Word: change one character, delete an equation before others, insert a new equation;
   - a 3.x file;
   - refused formulas;
   - tracked revisions;
   - every context.

## Acceptance

- The "Done means" checks in AGENTS.md pass, plus `cargo test --workspace`, `libreoffice-check.sh` and `schema-check.sh`.
- Every fixture round trips, `mth` included, with no skip left.
- A real Word session works: write a document, edit two equations in Word, add one and delete one, save, and read back. The unchanged equations come back byte for byte; the edited ones come back as sensible LaTeX or warn; nothing is lost.
  - Word only through `~/Library/Application Support/Formwork/word-export`, by JXA in the background.
  - Quit Word only if it was not running before, and never close a document you did not open.
- Tests never drive Word, nor touch the real Formwork folder.
- The CI pushed for your branch is green on Linux. Quote the run.
- Synthetic files only. Never read `samples/`. Never write the user's real organization name anywhere.

## Out of scope

- The writer, the docs outside PITFALLS and SPEC §8, the app and `check` (WP-49d).
