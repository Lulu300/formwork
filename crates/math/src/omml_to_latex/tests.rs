//! Modified for Formwork: the upstream unit tests of `omml_to_latex.rs`, in English,
//! moved to their own file, with tests for the fixes. See CHANGES.md.

use super::*;

/// Wraps raw inner XML in a proper `<m:oMath>` envelope.
fn omath(inner: &str) -> String {
    format!(
        "<m:oMath xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\" \
         xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
         {inner}</m:oMath>"
    )
}

#[test]
fn simple_text_run() {
    let xml = omath("<m:r><m:t>abc</m:t></m:r>");
    assert_eq!(convert(&xml).unwrap(), "abc");
}

#[test]
fn text_with_special_chars() {
    // Characters like $, %, _, ^ should be escaped
    let xml = omath("<m:r><m:t>$x</m:t></m:r>");
    assert_eq!(convert(&xml).unwrap(), r"\$x");
}

#[test]
fn fraction_simple() {
    let xml = omath(
        "<m:f>\
           <m:num><m:r><m:t>1</m:t></m:r></m:num>\
           <m:den><m:r><m:t>2</m:t></m:r></m:den>\
         </m:f>",
    );
    assert_eq!(convert(&xml).unwrap(), r"\frac{1}{2}");
}

#[test]
fn fraction_with_variables() {
    let xml = omath(
        "<m:f>\
           <m:num><m:r><m:t>a+b</m:t></m:r></m:num>\
           <m:den><m:r><m:t>c</m:t></m:r></m:den>\
         </m:f>",
    );
    assert_eq!(convert(&xml).unwrap(), r"\frac{a+b}{c}");
}

#[test]
fn square_root() {
    let xml = omath(
        "<m:rad>\
           <m:deg/>\
           <m:e><m:r><m:t>x</m:t></m:r></m:e>\
         </m:rad>",
    );
    assert_eq!(convert(&xml).unwrap(), r"\sqrt{x}");
}

#[test]
fn nth_root() {
    let xml = omath(
        "<m:rad>\
           <m:deg><m:r><m:t>3</m:t></m:r></m:deg>\
           <m:e><m:r><m:t>x</m:t></m:r></m:e>\
         </m:rad>",
    );
    assert_eq!(convert(&xml).unwrap(), r"\sqrt[3]{x}");
}

#[test]
fn subscript() {
    let xml = omath(
        "<m:sSub>\
           <m:e><m:r><m:t>x</m:t></m:r></m:e>\
           <m:sub><m:r><m:t>1</m:t></m:r></m:sub>\
         </m:sSub>",
    );
    assert_eq!(convert(&xml).unwrap(), "x_{1}");
}

#[test]
fn superscript() {
    let xml = omath(
        "<m:sSup>\
           <m:e><m:r><m:t>x</m:t></m:r></m:e>\
           <m:sup><m:r><m:t>2</m:t></m:r></m:sup>\
         </m:sSup>",
    );
    assert_eq!(convert(&xml).unwrap(), "x^{2}");
}

#[test]
fn sub_superscript() {
    let xml = omath(
        "<m:sSubSup>\
           <m:e><m:r><m:t>x</m:t></m:r></m:e>\
           <m:sub><m:r><m:t>i</m:t></m:r></m:sub>\
           <m:sup><m:r><m:t>2</m:t></m:r></m:sup>\
         </m:sSubSup>",
    );
    assert_eq!(convert(&xml).unwrap(), "x_{i}^{2}");
}

#[test]
fn pre_sub_superscript() {
    // The OMML element is `m:sPre`; upstream matched `spre` and dropped it.
    let xml = omath(
        "<m:sPre>\
           <m:sub><m:r><m:t>j</m:t></m:r></m:sub>\
           <m:sup><m:r><m:t>i</m:t></m:r></m:sup>\
           <m:e><m:r><m:t>A</m:t></m:r></m:e>\
         </m:sPre>",
    );
    assert_eq!(convert(&xml).unwrap(), "{}^{i}_{j}A");
}

