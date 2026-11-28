//! Formulas written as Word equations (MTH-01, MTH-02, MTH-04), on the fixtures of
//! `tests/fixtures/mth/` and the synthetic template. All content is made up.

use std::path::Path;

use formwork_core::metadata::Equation;
use formwork_core::profile::FirstH1;
use formwork_core::typography::{Quotes, Typography};
use formwork_core::warning::Location;
use formwork_core::{EmbeddedMetadata, FamilyPackage, Profile, ProfilePackage, Warning};

use super::{part, profile, template};
use crate::diagram::testing::NoDiagrams;
use crate::markdown_to_docx;
use crate::package::Package;
use crate::write::slug::Slugger;

/// What a conversion gives: the main document, the footnotes, the metadata and the
/// warnings.
struct Converted {
    document: String,
    footnotes: Option<String>,
    metadata: EmbeddedMetadata,
    warnings: Vec<Warning>,
}

impl Converted {
    /// The LaTeX and refusal of each recorded formula.
    fn formulas(&self) -> Vec<(&str, bool)> {
        self.metadata
            .equations
            .iter()
            .map(|e| (e.latex.as_str(), e.refused))
            .collect()
    }

    /// The warnings with this ID, as their message and line.
    fn warned(&self, id: &str) -> Vec<(String, Option<Location>)> {
        self.warnings
            .iter()
            .filter(|w| w.id == id)
            .map(|w| (w.message.clone(), w.location.clone()))
            .collect()
    }
}

/// The input of the fixture `tests/fixtures/mth/<name>`.
fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/mth")
        .join(name)
        .join("input.md");
    std::fs::read_to_string(path).unwrap()
}

/// The synthetic profile; a leading `# Heading` stays in the body unless `first_h1` says.
fn math_profile(first_h1: FirstH1) -> Profile {
    let mut profile = profile();
    profile.options.first_h1 = Some(first_h1);
    profile
}

fn convert_with(profile: Profile, markdown: &str) -> Converted {
    convert_package(&ProfilePackage::new(profile, template()).unwrap(), markdown)
}

fn convert_package(package: &ProfilePackage, markdown: &str) -> Converted {
    let output = markdown_to_docx(
        markdown,
        Path::new("."),
        package,
        &[],
        true,
        None,
        &NoDiagrams,
    )
    .unwrap();
    let docx = Package::open(&output.value).unwrap();
    Converted {
        document: part(&docx, "word/document.xml"),
        footnotes: docx
            .part_str("word/footnotes.xml")
            .map(|_| part(&docx, "word/footnotes.xml")),
        metadata: docx.metadata().unwrap().unwrap(),
        warnings: output.warnings,
    }
}

fn convert(markdown: &str) -> Converted {
    convert_with(math_profile(FirstH1::Keep), markdown)
}

