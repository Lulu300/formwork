//! The Typst and MathML writers (WP-61): what they write for the constructs the corpus
//! does not show, and that a formula can never inject Typst code or HTML.

use crate::common;

use common::{TYPST_ATTACKS, assert_mathml_core, assert_safe_typst};
use formwork_math::{Display, latex_to_mathml, latex_to_omml, latex_to_typst};

fn typst(latex: &str) -> String {
    let typst = latex_to_typst(latex, Display::Inline).unwrap();
    assert_safe_typst(&typst, latex);
    typst
}

fn mathml(latex: &str) -> String {
    let mathml = latex_to_mathml(latex, Display::Inline).unwrap();
    assert_mathml_core(&mathml, latex);
    mathml
}

#[test]
fn display_sets_the_equation_kind() {
    assert_eq!(latex_to_typst("x", Display::Inline).unwrap(), "$x$");
    assert_eq!(latex_to_typst("x", Display::Block).unwrap(), "$ x $");
    assert_eq!(
        latex_to_mathml("x", Display::Inline).unwrap(),
        "<math><mi>x</mi></math>"
    );
    assert_eq!(
        latex_to_mathml("x", Display::Block).unwrap(),
        "<math display=\"block\"><mi>x</mi></math>"
    );
    assert_eq!(latex_to_typst("", Display::Inline).unwrap(), "$$");
    assert_eq!(
        latex_to_mathml("", Display::Inline).unwrap(),
        "<math></math>"
    );
}

/// MTH-02: every output prepares the formula as the Word one does: style commands are
/// dropped, and a display block with rows is `gathered`; inline rows stay refused.
#[test]
fn every_output_prepares_the_formula() {
    for display in [Display::Inline, Display::Block] {
        assert_eq!(
            latex_to_typst(r"\displaystyle\frac{a}{b}", display),
            latex_to_typst(r"\frac{a}{b}", display)
        );
        assert_eq!(
            latex_to_mathml(r"\textstyle\frac{a}{b}", display),
            latex_to_mathml(r"\frac{a}{b}", display)
        );
    }
    let rows = r"a = b \\ c = d";
    let gathered = r"\begin{gathered}a = b \\ c = d\end{gathered}";
    assert_eq!(
        latex_to_typst(rows, Display::Block),
        latex_to_typst(gathered, Display::Block)
    );
    assert_eq!(
        latex_to_mathml(rows, Display::Block),
        latex_to_mathml(gathered, Display::Block)
    );
    assert!(latex_to_typst(rows, Display::Inline).is_err());
    assert!(latex_to_mathml(rows, Display::Inline).is_err());
}

#[test]
fn spaces_are_latex_widths() {
    assert_eq!(
        typst(r"a\,b\:c\;d\quad e~f"),
        "$a thin b med c thick d quad e space.nobreak f$"
    );
    assert!(mathml(r"a\,b").contains("<mtext>\u{2009}</mtext>"));
}

#[test]
fn run_characters_are_math_symbols() {
    // `-` is a minus, `*` an asterisk operator, `'` a prime; ASCII punctuation is escaped.
    assert_eq!(typst("f'-a*b/c"), "$f ′ − a ∗ b \\/ c$");
    assert_eq!(typst("3.14x"), "$3.14 x$");
    assert_eq!(
        mathml("3.14x-1"),
        "<math><mn>3.14</mn><mi>x</mi><mo>−</mo><mn>1</mn></math>"
    );
    // Brackets in the text keep their size; ordinary symbols are no operators.
    assert!(mathml("(x)").contains("<mo stretchy=\"false\">(</mo>"));
    assert!(mathml(r"\infty \% \cdots").contains("<mi>∞</mi><mi>%</mi><mi>⋯</mi>"));
}

#[test]
fn operator_names_text_and_upright_letters_differ() {
    assert_eq!(typst(r"\sin x"), "$op(\"sin\") x$");
    assert_eq!(typst(r"\text{a b}"), "$\"a b\"$");
    assert_eq!(typst(r"\mathrm{d}x"), "$upright(d) x$");
    assert_eq!(typst(r"\mathbf{v}"), "$upright(bold(v))$");
    // A thin space after an operator name, none before a bracket (`\sin(x)`).
    assert!(mathml(r"\sin x").contains("<mi>sin</mi><mspace width=\"0.1667em\"/><mi>x</mi>"));
    assert!(mathml(r"\sin(x)").contains("<mi>sin</mi><mo stretchy=\"false\">(</mo>"));
    assert!(mathml(r"\text{a b}").contains("<mtext>a\u{a0}b</mtext>"));
    assert!(mathml(r"\mathrm{d}").contains("<mi mathvariant=\"normal\">d</mi>"));
    assert!(mathml(r"\mathbf{F}").contains("<mi mathvariant=\"normal\">𝐅</mi>"));
}