#[test]
fn delimiter_parentheses() {
    let xml = omath("<m:d><m:e><m:r><m:t>x</m:t></m:r></m:e></m:d>");
    assert_eq!(convert(&xml).unwrap(), r"\left(x\right)");
}

#[test]
fn nary_sum() {
    let xml = omath(
        "<m:nary>\
           <m:naryPr><m:chr m:val=\"\u{2211}\"/></m:naryPr>\
           <m:sub><m:r><m:t>i=0</m:t></m:r></m:sub>\
           <m:sup><m:r><m:t>n</m:t></m:r></m:sup>\
           <m:e><m:r><m:t>x_i</m:t></m:r></m:e>\
         </m:nary>",
    );
    assert_eq!(convert(&xml).unwrap(), r"\sum\nolimits_{i=0}^{n}x\_i");
}

#[test]
fn nary_without_chr_is_an_integral() {
    // Word leaves out m:chr when it is the default ∫ (WP-48).
    let xml = omath(
        "<m:nary><m:naryPr><m:limLoc m:val=\"subSup\"/></m:naryPr>\
         <m:sub><m:r><m:t>0</m:t></m:r></m:sub><m:sup><m:r><m:t>1</m:t></m:r></m:sup>\
         <m:e><m:r><m:t>x</m:t></m:r></m:e></m:nary>",
    );
    assert_eq!(convert(&xml).unwrap(), r"\int_{0}^{1}x");
}

#[test]
fn matrix_2x2() {
    let xml = omath(
        "<m:m>\
           <m:mr>\
             <m:e><m:r><m:t>a</m:t></m:r></m:e>\
             <m:e><m:r><m:t>b</m:t></m:r></m:e>\
           </m:mr>\
           <m:mr>\
             <m:e><m:r><m:t>c</m:t></m:r></m:e>\
             <m:e><m:r><m:t>d</m:t></m:r></m:e>\
           </m:mr>\
         </m:m>",
    );
    assert_eq!(
        convert(&xml).unwrap(),
        r"\begin{matrix}a&b\\c&d\end{matrix}"
    );
}

#[test]
fn accent_hat() {
    let xml = omath(
        "<m:acc>\
           <m:accPr><m:chr m:val=\"\u{0302}\"/></m:accPr>\
           <m:e><m:r><m:t>x</m:t></m:r></m:e>\
         </m:acc>",
    );
    assert_eq!(convert(&xml).unwrap(), r"\hat{x}");
}

#[test]
fn bar_overline() {
    let xml = omath(
        "<m:bar>\
           <m:barPr><m:pos m:val=\"top\"/></m:barPr>\
           <m:e><m:r><m:t>x</m:t></m:r></m:e>\
         </m:bar>",
    );
    assert_eq!(convert(&xml).unwrap(), r"\overline{x}");
}

#[test]
fn bar_without_position_is_an_underline() {
    // `bot` is the OMML default, which Word leaves out.
    let xml = omath("<m:bar><m:e><m:r><m:t>x</m:t></m:r></m:e></m:bar>");
    assert_eq!(convert(&xml).unwrap(), r"\underline{x}");
}

#[test]
fn func_sin() {
    let xml = omath(
        "<m:func>\
           <m:fName><m:r><m:t>sin</m:t></m:r></m:fName>\
           <m:e><m:r><m:t>x</m:t></m:r></m:e>\
         </m:func>",
    );
    // No parentheses of its own: Word puts them in `m:e` when there are any.
    assert_eq!(convert(&xml).unwrap(), r"\sin x");
}