/// Whether the root of the main document declares the OMML namespace.
fn declares_math(document: &str) -> bool {
    let root = &document[document.find("<w:document").unwrap()..];
    root[..root.find('>').unwrap()].contains(&format!(r#"xmlns:m="{}""#, crate::math::NAMESPACE))
}

#[test]
fn mth_01_prices_stay_text_and_the_document_is_as_before() {
    let out = convert(&fixture("MTH-01-prices"));
    assert!(!out.document.contains("<m:"), "{}", out.document);
    assert!(!declares_math(&out.document));
    assert_eq!(out.metadata.equations, []);
    assert!(out.document.contains("It costs $5 and $10."));
    assert!(out.document.contains("$x$5 stay text"));
}

#[test]
fn mth_01_the_math_switch_off_keeps_dollars_as_text() {
    let markdown = fixture("MTH-01-math-off");
    let mut off = math_profile(FirstH1::Keep);
    off.options.math = Some(false);
    let in_front_matter = format!("---\nformwork:\n  math: false\n---\n{markdown}");
    for out in [convert_with(off, &markdown), convert(&in_front_matter)] {
        assert!(!out.document.contains("<m:"));
        assert!(out.document.contains("$x$ and $$y$$ are text"));
        // The fence is a code block of language `math`, as in 3.0.
        assert_eq!(out.metadata.code_languages, [Some("math".to_owned())]);
        assert_eq!(out.metadata.equations, []);
        assert!(out.warnings.iter().all(|w| !w.id.starts_with("MTH")));
    }
}

#[test]
fn mth_02_inline_formulas_are_equations_in_their_runs() {
    let out = convert(&fixture("MTH-02-inline"));
    assert_eq!(
        out.formulas(),
        [
            ("x^2 + y^2 = z^2", false),
            (r"\frac{a}{b}", false),
            (r"\alpha", false),
            (r"\beta", false),
            (r"\sqrt{x}", false),
            ("a", false),
            ("b", false),
            ("c+d", false),
            ("E=mc^2", false),
            (r"\pi", false),
        ]
    );
    assert_eq!(out.document.matches("<m:oMath>").count(), 10);
    assert!(!out.document.contains("<m:oMathPara>"));
    assert!(declares_math(&out.document));
    // An equation sits among the runs of its paragraph, also in a link.
    assert!(
        out.document
            .contains(r#"<w:t xml:space="preserve">Inline: </w:t></w:r><m:oMath><m:sSup>"#)
    );
    assert!(
        out.document
            .contains(r#"<m:oMath><m:r><m:t>π</m:t></m:r></m:oMath></w:hyperlink>"#)
    );
    for equation in &out.metadata.equations {
        assert!(!equation.fingerprint.is_empty(), "{equation:?}");
    }
    assert!(out.warned("MTH-02").is_empty());
}

#[test]
fn mth_02_display_formulas_are_paragraphs_of_their_own() {
    let out = convert(&fixture("MTH-02-display"));
    let latex: Vec<&str> = out.formulas().iter().map(|(latex, _)| *latex).collect();
    assert_eq!(
        latex,
        [
            r"\sum_{i=1}^{n} i = \frac{n(n+1)}{2}",
            r"\int_0^1 x^2 \, dx = \frac{1}{3}",
            r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}",
            "\\displaystyle a = b + c \\\\\nd = e - f",
        ]
    );
    let body_paragraph = |omml: &str| format!(r#"<w:pStyle w:val="Normal"/></w:pPr>{omml}"#);
    assert_eq!(
        out.document
            .matches(&body_paragraph("<m:oMathPara>"))
            .count(),
        4,
        "{}",
        out.document
    );
    assert_eq!(out.document.matches("</m:oMathPara></w:p>").count(), 4);
    // Rows without an environment are gathered, `\displaystyle` dropped.
    assert!(out.document.contains("<m:eqArr>"));
    assert!(out.warned("MTH-02").is_empty());
}

#[test]
fn mth_02_formulas_in_every_context_are_recorded_in_document_order() {
    let out = convert(&fixture("MTH-02-contexts"));
    let latex: Vec<&str> = out.formulas().iter().map(|(latex, _)| *latex).collect();
    assert_eq!(
        latex,
        [
            "E = mc^2",
            r"\sqrt{2}",
            "f(x) + 1",
            r"\lim_{x \to 0} \frac{\sin x}{x}",
            r"\pi r^2",
            "m_0",
            r"\hat{x}",
            "a^2 + b^2 = c^2",
            r"\binom{n}{k}",
        ]
    );
    // The footnote part declares the namespace for its equation.
    let footnotes = out.footnotes.unwrap();
    assert!(
        footnotes
            .contains(r#"xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math""#)
    );
    assert!(footnotes.contains("<m:d>"), "{footnotes}");
    // The cached TOC entries hold the heading equations, not their LaTeX.
    let toc_end = out.document.find("_FormworkBody").unwrap();
    let toc = &out.document[..toc_end];
    assert_eq!(toc.matches("<m:oMath>").count(), 2, "{toc}");
    assert!(!toc.contains("mc^2"));
    // Slugs keep the LaTeX text of the heading (LNK-01).
    let mut slugger = Slugger::default();
    assert_eq!(
        out.metadata.bookmarks[0].slug,
        slugger.slug("Energy E = mc^2")
    );
    assert_eq!(out.metadata.bookmarks[0].slug, "energy-e--mc2");
}

#[test]
fn mth_02_refused_formulas_stay_code_with_a_warning_naming_them() {
    let out = convert(&fixture("MTH-02-refused"));
    assert_eq!(
        out.formulas(),
        [
            (r"\foo{x}", true),
            (r"x \tag{1}", true),
            (r"\newcommand{\R}{\mathbb{R}} \R", true),
            ("x_1", false),
        ]
    );
    let refused: Vec<&Equation> = out
        .metadata
        .equations
        .iter()
        .filter(|e| e.refused)
        .collect();
    assert!(refused.iter().all(|e| e.fingerprint.is_empty()));
    assert_eq!(
        out.warned("MTH-02"),
        [
            (
                r"Formula `\foo{x}` cannot become a Word equation; its LaTeX is kept as code"
                    .to_owned(),
                Some(Location::Line(1))
            ),
            (
                r"Formula `x \tag{1}` cannot become a Word equation; its LaTeX is kept as code"
                    .to_owned(),
                Some(Location::Line(1))
            ),
            (
                r"Formula `\newcommand{\R}{\mathbb{R}} \R` cannot become a Word equation; its LaTeX is kept as code"
                    .to_owned(),
                Some(Location::Line(3))
            ),
        ]
    );
    assert_eq!(out.metadata.code_languages, [Some("latex".to_owned())]);
    assert!(
        out.document
            .contains(r#"<w:t xml:space="preserve">\foo{x}</w:t>"#)
    );
    assert_eq!(out.document.matches("<m:oMath>").count(), 1);
}

#[test]
fn typ_01_typography_leaves_formulas_alone() {
    let mut profile = math_profile(FirstH1::Keep);
    profile.typography = Typography {
        quotes: Some(Quotes::English),
        apostrophe: Some(true),
        ellipsis: Some(true),
        ..Typography::default()
    };
    let package = FamilyPackage::single(profile, "en".into(), template())
        .resolve(None)
        .unwrap()
        .value;
    let out = convert_package(&package, &fixture("MTH-02-typography"));
    // The text around is typeset; the formulas keep their straight quotes and dots.
    assert!(out.document.contains("“Quotes”"), "{}", out.document);
    assert!(
        out.document.contains(r#"&quot;a&quot;...b"#),
        "{}",
        out.document
    );
    assert!(out.document.contains("l'été..."), "{}", out.document);
    assert_eq!(out.metadata.equations.len(), 3);
}

#[test]
fn mth_04_a_title_from_the_first_heading_keeps_its_latex() {
    let out = convert_with(math_profile(FirstH1::Title), &fixture("MTH-04-title"));
    assert!(
        out.metadata
            .front_matter
            .contains("title: Energy $E = mc^2$"),
        "{}",
        out.metadata.front_matter
    );
    assert!(out.document.contains("Energy $E = mc^2$"));
    assert_eq!(
        out.warned("MTH-04"),
        [(
            "The title taken from the first heading shows the formula `E = mc^2` as LaTeX text: a field cannot hold a Word equation"
                .to_owned(),
            None
        )]
    );
    // The heading left the body: its formula is no equation.
    assert_eq!(out.metadata.equations, []);
}

#[test]
fn mth_04_a_field_value_with_math_shows_its_latex() {
    let markdown = "---\ntitle: Speed $v = d/t$\nsubtitle: Costs $5 and $10\n---\nText.\n";
    let out = convert(markdown);
    assert_eq!(
        out.warned("MTH-04"),
        [(
            "Field `title` shows the formula `v = d/t` as LaTeX text: a field cannot hold a Word equation"
                .to_owned(),
            None
        )]
    );
    let mut off = math_profile(FirstH1::Keep);
    off.options.math = Some(false);
    assert!(convert_with(off, markdown).warned("MTH-04").is_empty());
}
