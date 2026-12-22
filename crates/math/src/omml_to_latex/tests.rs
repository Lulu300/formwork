//! Modified for Formwork: the upstream unit tests of `omml_to_latex.rs`, in English,
//! moved to their own file, with tests for the fixes. See CHANGES.md.

use super::structures::ends_with_script;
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
    assert_eq!(convert(&xml).unwrap(), r"\sum_{i=0}^{n}{x\_i}");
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
    assert_eq!(convert(&xml).unwrap(), r"\genfrac{}{}{0pt}{}{a}{b}");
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
fn matrix_mcs_outside_its_properties_is_refused() {
    // `mcs` belongs in `mPr`, where it holds column properties only: content in an `mcs`
    // that is a child of the matrix is not understood, so refused rather than dropped.
    let xml = omath(
        "<m:m><m:mcs>\
         <m:mc><m:mcPr m:count=\"2\" m:mcJc=\"center\"/><m:e><m:r><m:t>x</m:t></m:r></m:e></m:mc>\
         </m:mcs></m:m>",
    );
    assert!(convert(&xml).is_err());
    let columns = omath(
        "<m:m><m:mPr><m:mcs><m:mc><m:mcPr><m:count m:val=\"2\"/></m:mcPr></m:mc></m:mcs></m:mPr>\
         <m:mr><m:e><m:r><m:t>x</m:t></m:r></m:e><m:e><m:r><m:t>y</m:t></m:r></m:e></m:mr></m:m>",
    );
    assert_eq!(convert(&columns).unwrap(), r"\begin{matrix}x&y\end{matrix}");
}

#[test]
fn eq_arr_is_gathered_or_aligned() {
    // The rows of an equation array, as Formwork writes `gathered`; `baseJc` is the
    // vertical alignment of the array, which LaTeX has no form for.
    let xml = omath(
        "<m:eqArr><m:eqArrPr m:baseJc=\"top\"/>\
         <m:e><m:r><m:t>a=b</m:t></m:r></m:e>\
         <m:e><m:r><m:t>c=d</m:t></m:r></m:e></m:eqArr>",
    );
    assert_eq!(
        convert(&xml).unwrap(),
        r"\begin{gathered}a=b\\c=d\end{gathered}"
    );
    // Word's alignment marks give `aligned`, the marks kept.
    let xml = omath(
        "<m:eqArr><m:e><m:r><m:t>a&amp;=b</m:t></m:r></m:e>\
         <m:e><m:r><m:t>c&amp;=d</m:t></m:r></m:e></m:eqArr>",
    );
    assert_eq!(
        convert(&xml).unwrap(),
        r"\begin{aligned}a&=b\\c&=d\end{aligned}"
    );
}

#[test]
fn a_fraction_without_bar_in_parentheses_is_a_binomial() {
    let no_bar = "<m:f><m:fPr><m:type m:val=\"noBar\"/></m:fPr>\
                  <m:num><m:r><m:t>n</m:t></m:r></m:num><m:den><m:r><m:t>k</m:t></m:r></m:den></m:f>";
    let paren = |inner: &str| {
        omath(&format!(
            "<m:d><m:dPr><m:begChr m:val=\"(\"/><m:endChr m:val=\")\"/></m:dPr><m:e>{inner}</m:e></m:d>"
        ))
    };
    assert_eq!(convert(&paren(no_bar)).unwrap(), r"\binom{n}{k}");
    // Anything else beside the fraction keeps the parentheses.
    let more = format!("{no_bar}<m:r><m:t>x</m:t></m:r>");
    assert_eq!(
        convert(&paren(&more)).unwrap(),
        r"\left(\genfrac{}{}{0pt}{}{n}{k}x\right)"
    );
}

#[test]
fn upright_runs_read_as_written() {
    // Formwork writes `\sin`, `\mathrm` and `\text` as normal-text runs (`m:nor`).
    let nor = |text: &str| format!("<m:r><m:rPr><m:nor/></m:rPr><m:t>{text}</m:t></m:r>");
    let x = "<m:r><m:t>x</m:t></m:r>";
    assert_eq!(
        convert(&omath(&format!("{}{x}", nor("sin")))).unwrap(),
        r"\sin x"
    );
    assert_eq!(
        convert(&omath(&format!("{}{x}", nor("d")))).unwrap(),
        r"\mathrm{d}x"
    );
    assert_eq!(
        convert(&omath(&nor("if x &gt; 0, {a}"))).unwrap(),
        r"\text{if x > 0, \{a\}}"
    );
    assert_eq!(
        convert(&omath(
            "<m:r><m:rPr><m:nor m:val=\"0\"/></m:rPr><m:t>d</m:t></m:r>"
        ))
        .unwrap(),
        "d"
    );
    // Word's sin²θ: a function whose name holds a script.
    let p = "<m:rPr><m:sty m:val=\"p\"/></m:rPr>";
    let sin2 = omath(&format!(
        "<m:func><m:fName><m:sSup><m:e><m:r>{p}<m:t>sin</m:t></m:r></m:e>\
         <m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup></m:fName>\
         <m:e><m:r><m:t>θ</m:t></m:r></m:e></m:func>"
    ));
    assert_eq!(convert(&sin2).unwrap(), r"\sin^{2}\theta ");
    // A space shown in a plain run is kept.
    assert_eq!(
        convert(&omath("<m:r><m:t>a (b</m:t></m:r>")).unwrap(),
        r"a\text{ }(b"
    );
}

