//! V3 values and outputs on real files: field defaults (D8), date names (D9), clean output
//! names (D16), existing outputs (D17), and document summaries and languages.

use crate::common;

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use common::{CORP, Home, docx_with_text, libreoffice_available, reviewed_docx, template};
use formwork_core::FamilyPackage;
use formwork_core::front_matter::format_date;
use formwork_core::profile::{DateDefault, Field, FieldDefault, Target};
use formwork_ops::{
    ConvertRequest, Error, Format, LanguageSource, OnExisting, PdfEngine, convert, detect_language,
    document_summary, form, output_name_preview, output_paths,
};
use indexmap::IndexMap;

/// 2026-03-05 at noon UTC.
const MARCH_5: u64 = 1_772_712_000;

const FRENCH: &str = "Le présent document décrit la migration du service de facturation vers \
    la nouvelle plateforme. Il précise les étapes, les responsables et les risques identifiés \
    par l'équipe, ainsi que les mesures prévues pour les réduire avant la fin de l'année.";

fn request(input: &Path) -> ConvertRequest {
    ConvertRequest {
        input: input.to_path_buf(),
        allow_missing: true,
        ..ConvertRequest::default()
    }
}

/// The text of the paragraphs of a DOCX's main part.
fn docx_text(path: &Path) -> String {
    let mut zip = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    let mut xml = String::new();
    zip.by_name("word/document.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    regex::Regex::new("<[^>]+>")
        .unwrap()
        .replace_all(&xml.replace("</w:p>", "\n"), "")
        .into_owned()
}

fn text_target(placeholder: &str) -> Option<Target> {
    Some(Target::Text {
        placeholder: placeholder.into(),
        occurrence: None,
    })
}

/// Installs `dated`, a French profile whose `x.yz` shows `issued` (default: the conversion
/// day) and whose `ACCESS` shows `checked` (default: the file day).
fn install_dated(home: &Home) {
    let mut profile = common::corp_profile();
    profile.id = "dated".into();
    profile.output_name = None;
    profile.fields.insert(
        "version".into(),
        Field {
            target: text_target("x.yz"),
            source: Some("issued".into()),
            format: Some("d MMMM yyyy".into()),
            default: Some(FieldDefault::Date {
                date: DateDefault::Conversion,
            }),
            ..Field::default()
        },
    );
    profile.fields.insert(
        "access".into(),
        Field {
            target: text_target("ACCESS"),
            source: Some("checked".into()),
            format: Some("EEEE d MMM yyyy".into()),
            default: Some(FieldDefault::Date {
                date: DateDefault::File,
            }),
            ..Field::default()
        },
    );
    let package = FamilyPackage::single(profile, "fr".into(), template());
    home.store().save(&package).unwrap();
}

/// Writes `name` in the work folder, last modified on 2026-03-05.
fn write_dated(home: &Home, name: &str, content: &str) -> PathBuf {
    let path = home.write(name, content);
    let file = fs::File::options().write(true).open(&path).unwrap();
    file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(MARCH_5))
        .unwrap();
    path
}

#[test]
fn d8_date_defaults_give_the_conversion_or_file_day_in_the_variant_language() {
    let home = Home::new();
    install_dated(&home);
    let store = home.store();
    let input = write_dated(
        &home,
        "dated.md",
        "---\ntitle: T\nprofile: dated\n---\nBody\n",
    );
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();

    // The form shows each default as its day.
    let fields = form(&store, &input, None, None).unwrap().fields;
    let default = |key: &str| {
        let field = fields.iter().find(|f| f.key == key).unwrap();
        field.default.clone()
    };
    assert_eq!(default("version").as_deref(), Some(today.as_str()));
    assert_eq!(default("access").as_deref(), Some("2026-03-05"));

    // No `lang`: month and day names follow the `fr` variant.
    let out = convert(&store, &request(&input)).unwrap();
    let text = docx_text(&out.value.output);
    let issued = format_date(&today, "d MMMM yyyy", Some("fr")).value;
    assert!(text.contains(&format!("Version {issued}")), "{text}");
    assert!(text.contains("Access: jeudi 5 mars 2026"), "{text}");

    // The document's values win, and its `lang` picks the names.
    let input = write_dated(
        &home,
        "valued.md",
        "---\ntitle: T\nprofile: dated\nlang: en\nissued: 2026-11-12\nchecked: 2026-01-02\n---\nBody\n",
    );
    let out = convert(&store, &request(&input)).unwrap();
    let text = docx_text(&out.value.output);
    assert!(text.contains("Version 12 November 2026"), "{text}");
    assert!(text.contains("Access: Friday 2 Jan 2026"), "{text}");
}

