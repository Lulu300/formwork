//! Modified for Formwork: the upstream unit tests of `latex_to_omml.rs`, in English,
//! moved to their own file, with tests for the fixes. See CHANGES.md.

use super::*;

/// Asserts that the conversion succeeds and contains `expected`.
fn ok_contains(latex: &str, expected: &str) {
    let omml = convert(latex).unwrap_or_else(|e| panic!("{latex} should convert: {e}"));
    assert!(
        omml.contains(expected),
        "{latex} should contain {expected}, got: {omml}"
    );
}

/// Asserts that the conversion is refused.
fn err(latex: &str) {
    let r = convert(latex);
    assert!(r.is_err(), "{latex} should be refused, got: {r:?}");
}

#[test]
fn simple_run() {
    let omml = convert("x^2").unwrap();
    assert_eq!(
        omml,
        "<m:oMath><m:sSup><m:e><m:r><m:t>x</m:t></m:r></m:e><m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup></m:oMath>"
    );
}

#[test]
fn fraction() {
    ok_contains(r"\frac{1}{2}", "<m:f>");
    ok_contains(r"\frac{1}{2}", "m:val=\"bar\"");
}

#[test]
fn sqrt_and_root() {
    ok_contains(r"\sqrt{x}", "<m:rad>");
    ok_contains(r"\sqrt[3]{x}", "<m:deg>");
    ok_contains(r"\sqrt[3]{x}", "m:val=\"0\"");
}

#[test]
fn scripts_both_orders() {
    ok_contains("x_i^2", "<m:sSubSup>");
    ok_contains("x^2_i", "<m:sSubSup>");
}

#[test]
fn nary_sum_int() {
    ok_contains(r"\sum_{i=1}^{n} i", "m:limLoc m:val=\"undOvr\"");
    ok_contains(r"\int_0^1 x", "m:limLoc m:val=\"subSup\"");
}

#[test]
fn nary_operand_single_atom() {
    // The operand is one atom, as LaTeX binds it: in \sum_{i=1}^n i + j it is i
    let omml = convert(r"\sum_{i=1}^n i + j").unwrap();
    assert!(
        omml.contains("<m:e><m:r><m:t>i</m:t></m:r></m:e>"),
        "{omml}"
    );
    assert!(
        omml.contains("+j"),
        "the + j after the operand is kept: {omml}"
    );
}

#[test]
fn left_right_delim() {
    ok_contains(r"\left(\frac{a}{b}\right)", "<m:d>");
    ok_contains(r"\left(\frac{a}{b}\right)", "m:begChr m:val=\"(\"");
    ok_contains(r"\left\{x\right\}", "m:begChr m:val=\"{\"");
    // \left| is a single bar, not ‖
    ok_contains(r"\left|x\right|", "m:begChr m:val=\"|\"");
    ok_contains(r"\left\|x\right\|", "m:begChr m:val=\"‖\"");
    ok_contains(r"\left.x\right|", "m:begChr m:val=\"\"");
}

#[test]
fn accent_bar() {
    ok_contains(r"\hat{x}", "<m:acc>");
    ok_contains(r"\vec{v}", "\u{20D7}");
    ok_contains(r"\overline{AB}", "<m:bar>");
    ok_contains(r"\overline{AB}", "m:pos m:val=\"top\"");
    ok_contains(r"\underline{x}", "m:pos m:val=\"bot\"");
}

#[test]
fn styled_and_functions() {
    ok_contains(r"\mathbf{v}", "<m:sty m:val=\"b\"/>");
    ok_contains(r"\sin x", "<m:nor/>");
    ok_contains(r"\mathrm{d}x", "<m:nor/>");
    ok_contains(r"\text{hello}", "hello");
}

#[test]
fn binom() {
    ok_contains(r"\binom{n}{k}", "m:type m:val=\"noBar\"");
    ok_contains(r"\binom{n}{k}", "m:begChr m:val=\"(\"");
}

#[test]
fn matrix_envs() {
    ok_contains(r"\begin{pmatrix}a&b\\c&d\end{pmatrix}", "<m:m>");
    ok_contains(
        r"\begin{pmatrix}a&b\\c&d\end{pmatrix}",
        "m:begChr m:val=\"(\"",
    );
    ok_contains(
        r"\begin{cases}x&x>0\\-x&x\le0\end{cases}",
        "m:begChr m:val=\"{\"",
    );
    // Starred environments
    ok_contains(r"\begin{matrix*}a&b\\c&d\end{matrix*}", "<m:m>");
}

#[test]
fn aligned_becomes_eq_arr() {
    let omml = convert(r"\begin{aligned}a&=b\\c&=d\end{aligned}").unwrap();
    assert_eq!(
        omml,
        "<m:oMath><m:eqArr><m:e><m:r><m:t>a=b</m:t></m:r></m:e>\
         <m:e><m:r><m:t>c=d</m:t></m:r></m:e></m:eqArr></m:oMath>"
    );
}

