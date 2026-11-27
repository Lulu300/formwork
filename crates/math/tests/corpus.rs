//! The formula corpus (`tests/corpus/formulas.txt`): the OMML of each formula against
//! `golden.txt`, well-formed and readable back, valid against the ECMA-376 schemas, and
//! with a fingerprint that a Word save keeps.

use std::path::{Path, PathBuf};
use std::process::Command;

use formwork_math::{Display, fingerprint, latex_to_omml, omml_to_latex};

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

/// Each formula, then its OMML or "refused", then a blank line.
fn golden_text() -> String {
    formulas()
        .iter()
        .map(|f| {
            let omml = latex_to_omml(f, Display::Inline).unwrap_or_else(|_| "refused".into());
            format!("{f}\n→ {omml}\n\n")
        })
        .collect()
}

#[test]
fn corpus_matches_golden_omml() {
    let path = corpus_dir().join("golden.txt");
    let actual = golden_text();
    if std::env::var_os("FORMWORK_REGENERATE").is_some() {
        std::fs::write(&path, &actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap();
    for (a, e) in actual.lines().zip(expected.lines()) {
        assert_eq!(
            a, e,
            "golden.txt differs; FORMWORK_REGENERATE=1 rewrites it"
        );
    }
    assert_eq!(actual.lines().count(), expected.lines().count());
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
            r"\displaystyle \frac{a}{b}",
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

/// The ECMA-376 schemas that `scripts/schema-check.sh` downloads into `target/ecma-376`.
fn schemas() -> Option<PathBuf> {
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
        eprintln!("skipped: no ECMA-376 schemas in target/ecma-376 (scripts/schema-check.sh)");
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
