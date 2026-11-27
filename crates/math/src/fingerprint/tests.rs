//! Added for Formwork. See CHANGES.md.

use super::*;
use crate::{Display, latex_to_omml};

/// The fingerprint of a LaTeX formula as Formwork writes it.
fn written(latex: &str) -> String {
    fingerprint(&latex_to_omml(latex, Display::Inline).expect("converts"))
}

#[test]
fn a_word_save_keeps_the_fingerprint() {
    // As Formwork writes `\frac{x}{2} - \int f + \mathbb{R}`.
    let ours = concat!(
        "<m:oMath><m:f><m:fPr><m:type m:val=\"bar\"/></m:fPr>",
        "<m:num><m:r><m:t>x</m:t></m:r></m:num><m:den><m:r><m:t>2</m:t></m:r></m:den></m:f>",
        "<m:r><m:t>\u{2212}</m:t></m:r>",
        "<m:nary><m:naryPr><m:chr m:val=\"\u{222b}\"/><m:subHide m:val=\"1\"/><m:supHide m:val=\"on\"/></m:naryPr>",
        "<m:sub/><m:sup/><m:e><m:r><m:t>f+\u{211d}</m:t></m:r></m:e></m:nary></m:oMath>",
    );
    // As Word saves it in a bold heading: control properties, fonts, defaults left out,
    // runs split, `ℝ` as `R` with its alphabet, `−` as `-`, bold-italic style.
    let word = concat!(
        "<m:oMathPara xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\" ",
        "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><m:oMath>",
        "<m:f><m:fPr><m:ctrlPr><w:rPr><w:rFonts w:ascii=\"Cambria Math\"/></w:rPr></m:ctrlPr></m:fPr>",
        "<m:num><m:r><m:rPr><m:sty m:val=\"bi\"/></m:rPr><w:rPr><w:b/></w:rPr><m:t>x</m:t></m:r></m:num>",
        "<m:den><m:r><m:t>2</m:t></m:r></m:den></m:f>",
        "<m:r><m:t>-</m:t></m:r>",
        "<m:nary><m:naryPr><m:subHide/><m:supHide m:val=\"true\"/><m:ctrlPr/></m:naryPr>",
        "<m:sub/><m:sup/><m:e><m:r><m:t>f</m:t></m:r><m:r><m:t>+</m:t></m:r>",
        "<m:r><m:rPr><m:scr m:val=\"double-struck\"/><m:sty m:val=\"p\"/></m:rPr><m:t>R</m:t></m:r>",
        "</m:e></m:nary></m:oMath></m:oMathPara>",
    );
    assert_eq!(fingerprint(ours), fingerprint(word));
    assert_eq!(
        fingerprint(ours),
        "f[type=bar](num[]('x') den[]('2')) '-' \
         nary[chr=\u{222b},limLoc=subSup,subHide=on,supHide=on](sub[]() sup[]() e[]('f+R<double-struck>'))"
    );
}

#[test]
fn what_is_shown_changes_the_fingerprint() {
    assert_ne!(written("x+1"), written("x+2"));
    assert_ne!(written(r"\frac{a}{b}"), written(r"\binom{a}{b}"));
    assert_ne!(written(r"\mathbb{R}"), written("R"));
    assert_ne!(written(r"\mathrm{d}x"), written("dx"));
    assert_ne!(written(r"\left(x\right)"), written(r"\left[x\right]"));
    // Bold alone is a style, which Word changes on its own.
    assert_eq!(written(r"\mathbf{F}"), written("F"));
}

#[test]
fn defaults_and_on_off_values_are_unified() {
    let delimiter = |pr: &str| fingerprint(&format!("<m:oMath><m:d>{pr}<m:e/></m:d></m:oMath>"));
    let default = delimiter("");
    assert_eq!(default, "d[begChr=(,endChr=),sepChr=|](e[]())");
    assert_eq!(delimiter("<m:dPr><m:sepChr m:val=\"\"/></m:dPr>"), default);
    assert_eq!(delimiter("<m:dPr><m:begChr m:val=\"(\"/></m:dPr>"), default);
    assert_ne!(delimiter("<m:dPr><m:begChr m:val=\"[\"/></m:dPr>"), default);
    let radical = |pr: &str| {
        fingerprint(&format!(
            "<m:oMath><m:rad><m:radPr>{pr}</m:radPr><m:deg/><m:e/></m:rad></m:oMath>"
        ))
    };
    assert_eq!(radical("<m:degHide/>"), radical("<m:degHide m:val=\"1\"/>"));
    assert_eq!(radical(""), radical("<m:degHide m:val=\"0\"/>"));
    assert_ne!(radical(""), radical("<m:degHide m:val=\"on\"/>"));
}

#[test]
fn math_letters_are_a_letter_and_its_alphabet() {
    let run = |text: &str| fingerprint(&format!("<m:oMath><m:r><m:t>{text}</m:t></m:r></m:oMath>"));
    assert_eq!(run("\u{1d431}\u{1d6fc}\u{210e}"), "'x\u{3b1}h'");
    assert_eq!(
        run("\u{1d509}\u{1d7d9}\u{2112}"),
        "'F<fraktur>1<double-struck>L<script>'"
    );
    assert_eq!(run("\u{1d6f3}\u{1d6c1}"), "'\u{3f4}\u{2207}'");
    let styled = |pr: &str| {
        fingerprint(&format!(
            "<m:oMath><m:r><m:rPr>{pr}</m:rPr><m:t>F</m:t></m:r></m:oMath>"
        ))
    };
    assert_eq!(styled("<m:scr m:val=\"fraktur\"/>"), run("\u{1d509}"));
    assert_eq!(styled("<m:scr m:val=\"roman\"/>"), run("F"));
    assert_eq!(styled("<m:nor/>"), "'F<nor>'");
    assert_eq!(styled("<m:nor m:val=\"0\"/>"), run("F"));
}