#[test]
fn d16_names_from_the_pattern_are_cleaned_unless_the_profile_says_no() {
    let home = Home::new();
    let store = home.store();
    let accents =
        "---\ntitle: \"Évaluation : coût/risque\"\nversion: \"1.2\"\nprofile: corp\n---\nBody\n";
    let input = home.write("Mon fichier é.md", accents);
    let out = convert(&store, &request(&input)).unwrap();
    assert_eq!(
        out.value.output,
        home.work().join("Evaluation_coutrisque-V1.2.docx")
    );

    // A name taken from the input file is not changed.
    let input = home.write(
        "Mon fichier é.md",
        "---\ntitle: T\nprofile: corp\n---\nBody\n",
    );
    let out = convert(&store, &request(&input)).unwrap();
    assert_eq!(out.value.output, home.work().join("Mon fichier é.docx"));

    // The document or the profile can turn cleaning off.
    let kept = "---\ntitle: \"Évaluation : coût\"\nversion: \"1.2\"\nprofile: corp\nformwork:\n  clean_file_names: false\n---\nBody\n";
    let input = home.write("kept.md", kept);
    let out = convert(&store, &request(&input)).unwrap();
    assert_eq!(
        out.value.output,
        home.work().join("Évaluation _ coût-V1.2.docx")
    );

    let mut profile = common::corp_profile();
    profile.options.clean_file_names = Some(false);
    let values = IndexMap::from([
        ("title".to_string(), "Été 2026".to_string()),
        ("version".to_string(), "2.0".to_string()),
    ]);
    assert_eq!(
        output_name_preview(&profile, &values).as_deref(),
        Some("Été 2026-V2.0")
    );
    profile.options.clean_file_names = None;
    assert_eq!(
        output_name_preview(&profile, &values).as_deref(),
        Some("Ete_2026-V2.0")
    );
    // Without a value for every key of the pattern, the input name is used.
    let title_only = IndexMap::from([("title".to_string(), "Été".to_string())]);
    assert_eq!(output_name_preview(&profile, &title_only), None);
}

#[test]
fn d17_keep_both_gives_every_output_the_same_free_suffix() {
    let home = Home::new();
    let store = home.store();

    // MD → DOCX: the name is taken, the new file gets `_2`, then `_3`.
    let input = home.write(
        "spec.md",
        "---\ntitle: Spec\nversion: \"1.0\"\nprofile: corp\n---\nBody\n",
    );
    convert(&store, &request(&input)).unwrap();
    let keep = ConvertRequest {
        on_existing: OnExisting::KeepBoth,
        ..request(&input)
    };
    let second = home.work().join("Spec-V1.0_2.docx");
    assert_eq!(
        output_paths(&store, &keep).unwrap(),
        std::slice::from_ref(&second)
    );
    assert_eq!(convert(&store, &keep).unwrap().value.output, second);
    assert_eq!(
        convert(&store, &keep).unwrap().value.output,
        home.work().join("Spec-V1.0_3.docx")
    );

    // DOCX → MD + PDF with a review file: only the PDF name is taken, yet the Markdown,
    // the review file and the PDF share `_2`. A theme PDF cannot come from a DOCX.
    let docx = home.write("report.docx", reviewed_docx());
    home.write("report.pdf", "old");
    let both = ConvertRequest {
        to: vec![Format::Md, Format::Pdf],
        pdf_engine: Some(PdfEngine::Theme),
        on_existing: OnExisting::KeepBoth,
        ..request(&docx)
    };
    let markdown = home.work().join("report_2.md");
    let pdf = home.work().join("report_2.pdf");
    assert_eq!(
        output_paths(&store, &both).unwrap(),
        [markdown.clone(), pdf]
    );
    let out = convert(&store, &both).unwrap();
    assert_eq!(out.value.output, markdown);
    assert_eq!(
        out.value.review,
        Some(home.work().join("report_2.review.md"))
    );
    assert!(out.value.pdf_error.is_some());

    // A taken review file name moves every output on.
    home.write("report_3.review.md", "old");
    let out = convert(&store, &both).unwrap();
    assert_eq!(out.value.output, home.work().join("report_4.md"));
    assert_eq!(
        out.value.review,
        Some(home.work().join("report_4.review.md"))
    );

    // Replace overwrites, fail refuses; `force` is replace.
    let replace = ConvertRequest {
        on_existing: OnExisting::Replace,
        ..request(&input)
    };
    assert_eq!(
        convert(&store, &replace).unwrap().value.output,
        home.work().join("Spec-V1.0.docx")
    );
    assert!(matches!(
        convert(&store, &request(&input)),
        Err(Error::OutputExists(_))
    ));
    let forced = ConvertRequest {
        force: true,
        on_existing: OnExisting::Fail,
        ..request(&input)
    };
    convert(&store, &forced).unwrap();

    // The input is never an output: keep both moves the name on.
    let source = fs::read(&input).unwrap();
    let same = ConvertRequest {
        output: Some(input.clone()),
        on_existing: OnExisting::KeepBoth,
        ..request(&input)
    };
    assert_eq!(
        convert(&store, &same).unwrap().value.output,
        home.work().join("spec_2.md")
    );
    assert_eq!(fs::read(&input).unwrap(), source);
}

