# WP-49a — The math crate: easydoc-math vendored and fixed (phase 16)

Goal: Formwork has its own crate `crates/math`, which:
- converts LaTeX to OMML and OMML to LaTeX;
- is vendored from `easydoc-math` 0.1.2 (Apache-2.0), without `easydoc-core`;
- has every defect of the WP-49r review fixed;
- never panics, hangs or aborts on any input;
- has its licence obligations met.

WP-49b (write) and WP-49c (read and round trip) build on its API.

Read:
- AGENTS.md (with Disk hygiene and Private files);
- `docs/work/V4.md` (V4-D8, D1 revised);
- `docs/work/archive/WP-49r-report.md` (every finding, F1–F12);
- `docs/work/archive/WP-48-report.md` (Q2 coverage, Q3 fingerprint, Q4 refusals, Q7 risks);
- the workspace `Cargo.toml` (MSRV 1.92, `quick-xml` 0.38, lints).

Owns:
- `crates/math/**` (new);
- the workspace `Cargo.toml` members, and `Cargo.lock`;
- `THIRD_PARTY.md` (new, at the repo root: the vendored crate's notices);
- `docs/PITFALLS.md` (MTH rows about the converter, if any change);
- one line under `[Unreleased]` in `CHANGELOG.md`.

## Context

The user decided (2026-11-27) to vendor and fix the crate rather than depend on it: "a clean codebase we control". Nothing in `crates/docx` uses the crate yet. WP-49b and WP-49c do that.

## Deliver

1. **Vendoring.**
   - Copy the source of `easydoc-math` 0.1.2 (crates.io, SHA-256 checked against the index) into `crates/math`.
   - Remove the dependency on `easydoc-core`: replace `DocError` with a small error type of our own.
   - Use the workspace `quick-xml` (0.38), with no second version, and keep `cargo tree -d` free of new duplicates.
   - The code builds on MSRV 1.92 and passes Formwork's lints (fmt, clippy `-D warnings`).
   - Translate the comments and error texts to English. Keep error texts out of user messages; Formwork only needs "refused".
2. **Licence compliance.**
   - The crate's `Cargo.toml` says `license = "Apache-2.0"`.
   - Add `crates/math/LICENSE` (the Apache-2.0 text) and a `crates/math/NOTICE` naming the original project and authors, with its URL and commit `9d09c8f`.
   - State changes: a short header comment in each modified file ("Modified for Formwork: …"), and a `CHANGES.md` in the crate.
   - Reproduce the upstream notices it derives from: tex2word (MIT, with its copyright line), markitdown (MIT), and dwml (Apache-2.0; upstream lists it wrongly as MIT, see WP-49r F9).
   - Collect them in a root `THIRD_PARTY.md`.
   - The rest of Formwork stays MIT OR Apache-2.0; say so in the README licence section in one line.
3. **Fix every review finding:**
   - F1: OMML → LaTeX recursion gets a depth limit with a clean refusal. No input may overflow the stack; test 10k and 100k nesting on a 2 MiB thread.
   - F2: entities, character references and CDATA in OMML are read: `&lt;` → `<`, etc.
   - F3: U+FFFE/U+FFFF and all invalid XML characters are escaped or refused in LaTeX → OMML output.
   - F4: no silent loss in LaTeX → OMML:
     - `\text{…}` keeps its spaces;
     - a double script, a stray `}`, or an unknown `\left\foo` is refused rather than dropped.
   - F5: empty `matrix`/`aligned` environments give schema-valid OMML, or are refused.
   - F6: memory on large input. Add an input size limit and avoid copying bodies per nesting level.
   - F7: the LaTeX returned by OMML → LaTeX is safe to embed: escape `$`, `\`, `{`, `}` where they are text; no stray `m:val` text; attribute values escaped.
   - F10–F12, as cheap: refuse unknown environments rather than turning them into a matrix; make the stated depth limit true; build the symbol tables once.
4. **API.** A small, documented public API, for example:
   - `latex_to_omml(&str, Display) -> Result<String, Refused>`;
   - `omml_to_latex(&str) -> Result<String, Refused>`.

   Errors give a short English reason. Keep it minimal; WP-49b and WP-49c are the callers.
5. **Tests:**
   - the upstream tests, translated;
   - one test per finding;
   - a corpus of about 60 formulas (from WP-48 `wp48-formulas.txt` and more), checked as golden OMML;
   - a schema check of the corpus output against ECMA-376 `wml.xsd`, reusing `scripts/schema-check.sh`'s schemas if practical;
   - a property test (random LaTeX and random OMML, a few thousand cases in CI) that asserts: no panic, output well-formed, bounded time.
6. **Renders.** The corpus in Word for Mac and LibreOffice, compared with WP-48's easydoc renders: no regression. Word only through `~/Library/Application Support/Formwork/word-export`, under the usual rules.

## Acceptance

- The "Done means" checks in AGENTS.md pass, with `cargo test --workspace`. Run `cargo deny check advisories` if available: no new advisory.
- Every WP-49r finding F1–F7 has a test that fails on the original crate and passes here.
- The licence files and notices are present and correct.
- The CI pushed for your branch is green on Linux. Quote the run.
- Synthetic formulas only. Never read `samples/`. Never write the user's real organization name anywhere.

## Out of scope

- Any change in `crates/docx`, `crates/ops`, `crates/cli` or `app` (WP-49b, WP-49c, WP-49d).
