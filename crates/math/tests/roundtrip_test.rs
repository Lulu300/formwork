//! Modified for Formwork: comments in English, through the crate's public API; the
//! read-back forms of Formwork's reader (function names, `\text`, `gathered`, trimmed
//! output). See CHANGES.md.
//!
//! LaTeX → OMML → LaTeX round trips.
//!
//! Both directions are deterministic, so for the supported constructs, written in the
//! converters' normal form, the round trip gives back the same LaTeX.

use formwork_math::{Display, latex_to_omml, omml_to_latex};

/// Asserts that LaTeX comes back unchanged through OMML.
fn roundtrip_exact(latex: &str) {
    let omml = latex_to_omml(latex, Display::Inline)
        .unwrap_or_else(|e| panic!("{latex} → OMML failed: {e}"));
    let back =
        omml_to_latex(&omml).unwrap_or_else(|e| panic!("OMML of {latex} → LaTeX failed: {e}"));
    assert_eq!(
        back, latex,
        "round trip changed it: {latex} → {omml} → {back}"
    );
}

/// The LaTeX read back from the OMML of `latex`.
fn back(latex: &str) -> String {
    omml_to_latex(&latex_to_omml(latex, Display::Inline).unwrap()).unwrap()
}

#[test]
fn fraction_roundtrip() {
    roundtrip_exact(r"\frac{a}{b}");
    roundtrip_exact(r"\frac{1}{2}");
}

#[test]
fn scripts_roundtrip() {
    roundtrip_exact("x^{2}");
    roundtrip_exact("x_{i}");
    roundtrip_exact("x_{i}^{2}");
}

#[test]
fn radicals_roundtrip() {
    roundtrip_exact(r"\sqrt{x}");
    roundtrip_exact(r"\sqrt[3]{x}");
}

#[test]
fn nary_roundtrip() {
    roundtrip_exact(r"\sum_{i=1}^{n}i");
    roundtrip_exact(r"\int_{0}^{1}x");
    roundtrip_exact(r"\iint_{D}f");
    roundtrip_exact(r"\oint_{C}F");
}

#[test]
fn delimiters_roundtrip() {
    roundtrip_exact(r"\left(x\right)");
    roundtrip_exact(r"\left\{x\right\}");
    roundtrip_exact(r"\left[x\right]");
    roundtrip_exact(r"\left|x\right|");
}

#[test]
fn accents_bars_roundtrip() {
    roundtrip_exact(r"\hat{x}");
    roundtrip_exact(r"\vec{v}");
    roundtrip_exact(r"\overline{x}");
    roundtrip_exact(r"\underline{x}");
}

#[test]
fn underbrace_roundtrip() {
    roundtrip_exact(r"\underbrace{x+y}");
}

#[test]
fn lim_roundtrip() {
    roundtrip_exact(r"\lim_{x\to 0}");
}

#[test]
fn styled_roundtrip() {
    roundtrip_exact(r"\mathbf{v}");
    // \sin x is two runs (no m:func), the name upright: it comes back as written
    roundtrip_exact(r"\sin x");
    roundtrip_exact(r"\mathrm{d}x");
}

#[test]
fn greek_and_symbols_roundtrip() {
    // The symbol table writes a space after each command, which the end trims
    for (latex, expected) in [
        (r"\alpha", "\\alpha"),
        (r"\infty", "\\infty"),
        (r"\leq", "\\leq"),
        (r"\to", "\\rightarrow"),
        (r"\Gamma", "\\Gamma"),
    ] {
        assert_eq!(back(latex), expected, "{latex}");
    }
}

#[test]
fn matrix_roundtrip_content() {
    // The delimiters come back as \left…\right around a plain matrix
    assert_eq!(
        back(r"\begin{pmatrix}a&b\\c&d\end{pmatrix}"),
        r"\left(\begin{matrix}a&b\\c&d\end{matrix}\right)"
    );
}

#[test]
fn aligned_roundtrip_rows_preserved() {
    // The rows come back, without their & marks, as `gathered`
    assert_eq!(
        back(r"\begin{aligned}a&=b\\c&=d\end{aligned}"),
        r"\begin{gathered}a=b\\c=d\end{gathered}"
    );
}

#[test]
fn unsupported_latex_is_rejected_not_silent() {
    // An unknown command is refused, never dropped
    assert!(latex_to_omml(r"\cancel{x}", Display::Inline).is_err());
    assert!(latex_to_omml(r"\xrightarrow{a}", Display::Inline).is_err());
}

#[test]
fn text_roundtrip_keeps_its_spaces() {
    // \text writes an upright run with its spaces, which the reader gives back as \text
    assert_eq!(back(r"\text{if } x"), r"\text{if }x");
}

#[test]
fn display_block_wraps_in_omath_para() {
    let omml = latex_to_omml("x", Display::Block).unwrap();
    assert_eq!(
        omml,
        "<m:oMathPara><m:oMath><m:r><m:t>x</m:t></m:r></m:oMath></m:oMathPara>"
    );
    assert_eq!(omml_to_latex(&omml).unwrap(), "x");
}