#[test]
fn quadratic_formula() {
    let xml = omath(
        "<m:r><m:t>x=</m:t></m:r>\
         <m:f>\
           <m:num>\
             <m:r><m:t>-b</m:t></m:r>\
             <m:sSup>\
               <m:e><m:rad><m:deg/><m:e><m:r><m:t>b</m:t></m:r></m:e></m:rad></m:e>\
               <m:sup><m:r><m:t>2</m:t></m:r></m:sup>\
             </m:sSup>\
           </m:num>\
           <m:den><m:r><m:t>2a</m:t></m:r></m:den>\
         </m:f>",
    );
    assert_eq!(convert(&xml).unwrap(), r"x=\frac{-b\sqrt{b}^{2}}{2a}");
}

#[test]
fn empty_omath_returns_empty() {
    let xml = "<m:oMath xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"/>";
    assert_eq!(convert(xml).unwrap(), "");
}

#[test]
fn greek_alpha_symbol() {
    // Mathematical italic alpha U+1D6FC
    let xml = omath("<m:r><m:t>\u{1d6fc}</m:t></m:r>");
    assert_eq!(convert(&xml).unwrap(), "\\alpha ");
}

#[test]
fn infinity_symbol() {
    let xml = omath("<m:r><m:t>\u{221e}</m:t></m:r>");
    assert_eq!(convert(&xml).unwrap(), "\\infty ");
}

#[test]
fn lim_low() {
    // Upstream wrote the arrow as LaTeX text in `m:t`, which is now escaped (F7).
    let xml = omath(
        "<m:limLow>\
           <m:e><m:r><m:t>lim</m:t></m:r></m:e>\
           <m:lim><m:r><m:t>x\u{2192}0</m:t></m:r></m:lim>\
         </m:limLow>",
    );
    assert_eq!(convert(&xml).unwrap(), r"\lim_{x\to 0}");
}

#[test]
fn group_chr_underbrace() {
    let xml = omath(
        "<m:groupChr>\
           <m:groupChrPr><m:chr m:val=\"\u{23df}\"/></m:groupChrPr>\
           <m:e><m:r><m:t>x+y</m:t></m:r></m:e>\
         </m:groupChr>",
    );
    assert_eq!(convert(&xml).unwrap(), r"\underbrace{x+y}");
}

#[test]
fn nested_fraction_in_fraction() {
    let xml = omath(
        "<m:f><m:num><m:f><m:num><m:r><m:t>1</m:t></m:r></m:num><m:den><m:r><m:t>2</m:t></m:r></m:den></m:f></m:num><m:den><m:r><m:t>3</m:t></m:r></m:den></m:f>",
    );
    assert_eq!(convert(&xml).unwrap(), r"\frac{\frac{1}{2}}{3}");
}

#[test]
fn empty_run_produces_nothing() {
    let xml = omath("<m:r><m:t></m:t></m:r>");
    assert_eq!(convert(&xml).unwrap(), "");
}

#[test]
fn phantom_hides_content() {
    // m:phant: invisible content that takes space, \phantom{...} (after litchi)
    let xml = omath("<m:phant><m:e><m:r><m:t>x</m:t></m:r></m:e></m:phant>");
    assert_eq!(convert(&xml).unwrap(), r"\phantom{x}");
}

#[test]
fn border_box_wraps_content() {
    // m:borderBox: \boxed{...} (after litchi)
    let xml = omath("<m:borderBox><m:e><m:r><m:t>x</m:t></m:r></m:e></m:borderBox>");
    assert_eq!(convert(&xml).unwrap(), r"\boxed{x}");
}

#[test]
fn run_styles() {
    for (rpr, expected) in [
        ("<m:sty m:val=\"b\"/>", r"\mathbf{x}"),
        ("<m:sty m:val=\"i\"/>", r"\mathit{x}"),
        ("<m:scr m:val=\"ds\"/>", r"\mathbb{x}"),
        // `m:scr` wins over `m:sty`
        ("<m:sty m:val=\"b\"/><m:scr m:val=\"ds\"/>", r"\mathbb{x}"),
    ] {
        let xml = omath(&format!("<m:r><m:rPr>{rpr}</m:rPr><m:t>x</m:t></m:r>"));
        assert_eq!(convert(&xml).unwrap(), expected, "{rpr}");
    }
}

