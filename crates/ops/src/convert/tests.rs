//! Tests of the output rules, on built-in and theme-only variants.

use std::fs;

use formwork_core::ProfilePackage;
use formwork_core::family::built_in_default;
use formwork_core::layout::{Layout, LayoutRules};
use formwork_core::theme::Theme;
use formwork_core::typography::Typography;

use super::*;
use crate::convert::docx::unused_options;
use crate::convert::markdown::skip_rules;
use crate::convert::markdown_job::chosen_theme;
use crate::convert::plan::{PdfSource, Plan, engine_choice, pdf_source};

/// The built-in profile's variant, with a theme part when `theme`, and without its
/// Word template when `word` is false.
fn variant(word: bool, theme: bool) -> ProfilePackage {
    let mut package = built_in_default().unwrap().resolve(None).unwrap().value;
    if !word {
        package.template = None;
        package.profile.template = None;
    }
    package.theme = theme.then(Theme::default);
    package
}

/// The plan of a Markdown conversion to `to`.
fn plan(to: &[Format]) -> Plan {
    let request = ConvertRequest {
        input: "doc.md".into(),
        to: to.to_vec(),
        ..ConvertRequest::default()
    };
    Plan::of(&request, Format::Docx).unwrap()
}

/// Where the PDF of `to` comes from, with the warnings, for `engine` and `package`.
fn source(
    to: &[Format],
    engine: PdfEngine,
    package: &ProfilePackage,
) -> Result<(Option<PdfSource>, Vec<&'static str>), Error> {
    let mut warnings = Vec::new();
    let source = pdf_source(&plan(to), engine, package, None, &mut warnings)?;
    Ok((source, warnings.iter().map(|w| w.id).collect()))
}

/// The catalog key of an error.
fn key<T>(result: Result<T, Error>) -> &'static str {
    result.err().expect("an error").text().key()
}

#[test]
fn a_docx_needs_a_word_template() {
    let theme_only = variant(false, true);
    assert_eq!(
        key(source(&[Format::Docx], PdfEngine::Auto, &theme_only)),
        "usage.no-word-template"
    );
    let mut warnings = Vec::new();
    let paper: ThemeId = "paper".parse().unwrap();
    let built_in = pdf_source(
        &plan(&[Format::Docx]),
        PdfEngine::Auto,
        &theme_only,
        Some(&paper),
        &mut warnings,
    );
    assert_eq!(key(built_in), "usage.theme-no-docx");
    assert!(source(&[Format::Docx], PdfEngine::Auto, &variant(true, false)).is_ok());
}

#[test]
fn a_web_page_and_a_theme_pdf_need_a_theme() {
    let word_only = variant(true, false);
    assert_eq!(
        key(source(&[Format::Html], PdfEngine::Auto, &word_only)),
        "usage.no-theme"
    );
    assert_eq!(
        key(source(&[Format::Pdf], PdfEngine::Theme, &word_only)),
        "usage.no-theme"
    );
    let both = variant(true, true);
    assert_eq!(
        source(&[Format::Html], PdfEngine::Auto, &both).unwrap(),
        (None, vec![])
    );
}

#[test]
fn the_pdf_comes_from_the_word_template_unless_the_theme_is_asked_or_alone() {
    let both = variant(true, true);
    for engine in [PdfEngine::Auto, PdfEngine::Word, PdfEngine::Libreoffice] {
        assert_eq!(
            source(&[Format::Pdf], engine, &both).unwrap(),
            (Some(PdfSource::Word(engine)), vec![])
        );
    }
    assert_eq!(
        source(&[Format::Docx, Format::Pdf], PdfEngine::Theme, &both).unwrap(),
        (Some(PdfSource::Theme), vec![])
    );
    // Without a Word template: the theme, with PRF-08 when a Word engine was asked.
    let theme_only = variant(false, true);
    assert_eq!(
        source(&[Format::Pdf], PdfEngine::Auto, &theme_only).unwrap(),
        (Some(PdfSource::Theme), vec![])
    );
    for engine in [PdfEngine::Word, PdfEngine::Libreoffice] {
        assert_eq!(
            source(&[Format::Pdf], engine, &theme_only).unwrap(),
            (Some(PdfSource::Theme), vec!["PRF-08"])
        );
    }
}