#[test]
fn text_out_of_place_is_refused() {
    // Text between the children of a structure, or in a run outside m:t.
    let between = omath(
        "<m:f>lost<m:num><m:r><m:t>a</m:t></m:r></m:num>\
         <m:den><m:r><m:t>b</m:t></m:r></m:den></m:f>",
    );
    assert!(convert(&between).is_err());
    assert!(convert(&omath("<m:r>lost<m:t>a</m:t></m:r>")).is_err());
    // Indentation is not text, and a tracked deletion inside a run is not shown.
    let indented = omath("<m:f>\n  <m:num><m:r><m:t>a</m:t></m:r></m:num>\n  <m:den/>\n</m:f>");
    assert_eq!(convert(&indented).unwrap(), r"\frac{a}{}");
    let deleted = omath("<m:r><w:del><m:t>x</m:t></w:del><m:t>y</m:t></m:r>");
    assert_eq!(convert(&deleted).unwrap(), "y");
}

#[test]
fn n_ary_limits_without_lim_loc_follow_word_defaults() {
    let nary = |chr: &str| {
        omath(&format!(
            "<m:nary><m:naryPr><m:chr m:val=\"{chr}\"/></m:naryPr>\
             <m:sub><m:r><m:t>a</m:t></m:r></m:sub><m:sup><m:r><m:t>b</m:t></m:r></m:sup>\
             <m:e><m:r><m:t>x</m:t></m:r></m:e></m:nary>"
        ))
    };
    assert_eq!(convert(&nary("∑")).unwrap(), r"\sum_{a}^{b}x");
    assert_eq!(convert(&nary("∫")).unwrap(), r"\int_{a}^{b}x");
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

// ===== Round 2 of the verification =====

#[test]
fn unknown_accent_is_refused() {
    let acc = |pr: &str| {
        omath(&format!(
            "<m:acc>{pr}<m:e><m:r><m:t>x</m:t></m:r></m:e></m:acc>"
        ))
    };
    assert_eq!(convert(&acc("")).unwrap(), r"\hat{x}");
    assert!(convert(&acc("<m:accPr><m:chr m:val=\"\u{0311}\"/></m:accPr>")).is_err());
    assert!(convert(&acc("<m:accPr><m:chr m:val=\"\u{2192}\"/></m:accPr>")).is_err());
}

#[test]
fn group_characters_follow_their_position() {
    let group = |pr: &str| {
        omath(&format!(
            "<m:groupChr>{pr}<m:e><m:r><m:t>x</m:t></m:r></m:e></m:groupChr>"
        ))
    };
    assert_eq!(convert(&group("")).unwrap(), r"\underbrace{x}");
    let arrow = "<m:groupChrPr><m:chr m:val=\"→\"/><m:pos m:val=\"top\"/></m:groupChrPr>";
    assert_eq!(convert(&group(arrow)).unwrap(), r"\overrightarrow{x}");
    let top = "<m:groupChrPr><m:chr m:val=\"⏞\"/><m:pos m:val=\"top\"/></m:groupChrPr>";
    assert_eq!(convert(&group(top)).unwrap(), r"\overbrace{x}");
    // An under brace drawn above has no LaTeX command
    let wrong = "<m:groupChrPr><m:pos m:val=\"top\"/></m:groupChrPr>";
    assert!(convert(&group(wrong)).is_err());
    assert!(convert(&group("<m:groupChrPr m:chr=\"#\"/>")).is_err());
}

#[test]
fn unexpected_or_repeated_children_are_refused() {
    let num = "<m:num><m:r><m:t>a</m:t></m:r></m:num>";
    let den = "<m:den><m:r><m:t>b</m:t></m:r></m:den>";
    let extra = "<m:e><m:r><m:t>c</m:t></m:r></m:e>";
    assert!(convert(&omath(&format!("<m:f>{num}{den}{extra}</m:f>"))).is_err());
    assert!(convert(&omath(&format!("<m:f>{num}{num}{den}</m:f>"))).is_err());
    let rad = "<m:rad><m:deg/><m:e><m:r><m:t>a</m:t></m:r></m:e><m:r><m:t>c</m:t></m:r></m:rad>";
    assert!(convert(&omath(rad)).is_err());
    // An empty or property child is fine
    assert_eq!(
        convert(&omath(&format!("<m:f><m:ctrlPr/>{num}{den}<m:e/></m:f>"))).unwrap(),
        r"\frac{a}{b}"
    );
}

#[test]
fn word_function_names_are_commands() {
    // Word writes function names upright (`m:sty p`)
    let p = "<m:rPr><m:sty m:val=\"p\"/></m:rPr>";
    let func = |name: &str| {
        omath(&format!(
            "<m:func><m:fName><m:r>{p}<m:t>{name}</m:t></m:r></m:fName>\
             <m:e><m:r><m:t>x</m:t></m:r></m:e></m:func>"
        ))
    };
    assert_eq!(convert(&func("sin")).unwrap(), r"\sin x");
    assert_eq!(convert(&func("log")).unwrap(), r"\log x");
    // A name that is no command, even one spelling the old placeholder, stays whole
    assert_eq!(convert(&func("fe")).unwrap(), r"\mathrm{fe}x");
    let lim = omath(&format!(
        "<m:limLow><m:e><m:r>{p}<m:t>lim</m:t></m:r></m:e>\
         <m:lim><m:r><m:t>n</m:t></m:r></m:lim></m:limLow>"
    ));
    assert_eq!(convert(&lim).unwrap(), r"\lim_{n}");
}

#[test]
fn script_bases_ending_with_a_script_are_braced() {
    let x2 =
        "<m:sSup><m:e><m:r><m:t>x</m:t></m:r></m:e><m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup>";
    let nested = format!("<m:sSup><m:e>{x2}</m:e><m:sup><m:r><m:t>3</m:t></m:r></m:sup></m:sSup>");
    assert_eq!(convert(&omath(&nested)).unwrap(), "{x^{2}}^{3}");
    let a1 =
        "<m:sSub><m:e><m:r><m:t>a</m:t></m:r></m:e><m:sub><m:r><m:t>1</m:t></m:r></m:sub></m:sSub>";
    let low = format!("<m:limLow><m:e>{a1}</m:e><m:lim><m:r><m:t>n</m:t></m:r></m:lim></m:limLow>");
    assert_eq!(convert(&omath(&low)).unwrap(), r"\underset{n}{a_{1}}");
    // An escaped brace is text, not a script
    let text = "<m:sSup><m:e><m:r><m:t>a_}</m:t></m:r></m:e><m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup>";
    assert_eq!(convert(&omath(text)).unwrap(), r"a\_\}^{2}");
}

#[test]
fn content_outside_the_equation_is_refused() {
    let x = omath("<m:r><m:t>x</m:t></m:r>");
    assert!(convert(&format!("<root>A{x}B</root>")).is_err());
    assert!(convert(&format!("{x}<m:r><m:t>y</m:t></m:r>")).is_err());
    // Wrappers, their properties and indentation are fine
    let para = format!(
        "<m:oMathPara xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\">\n  \
         <m:oMathParaPr><m:jc m:val=\"center\"/></m:oMathParaPr>\n  {x}\n</m:oMathPara>"
    );
    assert_eq!(convert(&para).unwrap(), "x");
}

#[test]
fn repeated_attribute_is_refused() {
    let xml = omath(
        "<m:d><m:dPr><m:begChr m:val=\"[\" m:val=\"(\"/></m:dPr><m:e><m:r><m:t>x</m:t></m:r></m:e></m:d>",
    );
    assert!(convert(&xml).is_err());
}

#[test]
fn a_script_ending_is_found_scanning_back() {
    assert!(ends_with_script("x^{2}"));
    assert!(ends_with_script("é_{ü{a}}"));
    assert!(!ends_with_script(r"x^{2}\}"));
    assert!(!ends_with_script(r"\frac{a}{b}"));
    assert!(!ends_with_script("ü"));
    assert!(!ends_with_script(""));
    // A base that does not end with `}` is not scanned at all.
    assert!(!ends_with_script(&"é".repeat(1 << 20)));
}

#[test]
fn symbols_are_read_or_refused() {
    // A `w:sym` is its character; a symbol font's private code is refused, not dropped.
    let sym = |code: &str| {
        omath(&format!(
            "<m:r><m:t>x</m:t><w:sym w:font=\"Symbol\" w:char=\"{code}\"/></m:r>"
        ))
    };
    assert_eq!(convert(&sym("03A9")).unwrap(), r"x\Omega ");
    assert!(convert(&sym("F057")).is_err());
    assert!(convert(&omath("<m:r><w:sym w:font=\"Symbol\"/></m:r>")).is_err());
}
