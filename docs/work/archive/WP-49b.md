# WP-49b — Formulas: Markdown → Word equations (phase 16)

Goal: `$…$` and `$$…$$` in Markdown become native Word equations. Formulas the converter refuses stay visible as code, with a warning that names them. Every equation is recorded in the document's metadata, with its LaTeX and a fingerprint, so that WP-49c can read it back exactly.

Read:
- AGENTS.md (with Disk hygiene and Private files);
- `docs/work/V4.md` (V4-D8: D1 revised, D2, D4, D5);
- `docs/work/archive/WP-48-report.md`, all of it: Q1 syntax, Q2 pre-normalisation, Q3 fingerprint, Q4 refusals, Q5 TOC/title/fields, the 49b row of the WP-49 split;
- `crates/math` (the API: `latex_to_omml`, `Display`, `Refused`);
- the leftovers of its review, in <scratchpad>/wp49a-leftovers.md ("Leftovers" section);
- `crates/docx/src/{markdown.rs,model.rs,write.rs,write/*}`, `template/{toc.rs,fill.rs,convert.rs}`;
- `crates/core/src/{metadata.rs,profile.rs,family.rs,message.rs}`;
- `docs/PITFALLS.md` (MTH-*, TYP-01, LNK-01, HDG-05);
- SPEC §5, §6.1, §7.

Owns:
- `crates/docx/src/**`, except the reader (`read/**`), which is WP-49c's;
- `crates/math/**`, for leftovers L1, L2 and L4, and the fingerprint function below;
- `crates/core/src/metadata.rs` (the equations entries, D4: contract change approved by the user);
- `crates/core/src/{profile.rs,family.rs}`, for the `math` switch only;
- `crates/core/src/message.rs` (MTH-02 and MTH-04 texts);
- `tests/fixtures/mth/**`;
- `docs/PITFALLS.md` (MTH rows);
- SPEC §5, §6.1, §7;
- one line under `[Unreleased]` in `CHANGELOG.md`.

## Context

V4 phase 16. WP-49a is merged: `crates/math` is ours (Apache-2.0, vendored and fixed). WP-49c (read and round trip) comes after this package and uses the metadata and fingerprint defined here. WP-49d does the docs, MCP guide and app switch.

## Deliver

1. **Syntax.**
   - Turn on comrak `math_dollars` and `math_code`. A ```` ```math ```` fence maps to `Block::Math`.
   - A paragraph holding only display math is a `Block::Math`; any other math node is an `Inline::Math`.
   - MTH-01 holds: prices are not math. Keep WP-48's probes as tests.
2. **Profile switch (D2).** A per-variant option, on by default. Off turns math parsing off, and `$` stays text, as in 3.0. Follow the existing `Options` pattern and its partial save. It must not change the profile hash of profiles that do not set it.
3. **The seam: `crates/docx/src/math.rs`**, the only caller of `formwork_math`.
   - **Pre-normalisation (WP-48 Q2):** strip `\displaystyle`/`\textstyle`, and wrap a display block with a top-level `\\` in `gathered`.
   - **Converted:** write the OMML (`m:oMath` inline, `m:oMathPara` for a display block), with `xmlns:m` declared on the `w:document` root as Word does. Keep the OMML of display math in its own paragraph, in the body style.
   - **Refused:** keep the formula as a code span or a ```` ```latex ```` block, and emit MTH-02, which names the formula (its first ~40 characters) and its line.
4. **Fingerprint.** In `crates/math`, add `fingerprint(omml) -> String`: the canonical form of WP-48 Q3, a Rust port of its prototype. Its rules:
   - drop the property containers;
   - fill in the OMML defaults;
   - unify on/off values;
   - merge runs;
   - map math alphanumerics to letter + script;
   - ignore `m:sty`;
   - map `−` to `-`, and treat an empty `m:sepChr` as the default.

   Test it on OMML before and after a Word save: write the equations, open and save them in Word through `word-export`, and assert equal fingerprints for the whole corpus.
5. **Metadata (D4).** `EmbeddedMetadata.equations` becomes entries `{ latex, fingerprint, refused }`, in document order, counting refused formulas too. Files from 3.x carry none, and read as before. Bump nothing else in the metadata format, unless the existing versioning requires it.
6. **TOC.** The cached TOC entry of a heading with math holds the OMML, not the raw LaTeX.
7. **Title and fields (D5).** Math that reaches a field value or the title from `# H1` stays LaTeX text, and emits MTH-04.
8. **Typography.** Math is already excluded (TYP-01). Add a fixture that proves it. Slugs keep their LaTeX text (LNK-01).
9. **Leftovers of the crate review.**
   - L1: refuse an option on `array`, and skip `*` after `\\`.
   - L2: prescripts with one script.
   - L4: `ends_with_script` scans back without copying.
   - Remove the dead `mcs` path, if it is unused.
10. **Fixtures and tests.**
    - `tests/fixtures/mth/`: inline, display, every context (heading, list, table, quote, footnote), refused formulas, prices, the `math` switch off.
    - Assert the XML, the metadata entries and the warnings.
11. **Renders.** A synthetic document with about 30 formulas in every context, in Word for Mac and LibreOffice (PDF to PNG). Fields and the TOC must update in Word. Word only through `~/Library/Application Support/Formwork/word-export`, under the usual rules.

## Acceptance

- The "Done means" checks in AGENTS.md pass, plus `cargo test --workspace`, `scripts/libreoffice-check.sh` and `scripts/schema-check.sh`. The schema check covers documents with equations.
- No change to documents without math: the fixture DOCX are byte-identical to main, dates normalised.
- The fingerprint is stable across a Word save for the whole corpus.
- The CI pushed for your branch is green on Linux. Quote the run.
- Tests never drive Word, nor touch the real Formwork folder.
- Synthetic files only. Never read `samples/`. Never write the user's real organization name anywhere.

## Out of scope

- The reader and the round trip (WP-49c).
- The app switch, the MCP guide and the user docs (WP-49d).
