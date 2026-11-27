//! Modified for Formwork: comments in English, through the crate's public API; an
//! n-ary base of more than one atom is braced. See CHANGES.md.
//!
//! OMML → LaTeX integration tests on OMML in the style Word writes.
//!
//! Unlike the unit tests, these use the attribute form of the Pr elements that Word's
//! equation editor writes (`<m:dPr m:begChr="["/>`) and whole fragments with the
//! namespace declared, through the public API.

use formwork_math::omml_to_latex;

/// Wraps a whole `<m:oMath>`, with the `m:` namespace declared as Word does.
fn wrap(inner: &str) -> String {
    format!(
        "<m:oMath xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\">\
         {inner}</m:oMath>"
    )
}

#[test]
fn word_style_quadratic_formula() {
    // Word's quadratic formula: fraction, root, scripts, fPr as attributes
    let xml = wrap(
        "<m:f><m:fPr m:type=\"bar\"/>\
         <m:num><m:r><m:t>-b</m:t></m:r><m:sSup><m:e><m:r><m:t>b</m:t></m:r></m:e>\
         <m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup>\
         <m:r><m:t>-4ac</m:t></m:r></m:num>\
         <m:den><m:r><m:t>2a</m:t></m:r></m:den></m:f>",
    );
    let latex = omml_to_latex(&xml).unwrap();
    assert_eq!(latex, r"\frac{-bb^{2}-4ac}{2a}");
}

#[test]
fn word_style_integral_with_limits() {
    // Word's integral: naryPr as attributes (chr and limLoc)
    let xml = wrap(
        "<m:nary><m:naryPr m:chr=\"∫\" m:limLoc=\"subSup\" m:grow=\"1\"/>\
         <m:sub><m:r><m:t>0</m:t></m:r></m:sub>\
         <m:sup><m:r><m:t>1</m:t></m:r></m:sup>\
         <m:e><m:r><m:t>x</m:t></m:r><m:sSup><m:e><m:r><m:t>x</m:t></m:r></m:e>\
         <m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup></m:e></m:nary>",
    );
    let latex = omml_to_latex(&xml).unwrap();
    // The base of more than one atom is braced, as LaTeX binds one atom to the operator
    assert_eq!(latex, r"\int_{0}^{1}{xx^{2}}", "{latex}");
}

#[test]
fn word_style_matrix_with_brackets() {
    // Word's matrix: dPr as attributes around m:m
    let xml = wrap(
        "<m:d><m:dPr m:begChr=\"[\" m:endChr=\"]\"/>\
         <m:e><m:m><m:mr><m:e><m:r><m:t>1</m:t></m:r></m:e>\
         <m:e><m:r><m:t>2</m:t></m:r></m:e></m:mr>\
         <m:mr><m:e><m:r><m:t>3</m:t></m:r></m:e>\
         <m:e><m:r><m:t>4</m:t></m:r></m:e></m:mr></m:m></m:e></m:d>",
    );
    let latex = omml_to_latex(&xml).unwrap();
    assert_eq!(latex, r"\left[\begin{matrix}1&2\\3&4\end{matrix}\right]");
}

#[test]
fn word_style_accents_and_bars() {
    // Word's accent and overbar: accPr and barPr as attributes
    let xml = wrap(
        "<m:acc><m:accPr m:chr=\"̂\"/><m:e><m:r><m:t>x</m:t></m:r></m:e></m:acc>\
         <m:bar><m:barPr m:pos=\"top\"/><m:e><m:r><m:t>AB</m:t></m:r></m:e></m:bar>",
    );
    let latex = omml_to_latex(&xml).unwrap();
    assert_eq!(latex, r"\hat{x}\overline{AB}");
}

#[test]
fn word_style_lim_low() {
    // Word's m:limLow (limit layout)
    let xml = wrap(
        "<m:limLow><m:e><m:r><m:rPr><m:nor/></m:rPr><m:t>lim</m:t></m:r></m:e>\
         <m:lim><m:r><m:t>x</m:t></m:r><m:r><m:t>→</m:t></m:r><m:r><m:t>0</m:t></m:r></m:lim>\
         </m:limLow>",
    );
    let latex = omml_to_latex(&xml).unwrap();
    assert_eq!(latex, r"\lim_{x\to 0}");
}

#[test]
fn word_style_display_paragraph() {
    // A display equation in m:oMathPara: the wrapper is skipped
    let xml = format!(
        "<m:oMathPara>{}</m:oMathPara>",
        wrap("<m:r><m:t>x+y</m:t></m:r>")
    );
    let latex = omml_to_latex(&xml).unwrap();
    assert_eq!(latex, "x+y");
}
