# FIX-22 — Keep Word equations on DOCX → Markdown (3.0.4)

Goal: a Word equation is never dropped when a DOCX is converted to Markdown. Formwork 3.0.3 drops every `m:oMath` and `m:oMathPara` silently. In 3.0.4, each equation comes back as its plain text, with a warning, until 4.0 brings the real LaTeX conversion.

Read:
- AGENTS.md (principle 8: never lose content silently; Disk hygiene; Private files);
- `docs/work/archive/WP-48-report.md` (Q3 "Today", and Q5 on the TOC copies);
- `docs/work/V4.md` (V4-D8);
- `crates/docx/src/read/inline.rs` (`walk`) and the block reader;
- `docs/PITFALLS.md` (MTH-*);
- `crates/core/src/message.rs` (the warning catalog, EN and FR).

Base: this package starts from the tag `v3.0.3`, not from main. Work on a branch `fix/22-keep-equations` created from `origin/release/3.0`, which the coordinator creates at `v3.0.3`.

Owns:
- `crates/docx/src/read/**`;
- `crates/core/src/message.rs` (one new warning, MTH-03, in EN and FR);
- `docs/PITFALLS.md` (MTH-03);
- SPEC §8 (reading), one line;
- one line under `[Unreleased]` in `CHANGELOG.md`;
- the tests.

## Deliver

1. **Inline equations.** An `m:oMath` inside a paragraph reads as an inline code span holding the equation's plain text: the text of its `m:t` runs in document order. For example, `E=mc2`. For a better reading, use `^`/`_` only if it is trivial and safe; otherwise keep the plain text.
2. **Display equations.** An `m:oMathPara` reads as a code block with info `math` holding the plain text, one line per `m:oMath`.
3. **One warning per document**, MTH-03, in EN and FR. It names how many equations were kept as text and the first one's text, for example: "3 Word equations kept as text; Formwork 4.0 reads them as LaTeX". No content may be lost.
4. **TOC copies.** Word copies heading equations into its TOC on update. The reader already skips the TOC; keep it so, and test a TOC that holds an equation.
5. **Other contexts.** Equations in headings, list items, tables, quotes and footnotes must read back too.
6. **Fixtures and tests.** Add a synthetic DOCX with inline and display equations in each context. Write it by hand as minimal OMML, or produce it with Word through `word-export`. Assert that the text is kept and that the warning comes once.

## Acceptance

- The "Done means" checks in AGENTS.md pass, with `cargo test --workspace`, on the `v3.0.3` base.
- No other output change: the fixture round trips are byte-identical to `v3.0.3`.
- The CI pushed for your branch is green on Linux. Quote the run.
- Synthetic files only. Never read `samples/`. Never write the user's real organization name anywhere.

## Out of scope

- LaTeX conversion of any kind (4.0, WP-49a–c).
- Any writer change.