#[test]
fn limits_follow_the_operator() {
    assert_eq!(
        typst(r"\sum_i x"),
        "$attach(limits(∑, inline: #false), b: i) x$"
    );
    assert_eq!(
        typst(r"\int\limits_0^1 x"),
        "$attach(limits(∫, inline: #false), b: 0, t: 1) x$"
    );
    assert_eq!(typst(r"\sum\nolimits_i x"), "$attach(scripts(∑), b: i) x$");
    assert!(mathml(r"\sum_i x").starts_with("<math><munder><mo>∑</mo><mi>i</mi></munder>"));
    assert!(mathml(r"\int_0^1 x").starts_with("<math><msubsup><mo>∫</mo>"));
}

#[test]
fn structures_without_a_corpus_formula() {
    assert_eq!(typst(r"\not= \not\in \not x"), "$≠ ∉ cancel(x)$");
    assert!(mathml(r"\not=").contains("<mo>≠</mo>"));
    assert_eq!(
        typst(r"\genfrac{}{}{0pt}{}{a}{b}"),
        "$mat(delim: #none, a; b)$"
    );
    assert!(mathml(r"\genfrac{}{}{0pt}{}{a}{b}").contains("<mfrac linethickness=\"0\">"));
    assert_eq!(typst(r"{}^{14}C"), "$attach(C, tl: 14)$");
    assert!(
        mathml(r"{}^{14}C")
            .contains("<mmultiscripts><mi>C</mi><mprescripts/><mrow></mrow><mn>14</mn>")
    );
    assert_eq!(typst(r"\left. x \right|"), "$lr(x \\|)$");
    assert_eq!(
        typst(r"\begin{Vmatrix} a \\ b \end{Vmatrix}"),
        "$mat(delim: \"‖\", a; b)$"
    );
    assert_eq!(
        typst(r"\begin{aligned} a &= b \\ &= c \end{aligned}"),
        "$mat(delim: #none, row-gap: #0.5em, display(a & \\= b); display( & \\= c))$"
    );
    let aligned = mathml(r"\begin{aligned} a &= b \\ c &= d \end{aligned}");
    assert!(aligned.contains(
        "<mtable displaystyle=\"true\"><mtr><mtd style=\"text-align: right; padding-right: 0\">"
    ));
    assert_eq!(
        typst(r"\boxed{x}"),
        "$#box(stroke: 0.5pt, inset: 0.2em, $x$)$"
    );
    assert!(mathml(r"\boxed{x}").contains("<mrow style=\"border: 0.06em solid; padding: 0.2em\">"));
    assert_eq!(typst(r"\overbrace{a}^{n}"), "$overbrace(a, n)$");
    assert_eq!(typst(r"\underset{a}{b}"), "$attach(limits(b), b: a)$");
}

#[test]
fn typst_has_no_code_of_the_formula() {
    for attack in TYPST_ATTACKS {
        let output = typst(attack);
        assert!(
            !output.contains("#import") || output.contains("\"#import"),
            "{output}"
        );
    }
    assert_eq!(typst(r#"\text{#read("x")}"#), r##"$"#read(\"x\")"$"##);
    assert_eq!(
        typst(r#"\#\{ read("x") \}"#),
        r#"$\# \{ r e a d \( \" x \" \) \}$"#
    );
    assert_eq!(typst(r"a // b"), r"$a \/ \/ b$");
    assert_eq!(typst(r"\$ \backslash"), r"$\$ \\$");
    // A dollar inside `\text` would end LaTeX math; it is refused as the OMML path does.
    assert!(latex_to_typst(r"\text{$x$}", Display::Inline).is_err());
    assert!(latex_to_omml(r"\text{$x$}", Display::Inline).is_err());
}

#[test]
fn mathml_escapes_markup() {
    let script = mathml(r"\text{<script>alert(1)</script>}");
    assert!(script.contains("<mtext>&lt;script&gt;alert(1)&lt;/script&gt;</mtext>"));
    let quote = mathml(r#"\text{" onmouseover="alert(1)}"#);
    assert!(quote.contains("<mtext>&quot;\u{a0}onmouseover=&quot;alert(1)</mtext>"));
    assert!(mathml("a<b>c").contains("<mo>&lt;</mo><mi>b</mi><mo>&gt;</mo>"));
    assert!(mathml(r"\&").contains("<mi>&amp;</mi>"));
    mathml(r"\operatorname{<img src=x onerror=alert(1)>}");
    mathml(r"\mathrm{'\&'}");
}

/// The MathML checker refuses a `style` the writer never writes.
#[test]
#[should_panic(expected = "style")]
fn mathml_checker_pins_the_style_values() {
    assert_mathml_core("<math><mrow style=\"color: red\"></mrow></math>", "check");
}