#[test]
fn one_pdf_per_conversion() {
    let twice = plan(&[Format::Pdf, Format::Docx, Format::Pdf]);
    let request = ConvertRequest {
        input: "/w/doc.md".into(),
        ..ConvertRequest::default()
    };
    let paths = twice.paths(&request, Path::new("/w/doc.docx")).unwrap();
    let all: Vec<_> = paths.outputs().collect();
    assert_eq!(all, [Path::new("/w/doc.docx"), Path::new("/w/doc.pdf")]);
}

#[test]
fn the_default_output_and_the_theme_variant_engine() {
    // The engine: the request, the document, the variant's theme default, the profile.
    let mut themed = variant(true, true);
    themed.pdf_from_theme = true;
    themed.profile.options.pdf_engine = Some(PdfEngine::Libreoffice);
    let request = ConvertRequest::default();
    let none = FrontMatter::default();
    assert_eq!(engine_choice(&request, &none, &themed), PdfEngine::Theme);
    let mut document = FrontMatter::default();
    document.formwork.pdf_engine = Some(PdfEngine::Word);
    assert_eq!(engine_choice(&request, &document, &themed), PdfEngine::Word);
    // `formwork: pdf: word` sets the theme default aside; `pdf: theme` asks for it.
    let word = FrontMatter {
        pdf: Some(Part::Word),
        ..FrontMatter::default()
    };
    assert_eq!(
        engine_choice(&request, &word, &themed),
        PdfEngine::Libreoffice
    );
    themed.pdf_from_theme = false;
    assert_eq!(
        engine_choice(&request, &none, &themed),
        PdfEngine::Libreoffice
    );
    let theme = FrontMatter {
        pdf: Some(Part::Theme),
        ..FrontMatter::default()
    };
    assert_eq!(engine_choice(&request, &theme, &themed), PdfEngine::Theme);
    // `-o` names the first output and must have its extension.
    let request = ConvertRequest {
        input: "/w/doc.md".into(),
        output: Some("/w/page.pdf".into()),
        ..ConvertRequest::default()
    };
    let pages = plan(&[Format::Html, Format::Pdf]);
    let paths = pages.paths(&request, Path::new("/w/x.docx")).unwrap();
    assert_eq!(paths.main(), Path::new("/w/page.pdf"));
    assert_eq!(paths.html.as_deref(), Some(Path::new("/w/page.html")));
    let html = plan(&[Format::Html]);
    assert_eq!(
        key(html.paths(&request, Path::new("/w/x.docx"))),
        "usage.output-extension"
    );
}

#[test]
fn prf_08_a_document_asking_for_word_without_a_word_template() {
    let word = FrontMatter {
        pdf: Some(Part::Word),
        ..FrontMatter::default()
    };
    let request = ConvertRequest::default();
    let theme_only = variant(false, true);
    let engine = engine_choice(&request, &word, &theme_only);
    assert_eq!(engine, PdfEngine::Word);
    assert_eq!(
        source(&[Format::Pdf], engine, &theme_only).unwrap(),
        (Some(PdfSource::Theme), vec!["PRF-08"])
    );
    // With a Word template, `pdf: word` keeps the usual engine chain.
    assert_eq!(
        engine_choice(&request, &word, &variant(true, true)),
        PdfEngine::Auto
    );
}