/// What a killed job leaves for `name`: the empty file and the record of its reservation
/// in the temporary folder (named as `files/claim.rs` does).
fn leave_reservation(name: &Path) {
    use sha2::{Digest, Sha256};
    let file = fs::File::create(name).unwrap();
    let modified = file.metadata().unwrap().modified().unwrap();
    let nanos = modified
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let user = std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_default();
    let digest = Sha256::digest(
        std::path::absolute(name)
            .unwrap()
            .as_os_str()
            .as_encoded_bytes(),
    );
    let record = std::env::temp_dir().join(format!("formwork-hold-{user}-{digest:x}"));
    fs::write(record, nanos.to_string()).unwrap();
}

/// An empty output name left by a killed job is free again under every policy; the same
/// empty file made by somebody else is not.
#[test]
fn enc_06_a_stale_reservation_is_swept_before_keep_both_and_fail_choose_names() {
    let home = Home::new();
    let store = home.store();
    let input = home.write(
        "spec.md",
        "---\ntitle: Spec\nversion: \"1.0\"\nprofile: corp\n---\nBody\n",
    );
    let name = home.work().join("Spec-V1.0.docx");
    for policy in [OnExisting::KeepBoth, OnExisting::Fail] {
        leave_reservation(&name);
        let asked = ConvertRequest {
            on_existing: policy,
            ..request(&input)
        };
        assert_eq!(
            output_paths(&store, &asked).unwrap(),
            std::slice::from_ref(&name)
        );
        let out = convert(&store, &asked).unwrap();
        assert_eq!(out.value.output, name);
        assert!(fs::metadata(&name).unwrap().len() > 0);
        fs::remove_file(&name).unwrap();
    }

    // An empty file nobody reserved, or whose reservation is no longer its own, stays.
    fs::write(&name, "").unwrap();
    let keep = ConvertRequest {
        on_existing: OnExisting::KeepBoth,
        ..request(&input)
    };
    let out = convert(&store, &keep).unwrap();
    assert_eq!(out.value.output, home.work().join("Spec-V1.0_2.docx"));
    assert_eq!(fs::metadata(&name).unwrap().len(), 0);
}

#[test]
fn d17_keep_both_names_the_docx_and_its_pdf_alike() {
    if !libreoffice_available() {
        return;
    }
    let home = Home::new();
    let store = home.store();
    let input = home.write(
        "spec.md",
        "---\ntitle: Spec\nversion: \"1.0\"\nprofile: corp\n---\nBody\n",
    );
    home.write("Spec-V1.0.pdf", "old");
    let both = ConvertRequest {
        to: vec![Format::Docx, Format::Pdf],
        pdf_engine: Some(PdfEngine::Libreoffice),
        on_existing: OnExisting::KeepBoth,
        ..request(&input)
    };
    let docx = home.work().join("Spec-V1.0_2.docx");
    let pdf = home.work().join("Spec-V1.0_2.pdf");
    assert_eq!(
        output_paths(&store, &both).unwrap(),
        [docx.clone(), pdf.clone()]
    );
    let out = convert(&store, &both).unwrap();
    assert_eq!(out.value.output, docx);
    assert_eq!(out.value.pdf, Some(pdf.clone()));
    assert!(fs::read(&pdf).unwrap().starts_with(b"%PDF"));
}