#[test]
fn math_alphabets() {
    for (text, expected) in [
        ("\u{1d400}\u{1d41a}", r"\mathbf{A}\mathbf{a}"),
        ("\u{1d6c2}", r"\boldsymbol{\alpha}"),
        ("\u{1d468}\u{1d482}", r"\boldsymbol{A}\boldsymbol{a}"),
        ("\u{1d5a0}", r"\mathsf{A}"),
        ("\u{1d68a}", r"\mathtt{a}"),
        ("\u{1d54a}", r"\mathbb{S}"),
        ("\u{1d7ce}\u{1d7d9}", r"\mathbf{0}\mathbb{1}"),
        ("\u{03b1}", "\\alpha "),
        ("\u{211d}", r"\mathbb{R}"),
    ] {
        let xml = omath(&format!("<m:r><m:t>{text}</m:t></m:r>"));
        assert_eq!(convert(&xml).unwrap(), expected, "{text}");
    }
}

#[test]
fn symbol_mapping_survives_special_char_escaping() {
    // A mapped value with braces is not escaped again; an unmapped _ still is
    let xml = omath("<m:r><m:t>\u{211d}_x</m:t></m:r>");
    assert_eq!(convert(&xml).unwrap(), r"\mathbb{R}\_x");
}

#[test]
fn plain_text_special_chars_still_escaped() {
    let xml = omath("<m:r><m:t>a%b</m:t></m:r>");
    assert_eq!(convert(&xml).unwrap(), "a\\%b");
}

// ===== Pr as attributes (Word writes `<m:dPr m:begChr="["/>`) =====

#[test]
fn delimiter_attr_form_pr() {
    let xml = omath(
        "<m:d><m:dPr m:begChr=\"[\" m:endChr=\"]\"/><m:e><m:r><m:t>x</m:t></m:r></m:e></m:d>",
    );
    assert_eq!(convert(&xml).unwrap(), r"\left[x\right]");
}

#[test]
fn delimiter_attr_form_start_tag() {
    // Attributes on a start tag rather than an empty element
    let xml = omath(
        "<m:d><m:dPr m:begChr=\"{\" m:endChr=\"}\"></m:dPr><m:e><m:r><m:t>x</m:t></m:r></m:e></m:d>",
    );
    assert_eq!(convert(&xml).unwrap(), r"\left\{x\right\}");
}

#[test]
fn nary_attr_form_pr() {
    let xml = omath(
        "<m:nary><m:naryPr m:chr=\"∫\" m:limLoc=\"subSup\"/>\
         <m:sub><m:r><m:t>0</m:t></m:r></m:sub>\
         <m:sup><m:r><m:t>1</m:t></m:r></m:sup>\
         <m:e><m:r><m:t>x</m:t></m:r></m:e></m:nary>",
    );
    assert_eq!(convert(&xml).unwrap(), r"\int_{0}^{1}x");
}

#[test]
fn fraction_attr_form_pr() {
    let xml = omath(
        "<m:f><m:fPr m:type=\"noBar\"/><m:num><m:r><m:t>a</m:t></m:r></m:num>\
         <m:den><m:r><m:t>b</m:t></m:r></m:den></m:f>",
    );
    assert_eq!(convert(&xml).unwrap(), r"\genfrac{}{0pt}{}{a}{b}");
}

// ===== m:box / boxPr =====

#[test]
fn box_passthrough_content() {
    let xml = omath("<m:box><m:e><m:r><m:t>x+y</m:t></m:r></m:e></m:box>");
    assert_eq!(convert(&xml).unwrap(), "x+y");
}

#[test]
fn box_op_emu_wraps_mathop() {
    let xml = omath("<m:box><m:boxPr m:opEmu=\"1\"/><m:e><m:r><m:t>max</m:t></m:r></m:e></m:box>");
    assert_eq!(convert(&xml).unwrap(), r"\mathop{max}");
}