#[test]
fn a_built_in_theme_replaces_the_profile_and_says_so() {
    let paper: ThemeId = "paper".parse().unwrap();
    let named = FrontMatter {
        profile: Some("acme".into()),
        ..FrontMatter::default()
    };
    let mut warnings = Vec::new();
    let asked = ConvertRequest {
        theme: Some(paper.clone()),
        ..ConvertRequest::default()
    };
    assert_eq!(
        chosen_theme(&asked, &named, &mut warnings).unwrap(),
        Some(paper.clone())
    );
    assert_eq!(warnings[0].id, "SMP-05");
    // With a profile too: refused.
    let both = ConvertRequest {
        profile: Some("acme".into()),
        ..asked.clone()
    };
    assert_eq!(
        key(chosen_theme(&both, &named, &mut warnings)),
        "usage.theme-and-profile"
    );
    // The front matter's theme, unless the request names a profile.
    let themed = FrontMatter {
        theme: Some("memo".into()),
        ..FrontMatter::default()
    };
    let none = ConvertRequest::default();
    let memo = chosen_theme(&none, &themed, &mut warnings).unwrap();
    assert_eq!(memo.map(|theme| theme.to_string()), Some("memo".into()));
    let profile = ConvertRequest {
        profile: Some("acme".into()),
        ..ConvertRequest::default()
    };
    assert_eq!(
        chosen_theme(&profile, &themed, &mut warnings).unwrap(),
        None
    );
    let unknown = FrontMatter {
        theme: Some("glossy".into()),
        ..FrontMatter::default()
    };
    assert_eq!(
        key(chosen_theme(&none, &unknown, &mut warnings)),
        "usage.unknown-theme"
    );
}

#[test]
fn skip_layout_turns_the_layout_off_for_one_conversion() {
    let mut package = variant(true, false);
    package.profile.layout = Layout {
        widow_control: Some(true),
        ..Layout::default()
    };
    let installed = package.profile.clone();

    skip_rules(&ConvertRequest::default(), &mut package);
    assert_eq!(package.profile, installed);
    assert_eq!(package.profile.layout.rules().table_width, None);

    let request = ConvertRequest {
        skip_layout: true,
        ..ConvertRequest::default()
    };
    skip_rules(&request, &mut package);
    let profile = &package.profile;
    assert_eq!(profile.layout.rules(), LayoutRules::OFF);
    // The rules stay in the record; the typography is untouched.
    assert_eq!(profile.layout.widow_control, Some(true));
    assert_eq!(profile.typography, installed.typography);
}

#[test]
fn skip_typography_also_turns_off_the_theme_s_own_rules() {
    let request = ConvertRequest {
        skip_typography: true,
        ..ConvertRequest::default()
    };
    let mut linked = variant(true, true);
    skip_rules(&request, &mut linked);
    assert_eq!(linked.profile.typography, Typography::off());
    assert_eq!(linked.theme.unwrap().typography, None);

    let mut unlinked = variant(true, true);
    unlinked.theme.as_mut().unwrap().typography = Some(Typography::default());
    skip_rules(&request, &mut unlinked);
    assert_eq!(unlinked.theme.unwrap().typography, Some(Typography::off()));
}

#[test]
fn pdf_10_names_the_markdown_options_a_docx_ignores() {
    assert_eq!(unused_options(&ConvertRequest::default()), None);
    let request = ConvertRequest {
        math: Some(true),
        skip_typography: true,
        ..ConvertRequest::default()
    };
    let warning = unused_options(&request).expect("a warning");
    assert_eq!(warning.text.key(), "PDF-10.options-unused");
    assert_eq!(warning.text.arg("options"), Some("math, typography"));
}

/// The text of `word/document.xml` in the DOCX at `path`.
fn document_xml(path: &Path) -> String {
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let mut xml = String::new();
    let mut part = archive.by_name("word/document.xml").unwrap();
    std::io::Read::read_to_string(&mut part, &mut xml).unwrap();
    xml
}