#[test]
fn summaries_read_markdown_and_word_files_without_converting() {
    let home = Home::new();
    let markdown = "---\ntitle: Spec\nauthor: [Jean, Marie]\ndate: 2026-11-12\nversion: \"1.2\"\nprofile: corp\nlang: fr-FR\nclient: ACME\n---\nBody\n";
    let input = home.write("spec.md", markdown);
    let summary = document_summary(&input).unwrap();
    assert_eq!(summary.title.as_deref(), Some("Spec"));
    assert_eq!(summary.author, ["Jean", "Marie"]);
    assert_eq!(summary.date.as_deref(), Some("2026-11-12"));
    assert_eq!(summary.version.as_deref(), Some("1.2"));
    assert_eq!(summary.profile.as_deref(), Some(CORP));
    let lang = summary.lang.unwrap();
    assert_eq!(
        (lang.lang.as_str(), lang.source),
        ("fr-FR", LanguageSource::FrontMatter)
    );
    assert_eq!(summary.fields["client"], "ACME");
    assert_eq!(summary.fields["author"], "Jean, Marie");
    // HDG-05: without a front matter title, the leading heading's, as a conversion uses it.
    let headed = home.write("headed.md", "# From *heading*\n\nBody\n");
    let summary = document_summary(&headed).unwrap();
    assert_eq!(summary.title.as_deref(), Some("From heading"));

    // A DOCX made by Formwork: its embedded front matter, profile and variant.
    let without_lang = home.write("plain.md", markdown.replace("lang: fr-FR\n", ""));
    let docx = convert(&home.store(), &request(&without_lang))
        .unwrap()
        .value
        .output;
    let summary = document_summary(&docx).unwrap();
    assert_eq!(summary.title.as_deref(), Some("Spec"));
    assert_eq!(summary.profile.as_deref(), Some(CORP));
    assert_eq!(summary.fields["client"], "ACME");
    let lang = summary.lang.unwrap();
    assert_eq!(
        (lang.lang.as_str(), lang.source),
        ("en-US", LanguageSource::Variant)
    );
    // The language the document was made in, as its proofing language stores it, not the
    // variant's bare language (TPL-14).
    let british = ConvertRequest {
        lang: Some("en-GB".into()),
        on_existing: OnExisting::Replace,
        ..request(&without_lang)
    };
    let docx = convert(&home.store(), &british).unwrap().value.output;
    let lang = document_summary(&docx).unwrap().lang.unwrap();
    assert_eq!(
        (lang.lang.as_str(), lang.source),
        ("en-GB", LanguageSource::Variant)
    );

    // Other files are refused.
    let other = home.write("notes.txt", "x");
    assert!(matches!(
        document_summary(&other),
        Err(Error::Unsupported(_))
    ));
}

#[test]
fn the_language_is_written_else_recorded_else_guessed_from_long_enough_text() {
    let home = Home::new();
    let french = home.write("fr.md", format!("# Migration\n\n{FRENCH}\n"));
    let lang = detect_language(&french).unwrap().unwrap();
    assert_eq!(
        (lang.lang.as_str(), lang.source),
        ("fr", LanguageSource::Guess)
    );
    let short = home.write("short.md", "Le présent document décrit la migration.\n");
    assert_eq!(detect_language(&short).unwrap(), None);

    // A plain Word file: its text, else nothing.
    let plain = home.write("plain.docx", docx_with_text(&[FRENCH, "Fin."]));
    let lang = detect_language(&plain).unwrap().unwrap();
    assert_eq!(
        (lang.lang.as_str(), lang.source),
        ("fr", LanguageSource::Guess)
    );
    let summary = document_summary(&plain).unwrap();
    assert_eq!(summary.title, None);
    assert!(summary.fields.is_empty());
    let few = home.write("few.docx", docx_with_text(&["Plain text."]));
    assert_eq!(detect_language(&few).unwrap(), None);

    // Its default proofing language comes before a guess.
    let german = common::rewrite_parts(docx_with_text(&[FRENCH]), |name, data| {
        Some(match name {
            "word/styles.xml" => data.replacen(
                "<w:style ",
                r#"<w:docDefaults><w:rPrDefault><w:rPr><w:lang w:val="de-DE"/></w:rPr></w:rPrDefault></w:docDefaults><w:style "#,
                1,
            ),
            _ => data,
        })
    });
    let german = home.write("german.docx", german);
    let lang = detect_language(&german).unwrap().unwrap();
    assert_eq!(
        (lang.lang.as_str(), lang.source),
        ("de", LanguageSource::Proofing)
    );
}