// ===== m:d with several e =====

#[test]
fn delimiter_elements_side_by_side() {
    // Several m:e sit side by side with the separator, `|` by default (upstream
    // stacked them in a matrix and lost the separator).
    let xml = omath(
        "<m:d><m:dPr m:begChr=\"(\" m:endChr=\")\"/>\
         <m:e><m:r><m:t>a</m:t></m:r></m:e>\
         <m:e><m:r><m:t>b</m:t></m:r></m:e>\
         <m:e><m:r><m:t>c</m:t></m:r></m:e></m:d>",
    );
    assert_eq!(convert(&xml).unwrap(), r"\left(a|b|c\right)");
    let xml = omath(
        "<m:d><m:dPr m:sepChr=\",\"/><m:e><m:r><m:t>a</m:t></m:r></m:e>\
         <m:e><m:r><m:t>b</m:t></m:r></m:e></m:d>",
    );
    assert_eq!(convert(&xml).unwrap(), r"\left(a,b\right)");
}

// ===== m:naryPr limLoc / subHide / supHide =====

#[test]
fn nary_lim_loc_undovr_int_emits_limits() {
    // Integrals default to \nolimits; an explicit undOvr gives \limits
    let xml = omath(
        "<m:nary><m:naryPr m:chr=\"∫\" m:limLoc=\"undOvr\"/>\
         <m:sub><m:r><m:t>0</m:t></m:r></m:sub>\
         <m:sup><m:r><m:t>1</m:t></m:r></m:sup>\
         <m:e><m:r><m:t>x</m:t></m:r></m:e></m:nary>",
    );
    assert_eq!(convert(&xml).unwrap(), r"\int\limits_{0}^{1}x");
}

#[test]
fn nary_sub_sup_hide_omits_scripts() {
    let xml = omath(
        "<m:nary><m:naryPr m:chr=\"∑\" m:subHide=\"1\" m:supHide=\"1\"/>\
         <m:sub><m:r><m:t>i</m:t></m:r></m:sub>\
         <m:sup><m:r><m:t>n</m:t></m:r></m:sup>\
         <m:e><m:r><m:t>x</m:t></m:r></m:e></m:nary>",
    );
    assert_eq!(convert(&xml).unwrap(), r"\sum x");
}

#[test]
fn nary_sum_default_no_limits_marker() {
    // Sums default to \limits, which is not written
    let xml = omath(
        "<m:nary><m:naryPr><m:chr m:val=\"∑\"/><m:limLoc m:val=\"undOvr\"/></m:naryPr>\
         <m:sub><m:r><m:t>i</m:t></m:r></m:sub>\
         <m:sup><m:r><m:t>n</m:t></m:r></m:sup>\
         <m:e><m:r><m:t>x</m:t></m:r></m:e></m:nary>",
    );
    assert_eq!(convert(&xml).unwrap(), r"\sum_{i}^{n}x");
}

// ===== m:mPr / mcs / mcPr / eqArrPr layout properties =====

#[test]
fn matrix_mc_jc_left_uses_array() {
    // Cells with mcJc=left: \begin{array}{l}
    let xml = omath(
        "<m:m>\
         <m:mr><m:mc><m:mcPr m:mcJc=\"left\"/><m:e><m:r><m:t>a</m:t></m:r></m:e></m:mc>\
         <m:mc><m:mcPr m:mcJc=\"left\"/><m:e><m:r><m:t>b</m:t></m:r></m:e></m:mc></m:mr>\
         <m:mr><m:mc><m:mcPr m:mcJc=\"left\"/><m:e><m:r><m:t>c</m:t></m:r></m:e></m:mc>\
         <m:mc><m:mcPr m:mcJc=\"left\"/><m:e><m:r><m:t>d</m:t></m:r></m:e></m:mc></m:mr>\
         </m:m>",
    );
    assert_eq!(
        convert(&xml).unwrap(),
        r"\begin{array}{ll}a&b\\c&d\end{array}"
    );
}

