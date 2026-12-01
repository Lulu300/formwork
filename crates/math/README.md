<!-- Modified for Formwork: rewritten in English for the vendored copy. See CHANGES.md. -->

# formwork-math

LaTeX ↔ OMML (Office Math Markup Language, the format of Word equations) for Formwork,
and LaTeX → Typst math and MathML for the theme outputs.

A modified copy of [easydoc-math](https://crates.io/crates/easydoc-math) 0.1.2, from the
[easydoc-rust](https://github.com/easy-4-rust/easydoc-rust) project, commit `9d09c8f`.
Licence: Apache-2.0 (`LICENSE`); credits in `NOTICE`; changes in `CHANGES.md`.

## API

```rust
use formwork_math::{Display, latex_to_omml, omml_to_latex};

let omml = latex_to_omml(r"\frac{a}{b}", Display::Inline)?; // "<m:oMath>…</m:oMath>"
let latex = omml_to_latex(&omml)?; // "\frac{a}{b}"
```

- `latex_to_omml` gives an `m:oMath` (`Display::Inline`) or an `m:oMathPara`
  (`Display::Block`), without namespace declarations.
- `omml_to_latex` reads one `m:oMath`, bare or in a wrapper, and gives LaTeX that is safe
  between `$` signs.
- Both return `Refused` for anything they cannot convert without loss, and never panic.
  The reason is for logs and tests only.
- `fingerprint` gives the canonical form of an equation's OMML, which a Word save keeps
  (empty for malformed OMML).
- `latex_to_typst` gives a Typst equation (`$x$`, or `$ x $` for `Display::Block`) that
  is safe in a Typst document, and `latex_to_mathml` a MathML Core `<math>` element
  (`display="block"` for `Display::Block`). Both accept and refuse what
  `latex_to_omml` does. This code is Formwork's own (Apache-2.0, as the crate).

## Supported LaTeX

Fractions, roots, scripts, `\left…\right` delimiters, big operators with limits,
accents and bars, `\mathbf` and the other alphabets, `\text`, `\binom`, `\underbrace`,
`\overbrace`, `\overset`, `\underset`, `\stackrel`, `\boxed`, `\operatorname`, limits
under `\lim`, the `matrix`, `pmatrix`, `bmatrix`, `Bmatrix`, `vmatrix`, `Vmatrix`,
`cases`, `array`, `aligned`, `align` and `gathered` environments, about 160 symbols and
35 function names, and the spaces `\,` `\:` `\;` `\quad` `\qquad` `\!`.