#[test]
fn malformed_omml_has_an_empty_fingerprint() {
    for omml in [
        "<m:oMath><m:r>",
        "<m:oMath></m:r>",
        "<m:oMath a=\"1\"><m:t>&bad;</m:t></m:oMath>",
    ] {
        assert_eq!(fingerprint(omml), "", "{omml}");
    }
    let deep = format!("{}{}", "<m:e>".repeat(300), "</m:e>".repeat(300));
    assert_eq!(fingerprint(&format!("<m:oMath>{deep}</m:oMath>")), "");
    assert_eq!(fingerprint(&"x".repeat(MAX_OMML_BYTES + 1)), "");
}

#[test]
fn each_equation_of_a_wrapper_is_on_its_own_line() {
    let two = "<m:oMathPara><m:oMath><m:r><m:t>a</m:t></m:r></m:oMath>\
               <m:oMath><m:r><m:t>b</m:t></m:r></m:oMath></m:oMathPara>";
    assert_eq!(fingerprint(two), "'a'\n'b'");
    assert_eq!(
        fingerprint(&latex_to_omml("x", Display::Block).unwrap()),
        written("x")
    );
}

#[test]
fn a_structure_word_marks_deleted_is_not_shown() {
    // Word's form: the structure's control properties hold `w:del`; only the runs
    // inside are wrapped in `w:del` too.
    let deleted = concat!(
        "<m:oMath><m:acc><m:accPr><m:chr m:val=\"\u{302}\"/><m:ctrlPr><w:rPr/></m:ctrlPr></m:accPr>",
        "<m:e><m:r><m:t>x</m:t></m:r></m:e></m:acc>",
        "<m:acc><m:accPr><m:chr m:val=\"\u{20d7}\"/><m:ctrlPr><w:del w:id=\"1\" w:author=\"A\">",
        "<w:rPr/></w:del></m:ctrlPr></m:accPr><m:e><w:del w:id=\"2\" w:author=\"A\"><m:r>",
        "<m:t>v</m:t></m:r></w:del></m:e></m:acc></m:oMath>"
    );
    assert_eq!(fingerprint(deleted), written(r"\hat{x}"));
}

#[test]
fn content_outside_the_m_namespace_is_seen() {
    let plain = written("x+1");
    // Text in a wrapper Word does not write in equations, or in `w:t`, counts.
    for omml in [
        "<m:oMath><m:r><m:t>x+1</m:t></m:r><w:customXml><m:r><m:t>Z</m:t></m:r></w:customXml></m:oMath>",
        "<m:oMath><m:r><m:t>x+1</m:t></m:r><w:smartTag><m:r><m:t>Z</m:t></m:r></w:smartTag></m:oMath>",
        "<m:oMath><m:r><m:t>x+1</m:t><w:t>Z</w:t></m:r></m:oMath>",
        "<m:oMath><m:r><m:t>x+1</m:t><w:sym w:font=\"Symbol\" w:char=\"03A9\"/></m:r></m:oMath>",
    ] {
        assert_ne!(fingerprint(omml), plain, "{omml}");
    }
    assert_eq!(
        fingerprint("<m:oMath><m:r><m:t>x+1</m:t><w:sym w:char=\"03A9\"/></m:r></m:oMath>"),
        written("x+1\\Omega")
    );
    // A tracked insertion shows its content.
    assert_eq!(
        fingerprint(
            "<m:oMath><m:r><m:t>x</m:t></m:r><w:ins><m:r><m:t>+1</m:t></m:r></w:ins></m:oMath>"
        ),
        plain
    );
}

#[test]
fn reader_forms_give_the_writer_s_equation() {
    // Forms the reader gives for Word structures: written again, the same equation.
    let no_bar = "<m:f><m:fPr><m:type m:val=\"noBar\"/></m:fPr><m:num><m:r><m:t>n</m:t></m:r></m:num><m:den><m:r><m:t>k</m:t></m:r></m:den></m:f>";
    let angle = format!(
        "<m:oMath><m:d><m:dPr><m:begChr m:val=\"⟨\"/><m:endChr m:val=\"⟩\"/></m:dPr><m:e>{no_bar}</m:e></m:d></m:oMath>"
    );
    assert_eq!(
        fingerprint(&format!("<m:oMath>{no_bar}</m:oMath>")),
        written(r"\genfrac{}{}{0pt}{}{n}{k}")
    );
    assert_eq!(
        fingerprint(&angle),
        written(r"\left\langle \genfrac{}{}{0pt}{}{n}{k}\right\rangle")
    );
    let side = "<m:oMath><m:nary><m:naryPr><m:chr m:val=\"∑\"/><m:limLoc m:val=\"subSup\"/></m:naryPr><m:sub><m:r><m:t>i</m:t></m:r></m:sub><m:sup><m:r><m:t>n</m:t></m:r></m:sup><m:e><m:r><m:t>i</m:t></m:r></m:e></m:nary></m:oMath>";
    assert_eq!(fingerprint(side), written(r"\sum\nolimits_{i}^{n}i"));
}