#[test]
fn greek_and_operators() {
    ok_contains(r"\alpha + \beta", "α");
    ok_contains(r"\leq", "≤");
    ok_contains(r"\to", "→");
    ok_contains(r"\infty", "∞");
    ok_contains(r"\Gamma", "Γ");
}

#[test]
fn under_overbrace() {
    ok_contains(r"\underbrace{x+y}", "<m:groupChr>");
    ok_contains(r"\underbrace{x+y}", "\u{23df}");
    ok_contains(r"\overbrace{x+y}", "\u{23de}");
    ok_contains(r"\overbrace{x+y}", "m:pos m:val=\"top\"");
}

#[test]
fn overset_underset() {
    ok_contains(r"\overset{\to}{x}", "<m:limUpp>");
    ok_contains(r"\underset{x\to 0}{\lim}", "<m:limLow>");
    ok_contains(r"\stackrel{def}{=}", "<m:limUpp>");
}

#[test]
fn lim_with_limits_uses_lim_low() {
    ok_contains(r"\lim_{x\to 0}", "<m:limLow>");
    ok_contains(r"\max_{x\in X}", "<m:limLow>");
    ok_contains(r"\lim_{x\to 0} f(x)", "<m:limLow>");
}

#[test]
fn boxed() {
    ok_contains(r"\boxed{x}", "<m:borderBox>");
}

#[test]
fn mathbb_alphabet() {
    ok_contains(r"\mathbb{R}", "ℝ");
    ok_contains(r"\mathcal{L}", "ℒ");
    ok_contains(r"\mathfrak{g}", "𝔤");
}

#[test]
fn unsupported_commands_error() {
    err(r"\cancel{x}");
    err(r"\xrightarrow{a}");
    err(r"\color{red}x");
    err(r"\begin"); // no environment name
    err(r"\end{pmatrix}"); // \end without \begin
}

#[test]
fn unbalanced_braces_error() {
    err(r"\frac{1}{2");
    err(r"x^2}");
    err(r"\left(x\right");
}

#[test]
fn escaped_literals() {
    ok_contains(r"\{x\}", "{");
    ok_contains(r"a\%b", "%");
}

#[test]
fn xml_escaping() {
    let omml = convert(r"\text{a<b&c}").unwrap();
    assert!(omml.contains("a&lt;b&amp;c"), "{omml}");
}

#[test]
fn empty_input() {
    let omml = convert("").unwrap();
    assert_eq!(omml, "<m:oMath></m:oMath>");
}

#[test]
fn deep_nesting_errors() {
    let deep = format!("{}1{}", "\\frac{".repeat(300), "}".repeat(300));
    assert!(convert(&deep).is_err(), "deep nesting is refused");
}

#[test]
fn not_uses_negation_slash() {
    // \not: the combining U+0338, in m:acc
    let omml = convert(r"\not{=}").unwrap();
    assert!(omml.contains("\u{0338}"), "{omml}");
    assert!(omml.contains("<m:acc>"), "{omml}");
}

#[test]
fn spacing_levels_distinct() {
    // Thin, medium, thick and em spaces map to distinct Unicode spaces
    ok_contains(r"a\,b", "\u{2009}");
    ok_contains(r"a\:b", "\u{2005}");
    ok_contains(r"a\;b", "\u{2004}");
    ok_contains(r"a\quad b", "\u{2003}");
}

#[test]
fn negative_space_dropped() {
    // \! (negative thin space) has no Unicode form: nothing is written
    let omml = convert(r"a\!b").unwrap();
    assert!(omml.contains("ab"), "{omml}");
    assert!(!omml.contains("\u{2009}"), "no space for \\!: {omml}");
}

// ===== Fixes =====

#[test]
fn script_without_base() {
    // `^{14}C`: an empty base, not a literal ^
    let omml = convert("^{14}C").unwrap();
    assert!(
        omml.starts_with("<m:oMath><m:sSup><m:e><m:r><m:t></m:t></m:r></m:e>"),
        "{omml}"
    );
}

#[test]
fn missing_argument_is_refused() {
    err(r"\frac{a}");
    err(r"\sqrt");
    err("x^");
    err(r"\hat");
}

#[test]
fn operatorname_star() {
    let omml = convert(r"\operatorname*{argmax}_x f").unwrap();
    assert!(omml.contains(">argmax<"), "{omml}");
    assert!(!omml.contains('*'), "{omml}");
}

#[test]
fn nested_environment_cells() {
    // An & inside a nested environment does not split the outer cell.
    let omml = convert(r"\begin{pmatrix}\begin{matrix}a&b\end{matrix}&c\end{pmatrix}").unwrap();
    assert_eq!(omml.matches("<m:mr>").count(), 2, "{omml}");
    assert_eq!(omml.matches("<m:e>").count(), 5, "{omml}");
}

#[test]
fn leading_space_is_preserved() {
    // \pmod writes " (": the run keeps its space (WP-49r F10)
    ok_contains(r"a\pmod{n}", "<m:t xml:space=\"preserve\"> (</m:t>");
}