/// TPL-14: the proofing language is the front matter `lang`, else the language asked for
/// the conversion (`--lang`, MCP `lang`) as given, region included, else the variant's.
#[test]
fn the_asked_language_sets_the_proofing_language_after_the_front_matter() {
    let home = Home::new();
    let proofing = |markdown: &str, lang: Option<&str>| {
        let input = home.write("lang.md", markdown);
        let out = convert(
            &home.store(),
            &ConvertRequest {
                lang: lang.map(str::to_owned),
                force: true,
                ..request(&input)
            },
        )
        .unwrap();
        let mut zip = zip::ZipArchive::new(fs::File::open(&out.value.output).unwrap()).unwrap();
        let mut styles = String::new();
        zip.by_name("word/styles.xml")
            .unwrap()
            .read_to_string(&mut styles)
            .unwrap();
        let at = styles.find(r#"<w:lang w:val=""#).unwrap() + r#"<w:lang w:val=""#.len();
        styles[at..at + styles[at..].find('"').unwrap()].to_owned()
    };
    let plain = "---\ntitle: T\nprofile: corp\n---\nBody\n";
    assert_eq!(proofing(plain, Some("en-US")), "en-US");
    assert_eq!(proofing(plain, Some("en-AU")), "en-AU");
    let with_lang = "---\ntitle: T\nprofile: corp\nlang: en-GB\n---\nBody\n";
    assert_eq!(proofing(with_lang, Some("en-US")), "en-GB");
}

#[test]
fn a_docx_reports_the_variant_it_was_made_with_before_its_front_matter_lang() {
    let home = Home::new();
    let mut profile = common::corp_profile();
    profile.id = "solo".into();
    let package = FamilyPackage::single(profile, "fr".into(), template());
    home.store().save(&package).unwrap();
    let input = home.write(
        "ja.md",
        "---\ntitle: T\nversion: \"1.0\"\nprofile: solo\nlang: ja\n---\nBody\n",
    );
    let docx = convert(&home.store(), &request(&input))
        .unwrap()
        .value
        .output;
    let lang = detect_language(&docx).unwrap().unwrap();
    assert_eq!(
        (lang.lang.as_str(), lang.source),
        ("fr", LanguageSource::Variant)
    );
}

#[test]
fn prf_02_a_clean_name_that_comes_out_empty_names_the_output_after_the_input() {
    let home = Home::new();
    let mut profile = common::corp_profile();
    profile.id = "titled".into();
    profile.output_name = Some("{title}".into());
    home.store()
        .save(&common::package(profile.clone()))
        .unwrap();
    let input = home.write(
        "notes.md",
        "---\ntitle: \"« ? » !\"\nprofile: titled\n---\nBody\n",
    );
    let out = convert(&home.store(), &request(&input)).unwrap();
    assert_eq!(out.value.output, home.work().join("notes.docx"));
    let warning = out
        .warnings
        .iter()
        .find(|w| w.id == "PRF-02")
        .expect("PRF-02");
    assert_eq!(warning.text.key(), "PRF-02.empty-value");
    let values = IndexMap::from([("title".to_string(), "« ? » !".to_string())]);
    assert_eq!(output_name_preview(&profile, &values), None);
}

#[test]
fn prf_02_a_value_without_letter_or_digit_once_cleaned_names_the_output_after_the_input() {
    // O4: `{title}-V{version}` never gives `-V…`.
    let mut profile = common::corp_profile();
    profile.output_name = Some("{title}-V{version}".into());
    let values = |title: &str, version: &str| {
        IndexMap::from([
            ("title".to_string(), title.to_string()),
            ("version".to_string(), version.to_string()),
        ])
    };
    assert_eq!(output_name_preview(&profile, &values("?!", "1.0")), None);
    assert_eq!(output_name_preview(&profile, &values("Plan", "—")), None);
    assert_eq!(
        output_name_preview(&profile, &values("Plan", "1.0")).as_deref(),
        Some("Plan-V1.0")
    );
    // With clean names off, the values stay as written.
    profile.options.clean_file_names = Some(false);
    assert_eq!(
        output_name_preview(&profile, &values("?!", "1.0")).as_deref(),
        Some("_!-V1.0")
    );
}

#[test]
fn a_plain_docx_gives_the_title_and_author_of_its_core_properties() {
    let home = Home::new();
    let core = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Rapport &amp; annexe d&#8217;&#233;t&#xE9;</dc:title><dc:creator>Jean Dupont</dc:creator></cp:coreProperties>"#;
    let docx = common::with_part(docx_with_text(&["Plain text."]), "docProps/core.xml", core);
    let summary = document_summary(&home.write("plain.docx", docx)).unwrap();
    let title = "Rapport & annexe d\u{2019}été";
    assert_eq!(summary.title.as_deref(), Some(title));
    assert_eq!(summary.author, ["Jean Dupont"]);
    assert_eq!(summary.fields["title"], title);
    assert_eq!(summary.profile, None);
}

/// Bytes that no longer match the CRC-32 of a template stored in the profile package fail
/// only a whole read of it: the conversion's error names the profile, the language and
/// that template (PRF-13).
#[test]
fn prf_13_a_damaged_template_is_named_in_the_conversion_error() {
    let home = Home::new();
    let store = home.store();
    let family = store.load_family(CORP).unwrap();
    let path = family.variants["en"].template.clone().unwrap();
    let package = store
        .dir()
        .unwrap()
        .join(format!("{CORP}.formwork-profile"));
    crate::previews::damage(&package, &path);
    let input = home.write("doc.md", "---\nprofile: corp\n---\n\nBody\n");
    let error = convert(&store, &request(&input)).unwrap_err();
    assert_damaged_template_error(&error, &path);
    assert!(!home.work().join("doc.docx").exists());
}

/// Checks that `error` is the PRF-13 error naming profile `corp`, language `en` and the
/// template `path`, in English and in French.
pub(crate) fn assert_damaged_template_error(error: &Error, path: &str) {
    use formwork_core::message::Language;
    let Error::Usage(text) = error else {
        panic!("not a PRF-13 error: {error:?}");
    };
    assert_eq!(text.key(), "PRF-13.template-damaged");
    let (en, fr) = (text.render(Language::En), text.render(Language::Fr));
    for shown in [&en, &fr] {
        assert!(shown.contains(CORP) && shown.contains(path), "{shown}");
    }
    assert!(en.contains("of its en variant is damaged"), "{en}");
    assert!(fr.contains("de sa variante en est endommag"), "{fr}");
}

/// A Markdown file and an existing output with other hard links are written in place on
/// every platform (on Windows from the link count), so the other names see the new
/// content, and no staged copy stays beside them (ENC-06).
#[test]
fn enc_06_hard_linked_sources_and_outputs_keep_their_other_names() {
    let home = Home::new();
    let input = home.write("spec.md", "---\ntitle: Spec\nprofile: corp\n---\nBody\n");
    let output = home.write("out.docx", "old output");
    let input_link = home.work().join("spec-link.md");
    let output_link = home.work().join("out-link.docx");
    fs::hard_link(&input, &input_link).unwrap();
    fs::hard_link(&output, &output_link).unwrap();
    let mut asked = ConvertRequest {
        output: Some(output.clone()),
        on_existing: OnExisting::Replace,
        write_back: true,
        ..request(&input)
    };
    asked.values.insert("client".into(), "ACME".into());

    let out = convert(&home.store(), &asked).unwrap();

    assert!(out.value.input_updated);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(fs::read_to_string(&input_link).unwrap().contains("ACME"));
    assert_eq!(fs::read(&input_link).unwrap(), fs::read(&input).unwrap());
    let written = fs::read(&output_link).unwrap();
    assert!(written.starts_with(b"PK"));
    assert_eq!(written, fs::read(&output).unwrap());
    let staged = fs::read_dir(home.work())
        .unwrap()
        .filter(|entry| {
            let name = entry.as_ref().unwrap().file_name();
            name.to_string_lossy().starts_with(".formwork-")
        })
        .count();
    assert_eq!(staged, 0);
}
