# FIX-28 — 4.0.2: a dollar after a letter is not math

Goal: amounts written with a currency suffix, such as "M$", "k$" or "US$", never become a formula. A colleague's French text "Montants en M$. Le matériel représente 12 217 M$ sur 5 ans" came out in Word as an italic equation "Lematérielreprésente12 217M". The pair `$. Le … M$` meets comrak's `math_dollars` rule (Pandoc's): a non-space after the opening `$`, and a non-space before the closing `$`. The mistake is French and business-English usage: the `$` comes right after a letter or a digit as a unit.

Read:
- AGENTS.md;
- `docs/PITFALLS.md` (MTH-01, the price rule);
- `crates/docx/src/markdown.rs`: `math_dollars`, the `NodeValue::Math` handling, the test `mth_01_prices_and_variables_are_not_math`;
- the Markdown emitter (`crates/docx/src/emit.rs`) for the way back;
- `docs/work/archive/WP-48-report.md` §Q1, for the price probes.

Owns:
- `crates/docx/src/markdown.rs`, `crates/docx/src/emit.rs` and their tests;
- `docs/PITFALLS.md` (MTH-01), the GUIDE formula section, the MCP guide's math line;
- the 4.0.2 CHANGELOG entry.

## Deliver

1. **Rule.** An inline `$…$` is text when its opening `$` comes right after a letter or a digit (Unicode: `M$`, `k$`, `US$`, `5$`, `CA$`), or when its closing `$` comes right before a letter or a digit.
   - Keep Pandoc's other rules.
   - `$$…$$` and ```` ```math ```` are unchanged.
   - Lose nothing: the text keeps its other inline Markdown (emphasis, links, code) as if math were off for that span. For example, re-parse that stretch of the paragraph without math, or prevent the match before parsing while leaving code spans and code blocks untouched.
   - Pick the simplest correct way, and say why.
2. **Way back.** DOCX → Markdown must not create math by accident. When text holding `$` would read back as a formula under the rules (math on), the emitter escapes the `$` (`\$`). Source reuse keeps the original text unchanged where it applies.
3. **Check and warn.** `formwork check` reports nothing for such amounts. Where a pair is ambiguous in a way the rule does not settle, choose text, and warn only if content changes.
4. **A broad corpus.** Extend the MTH-01 test into a real corpus of business text in French and English:
   - currencies: `$`, `€`, `£`, `M$`, `k€`, `US$`, `12 217 M$`, `$5–$10`, `(5 $)`, `5$/mois`;
   - percentages and units next to `$`;
   - `$` in URLs, code spans, code blocks, link titles, tables and footnotes;
   - real formulas next to amounts on the same line: `Le coût $C = n \cdot p$ vaut 5 M$.`;
   - French typography (no-break spaces) around `$`.
   Each case states the expected result (text or formula), and the round trip MD → DOCX → MD must give the same Markdown.
5. **Docs:** PITFALLS MTH-01, the GUIDE formula section ("write `\$` to force a dollar sign"), and the MCP guide line.

## Acceptance

- The "Done means" checks pass, with `cargo test --workspace`, `scripts/libreoffice-check.sh` and `scripts/schema-check.sh`.
- The colleague's sentence, rebuilt synthetically (do not ask for or read their file), gives plain text in Word.
- The math corpus and fixtures are unchanged, except for the new text cases.
- The CI pushed for your branch is green on Linux.
- Never read `samples/`. Never write the user's real organization name.
- Work on branch `fix/28-currency-dollars` (from `release/4.0`), in its worktree `../md2docx-fix28`. Clean up per Disk hygiene. No VMs, no `docker` commands, no `rustup`.