/// The request's `math` and `mermaid` win over the front matter, which wins over the
/// profile; the DOCX records them, so DOCX → MD reads the body as it was made and
/// shows the `formwork:` keys; the input is never changed (MTH-01, MER-01).
#[test]
fn mth_01_mer_01_the_request_wins_and_the_docx_records_it() {
    let home = tempfile::tempdir().unwrap();
    let store = ProfileStore::new(home.path().join("profiles"));
    let source = "---\ntitle: Prices\nformwork:\n  math: true\n  mermaid: true\n---\n\n\
                  From $x$ to $y$.\n\n```mermaid\ngraph TD\n  A-->B\n```\n";
    let input = home.path().join("doc.md");
    std::fs::write(&input, source).unwrap();
    let to_docx = |name: &str, math, mermaid| {
        let request = ConvertRequest {
            input: input.clone(),
            output: Some(home.path().join(name)),
            math,
            mermaid,
            ..ConvertRequest::default()
        };
        let ids: Vec<_> = convert(&store, &request)
            .unwrap()
            .warnings
            .iter()
            .map(|w| w.id)
            .collect();
        let xml = document_xml(&home.path().join(name));
        (ids, xml)
    };

    // Unset: the front matter's choice, formulas and a diagram that this test, with no
    // CLI to draw it, keeps as code (MER-02).
    let (ids, xml) = to_docx("asked.docx", None, None);
    assert!(xml.contains("<m:oMath"), "{xml}");
    assert!(ids.contains(&"MER-02"), "{ids:?}");

    let (ids, xml) = to_docx("off.docx", Some(false), Some(false));
    assert!(
        !xml.contains("<m:oMath") && xml.contains("From $x$ to $y$."),
        "{xml}"
    );
    assert!(!ids.contains(&"MER-02"), "{ids:?}");
    assert_eq!(std::fs::read_to_string(&input).unwrap(), source);

    let back = home.path().join("back.md");
    let request = ConvertRequest {
        input: home.path().join("off.docx"),
        output: Some(back.clone()),
        ..ConvertRequest::default()
    };
    convert(&store, &request).unwrap();
    let markdown = std::fs::read_to_string(back).unwrap();
    let head = "formwork:\n  math: false\n  mermaid: false\n";
    assert!(markdown.contains(head), "{markdown}");
    assert!(markdown.contains("From $x$ to $y$."), "{markdown}");
    assert!(
        markdown.contains("```mermaid\ngraph TD\n  A-->B\n```"),
        "{markdown}"
    );
}

/// The document's `formwork: math` and `mermaid` reach the app as the defaults it shows.
#[test]
fn document_choice_carries_the_front_matter_math_and_mermaid() {
    let dir = tempfile::tempdir().unwrap();
    let write = |name: &str, text: &str| {
        let path = dir.path().join(name);
        fs::write(&path, text).unwrap();
        path
    };
    let set = write(
        "set.md",
        "---\nformwork:\n  math: false\n  mermaid: true\n---\nBody\n",
    );
    let choice = document_choice(&set).unwrap();
    assert_eq!((choice.math, choice.mermaid), (Some(false), Some(true)));
    let plain = write("plain.md", "Body\n");
    let choice = document_choice(&plain).unwrap();
    assert_eq!((choice.math, choice.mermaid), (None, None));
}

/// A conversion reads back from its JSON as it was written: with the failure of its
/// PDF (D18), in any language, and with the fields left out of the JSON when unset.
#[test]
fn a_conversion_reads_back_from_its_json() {
    let failed = Error::Pdf(message::pdf_timeout("LibreOffice", 120));
    let converted = Converted {
        output: "/work/a.docx".into(),
        images: vec!["/work/img/one.png".into()],
        review: None,
        profile: "default".into(),
        lang: "fr".into(),
        input_updated: true,
        pdf: None,
        pdf_engine: Some("libreoffice".into()),
        pdf_error: Some(PdfError::from(&failed)),
        html: None,
        theme: None,
    };
    let json = serde_json::to_string(&converted).unwrap();
    let read: Converted = serde_json::from_str(&json).unwrap();
    assert_eq!(read, converted);
    let text = read.pdf_error.unwrap().text;
    assert_eq!(text, failed.text());
    let plain = Converted {
        pdf_engine: None,
        pdf_error: None,
        ..converted
    };
    let json = serde_json::to_string(&plain).unwrap();
    assert!(!json.contains("pdf"), "{json}");
    assert_eq!(serde_json::from_str::<Converted>(&json).unwrap(), plain);
}
