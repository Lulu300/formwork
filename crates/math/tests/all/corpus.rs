//! The formula corpus (`tests/corpus/formulas.txt`): the OMML of each formula against
//! `golden.txt`, well-formed and readable back, valid against the ECMA-376 schemas, and
//! with a fingerprint that a Word save keeps; its Typst and MathML against
//! `golden-typst.txt` and `golden-mathml.txt`, with the same refusals.

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::{TYPST_ATTACKS, assert_mathml_core, assert_safe_typst};

use formwork_math::{
    Display, Refused, fingerprint, latex_to_mathml, latex_to_omml, latex_to_typst, omml_to_latex,
};

const NAMESPACES: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
     xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"";

fn corpus_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus")
}

/// The corpus formulas, without the comment lines.
fn formulas() -> Vec<String> {
    std::fs::read_to_string(corpus_dir().join("formulas.txt"))
        .unwrap()
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

/// The accepted formulas with their inline OMML.
fn accepted() -> Vec<(String, String)> {
    formulas()
        .into_iter()
        .filter_map(|f| latex_to_omml(&f, Display::Inline).ok().map(|o| (f, o)))
        .collect()
}

/// A converter from LaTeX: `latex_to_omml`, `latex_to_typst` or `latex_to_mathml`.
type Convert = fn(&str, Display) -> Result<String, Refused>;

/// Checks the inline output of each formula against a golden file: the formula, then its
/// output or "refused", then a blank line. `FORMWORK_REGENERATE=1` rewrites the file.
fn check_golden(file: &str, convert: Convert) {
    let path = corpus_dir().join(file);
    let actual: String = formulas()
        .iter()
        .map(|f| {
            let output = convert(f, Display::Inline).unwrap_or_else(|_| "refused".into());
            format!("{f}\n→ {output}\n\n")
        })
        .collect();
    if std::env::var_os("FORMWORK_REGENERATE").is_some() {
        std::fs::write(&path, &actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap();
    for (a, e) in actual.lines().zip(expected.lines()) {
        assert_eq!(a, e, "{file} differs; FORMWORK_REGENERATE=1 rewrites it");
    }
    assert_eq!(actual.lines().count(), expected.lines().count());
}

#[test]
fn corpus_matches_golden_omml() {
    check_golden("golden.txt", latex_to_omml);
}

#[test]
fn corpus_matches_golden_typst() {
    check_golden("golden-typst.txt", latex_to_typst);
}

#[test]
fn corpus_matches_golden_mathml() {
    check_golden("golden-mathml.txt", latex_to_mathml);
}

/// MTH-02: one document behaves the same in every output, so Typst and MathML refuse
/// exactly the corpus formulas OMML refuses, inline and as a display block.
#[test]
fn corpus_refusals_are_the_same_in_every_output() {
    for formula in formulas() {
        for display in [Display::Inline, Display::Block] {
            let omml = latex_to_omml(&formula, display).is_ok();
            assert_eq!(latex_to_typst(&formula, display).is_ok(), omml, "{formula}");
            assert_eq!(
                latex_to_mathml(&formula, display).is_ok(),
                omml,
                "{formula}"
            );
        }
    }
}

/// The Typst of every accepted formula, inline and as a display block, is safe, and its
/// MathML is well-formed MathML Core.
#[test]
fn corpus_theme_outputs_are_safe() {
    for (formula, _) in accepted() {
        for display in [Display::Inline, Display::Block] {
            assert_safe_typst(&latex_to_typst(&formula, display).unwrap(), &formula);
            assert_mathml_core(&latex_to_mathml(&formula, display).unwrap(), &formula);
        }
    }
}

/// The render check (WP-61). With `FORMWORK_TYPST` set to a Typst CLI, the corpus and
/// the injection attempts as a Typst document must compile without error or warning. With `FORMWORK_RENDER_DIR` set,
/// the document, its PNG pages and an HTML page of the corpus MathML are written there,
/// to look at (the HTML in a browser).
#[test]
fn corpus_renders() {
    let typst = std::env::var_os("FORMWORK_TYPST");
    let render_dir = std::env::var_os("FORMWORK_RENDER_DIR").map(PathBuf::from);
    if typst.is_none() && render_dir.is_none() {
        eprintln!("skipped: set FORMWORK_TYPST and/or FORMWORK_RENDER_DIR");
        return;
    }
    let mut document =
        String::from("#set page(width: 16cm, height: 20cm, margin: 8mm)\n#set text(size: 11pt)\n");
    let mut html = String::from(
        "<!doctype html><html><head><meta charset=\"utf-8\"><style>\
         body{font:16px serif;width:60em;margin:1em}p{margin:.3em 0}\
         math[display=block]{margin:.2em 0}</style></head><body>",
    );
    let attacks = TYPST_ATTACKS.iter().map(|attack| attack.to_string());
    let formulas = accepted()
        .into_iter()
        .map(|(formula, _)| formula)
        .chain(attacks);
    for (n, formula) in formulas.enumerate() {
        let inline = latex_to_typst(&formula, Display::Inline).unwrap();
        let block = latex_to_typst(&formula, Display::Block).unwrap();
        document.push_str(&format!(
            "{}. Inline {inline} and display:\n{block}\n\n",
            n + 1
        ));
        let inline = latex_to_mathml(&formula, Display::Inline).unwrap();
        let block = latex_to_mathml(&formula, Display::Block).unwrap();
        html.push_str(&format!(
            "<p>{}. Inline {inline} and display:</p>{block}",
            n + 1
        ));
    }
    html.push_str("</body></html>");
    let work = tempfile::tempdir().unwrap();
    let dir = render_dir.unwrap_or_else(|| work.path().to_owned());
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("corpus.typ"), &document).unwrap();
    std::fs::write(dir.join("corpus.html"), &html).unwrap();
    if let Some(typst) = typst {
        let output = Command::new(typst)
            .arg("compile")
            .arg(dir.join("corpus.typ"))
            .arg(dir.join("corpus-{p}.png"))
            .args(["--ppi", "110"])
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            output.status.success() && stderr.trim().is_empty(),
            "{stderr}"
        );
    }
}

#[test]
fn corpus_refuses_only_what_it_must() {
    let refused: Vec<String> = formulas()
        .into_iter()
        .filter(|f| latex_to_omml(f, Display::Inline).is_err())
        .collect();
    assert_eq!(
        refused,
        [
            r"\left| x \right| + \lVert v \rVert",
            r"\frac{a}{",
            r"\foo{x}",
            "x^a^b",
            r"\begin{pmatrix}\end{pmatrix}",
            r"\left\foo x \right)",
            r"\begin{equation} x \end{equation}",
            r"\scriptstyle \frac{a}{b}",
            r"a \\ b",
        ]
    );
}

/// Word rewrites every equation it saves; the fingerprint of each corpus equation, inline,
/// in a bold heading and as a display block, is the same after a Word save as Formwork
/// wrote it (`word-saved.txt`, saved by Word for Mac).
#[test]
fn corpus_fingerprints_survive_a_word_save() {
    for (formula, saved) in word_saved() {
        let inline = fingerprint(&latex_to_omml(&formula, Display::Inline).unwrap());
        let block = fingerprint(&latex_to_omml(&formula, Display::Block).unwrap());
        assert!(!inline.is_empty() && inline == block, "{formula}");
        for (place, word) in saved {
            assert_eq!(fingerprint(&word), inline, "{formula}, {place}");
        }
    }
}

/// Each accepted corpus formula with its OMML as Word saved it, by place (`inline`,
/// `heading`, `display`).
fn word_saved() -> Vec<(String, Vec<(String, String)>)> {
    let saved = std::fs::read_to_string(corpus_dir().join("word-saved.txt")).unwrap();
    let entries: Vec<&str> = saved
        .split("\n\n")
        .map(str::trim)
        .filter(|entry| !entry.is_empty() && !entry.starts_with('#'))
        .collect();
    let formulas: Vec<String> = accepted().into_iter().map(|(formula, _)| formula).collect();
    assert_eq!(
        entries.len(),
        formulas.len(),
        "word-saved.txt covers the corpus"
    );
    entries
        .iter()
        .zip(formulas)
        .map(|(entry, formula)| {
            let mut lines = entry.lines();
            assert_eq!(lines.next(), Some(formula.as_str()));
            let places = lines
                .map(|line| {
                    let (place, word) = line.split_once(" → ").unwrap();
                    (place.to_owned(), word.to_owned())
                })
                .collect();
            (formula, places)
        })
        .collect()
}

/// A Word equation read with no stored LaTeX (an equation edited in Word, a 3.x file)
/// passes the round-trip check when its LaTeX gives an equation with the same
/// fingerprint. The share of the corpus, as Word saved it, that does so is measured
/// here; WP-49c's report quotes it. No equation is refused.
#[test]
fn corpus_reads_back_without_stored_latex() {
    let (mut total, mut checked, mut exact) = (0, 0, 0);
    let mut failures = Vec::new();
    for (formula, saved) in word_saved() {
        for (place, word) in saved {
            total += 1;
            let latex =
                omml_to_latex(&word).unwrap_or_else(|e| panic!("{formula}, {place}: refused: {e}"));
            let again = latex_to_omml(&latex, Display::Inline).map(|omml| fingerprint(&omml));
            if again.as_deref() == Ok(fingerprint(&word).as_str()) {
                checked += 1;
            } else {
                failures.push(format!("{formula} ({place}) → {latex}"));
            }
            exact += usize::from(latex == formula);
        }
    }
    eprintln!(
        "{checked}/{total} pass the check, {exact}/{total} give the source byte for byte; \
         failing:\n{}",
        failures.join("\n")
    );
    assert_eq!(checked, total, "{failures:#?}");
}

#[test]
fn corpus_output_is_well_formed_and_reads_back() {
    for (formula, _) in accepted() {
        let block = latex_to_omml(&formula, Display::Block).unwrap();
        let xml = format!("<w:p {NAMESPACES}>{block}</w:p>");
        let mut reader = quick_xml::Reader::from_str(&xml);
        loop {
            match reader.read_event() {
                Ok(quick_xml::events::Event::Eof) => break,
                Ok(_) => {}
                Err(e) => panic!("{formula}: {e}"),
            }
        }
        omml_to_latex(&block).unwrap_or_else(|e| panic!("{formula} does not read back: {e}"));
    }
}

/// The ECMA-376 schemas in the folder `FORMWORK_ECMA_376`, which must then hold them, or
/// those that `scripts/schema-check.sh` downloads into `target/ecma-376`.
fn schemas() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("FORMWORK_ECMA_376").filter(|dir| !dir.is_empty()) {
        return Some(dir.into());
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/ecma-376");
    dir.join("wml.xsd").is_file().then_some(dir)
}

/// Validates a `w:document` holding `body` against wml.xsd with xmllint; `Err` holds
/// its messages.
fn validate(schemas: &Path, body: &str) -> Result<(), String> {
    let work = tempfile::tempdir().unwrap();
    let xml_xsd = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/schema-check/xml.xsd");
    let entry = work.path().join("entry.xsd");
    std::fs::write(
        &entry,
        format!(
            "<xs:schema xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" \
             targetNamespace=\"urn:formwork:math-check\">\
             <xs:import namespace=\"http://www.w3.org/XML/1998/namespace\" schemaLocation=\"{}\"/>\
             <xs:import namespace=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
             schemaLocation=\"{}\"/></xs:schema>",
            xml_xsd.display(),
            schemas.join("wml.xsd").display()
        ),
    )
    .unwrap();
    let document = work.path().join("document.xml");
    std::fs::write(
        &document,
        format!("<w:document {NAMESPACES}><w:body>{body}</w:body></w:document>"),
    )
    .unwrap();
    let output = Command::new("xmllint")
        .args(["--noout", "--nonet", "--schema"])
        .arg(&entry)
        .arg(&document)
        .output()
        .unwrap();
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).into_owned())
    }
}

#[test]
fn corpus_output_is_schema_valid() {
    let Some(schemas) = schemas() else {
        eprintln!("skipped: no ECMA-376 schemas (scripts/schema-check.sh, FORMWORK_ECMA_376)");
        return;
    };
    if Command::new("xmllint").arg("--version").output().is_err() {
        eprintln!("skipped: xmllint not found");
        return;
    }
    let mut body = String::new();
    for (formula, inline) in accepted() {
        let block = latex_to_omml(&formula, Display::Block).unwrap();
        body.push_str(&format!("<w:p>{inline}</w:p><w:p>{block}</w:p>"));
    }
    validate(&schemas, &body).unwrap();
    // A negative control: an empty matrix is invalid, so the check does check.
    let invalid = "<w:p><m:oMath><m:m></m:m></m:oMath></w:p>";
    assert!(validate(&schemas, invalid).is_err());
}
