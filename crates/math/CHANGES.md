# Changes from easydoc-math 0.1.2

This crate is easydoc-math 0.1.2 as published on crates.io (SHA-256
`353927c048f29119d122b9e87e787f2971e53aa61808ee7f5981ff6be6086f5d`, the same as the
index), from upstream commit `9d09c8f14f2dbeb5b00599faeba674efbc48cd66`. The first
commit of `crates/math` in Formwork's history holds it unmodified, with the upstream
`LICENSE`; every change below is a later commit. Each modified file says so at its top.
The findings (F1–F12) are those of Formwork's review of the crate (WP-49r).

## Packaging

- The crate is `formwork-math`, a member of the Formwork workspace, not published. Its
  licence stays Apache-2.0.
- `easydoc-core` is gone: its `DocError` gives way to `Refused`, a short English reason.
- quick-xml is the workspace's 0.38, not 0.42.
- The public modules give way to two functions, `latex_to_omml` (with a `Display`
  choice: `m:oMath` or `m:oMathPara`) and `omml_to_latex`, and two size limits.
- The proptest suite and the proptest and tempfile dependencies are gone; a property
  test without dependencies replaces it (`tests/property.rs`).
- The upstream unit tests moved to `src/*/tests.rs`. Comments, error texts, tests and
  the README are in English. `Cargo.lock`, `.cargo_vcs_info.json` and the normalized
  `Cargo.toml` of the published package are not kept.
- Formwork's lints apply instead of upstream's pedantic set.

## LaTeX → OMML (`src/latex_to_omml.rs`)

- F3: a character XML forbids (C0 controls, U+FFFE, U+FFFF) is refused, not dropped or
  written.
- F4: `\text{…}` is read as text and keeps its spaces; a second superscript or
  subscript, a stray `}` inside `\left…\right` or `\sqrt[…]`, and an unknown delimiter
  after `\left` or `\right` are refused instead of dropping content. A missing argument
  (`\frac{a}`, `x^`) is refused too, and a script with nothing before it (`^{14}C`) has
  an empty base instead of a literal `^`.
- F5: an empty matrix or equation array is refused; it would be schema-invalid OMML.
- F6: sub-parses read ranges of one buffer instead of copying each body into a new
  parser; `latex_to_omml` refuses input over `MAX_LATEX_BYTES` (16 KiB).
- F10: an unknown environment is refused instead of becoming a matrix, and so is a
  missing `\end`; `&` and `\\` inside a nested environment no longer split the outer
  cell; `\operatorname*` drops its star; a run with a leading or trailing space gets
  `xml:space="preserve"` (`\pmod`).
- F11: the depth limit (64 nested atoms) is the one the error states.

## OMML → LaTeX (`src/omml_to_latex.rs`, `src/latex_dict.rs`)

- F1: a first pass without recursion refuses elements nested deeper than 256, an
  element left open and more than one `m:oMath`; the recursive descent never overflows
  the stack. `omml_to_latex` refuses input over `MAX_OMML_BYTES` (1 MiB). Attributes are
  read without quick-xml's duplicate check, which is quadratic (RUSTSEC-2026-0194): a tag
  with 60,000 attributes took 23 s, now under 0.1 s.
- F2: entity and character references and CDATA sections are read, in text and in
  attributes; an unknown entity is refused.
- F7: the LaTeX is safe between `$` signs: a text backslash becomes `\backslash`, text
  `$`, `{`, `}` are escaped, attribute values are mapped (delimiters through a table,
  refused when LaTeX has none; operators as text), an empty element no longer prints its
  `m:val`, and line breaks and tabs become spaces.
- F12: the symbol tables are built once (`LazyLock`), not on every call.
- Content no longer lost or added:
  - an element that holds content but is not understood is refused, not dropped;
  - `m:sPre` is read (upstream matched `spre`);
  - `w:ins` revisions are read, `w:del` ones skipped;
  - an `m:nary` without `m:chr` is an integral and an `m:bar` without `m:pos` is an
    underline, the OMML defaults that Word leaves out;
  - several `m:e` in an `m:d` sit side by side with their separator (`m:sepChr`, `|` by
    default), not stacked in a matrix without it;
  - `\sin` and the other function templates add no parentheses;
  - templates are filled in one pass, so that a value holding `{den}` or `{text}` is not
    filled again;
  - `\genfrac` for a fraction without bar has its arguments right (`{}{0pt}{}`), and an
    n-ary operator leaves out an empty script;
  - `∬`, `∭` and `∮` are big operators.

## Tests

- `tests/findings.rs`: one test per finding; each fails on the original crate.
- `tests/corpus.rs`: 64 synthetic formulas against golden OMML (`tests/corpus/`),
  well-formed and readable back, and valid against ECMA-376 `wml.xsd` when the schemas
  of `scripts/schema-check.sh` are in `target/ecma-376`.
- `tests/property.rs`: random LaTeX, random OMML and random bytes: no panic, well-formed
  output, bounded time.