#[test]
fn matrix_all_center_keeps_matrix() {
    // Every mcJc centred (the default): \begin{matrix}
    let xml = omath(
        "<m:m>\
         <m:mr><m:mc><m:mcPr m:mcJc=\"center\"/><m:e><m:r><m:t>a</m:t></m:r></m:e></m:mc>\
         <m:mc><m:mcPr m:mcJc=\"center\"/><m:e><m:r><m:t>b</m:t></m:r></m:e></m:mc></m:mr>\
         </m:m>",
    );
    assert_eq!(convert(&xml).unwrap(), r"\begin{matrix}a&b\end{matrix}");
}

#[test]
fn matrix_mcs_cells_preserved() {
    // mcs column sequence: the cells' content is kept, in one row
    let xml = omath(
        "<m:m><m:mcs>\
         <m:mc><m:mcPr m:count=\"2\" m:mcJc=\"center\"/><m:e><m:r><m:t>x</m:t></m:r></m:e></m:mc>\
         <m:mc><m:mcPr m:count=\"2\" m:mcJc=\"center\"/><m:e><m:r><m:t>y</m:t></m:r></m:e></m:mc>\
         </m:mcs></m:m>",
    );
    assert_eq!(convert(&xml).unwrap(), r"\begin{matrix}x&y\end{matrix}");
}

#[test]
fn eq_arr_base_jc_left() {
    let xml = omath(
        "<m:eqArr><m:eqArrPr m:baseJc=\"left\"/>\
         <m:e><m:r><m:t>a=b</m:t></m:r></m:e>\
         <m:e><m:r><m:t>c=d</m:t></m:r></m:e></m:eqArr>",
    );
    assert_eq!(
        convert(&xml).unwrap(),
        r"\begin{array}{l}a=b\\c=d\end{array}"
    );
}

#[test]
fn eq_arr_default_center() {
    let xml = omath("<m:eqArr><m:e><m:r><m:t>a</m:t></m:r></m:e></m:eqArr>");
    assert_eq!(convert(&xml).unwrap(), r"\begin{array}{c}a\end{array}");
}

// ===== Fixes beyond the review =====

#[test]
fn fill_does_not_refill_values() {
    // A numerator holding `{den}` must not receive the denominator.
    let xml = omath(
        "<m:f><m:num><m:sSub><m:e><m:r><m:t>x</m:t></m:r></m:e>\
         <m:sub><m:r><m:t>den</m:t></m:r></m:sub></m:sSub></m:num>\
         <m:den><m:r><m:t>2</m:t></m:r></m:den></m:f>",
    );
    assert_eq!(convert(&xml).unwrap(), r"\frac{x_{den}}{2}");
}

#[test]
fn unknown_element_with_content_is_refused() {
    let xml = omath("<m:foo><m:r><m:t>x</m:t></m:r></m:foo>");
    assert!(convert(&xml).is_err());
    // Without content it is skipped, like a bookmark.
    let xml = omath("<w:bookmarkStart/><m:foo/><m:r><m:t>x</m:t></m:r>");
    assert_eq!(convert(&xml).unwrap(), "x");
}

#[test]
fn revisions_inserted_kept_deleted_dropped() {
    let xml = omath("<w:ins><m:r><m:t>a</m:t></m:r></w:ins><w:del><m:r><m:t>b</m:t></m:r></w:del>");
    assert_eq!(convert(&xml).unwrap(), "a");
}

#[test]
fn more_than_one_equation_is_refused() {
    let one = omath("<m:r><m:t>x</m:t></m:r>");
    assert!(convert(&format!("<m:oMathPara>{one}{one}</m:oMathPara>")).is_err());
}

#[test]
fn unclosed_element_is_refused() {
    assert!(convert("<m:oMath><m:r><m:t>x</m:t></m:r>").is_err());
}
