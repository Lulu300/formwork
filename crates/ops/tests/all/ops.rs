//! Each ops function on real files in a temporary home with synthetic profiles.

use crate::common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use common::{
    CORP, DOCUMENT_MAIN, Home, TEMPLATE_MAIN, dotx_template, installed, main_content_type,
    pixel_png, plain_docx, reviewed_docx, template, template_with_first_heading,
    template_without_styles,
};
use formwork_core::profile::{BodyStart, Field, ProfileStore, Target};
use formwork_core::{FamilyPackage, Profile};
use formwork_ops::{
    BumpRequest, ConvertRequest, Converted, DocumentChoice, DocumentEdit, Error, FamilyInfo,
    FolderChange, FolderMode, Format, HistoryEntry, ImportChoice, ImportOutcome, Mapping,
    OnConflict, Output, Part, PdfEngine, ProfileFilter, add_variant, bump_version, check_file,
    convert, document_choice, document_profile, edit_document, export_profile, export_template,
    form, import_profiles, inspect_template, list_profiles, new_profile, output_paths,
    profile_name, remove_profile, save_blank_profile, save_mapping, save_profile, set_profiles_dir,
    template_language,
};

/// A French document of [`CORP`].
const SPEC_FR: &str =
    "---\ntitle: Spec\nversion: \"1.0\"\nprofile: corp\nlang: fr-FR\n---\n\nBody\n";

/// Installs `duo`, a profile of ACME of kind Report with a `fr` (default) and an `en`
/// variant.
fn install_bilingual(home: &Home) {
    let mut profile = common::default_profile();
    profile.id = "duo".into();
    profile.name = "Duo".into();
    let mut package = FamilyPackage::single(profile.clone(), "fr".into(), template());
    package.family.organization = Some("ACME".into());
    package.family.kind = Some("Report".into());
    package.family.set_profile("en", profile);
    home.store().save(&package).unwrap();
}

fn request(input: &Path) -> ConvertRequest {
    ConvertRequest {
        input: input.to_path_buf(),
        allow_missing: true,
        ..ConvertRequest::default()
    }
}

fn converted(home: &Home, request: &ConvertRequest) -> Output<Converted> {
    convert(&home.store(), request).expect("conversion")
}

fn ids(output: &Output<Converted>) -> Vec<&str> {
    output.warnings.iter().map(|w| w.id).collect()
}

fn already_exists(result: Result<impl std::fmt::Debug, Error>, path: &Path) {
    match result {
        Err(Error::OutputExists(existing)) => assert_eq!(existing, path),
        other => panic!("expected OutputExists, got {other:?}"),
    }
}

fn usage(result: Result<impl std::fmt::Debug, Error>, needle: &str) {
    match result {
        Err(error @ Error::Usage(_)) => assert!(error.to_string().contains(needle), "{error}"),
        other => panic!("expected Usage, got {other:?}"),
    }
}

#[test]
fn markdown_output_is_named_from_the_output_name_pattern() {
    let home = Home::new();
    let input = home.write(
        "spec.md",
        "---\ntitle: \"Spec: billing\"\nversion: \"1.2\"\nprofile: corp\n---\nBody\n",
    );
    let out = converted(&home, &request(&input));
    // The name is cleaned (D16): spaces become `_`, the colon goes.
    assert_eq!(out.value.output, home.work().join("Spec_billing-V1.2.docx"));
    assert!(out.value.output.is_file());
    assert_eq!(out.value.profile, CORP);
    assert!(out.value.images.is_empty());
}

#[test]
fn a_pattern_key_without_value_names_the_output_after_the_input() {
    let home = Home::new();
    let input = home.write("spec.md", "---\ntitle: Spec\nprofile: corp\n---\nBody\n");
    let out = converted(&home, &request(&input));
    assert_eq!(out.value.output, home.work().join("spec.docx"));
    assert!(ids(&out).contains(&"PRF-02"), "{:?}", out.warnings);
}

#[test]
fn explicit_values_fill_the_output_name() {
    let home = Home::new();
    let input = home.write("spec.md", "---\ntitle: Spec\nprofile: corp\n---\nBody\n");
    let mut request = request(&input);
    request.values.insert("version".into(), "2.0".into());
    let out = converted(&home, &request);
    assert_eq!(out.value.output, home.work().join("Spec-V2.0.docx"));
}

#[test]
fn markdown_profile_is_explicit_then_front_matter_then_default() {
    let home = Home::new();
    let input = home.write(
        "a.md",
        "---\ntitle: T\nversion: \"1.0\"\nprofile: corp\n---\nBody\n",
    );
    let plain = home.write("b.md", "Body\n");

    let mut explicit = request(&input);
    explicit.profile = Some("default".into());
    explicit.output = Some(home.work().join("explicit.docx"));
    assert_eq!(converted(&home, &explicit).value.profile, "default");
    assert_eq!(converted(&home, &request(&input)).value.profile, CORP);
    assert_eq!(converted(&home, &request(&plain)).value.profile, "default");

    let mut unknown = request(&input);
    unknown.profile = Some("nope".into());
    assert!(matches!(
        convert(&home.store(), &unknown),
        Err(Error::ProfileNotFound(id)) if id == "nope"
    ));
}

#[test]
fn docx_profile_is_explicit_then_embedded_then_default() {
    let home = Home::new();
    let input = home.write(
        "doc.md",
        "---\ntitle: T\nversion: \"1.0\"\nprofile: corp\n---\nBody\n",
    );
    let docx = converted(&home, &request(&input)).value.output;

    let mut back = request(&docx);
    back.output = Some(home.work().join("embedded.md"));
    assert_eq!(converted(&home, &back).value.profile, CORP);

    back.output = Some(home.work().join("explicit.md"));
    back.profile = Some("default".into());
    assert_eq!(converted(&home, &back).value.profile, "default");

    // A plain Word file has no embedded profile.
    let plain = home.write("plain.docx", template());
    assert_eq!(converted(&home, &request(&plain)).value.profile, "default");
}

#[test]
fn a_docx_whose_profile_is_not_installed_is_read_with_default() {
    let home = Home::new();
    let input = home.write(
        "doc.md",
        "---\ntitle: T\nversion: \"1.0\"\nprofile: corp\n---\nBody\n",
    );
    let docx = converted(&home, &request(&input)).value.output;
    fs::remove_file(home.root().join("profiles/corp.formwork-profile")).unwrap();

    let out = converted(&home, &request(&docx));
    assert_eq!(out.value.profile, "default");
    assert_eq!(out.value.output, home.work().join("T-V1.0.md"));
    assert!(ids(&out).contains(&"WRD-09"), "{:?}", out.warnings);
}

#[test]
fn existing_outputs_are_refused_unless_forced() {
    let home = Home::new();
    let input = home.write("doc.md", "Body\n");
    let output = home.work().join("doc.docx");
    fs::write(&output, b"keep me").unwrap();

    already_exists(convert(&home.store(), &request(&input)), &output);
    assert_eq!(fs::read(&output).unwrap(), b"keep me");

    let mut forced = request(&input);
    forced.force = true;
    converted(&home, &forced);
    assert_ne!(fs::read(&output).unwrap(), b"keep me");

    let back = home.work().join("doc.md");
    already_exists(convert(&home.store(), &request(&output)), &back);
}

#[test]
fn docx_to_markdown_writes_images_and_never_replaces_a_different_one() {
    let home = Home::new();
    home.write("pixel.png", pixel_png());
    let input = home.write("doc.md", "![Pixel](pixel.png)\n");
    let docx = converted(&home, &request(&input)).value.output;

    // Into another folder: the image is written at its original relative path.
    let mut back = request(&docx);
    back.output = Some(home.work().join("other/back.md"));
    let out = converted(&home, &back);
    let image = home.work().join("other/pixel.png");
    assert_eq!(out.value.images, std::slice::from_ref(&image));
    assert_eq!(fs::read(&image).unwrap(), pixel_png());
    assert!(
        fs::read_to_string(home.work().join("other/back.md"))
            .unwrap()
            .contains("![Pixel](pixel.png)")
    );

    // Same content already there: reused, not rewritten.
    back.output = Some(home.work().join("other/again.md"));
    assert!(converted(&home, &back).value.images.is_empty());

    // A different file at that path is never replaced (SPEC §9).
    fs::write(&image, b"edited on disk").unwrap();
    back.output = Some(home.work().join("other/third.md"));
    back.force = true;
    assert!(converted(&home, &back).value.images.is_empty());
    assert_eq!(fs::read(&image).unwrap(), b"edited on disk");
}

#[test]
fn comments_and_tracked_changes_give_a_review_file_next_to_the_markdown() {
    let home = Home::new();
    let plain = home.write("plain.docx", plain_docx());
    let out = converted(&home, &request(&plain));
    assert_eq!(out.value.review, None);
    assert!(!home.work().join("plain.review.md").exists());

    let input = home.write("report.docx", reviewed_docx());
    let mut to = request(&input);
    to.output = Some(home.work().join("out/notes.md"));
    let out = converted(&home, &to);
    let review = home.work().join("out/notes.review.md");
    assert_eq!(out.value.review, Some(review.clone()));
    assert!(!ids(&out).contains(&"WRD-01"));
    let text = fs::read_to_string(&review).unwrap();
    assert!(text.starts_with("---\nsource: report.docx\nextracted: 20"));
    assert!(text.contains("| 1 | insert | Marie Martin | 2026-10-20 | \"added\" |"));
    // The Markdown body is the accepted text.
    assert!(
        fs::read_to_string(home.work().join("out/notes.md"))
            .unwrap()
            .contains("Plain added")
    );
}

#[test]
fn an_existing_review_file_is_replaced_only_with_force_and_nothing_is_written_before() {
    let home = Home::new();
    let input = home.write("report.docx", reviewed_docx());
    let review = home.write("report.review.md", "keep me");

    already_exists(convert(&home.store(), &request(&input)), &review);
    assert_eq!(fs::read(&review).unwrap(), b"keep me");
    assert!(!home.work().join("report.md").exists());

    let mut forced = request(&input);
    forced.force = true;
    converted(&home, &forced);
    assert_ne!(fs::read(&review).unwrap(), b"keep me");
}

#[test]
fn an_older_review_file_is_left_alone_when_the_docx_has_no_review() {
    let home = Home::new();
    let input = home.write("report.docx", plain_docx());
    let review = home.write("report.review.md", "old");
    let out = converted(&home, &request(&input));
    assert_eq!(out.value.review, None);
    assert_eq!(fs::read(&review).unwrap(), b"old");
}

#[test]
fn write_back_changes_only_the_written_keys() {
    let home = Home::new();
    let body = "\n# Heading  \r\n\nText with trailing spaces   \r\n\n<!-- toc -->\r\n";
    let original = format!(
        "---\r\n# Cover\r\nprofile: corp\r\ntitle: Old  # main title\r\nversion: \"1.0\"\r\n---\r\n{body}"
    );
    let input = home.write("doc.md", &original);

    let mut without = request(&input);
    without.values.insert("title".into(), "New".into());
    without.output = Some(home.work().join("first.docx"));
    assert!(!converted(&home, &without).value.input_updated);
    assert_eq!(fs::read_to_string(&input).unwrap(), original);

    let mut with = without.clone();
    with.write_back = true;
    with.output = Some(home.work().join("second.docx"));
    with.values.insert("client".into(), "ACME".into());
    assert!(converted(&home, &with).value.input_updated);
    assert_eq!(
        fs::read_to_string(&input).unwrap(),
        format!(
            "---\r\n# Cover\r\nprofile: corp\r\ntitle: New  # main title\r\nversion: \"1.0\"\r\nclient: ACME\r\n---\r\n{body}"
        )
    );
}

#[test]
fn the_input_is_never_an_output_even_with_force() {
    let home = Home::new();
    let original = "---\ntitle: T\n---\nBody\n";
    let input = home.write("same.md", original);
    for output in [input.clone(), home.work().join("./same.md")] {
        let mut same = request(&input);
        same.output = Some(output);
        same.force = true;
        same.to = vec![Format::Docx];
        usage(convert(&home.store(), &same), "same.md is the input file");
    }
    assert_eq!(fs::read_to_string(&input).unwrap(), original);

    let docx = home.write("same.docx", template());
    let mut same = request(&docx);
    same.output = Some(docx.clone());
    same.force = true;
    same.to = vec![Format::Md];
    usage(convert(&home.store(), &same), "is the input file");
    assert_eq!(fs::read(&docx).unwrap(), template());
}

#[test]
fn missing_required_fields_fail_and_write_nothing() {
    let home = Home::new();
    let input = home.write("doc.md", "---\nprofile: corp\n---\nBody\n");
    let mut strict = request(&input);
    strict.allow_missing = false;
    strict.write_back = true;
    strict.values.insert("client".into(), "ACME".into());
    assert!(matches!(
        convert(&home.store(), &strict),
        Err(Error::MissingFields(keys)) if keys == ["title"]
    ));
    assert_eq!(fs::read_dir(home.work()).unwrap().count(), 1);
    assert_eq!(
        fs::read_to_string(&input).unwrap(),
        "---\nprofile: corp\n---\nBody\n"
    );
}

#[test]
fn unsupported_inputs_and_directions_fail() {
    let home = Home::new();
    for name in ["notes.txt", "legacy.doc", "no-extension"] {
        let input = home.write(name, "x");
        assert!(
            matches!(
                convert(&home.store(), &request(&input)),
                Err(Error::Unsupported(_))
            ),
            "{name}"
        );
    }
    let input = home.write("doc.md", "Body\n");
    let mut same = request(&input);
    same.to = vec![Format::Md];
    usage(convert(&home.store(), &same), "doc.md is already Markdown");
    usage(output_paths(&home.store(), &same), "already Markdown");
    let docx = home.write("doc.docx", template());
    let mut same = request(&docx);
    same.to = vec![Format::Docx];
    usage(convert(&home.store(), &same), "is already a Word document");
}

#[test]
fn form_lists_enabled_fields_with_current_values() {
    let home = Home::new();
    let input = home.write(
        "doc.md",
        "---\ntitle: Spec\nversion: \"1.2\"\nprofile: corp\n---\nBody\n",
    );
    let form = form(&home.store(), &input, None, None).unwrap();
    assert_eq!(form.profile, CORP);
    let summary: Vec<_> = form
        .fields
        .iter()
        .map(|f| (f.key.as_str(), f.required, f.value.as_deref()))
        .collect();
    assert_eq!(
        summary,
        [
            ("title", true, Some("Spec")),
            ("version", false, Some("1.2")),
            ("access", false, None)
        ]
    );
    assert_eq!(form.fields[1].format.as_deref(), Some("x.yz"));
    assert_eq!(form.fields[2].default.as_deref(), Some("Internal"));
    assert_eq!(form.fields[2].options, ["Internal", "Public"]);

    let other = formwork_ops::form(&home.store(), &input, Some("default"), None).unwrap();
    assert_eq!((other.profile.as_str(), other.fields.len()), ("default", 0));

    let docx = home.write("doc.docx", template());
    assert!(matches!(
        formwork_ops::form(&home.store(), &docx, None, None),
        Err(Error::Unsupported(_))
    ));
}

#[test]
fn check_file_reports_pitfalls_and_missing_files() {
    let home = Home::new();
    let input = home.write("doc.md", "\n---\ntitle: A\n---\nBody\n");
    let ids: Vec<_> = check_file(&home.store(), &input, None)
        .unwrap()
        .iter()
        .map(|w| w.id)
        .collect();
    assert_eq!(ids, ["FMT-03"]);

    let missing = home.work().join("missing.md");
    match check_file(&home.store(), &missing, None) {
        Err(Error::Io(e)) => assert!(e.to_string().contains("missing.md"), "{e}"),
        other => panic!("expected an I/O error, got {other:?}"),
    }
}

#[test]
fn check_markdown_lints_text_like_check_file() {
    let home = Home::new();
    let ids: Vec<_> =
        formwork_ops::check_markdown(&home.store(), "\n---\ntitle: A\n---\nBody\n", None)
            .unwrap()
            .iter()
            .map(|w| w.id)
            .collect();
    assert_eq!(ids, ["FMT-03"]);
}

/// IMG-01: Markdown text has no folder, so its local images give no warning, while its
/// remote ones do (IMG-08). A file's local images are checked, each one, a repeated
/// warning included.
#[test]
fn img_01_check_markdown_skips_local_images_and_check_file_checks_each() {
    let home = Home::new();
    let not_image = home.write("notes.txt", "text");
    let markdown = format!(
        "Body ![m](missing.png) ![m](missing.png) ![n]({}) ![r](https://example.com/r.png)\n",
        // Forward slashes: a backslash in a Windows path would escape its next character.
        not_image.display().to_string().replace('\\', "/")
    );
    let ids = |warnings: Vec<formwork_core::Warning>| -> Vec<&'static str> {
        warnings
            .iter()
            .map(|w| w.id)
            .filter(|id| *id != "TPL-15")
            .collect()
    };
    let text = formwork_ops::check_markdown(&home.store(), &markdown, None).unwrap();
    assert_eq!(ids(text), ["IMG-08"]);
    let file = home.write("doc.md", &markdown);
    let file = check_file(&home.store(), &file, None).unwrap();
    assert_eq!(ids(file), ["IMG-01", "IMG-01", "IMG-04", "IMG-08"]);
}

/// The warnings `check` gives for `markdown`, as `ID@line`, but those of the test
/// template, which lacks heading styles (TPL-15).
fn checked(home: &Home, markdown: &str) -> Vec<String> {
    formwork_ops::check_markdown(&home.store(), markdown, None)
        .unwrap()
        .iter()
        .filter(|w| w.id != "TPL-15")
        .map(|w| match &w.location {
            Some(formwork_core::warning::Location::Line(line)) => format!("{}@{line}", w.id),
            _ => w.id.to_string(),
        })
        .collect()
}

/// MTH-01: `check` reads formulas as the conversion would, with the switch of the document,
/// else of its profile variant, so a formula written as text gives no MTH-02.
#[test]
fn mth_01_check_follows_the_math_switch_of_the_profile_and_the_document() {
    let home = Home::new();
    let mut profile = common::default_profile();
    profile.id = "plain".into();
    profile.options.math = Some(false);
    home.store()
        .save(&FamilyPackage::single(profile, "en".into(), template()))
        .unwrap();
    // Each tag of the span warns.
    let body = "\n$\\foo{x}$ and <span>b</span>\n";

    // On by default: the refused formula warns, at its line in the file.
    let on = checked(&home, &format!("---\ntitle: A\n---\n{body}"));
    assert_eq!(on, ["MTH-02@5", "HTM-01@5", "HTM-01@5"]);
    // Off by the profile: no MTH-02, and the other warnings keep their lines.
    let by_profile = checked(&home, &format!("\n---\nprofile: plain\n---\n{body}"));
    assert_eq!(by_profile, ["FMT-03@1", "HTM-01@6", "HTM-01@6"]);
    // Off by the front matter.
    let by_document = checked(
        &home,
        &format!("---\nformwork:\n  math: false\n---\n{body}"),
    );
    assert_eq!(by_document, ["HTM-01@6", "HTM-01@6"]);
    // The front matter wins over the profile.
    let back_on = checked(
        &home,
        &format!("---\nprofile: plain\nformwork: {{math: true}}\n---\n{body}"),
    );
    assert_eq!(back_on, ["MTH-02@6", "HTM-01@6", "HTM-01@6"]);
    // A profile that is not installed leaves the choice to the front matter.
    let unknown = checked(&home, &format!("---\nprofile: gone\n---\n{body}"));
    assert_eq!(unknown, ["MTH-02@5", "HTM-01@5", "HTM-01@5"]);
}

#[test]
fn inspect_template_proposes_the_placeholders() {
    let home = Home::new();
    let path = home.write("template.docx", template());
    let proposal = inspect_template(&path).unwrap().value;
    assert!(proposal.id.is_empty());
    let targets: Vec<_> = proposal
        .fields
        .values()
        .filter_map(|f| f.target.as_ref())
        .collect();
    assert!(
        targets.contains(&&Target::Text {
            placeholder: "x.yz".into(),
            occurrence: None
        }),
        "{targets:?}"
    );
}

#[test]
fn bump_version_changes_only_version_date_and_history() {
    let home = Home::new();
    let body = "\nBody  with  spaces\n\n- item\n";
    let original = format!(
        "---\nclient: ACME   # customer\nauthor: [Ann, Bob]\nversion: \"1.09\"  # always quoted\ndate: 2026-01-01\nhistory:\n  - {{ version: \"1.09\", date: 2026-01-01 }}\n# keep me\nprofile: corp\n---\n{body}"
    );
    let input = home.write("doc.md", &original);
    let bump = BumpRequest {
        changes: "Fix typos".into(),
        ..BumpRequest::default()
    };
    let bumped = bump_version(&home.store(), &input, &bump).unwrap();
    assert_eq!(bumped.value, "1.10");
    assert!(bumped.warnings.is_empty());
    let text = fs::read_to_string(&input).unwrap();
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    // Line diff: `version` and `date` change, one history entry is added after the last
    // one, and every other line stays.
    let mut expected: Vec<String> = original.lines().map(str::to_owned).collect();
    expected[3] = "version: \"1.10\"  # always quoted".into();
    expected[4] = format!("date: {today}");
    expected.insert(
        7,
        format!("  - {{ version: \"1.10\", date: {today}, author: Ann, changes: Fix typos }}"),
    );
    assert_eq!(text.lines().collect::<Vec<_>>(), expected);

    // The first version follows the profile format; an explicit author wins.
    let first = home.write("first.md", "---\nprofile: corp\n---\nBody\n");
    let bump = BumpRequest {
        changes: "Creation".into(),
        author: Some("Eve".into()),
        major: false,
    };
    assert_eq!(
        bump_version(&home.store(), &first, &bump).unwrap().value,
        "1.00"
    );
    assert_eq!(
        fs::read_to_string(&first).unwrap(),
        format!(
            "---\nprofile: corp\ndate: {today}\nversion: \"1.00\"\nhistory:\n  - {{ version: \"1.00\", date: {today}, author: Eve, changes: Creation }}\n---\nBody\n"
        )
    );

    // A document with a version needs no profile, even one that is not installed.
    let foreign = home.write("foreign.md", "---\nversion: \"2.0\"\nprofile: gone\n---\n");
    assert_eq!(
        bump_version(&home.store(), &foreign, &bump).unwrap().value,
        "2.1"
    );
    let first_foreign = home.write("first-foreign.md", "---\nprofile: gone\n---\n");
    assert!(matches!(
        bump_version(&home.store(), &first_foreign, &bump),
        Err(Error::ProfileNotFound(id)) if id == "gone"
    ));

    let bad = home.write("bad.md", "---\nversion: v1\n---\n");
    assert!(matches!(
        bump_version(&home.store(), &bad, &bump),
        Err(Error::Version(_))
    ));
    assert_eq!(fs::read_to_string(&bad).unwrap(), "---\nversion: v1\n---\n");
}

/// The history editor rewrites only what changed: an untouched entry keeps its line and
/// comment, an edited one only its changed key, and author and toc their own lines
/// (FMT-09); the form reads them back, with the version from the history (FMT-10).
#[test]
fn edit_document_sets_history_author_and_toc_and_the_form_reads_them() {
    let home = Home::new();
    let original = "---\nprofile: corp\nlang: fr-FR\nauthor: Ann  # lead\nversion: \"1.0\"\nhistory:\n  - { version: \"1.0\", date: 2026-01-02, author: Ann, changes: Draft }  # first\n  - { version: \"1.1\", date: 2026-02-03, changes: Fix }\n---\nBody\n";
    let input = home.write("doc.md", original);

    let read = form(&home.store(), &input, None, None).unwrap();
    assert_eq!(read.author, ["Ann"]);
    assert_eq!((read.toc, read.lang.as_deref()), (None, Some("fr-FR")));
    assert_eq!(read.history.len(), 2);
    let version = read.fields.iter().find(|field| field.key == "version");
    assert_eq!(version.unwrap().value.as_deref(), Some("1.1"));

    let mut history = read.history.clone();
    history[1].changes = Some("Fix typos".into());
    history.push(HistoryEntry {
        version: "1.2".into(),
        date: "2026-03-04".into(),
        author: Some("Bob".into()),
        changes: None,
    });
    let edit = DocumentEdit {
        history: Some(history.clone()),
        author: Some(vec!["Ann".into(), " ".into(), "Bob".into()]),
        toc: Some(true),
        expected: Some(read.hash.clone()),
    };
    let written = edit_document(&input, &edit).unwrap();
    assert!(written.warnings.is_empty(), "{:?}", written.warnings);
    assert_eq!(
        fs::read_to_string(&input).unwrap(),
        "---\nprofile: corp\nlang: fr-FR\nauthor:\n  - Ann\n  - Bob\nversion: \"1.0\"\nhistory:\n  - { version: \"1.0\", date: 2026-01-02, author: Ann, changes: Draft }  # first\n  - { version: \"1.1\", date: 2026-02-03, changes: Fix typos }\n  - { version: \"1.2\", date: 2026-03-04, author: Bob }\ntoc: true\n---\nBody\n"
    );
    let read = form(&home.store(), &input, None, None).unwrap();
    assert_eq!((read.author.len(), read.toc), (2, Some(true)));
    assert_eq!(read.history, history);
    let version = read.fields.iter().find(|field| field.key == "version");
    assert_eq!(version.unwrap().value.as_deref(), Some("1.2"));

    // A key left out stays; no entry removes `history`, one author is a text again.
    let edit = DocumentEdit {
        history: Some(Vec::new()),
        author: Some(vec!["Eve".into()]),
        ..DocumentEdit::default()
    };
    edit_document(&input, &edit).unwrap();
    assert_eq!(
        fs::read_to_string(&input).unwrap(),
        "---\nprofile: corp\nlang: fr-FR\nauthor: Eve\nversion: \"1.0\"\ntoc: true\n---\nBody\n"
    );

    let docx = home.write("doc.docx", template());
    assert!(matches!(
        edit_document(&docx, &DocumentEdit::default()),
        Err(Error::Unsupported(_))
    ));
}

/// A history edited from a reading the file no longer matches is refused, nothing written,
/// so that an entry saved meanwhile by another program is never dropped (ENC-06).
#[test]
fn enc_06_an_edit_from_an_older_reading_is_refused() {
    let home = Home::new();
    let input = home.write("doc.md", "---\nversion: \"1.0\"\n---\nBody\n");
    let opened = form(&home.store(), &input, None, None).unwrap();
    // Another program adds an entry while the editor is open.
    let saved =
        "---\nversion: \"1.0\"\nhistory:\n  - { version: \"1.0\", date: 2026-01-02 }\n---\nBody\n";
    fs::write(&input, saved).unwrap();
    let edit = DocumentEdit {
        history: Some(Vec::new()),
        expected: Some(opened.hash.clone()),
        ..DocumentEdit::default()
    };
    let error = edit_document(&input, &edit).unwrap_err();
    let Error::Usage(text) = &error else {
        panic!("{error:?}");
    };
    assert_eq!(text.key(), "ENC-06.edit-refused");
    assert_eq!(fs::read_to_string(&input).unwrap(), saved);

    // Read again, the edit goes through.
    let reread = form(&home.store(), &input, None, None).unwrap();
    assert_ne!(reread.hash, opened.hash);
    let edit = DocumentEdit {
        expected: Some(reread.hash),
        ..edit
    };
    edit_document(&input, &edit).unwrap();
    assert_eq!(
        fs::read_to_string(&input).unwrap(),
        "---\nversion: \"1.0\"\n---\nBody\n"
    );
}

/// Writers that read the same version take turns: each one that finds the file changed
/// starts again from it.
#[test]
fn enc_06_concurrent_version_bumps_lose_none() {
    let home = Home::new();
    let store = home.store();
    let input = home.write("doc.md", "---\nversion: \"1.00\"\n---\nBody\n");
    let bump = BumpRequest {
        changes: "Edit".into(),
        ..BumpRequest::default()
    };
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| bump_version(&store, &input, &bump).unwrap());
        }
    });
    let text = fs::read_to_string(&input).unwrap();
    assert!(text.contains("version: \"1.04\""), "{text}");
    assert_eq!(text.matches("changes: Edit").count(), 4, "{text}");
}

#[cfg(unix)]
#[test]
fn a_linked_source_is_rewritten_and_stays_a_link() {
    let home = Home::new();
    let real = home.write("real.md", "---\nversion: \"1.00\"\n---\nBody\n");
    let link = home.work().join("link.md");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let bump = BumpRequest::default();
    bump_version(&home.store(), &link, &bump).unwrap();
    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    assert!(fs::read_to_string(&real).unwrap().contains("1.01"));
}

/// A Markdown file that is read-only fails the bump with the reason, in words (ENC-06).
#[test]
fn enc_06_a_read_only_source_fails_the_bump_with_the_reason() {
    let home = Home::new();
    let original = "---\nversion: \"1.00\"\n---\nBody\n";
    let input = home.write("doc.md", original);
    let mut permissions = fs::metadata(&input).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&input, permissions).unwrap();
    if fs::OpenOptions::new().write(true).open(&input).is_ok() {
        // Running as root: permissions do not stop a write.
        return;
    }
    let error = bump_version(&home.store(), &input, &BumpRequest::default()).unwrap_err();
    let Error::Usage(text) = &error else {
        panic!("{error:?}");
    };
    assert_eq!(text.key(), "usage.source-read-only");
    let message = error.to_string();
    assert!(message.contains("ENC-06"), "{message}");
    assert!(!message.contains("os error"), "{message}");
    assert_eq!(fs::read_to_string(&input).unwrap(), original);
}

/// Another program that holds the file without sharing writes (Windows only).
#[cfg(windows)]
#[test]
fn enc_06_a_source_held_by_another_program_fails_the_bump_with_the_reason() {
    use std::os::windows::fs::OpenOptionsExt;
    let home = Home::new();
    let original = "---\nversion: \"1.00\"\n---\nBody\n";
    let input = home.write("doc.md", original);
    // FILE_SHARE_READ only.
    let _holder = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&input)
        .unwrap();
    let error = bump_version(&home.store(), &input, &BumpRequest::default()).unwrap_err();
    assert!(matches!(&error, Error::Usage(text) if text.key() == "usage.source-held"));
    assert!(!error.to_string().contains("os error"), "{error}");
}

/// A guarded write keeps permissions, hard links and, on macOS, extended attributes such
/// as Finder tags (ENC-06).
#[cfg(unix)]
#[test]
fn enc_06_guarded_writes_keep_permissions_hard_links_and_attributes() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let home = Home::new();
    let tag = "formwork-test-tag";
    for (write_back, linked) in [(false, false), (false, true), (true, false), (true, true)] {
        let input = home.write("doc.md", "---\nversion: \"1.00\"\n---\nBody\n");
        let link = home.work().join("link.md");
        let _ = fs::remove_file(&link);
        if linked {
            fs::hard_link(&input, &link).unwrap();
        }
        fs::set_permissions(&input, fs::Permissions::from_mode(0o640)).unwrap();
        let inode = fs::metadata(&input).unwrap().ino();
        #[cfg(target_os = "macos")]
        let tagged = std::process::Command::new("/usr/bin/xattr")
            .args(["-w", "com.apple.metadata:_kMDItemUserTags", tag])
            .arg(&input)
            .status()
            .is_ok_and(|status| status.success());

        if write_back {
            let mut asked = request(&input);
            asked.write_back = true;
            asked.output = Some(home.work().join(format!("out{linked}.docx")));
            asked.values.insert("client".into(), "ACME".into());
            assert!(converted(&home, &asked).value.input_updated);
        } else {
            bump_version(&home.store(), &input, &BumpRequest::default()).unwrap();
        }

        let meta = fs::metadata(&input).unwrap();
        assert_eq!(meta.permissions().mode() & 0o777, 0o640);
        // A file with other names is written in place; any other is replaced atomically.
        assert_eq!(meta.ino() == inode, linked);
        if linked {
            assert_eq!(fs::read(&link).unwrap(), fs::read(&input).unwrap());
        }
        assert_ne!(
            fs::read_to_string(&input).unwrap(),
            "---\nversion: \"1.00\"\n---\nBody\n"
        );
        #[cfg(target_os = "macos")]
        if tagged {
            let shown = std::process::Command::new("/usr/bin/xattr")
                .args(["-p", "com.apple.metadata:_kMDItemUserTags"])
                .arg(&input)
                .output()
                .unwrap();
            assert_eq!(String::from_utf8_lossy(&shown.stdout).trim(), tag);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = tag;
    }
}

#[test]
fn profiles_are_created_exported_and_imported() {
    let home = Home::new();
    let template_path = home.write("Company Template.docx", template());
    let info = FamilyInfo {
        organization: Some(" ACME ".into()),
        kind: Some("Report".into()),
        lang: Some("fr-FR".into()),
    };
    let created = new_profile(
        &home.store(),
        &template_path,
        "company",
        "Company",
        &info,
        false,
    )
    .unwrap();
    let family = &created.value;
    assert_eq!(family.id, "company");
    assert_eq!(family.organization.as_deref(), Some("ACME"));
    assert_eq!(family.kind.as_deref(), Some("Report"));
    assert_eq!(family.default_lang, "fr");
    assert_eq!(
        family.variants["fr"].template.as_deref(),
        Some("templates/fr.docx")
    );
    assert_eq!(&home.store().load("company").unwrap().family, family);

    let mut edited = family.default_profile().unwrap();
    edited.name = "Edited".into();
    let dotx = home.write("company.dotx", template());
    let saved = save_profile(&home.store(), &dotx, edited, &FamilyInfo::default(), true)
        .unwrap()
        .value;
    // Without a language, the template's: the synthetic template states none.
    assert_eq!(saved.default_lang, "und");
    assert_eq!(
        saved.variants["und"].template.as_deref(),
        Some("templates/und.dotx")
    );
    assert_eq!(installed(&home.store(), "company").profile.name, "Edited");

    let out = home.work().join("shared/company.formwork-profile");
    export_profile(&home.store(), "company", &out, false).unwrap();
    already_exists(export_profile(&home.store(), "company", &out, false), &out);
    export_profile(&home.store(), "company", &out, true).unwrap();
    assert!(matches!(
        export_profile(&home.store(), "nope", &home.work().join("x"), false),
        Err(Error::ProfileNotFound(_))
    ));

    let other = Home::new();
    import_profiles(&other.store(), &out, &BTreeMap::new()).unwrap();
    assert_eq!(other.store().load("company").unwrap().family, saved);

    let junk = home.write("junk.formwork-profile", "not a zip");
    assert!(import_profiles(&home.store(), &junk, &BTreeMap::new()).is_err());
}

#[test]
fn a_package_exported_by_2_0_0_imports_and_converts() {
    let home = Home::new();
    let old = home.write("corp.formwork-profile", common::corp_format_1());
    let store = ProfileStore::new(home.root().join("fresh"));
    import_profiles(&store, &old, &BTreeMap::new()).unwrap();
    let imported = store.load(CORP).unwrap().family;
    assert_eq!(imported.id, CORP);
    assert_eq!(imported.variants.keys().collect::<Vec<_>>(), ["und"]);
    // Imported profiles are stored in format 2.
    let stored = fs::read(home.root().join("fresh/corp.formwork-profile")).unwrap();
    assert_eq!(FamilyPackage::from_bytes(&stored).unwrap().family, imported);

    let input = home.write("spec.md", SPEC_FR);
    let out = convert(&store, &request(&input)).unwrap();
    assert_eq!(out.value.output, home.work().join("Spec-V1.0.docx"));
    assert_eq!(
        (out.value.profile.as_str(), out.value.lang.as_str()),
        (CORP, "und")
    );
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
}

#[test]
fn a_format_1_file_in_the_store_converts_and_is_never_rewritten() {
    let home = Home::new();
    let format_1 = common::corp_format_1();
    let path = home.root().join("profiles/corp.formwork-profile");
    fs::write(&path, &format_1).unwrap();
    let input = home.write("spec.md", SPEC_FR);
    let docx = converted(&home, &request(&input)).value.output;
    let back = converted(&home, &request(&docx));
    assert_eq!(back.value.profile, CORP);
    assert_eq!(fs::read(&path).unwrap(), format_1);
}

#[test]
fn wrd_09_a_docx_made_with_a_format_1_profile_reads_back_with_it() {
    let home = Home::new();
    fs::write(
        home.root().join("profiles/corp.formwork-profile"),
        common::corp_format_1(),
    )
    .unwrap();
    let input = home.write("spec.md", SPEC_FR);
    let docx = converted(&home, &request(&input)).value.output;
    // A file made by 2.0.0 records the profile without a variant language.
    let old = common::rewrite_parts(fs::read(&docx).unwrap(), |name, data| {
        Some(if name.starts_with("customXml/item") {
            data.replace(",&quot;lang&quot;:&quot;und&quot;", "")
        } else {
            data
        })
    });
    let reference = formwork_docx::read_metadata(&old)
        .unwrap()
        .unwrap()
        .profile
        .unwrap();
    assert_eq!((reference.id.as_str(), reference.lang), (CORP, None));
    let old_path = home.write("old.docx", old);
    let back = converted(&home, &request(&old_path));
    assert_eq!(back.value.profile, CORP);
    assert!(
        back.warnings.iter().all(|w| w.id != "WRD-09"),
        "{:?}",
        back.warnings
    );
}

#[test]
fn the_variant_is_the_asked_language_then_the_document_one_then_the_default() {
    let home = Home::new();
    install_bilingual(&home);
    let lang_of = |request: &ConvertRequest| converted(&home, request).value.lang;

    // 4. Nothing asked: the default variant.
    let plain = home.write("plain.md", "---\nprofile: duo\n---\nBody\n");
    assert_eq!(lang_of(&request(&plain)), "fr");
    // 2. The front matter `lang`, by primary subtag.
    let english = home.write("english.md", "---\nprofile: duo\nlang: en-GB\n---\nBody\n");
    let mut asked = request(&english);
    asked.output = Some(home.work().join("english.docx"));
    assert_eq!(lang_of(&asked), "en");
    // 1. The caller's language wins over the front matter.
    let mut explicit = request(&english);
    explicit.lang = Some("fr".into());
    explicit.output = Some(home.work().join("explicit.docx"));
    assert_eq!(lang_of(&explicit), "fr");

    // 3. A DOCX: the variant it records, even against its front matter `lang`.
    assert_eq!(lang_of(&request(&home.work().join("explicit.docx"))), "fr");
    let mut back = request(&home.work().join("english.docx"));
    back.output = Some(home.work().join("english-back.md"));
    assert_eq!(lang_of(&back), "en");
    back.lang = Some("fr".into());
    back.output = Some(home.work().join("again.md"));
    assert_eq!(lang_of(&back), "fr");
}

#[test]
fn prf_03_a_language_the_profile_lacks_gives_the_default_variant_and_a_warning() {
    let home = Home::new();
    install_bilingual(&home);
    let german = home.write("german.md", "---\nprofile: duo\nlang: de-DE\n---\nBody\n");
    let out = converted(&home, &request(&german));
    assert_eq!(out.value.lang, "fr");
    assert_eq!(ids(&out), ["PRF-03"]);
    assert!(
        out.warnings[0].message.contains("de-DE"),
        "{:?}",
        out.warnings
    );

    let mut explicit = request(&german);
    explicit.lang = Some("it".into());
    explicit.force = true;
    let out = converted(&home, &explicit);
    assert_eq!((out.value.lang.as_str(), ids(&out)), ("fr", vec!["PRF-03"]));

    // A profile with one variant has no choice: the document's language does not warn,
    // an explicit one does.
    let single = home.write(
        "single.md",
        "---\nprofile: corp\nlang: de\ntitle: T\n---\nBody\n",
    );
    let out = converted(&home, &request(&single));
    assert!(!ids(&out).contains(&"PRF-03"), "{:?}", ids(&out));
    let mut explicit = request(&single);
    explicit.lang = Some("de".into());
    explicit.force = true;
    assert!(ids(&converted(&home, &explicit)).contains(&"PRF-03"));
}

#[test]
fn list_profiles_filters_by_organization_kind_and_language() {
    let home = Home::new();
    install_bilingual(&home);
    let ids_of = |filter: ProfileFilter| -> Vec<String> {
        list_profiles(&home.store(), &filter)
            .unwrap()
            .value
            .into_iter()
            .map(|family| family.id)
            .collect()
    };
    assert_eq!(ids_of(ProfileFilter::default()), [CORP, "default", "duo"]);
    let acme = ProfileFilter {
        organization: Some("acme".into()),
        ..ProfileFilter::default()
    };
    assert_eq!(ids_of(acme), ["duo"]);
    let memo = ProfileFilter {
        kind: Some("Memo".into()),
        ..ProfileFilter::default()
    };
    assert!(ids_of(memo).is_empty());
    let english = ProfileFilter {
        lang: Some("en-US".into()),
        ..ProfileFilter::default()
    };
    assert_eq!(ids_of(english), [CORP, "default", "duo"]);
    let french = ProfileFilter {
        lang: Some("fr".into()),
        ..ProfileFilter::default()
    };
    assert_eq!(ids_of(french), ["duo"]);
}

#[test]
fn installed_profiles_are_replaced_only_with_force() {
    let home = Home::new();
    let template_path = home.write("template.docx", template());
    let store = home.store();
    let none = FamilyInfo::default();
    let exists = |result: Result<_, Error>| {
        assert!(
            matches!(&result, Err(Error::ProfileExists(id)) if id == CORP),
            "{result:?}"
        );
    };
    exists(new_profile(&store, &template_path, CORP, "New", &none, false).map(|_| ()));
    let corp = installed(&store, CORP).profile;
    exists(save_profile(&store, &template_path, corp.clone(), &none, false).map(|_| ()));
    let out = home.work().join("corp.formwork-profile");
    export_profile(&store, CORP, &out, false).unwrap();
    // Importing an installed id writes nothing without a choice.
    let none_chosen = import_profiles(&store, &out, &BTreeMap::new()).unwrap();
    assert_eq!(none_chosen.value[0].outcome, ImportOutcome::Conflict);
    assert_eq!(store.load(CORP).unwrap().family.name, "Corporate");

    new_profile(&store, &template_path, CORP, "New", &none, true).unwrap();
    assert_eq!(store.load(CORP).unwrap().family.name, "New");
    let replace = BTreeMap::from([(CORP.to_string(), ImportChoice::Replace)]);
    import_profiles(&store, &out, &replace).unwrap();
    assert_eq!(store.load(CORP).unwrap().family.name, "Corporate");

    // The built-in default is not installed: a first `default` needs no force.
    let fresh = ProfileStore::new(home.root().join("fresh"));
    new_profile(&fresh, &template_path, "default", "Mine", &none, false).unwrap();
    assert_eq!(fresh.load("default").unwrap().family.name, "Mine");
}

#[test]
fn wrd_09_a_plain_docx_converts_with_the_built_in_default() {
    let home = Home::new();
    let input = home.write("plain.docx", plain_docx());
    // An empty store: the built-in default, whose body start is a marker.
    let store = ProfileStore::new(home.root().join("empty"));
    let out = convert(&store, &request(&input)).unwrap();
    assert_eq!(out.value.profile, "default");
    assert_eq!(out.value.lang, "en");
    let markdown = fs::read_to_string(&out.value.output).unwrap();
    assert_eq!(markdown, "Plain text.\n");
    let wrd_09: Vec<_> = out.warnings.iter().filter(|w| w.id == "WRD-09").collect();
    assert_eq!(wrd_09.len(), 1, "{:?}", out.warnings);
    assert!(
        !wrd_09[0].message.contains("template"),
        "{}",
        wrd_09[0].message
    );
}

#[test]
fn explicit_values_and_the_first_heading_come_back_from_the_docx() {
    let home = Home::new();
    let input = home.write(
        "doc.md",
        "---\ntitle: Old\nversion: \"1.0\"\nprofile: corp\n---\n\nBody\n",
    );
    let mut there = request(&input);
    there.values.insert("title".into(), "New".into());
    there.values.insert("client".into(), "ACME".into());
    let docx = converted(&home, &there).value.output;
    // Without `write_back`, the input keeps its values.
    assert!(fs::read_to_string(&input).unwrap().contains("title: Old"));
    let back = converted(&home, &request(&docx)).value.output;
    let markdown = fs::read_to_string(back).unwrap();
    assert!(markdown.starts_with("---\ntitle: New\n"), "{markdown}");
    assert!(markdown.contains("client: ACME\n"), "{markdown}");

    // `first_h1` unset means `title`: the heading becomes the title, and comes back as the
    // heading, with no `title:` key (HDG-05).
    let input = home.write(
        "heading.md",
        "---\nprofile: corp\n---\n# From heading\n\nBody\n",
    );
    let mut there = request(&input);
    there.output = Some(home.work().join("from-heading.docx"));
    let docx = converted(&home, &there).value.output;
    let back = converted(&home, &request(&docx)).value.output;
    let markdown = fs::read_to_string(back).unwrap();
    assert_eq!(
        markdown,
        "---\nprofile: corp\n---\n\n# From heading\n\nBody\n"
    );
}

#[test]
fn tpl_41_several_values_of_a_reserved_key_survive_a_write_back() {
    let home = Home::new();
    let mut profile = common::corp_profile();
    let access = profile.fields.get_mut("access").unwrap();
    (access.source, access.multiple) = (Some("status".into()), true);
    let date = Field {
        target: Some(Target::Property("Dates".into())),
        multiple: true,
        ..Field::default()
    };
    profile.fields.insert("date".into(), date);
    let package = FamilyPackage::single(profile, "en".into(), template());
    home.store().save(&package).unwrap();
    let original = "---\ntitle: Spec\nversion: \"1.0\"\nprofile: corp\n---\n\nBody\n";
    let input = home.write("doc.md", original);

    // A key that holds one value refuses two, before anything is written.
    let mut refused = request(&input);
    refused.write_back = true;
    refused
        .values
        .insert("date".into(), "2026-01-02\n2026-03-04".into());
    let error = convert(&home.store(), &refused).unwrap_err();
    assert!(error.to_string().contains("`date`"), "{error}");
    assert_eq!(fs::read_to_string(&input).unwrap(), original);
    assert_eq!(fs::read_dir(home.work()).unwrap().count(), 1);

    // As `--set status=Alpha --set status=Bravo` gives them.
    let mut with = request(&input);
    with.write_back = true;
    with.values.insert("access".into(), "Alpha\nBravo".into());
    converted(&home, &with);
    let written = fs::read_to_string(&input).unwrap();
    assert!(written.contains("status: \"Alpha\\nBravo\"\n"), "{written}");

    // The next conversion still shows two lines.
    let mut again = request(&input);
    again.output = Some(home.work().join("again.docx"));
    let docx = converted(&home, &again).value.output;
    let mut archive = zip::ZipArchive::new(fs::File::open(&docx).unwrap()).unwrap();
    let mut document = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("word/document.xml").unwrap(),
        &mut document,
    )
    .unwrap();
    assert!(
        document.contains(r#"Alpha</w:t><w:br/><w:t xml:space="preserve">Bravo"#),
        "{document}"
    );
}

/// An empty explicit value removes a key no field reads, but not one that a field of
/// another variant of the same profile reads.
#[test]
fn an_empty_value_keeps_a_key_that_another_variant_reads() {
    let home = Home::new();
    let mut package = FamilyPackage::single(common::corp_profile(), "en".into(), template());
    let mut french = package.family.variants["en"].clone();
    let reference = Field {
        target: Some(Target::Property("Reference".into())),
        ..Field::default()
    };
    french.fields.insert("reference".into(), reference);
    package.family.variants.insert("fr".into(), french);
    home.store().save(&package).unwrap();
    let input = home.write(
        "doc.md",
        "---\ntitle: Spec\nprofile: corp\nreference: R-1\nnote: Draft\n---\n\nBody\n",
    );

    // The English variant, chosen here, has no field `reference`; only French reads it.
    let mut asked = request(&input);
    asked.write_back = true;
    asked.values.insert("reference".into(), String::new());
    asked.values.insert("note".into(), String::new());
    let output = converted(&home, &asked);
    // Only the kept key warns, naming it.
    let kept: Vec<_> = output
        .warnings
        .iter()
        .filter(|w| w.id == "FMT-06")
        .collect();
    assert_eq!(kept.len(), 1, "{:#?}", output.warnings);
    assert_eq!(kept[0].text.key(), "FMT-06.other-variant-key");
    assert_eq!(kept[0].text.arg("key"), Some("reference"));
    let written = fs::read_to_string(&input).unwrap();
    assert!(written.contains("reference: R-1\n"), "{written}");
    assert!(!written.contains("note:"), "{written}");
}

/// Word saves a line break in a property as `\r\n`: an untouched value of several lines
/// reads back as written, without a WRD-11 warning and without a `\r` (TPL-41).
#[test]
fn wrd_11_line_endings_word_saves_in_properties_read_back_unchanged() {
    let home = Home::new();
    let mut profile = common::corp_profile();
    let access = profile.fields.get_mut("access").unwrap();
    (access.source, access.multiple) = (Some("status".into()), true);
    // The core property of `status` without `multiple`, as `inspect` names it.
    for (key, source, property, multiple) in [
        ("status-2", "status", "Status", false),
        ("related", "related", "Related", true),
    ] {
        let field = Field {
            source: Some(source.into()),
            target: Some(Target::Property(property.into())),
            multiple,
            ..Field::default()
        };
        profile.fields.insert(key.into(), field);
    }
    let package = FamilyPackage::single(profile, "en".into(), template());
    home.store().save(&package).unwrap();
    let input = home.write(
        "doc.md",
        "---\ntitle: Spec\nversion: \"1.0\"\nprofile: corp\nstatus: \"Alpha\\nBravo\"\nrelated: [A, B]\n---\n\nBody\n",
    );
    let docx = converted(&home, &request(&input)).value.output;
    let saved = common::rewrite_parts(fs::read(&docx).unwrap(), |name, xml| {
        Some(match name {
            "docProps/core.xml" | "docProps/custom.xml" => {
                assert!(
                    xml.contains("Alpha\nBravo") || xml.contains("A\nB"),
                    "{xml}"
                );
                xml.replace("Alpha\nBravo", "Alpha\r\nBravo")
                    .replace("A\nB", "A\rB")
            }
            _ => xml,
        })
    });
    let saved_path = home.work().join("saved.docx");
    fs::write(&saved_path, saved).unwrap();
    let back = converted(&home, &request(&saved_path));
    assert!(!ids(&back).contains(&"WRD-11"), "{:?}", back.warnings);
    let markdown = fs::read_to_string(back.value.output).unwrap();
    assert!(!markdown.contains('\r'), "{markdown:?}");
    assert!(
        markdown.contains("status: \"Alpha\\nBravo\"\n"),
        "{markdown}"
    );
    assert!(markdown.contains("related: [A, B]\n"), "{markdown}");
}

/// The form shows the title the leading heading gives. Converting without values, as the
/// app does when the form is left as shown, leaves the Markdown as it is and names the
/// output, and the title comes back as the heading. A title typed in the form wins
/// (HDG-05).
#[test]
fn hdg_05_the_form_shows_the_heading_title_and_converting_changes_nothing() {
    let home = Home::new();
    let source = "---\nversion: \"1.2\"\nprofile: corp\n---\n\n# From *heading*\n\nBody\n";
    let input = home.write("doc.md", source);
    let form = form(&home.store(), &input, None, None).unwrap();
    assert_eq!(form.fields[0].key, "title");
    assert_eq!(form.fields[0].value.as_deref(), Some("From heading"));

    let mut sent = request(&input);
    sent.write_back = true;
    let out = converted(&home, &sent);
    assert!(!out.value.input_updated);
    assert_eq!(fs::read_to_string(&input).unwrap(), source);
    assert_eq!(out.value.output, home.work().join("From_heading-V1.2.docx"));
    let back = converted(&home, &request(&out.value.output)).value.output;
    assert_eq!(fs::read_to_string(back).unwrap(), source);

    let mut typed = sent.clone();
    typed.values.insert("title".into(), "Typed".into());
    let out = converted(&home, &typed);
    assert!(out.value.input_updated);
    assert_eq!(out.value.output, home.work().join("Typed-V1.2.docx"));
    let written = fs::read_to_string(&input).unwrap();
    assert!(written.contains("title: Typed\n"), "{written}");
}

/// The form shows the version the cover shows, the highest `history` version. An explicit
/// value equal to it is still written back: the user typed it (FMT-10).
#[test]
fn fmt_10_the_form_shows_the_cover_version_and_a_value_set_to_it_is_written_back() {
    let home = Home::new();
    let source = "---\ntitle: Spec\nversion: \"1.1\"\nprofile: corp\nhistory:\n  - { version: \"1.2\", date: 2026-11-04 }\n---\n\nBody\n";
    let input = home.write("doc.md", source);
    let form = form(&home.store(), &input, None, None).unwrap();
    let version = form.fields.iter().find(|f| f.key == "version").unwrap();
    assert_eq!(version.value.as_deref(), Some("1.2"));

    let mut sent = request(&input);
    sent.write_back = true;
    let out = converted(&home, &sent);
    assert!(!out.value.input_updated);
    assert_eq!(fs::read_to_string(&input).unwrap(), source);
    assert_eq!(out.value.output, home.work().join("Spec-V1.2.docx"));
    assert!(
        out.warnings.iter().any(|w| w.id == "FMT-10"),
        "{:?}",
        out.warnings
    );

    sent.values.insert("version".into(), "1.2".into());
    sent.force = true;
    let out = converted(&home, &sent);
    assert!(out.value.input_updated);
    assert_eq!(
        fs::read_to_string(&input).unwrap(),
        source.replace("\"1.1\"", "\"1.2\"")
    );
    assert!(!ids(&out).contains(&"FMT-10"), "{:?}", out.warnings);
}

#[test]
fn output_paths_are_the_paths_convert_writes() {
    let home = Home::new();
    let input = home.write("spec.md", "---\ntitle: Spec\nprofile: corp\n---\nBody\n");
    let mut there = request(&input);
    there.values.insert("version".into(), "2.0".into());
    let planned = output_paths(&home.store(), &there).unwrap();
    assert_eq!(planned, [home.work().join("Spec-V2.0.docx")]);
    assert!(!planned[0].exists());
    assert_eq!(converted(&home, &there).value.output, planned[0]);

    let back = request(&planned[0]);
    let planned = output_paths(&home.store(), &back).unwrap();
    assert_eq!(planned, [home.work().join("Spec-V2.0.md")]);
    assert_eq!(converted(&home, &back).value.output, planned[0]);
}

#[test]
fn output_paths_list_the_document_then_the_pdf_for_every_format_choice() {
    let home = Home::new();
    let markdown = home.write(
        "spec.md",
        "---\ntitle: Spec\nversion: \"1.2\"\nprofile: corp\n---\nBody\n",
    );
    let word = home.write("report.docx", plain_docx());
    let (docx, md, pdf) = (Format::Docx, Format::Md, Format::Pdf);
    // The input, the formats asked for, the output named, and the files expected.
    type Case<'a> = (&'a Path, Vec<Format>, Option<&'a str>, &'a [&'a str]);
    let cases: [Case; 16] = [
        (&markdown, vec![], None, &["Spec-V1.2.docx"]),
        (&markdown, vec![docx], None, &["Spec-V1.2.docx"]),
        (&markdown, vec![pdf], None, &["Spec-V1.2.pdf"]),
        (
            &markdown,
            vec![pdf, docx],
            None,
            &["Spec-V1.2.docx", "Spec-V1.2.pdf"],
        ),
        (&markdown, vec![], Some("out/a.docx"), &["out/a.docx"]),
        (&markdown, vec![docx], Some("out/a.docx"), &["out/a.docx"]),
        (&markdown, vec![pdf], Some("out/a.pdf"), &["out/a.pdf"]),
        (
            &markdown,
            vec![docx, pdf],
            Some("out/a.docx"),
            &["out/a.docx", "out/a.pdf"],
        ),
        (&word, vec![], None, &["report.md"]),
        (&word, vec![md], None, &["report.md"]),
        (&word, vec![pdf], None, &["report.pdf"]),
        (&word, vec![pdf, md], None, &["report.md", "report.pdf"]),
        (&word, vec![], Some("out/b.md"), &["out/b.md"]),
        (&word, vec![md], Some("out/b.md"), &["out/b.md"]),
        (&word, vec![pdf], Some("out/b.pdf"), &["out/b.pdf"]),
        (
            &word,
            vec![md, pdf],
            Some("out/b.md"),
            &["out/b.md", "out/b.pdf"],
        ),
    ];
    for (input, to, output, expected) in cases {
        let mut asked = request(input);
        asked.to = to.clone();
        asked.output = output.map(|name| home.work().join(name));
        let expected: Vec<_> = expected.iter().map(|name| home.work().join(name)).collect();
        assert_eq!(
            output_paths(&home.store(), &asked).unwrap(),
            expected,
            "{input:?} {to:?} {output:?}"
        );
    }
}

#[test]
fn output_dir_moves_the_default_outputs_and_keeps_their_names_and_warnings() {
    let home = Home::new();
    let store = home.store();
    let folder = home.root().join("chosen");
    let markdown = home.write(
        "spec.md",
        "---\ntitle: Spec\nversion: \"1.2\"\nprofile: corp\n---\nBody\n",
    );
    let mut asked = request(&markdown);
    asked.to = vec![Format::Docx, Format::Pdf];
    asked.output_dir = Some(folder.clone());
    assert_eq!(
        output_paths(&store, &asked).unwrap(),
        [folder.join("Spec-V1.2.docx"), folder.join("Spec-V1.2.pdf")]
    );

    // A pattern key without a value names the file after the input, and says so (PRF-02).
    let unversioned = home.write("draft.md", "---\ntitle: Draft\nprofile: corp\n---\nBody\n");
    let mut asked = request(&unversioned);
    asked.output_dir = Some(folder.clone());
    let out = converted(&home, &asked);
    assert_eq!(out.value.output, folder.join("draft.docx"));
    assert!(ids(&out).contains(&"PRF-02"), "{:?}", ids(&out));

    let word = home.write("report.docx", plain_docx());
    let mut asked = request(&word);
    asked.output_dir = Some(folder.clone());
    assert_eq!(
        converted(&home, &asked).value.output,
        folder.join("report.md")
    );

    // `output` wins.
    asked.output = Some(home.work().join("named.md"));
    assert_eq!(
        output_paths(&store, &asked).unwrap(),
        [home.work().join("named.md")]
    );
    assert_eq!(
        converted(&home, &asked).value.output,
        home.work().join("named.md")
    );
}

#[test]
fn document_profile_is_the_profile_the_document_names() {
    let home = Home::new();
    let named = home.write("named.md", "---\nprofile: corp\n---\nBody\n");
    assert_eq!(document_profile(&named).unwrap().as_deref(), Some(CORP));
    let unnamed = home.write("unnamed.md", "---\ntitle: Notes\n---\nBody\n");
    assert_eq!(document_profile(&unnamed).unwrap(), None);
    // Not installed: still the name the document gives, without falling back.
    let elsewhere = home.write("elsewhere.md", "---\nprofile: gone\n---\nBody\n");
    assert_eq!(
        document_profile(&elsewhere).unwrap().as_deref(),
        Some("gone")
    );

    let mut to_word = request(&named);
    to_word.values.insert("title".into(), "Named".into());
    let docx = converted(&home, &to_word).value.output;
    assert_eq!(document_profile(&docx).unwrap().as_deref(), Some(CORP));
    let plain = home.write("plain.docx", plain_docx());
    assert_eq!(document_profile(&plain).unwrap(), None);

    let text = home.write("notes.txt", "text");
    assert!(matches!(
        document_profile(&text),
        Err(Error::Unsupported(_))
    ));
}

#[test]
fn document_choice_tells_the_theme_and_the_pdf_source_the_front_matter_asks_for() {
    let home = Home::new();
    let themed = home.write(
        "themed.md",
        "---\nprofile: corp\nformwork:\n  theme: report\n  pdf: theme\n---\nBody\n",
    );
    let choice = document_choice(&themed).unwrap();
    assert_eq!(choice.profile.as_deref(), Some(CORP));
    assert_eq!(choice.theme.as_deref(), Some("report"));
    assert_eq!(choice.pdf, Some(Part::Theme));
    let word = home.write("word.md", "---\nformwork:\n  pdf: word\n---\nBody\n");
    assert_eq!(document_choice(&word).unwrap().pdf, Some(Part::Word));
    let office = home.write(
        "office.md",
        "---\nformwork:\n  pdf_engine: libreoffice\n---\nBody\n",
    );
    let office = document_choice(&office).unwrap();
    assert_eq!(office.pdf, Some(Part::Word));
    assert_eq!(office.pdf_engine, Some(PdfEngine::Libreoffice));
    let plain = home.write("plain.md", "Body\n");
    assert_eq!(document_choice(&plain).unwrap(), DocumentChoice::default());
}

#[test]
fn remove_profile_deletes_installed_profiles_and_brings_back_the_built_in_default() {
    let home = Home::new();
    let store = home.store();
    remove_profile(&store, CORP).unwrap();
    assert!(matches!(store.load(CORP), Err(Error::ProfileNotFound(_))));
    assert!(matches!(
        remove_profile(&store, CORP),
        Err(Error::ProfileNotFound(id)) if id == CORP
    ));

    // The installed `default` goes; the built-in one is back, and cannot be removed.
    let installed_default = installed(&store, "default").template;
    remove_profile(&store, "default").unwrap();
    let built_in = installed(&store, "default");
    assert_ne!(built_in.template, installed_default);
    assert_eq!(built_in.profile.name, "Default");
    usage(remove_profile(&store, "default"), "built-in");
    assert!(
        store
            .list()
            .unwrap()
            .value
            .iter()
            .any(|p| p.id == "default")
    );
}

#[test]
fn profile_names_come_from_the_option_then_the_built_in_id_then_the_file() {
    assert_eq!(profile_name("corp", Some("Mine".into()), "Report"), "Mine");
    assert_eq!(profile_name("corp", None, "Report"), "Report");
    // Replacing the built-in default keeps its name.
    assert_eq!(profile_name("default", None, "Report"), "Default");
    assert_eq!(
        profile_name("default", Some("Mine".into()), "Report"),
        "Mine"
    );
}

#[test]
fn tpl_15_a_template_without_styles_is_installed_with_a_styles_part() {
    let home = Home::new();
    let path = home.write("bare.docx", template_without_styles());
    let none = FamilyInfo::default();
    let created = new_profile(&home.store(), &path, "bare", "Bare", &none, false).unwrap();
    assert!(created.warnings.iter().any(|w| w.id == "TPL-15"));
    let stored = installed(&home.store(), "bare").template.unwrap();
    let archive = zip::ZipArchive::new(std::io::Cursor::new(stored)).unwrap();
    assert!(
        archive
            .file_names()
            .any(|name| name.is_ok_and(|n| n == "word/styles.xml"))
    );
    // The stored template has its styles: converting adds no warning for the part.
    let input = home.write("doc.md", "---\ntitle: T\nprofile: bare\n---\n\n# Hi\n");
    let output = converted(&home, &request(&input));
    assert!(
        output
            .warnings
            .iter()
            .all(|w| !w.message.contains("styles part"))
    );
}

#[test]
fn tpl_15_save_profile_adds_the_styles_part_of_a_bare_template() {
    let home = Home::new();
    let none = FamilyInfo::default();
    let path = home.write("bare.docx", template_without_styles());
    let proposal = inspect_template(&path).unwrap().value;
    let profile = Profile {
        id: "bare".into(),
        name: "Bare".into(),
        ..proposal
    };
    let saved = save_profile(&home.store(), &path, profile, &none, false).unwrap();
    assert!(saved.warnings.iter().any(|w| w.id == "TPL-15"));
    let stored = installed(&home.store(), "bare").template.unwrap();
    let archive = zip::ZipArchive::new(std::io::Cursor::new(stored)).unwrap();
    assert!(
        archive
            .file_names()
            .any(|name| name.is_ok_and(|n| n == "word/styles.xml"))
    );

    // A template that has its styles raises no warning.
    let plain = home.write("plain.docx", template());
    let profile = Profile {
        id: "plain".into(),
        name: "Plain".into(),
        ..inspect_template(&plain).unwrap().value
    };
    assert!(
        save_profile(&home.store(), &plain, profile, &none, false)
            .unwrap()
            .warnings
            .is_empty()
    );
}

#[test]
fn tpl_09_a_template_with_a_heading_but_no_marker_or_toc_starts_its_body_there() {
    let home = Home::new();
    let path = home.write("headed.docx", template_with_first_heading());
    let none = FamilyInfo::default();
    let created = new_profile(&home.store(), &path, "headed", "Headed", &none, false).unwrap();
    let profile = created.value.default_profile().unwrap();
    assert_eq!(profile.body.start, BodyStart::FirstHeading);
    let input = home.write("doc.md", "---\ntitle: T\nprofile: headed\n---\n\n## Hi\n");
    let output = converted(&home, &request(&input));
    let docx = fs::read(&output.value.output).unwrap();
    let mut document = String::new();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(docx)).unwrap();
    std::io::Read::read_to_string(
        &mut archive.by_name("word/document.xml").unwrap(),
        &mut document,
    )
    .unwrap();
    assert!(document.contains("Cover line") && document.contains("Hi"));
    assert!(!document.contains("Sample"));
}

#[test]
fn a_dotx_template_gives_a_document_and_stays_as_given() {
    let home = Home::new();
    let store = home.store();
    let given = dotx_template();
    let dotx = home.write("company.dotx", &given);
    let none = FamilyInfo::default();
    new_profile(&store, &dotx, "company", "Company", &none, false).unwrap();
    let variant = installed(&store, "company");
    let stored = variant.template.as_deref().unwrap();
    // The profile keeps the file as given as its original (D2), a template still.
    let package = store.load("company").unwrap();
    assert_eq!(
        package.unknown_files.values().collect::<Vec<_>>(),
        [&given],
        "the original is the file as given"
    );
    assert_eq!(main_content_type(stored), TEMPLATE_MAIN);

    // A conversion declares the output a document, or Word refuses it (WRD-10).
    let input = home.write(
        "doc.md",
        "---\ntitle: Spec\nprofile: company\n---\n\nBody text\n",
    );
    let mut to_docx = request(&input);
    to_docx.output = Some(home.work().join("doc.docx"));
    converted(&home, &to_docx);
    let output = fs::read(home.work().join("doc.docx")).unwrap();
    assert_eq!(main_content_type(&output), DOCUMENT_MAIN);

    // The preview sample goes through the same call as `render_preview`.
    let sample = formwork_docx::markdown_to_docx(
        "---\ntitle: Sample\n---\n\nText\n",
        &home.work(),
        &variant,
        &[],
        true,
        None,
        &formwork_core::diagram::NoRenderer,
    )
    .unwrap();
    assert_eq!(main_content_type(&sample.value), DOCUMENT_MAIN);

    let mut back = request(&home.work().join("doc.docx"));
    back.output = Some(home.work().join("back.md"));
    converted(&home, &back);
    let markdown = fs::read_to_string(home.work().join("back.md")).unwrap();
    assert!(markdown.contains("title: Spec") && markdown.contains("Body text"));
    let kept = installed(&store, "company").template.unwrap();
    assert_eq!(main_content_type(&kept), TEMPLATE_MAIN);
}

#[test]
fn save_mapping_keeps_the_template_and_what_the_edit_leaves_out() {
    let home = Home::new();
    let store = home.store();
    let template_path = home.write("company.dotx", template());
    let none = FamilyInfo::default();
    let created = new_profile(&store, &template_path, "company", "Company", &none, false)
        .unwrap()
        .value;
    let mut created = created.default_profile().unwrap();
    created.options.date_format = Some("dd/MM/yyyy".into());
    save_profile(&store, &template_path, created.clone(), &none, true).unwrap();
    let before = installed(&store, "company");

    let mut edited = store.load("company").unwrap().family;
    edited.name = "Edited".into();
    let variant = edited.variants.get_mut("und").unwrap();
    variant.template = Some("ignored.docx".into());
    variant.fields.shift_remove("title");
    let saved = save_mapping(&store, "company", Mapping::Family(edited.clone()), None)
        .unwrap()
        .value;

    assert_eq!(
        saved.variants["und"].template.as_deref(),
        Some("templates/und.dotx")
    );
    let after = installed(&store, "company");
    assert_eq!(after.template, before.template);
    assert_eq!(after.profile.name, "Edited");
    assert_eq!(after.profile.options, created.options);
    assert_eq!(after.profile.body, created.body);
    assert_eq!(after.profile.version_table, created.version_table);
    assert_eq!(after.profile.styles, created.styles);
    assert!(!after.profile.fields.contains_key("title"));

    let mapping = || Mapping::Family(edited.clone());
    assert!(matches!(
        save_mapping(&store, "nope", mapping(), None),
        Err(Error::ProfileNotFound(_))
    ));
    let variant = Mapping::Variant(edited.variants["und"].clone().into());
    assert!(matches!(
        save_mapping(&store, "company", variant, Some("de")),
        Err(Error::Profile(_))
    ));
}

#[test]
fn save_mapping_installs_the_built_in_default_on_its_first_edit() {
    let store = ProfileStore::new(Home::new().root().join("fresh"));
    let mut default = store.load("default").unwrap().family;
    default.output_name = Some("{title}".into());
    save_mapping(&store, "default", Mapping::Family(default), None).unwrap();
    assert!(store.is_installed("default").unwrap());
    assert_eq!(
        installed(&store, "default").profile.output_name.as_deref(),
        Some("{title}")
    );
}

#[test]
fn invalid_fields_are_refused_and_nothing_is_saved() {
    let home = Home::new();
    let store = home.store();
    let corp = installed(&store, CORP).profile;

    let mut empty_key = corp.clone();
    let title = empty_key.fields["title"].clone();
    empty_key.fields.insert(" ".into(), title);
    let mut no_target = corp.clone();
    no_target.fields.get_mut("title").unwrap().target = None;

    for bad in [empty_key, no_target] {
        let mut family = store.load(CORP).unwrap().family;
        family.set_profile("en", bad.clone());
        let mapping = Mapping::Family(family);
        let result = save_mapping(&store, CORP, mapping, None);
        assert!(matches!(result, Err(Error::Profile(_))), "{result:?}");
        let path = home.write("t.docx", template());
        let result = save_profile(&store, &path, bad, &FamilyInfo::default(), true);
        assert!(matches!(result, Err(Error::Profile(_))), "{result:?}");
    }
    assert_eq!(installed(&store, CORP).profile, corp);
}

#[test]
fn a_template_is_exported_unless_the_file_exists() {
    let home = Home::new();
    let store = home.store();
    let out = home.work().join("shared/corp.docx");
    export_template(&store, CORP, None, &out, false).unwrap();
    assert_eq!(
        Some(fs::read(&out).unwrap()),
        installed(&store, CORP).template
    );

    already_exists(export_template(&store, CORP, None, &out, false), &out);
    fs::write(&out, "old").unwrap();
    export_template(&store, CORP, None, &out, true).unwrap();
    assert_ne!(fs::read(&out).unwrap(), b"old");
    assert!(matches!(
        export_template(&store, "nope", None, &home.work().join("x.docx"), false),
        Err(Error::ProfileNotFound(_))
    ));
}

#[test]
fn a_blank_profile_is_saved_in_the_chosen_language_or_not_at_all() {
    let home = Home::new();
    let store = home.store();
    let blank = formwork_core::family::built_in_default().unwrap().family;
    let mut family = blank.clone();
    family.id = "memo".into();
    let variant = family.variants.shift_remove(&blank.default_lang).unwrap();
    family.variants.insert("fr".into(), variant);

    // A default language without its variant fails before anything is written.
    let error = save_blank_profile(&store, family.clone(), false).unwrap_err();
    assert!(matches!(error, Error::Profile(_)), "{error}");
    assert!(!store.is_installed("memo").unwrap());

    family.default_lang = "fr".into();
    let saved = save_blank_profile(&store, family.clone(), false).unwrap();
    assert_eq!(saved.variants.keys().collect::<Vec<_>>(), ["fr"]);
    let installed = store.load("memo").unwrap();
    let built_in = formwork_core::family::built_in_default().unwrap();
    assert_eq!(installed.templates, built_in.templates);
    let template = installed.family.variants["fr"].template.as_ref().unwrap();
    assert!(installed.templates.contains_key(template));

    // An installed id is replaced only with `force`.
    family.name = "Other".into();
    assert!(matches!(
        save_blank_profile(&store, family.clone(), false),
        Err(Error::ProfileExists(id)) if id == "memo"
    ));
    save_blank_profile(&store, family.clone(), true).unwrap();
    assert_eq!(store.load("memo").unwrap().family.name, "Other");

    // The built-in `default` can be replaced by an installed one, which keeps its name.
    let fresh = ProfileStore::new(home.root().join("fresh"));
    family.id = "default".into();
    family.name = profile_name("default", None, "default");
    assert!(!fresh.is_installed("default").unwrap());
    let replaced = save_blank_profile(&fresh, family, false).unwrap();
    assert_eq!(replaced.name, "Default");
    assert!(fresh.is_installed("default").unwrap());
}

#[test]
fn a_blank_profile_does_not_take_the_previews_of_the_built_in() {
    let home = Home::new();
    let store = home.store();
    let mut family = formwork_core::family::built_in_default().unwrap().family;
    family.id = "memo".into();
    save_blank_profile(&store, family, false).unwrap();
    assert!(store.load("memo").unwrap().previews.is_empty());
}

#[test]
fn tpl_14_styles_in_another_proofing_language_warn_at_inspect_new_and_check() {
    let home = Home::new();
    let store = home.store();
    // A French template whose `Heading 2` proofs in English.
    let french = common::rewrite_parts(template(), |name, data| {
        Some(match name {
            "word/styles.xml" => data.replacen(
                "<w:style ",
                r#"<w:docDefaults><w:rPrDefault><w:rPr><w:lang w:val="fr-FR"/></w:rPr></w:rPrDefault></w:docDefaults><w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:rPr><w:lang w:val="en-US"/></w:rPr></w:style><w:style "#,
                1,
            ),
            _ => data,
        })
    });
    let french = home.write("french.docx", french);
    let named = |warnings: &[formwork_core::Warning]| {
        let found: Vec<_> = warnings.iter().filter(|w| w.id == "TPL-14").collect();
        assert_eq!(found.len(), 1, "{warnings:#?}");
        found[0].text.arg("styles").map(str::to_owned)
    };
    let inspected = formwork_ops::inspect_template_file(&french).unwrap();
    assert_eq!(named(&inspected.warnings).as_deref(), Some("heading 2"));
    let none = FamilyInfo::default();
    let created = new_profile(&store, &french, "fr", "French", &none, false).unwrap();
    assert_eq!(named(&created.warnings).as_deref(), Some("heading 2"));
    let check = formwork_ops::check_template(&store, "fr", None).unwrap();
    let ids: Vec<&str> = check.problems.iter().map(|p| p.warning.id).collect();
    assert_eq!(ids, ["TPL-14"]);
    // A French variant added with that template says so too.
    let added = add_variant(&store, CORP, "fr", None, Some(&french)).unwrap();
    assert_eq!(named(&added.warnings).as_deref(), Some("heading 2"));

    // With the option on, the check says nothing more.
    let on = Mapping::from_yaml("align_proofing: true\n").unwrap();
    save_mapping(&store, "fr", on, None).unwrap();
    assert!(store.load("fr").unwrap().family.variants["fr"].align_proofing);
    let check = formwork_ops::check_template(&store, "fr", None).unwrap();
    assert!(check.problems.is_empty(), "{:#?}", check.problems);
}

/// TPL-30: a content control bound by a path whose prefix its binding does not declare
/// warns once at each inspection of the template, naming the control and the prefix, and
/// the binding stays as it is.
#[test]
fn tpl_30_an_undeclared_binding_prefix_warns_at_each_inspection() {
    let home = Home::new();
    let store = home.store();
    let control = r#"<w:p><w:sdt><w:sdtPr><w:alias w:val="Client"/><w:tag w:val="ows_Client"/><w:dataBinding w:prefixMappings="xmlns:ns0='urn:properties'" w:xpath="/ns0:properties[1]/documentManagement[1]/ns3:Client[1]" w:storeItemID="{6C1B0A51-7A0B-4C2E-9E43-3B0D7A1C5E11}"/><w:text/></w:sdtPr><w:sdtContent><w:r><w:t>Client name</w:t></w:r></w:sdtContent></w:sdt></w:p>"#;
    let bound = common::docx_with_body(&format!(
        "{control}<w:p><w:r><w:t>{{{{body}}}}</w:t></w:r></w:p>"
    ));
    let bound = home.write("bound.docx", bound);
    let named = |warnings: &[formwork_core::Warning]| {
        let found: Vec<_> = warnings.iter().filter(|w| w.id == "TPL-30").collect();
        assert_eq!(found.len(), 1, "{warnings:#?}");
        found[0].text.arg("controls").map(str::to_owned)
    };
    let inspected = formwork_ops::inspect_template_file(&bound).unwrap();
    assert_eq!(named(&inspected.warnings).as_deref(), Some("Client (ns3)"));
    let created = new_profile(
        &store,
        &bound,
        "bound",
        "Bound",
        &FamilyInfo::default(),
        false,
    );
    assert_eq!(
        named(&created.unwrap().warnings).as_deref(),
        Some("Client (ns3)")
    );
    let check = formwork_ops::check_template(&store, "bound", None).unwrap();
    let problems: Vec<_> = check.problems.into_iter().map(|p| p.warning).collect();
    assert_eq!(named(&problems).as_deref(), Some("Client (ns3)"));
    let added = add_variant(&store, CORP, "fr", None, Some(&bound)).unwrap();
    assert_eq!(named(&added.warnings).as_deref(), Some("Client (ns3)"));
    // The marked copy keeps the binding as it was.
    let package = store.load("bound").unwrap();
    let copy = package.templates.values().next().unwrap();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(copy)).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("word/document.xml").unwrap(), &mut xml)
        .unwrap();
    assert!(
        xml.contains(r#"w:prefixMappings="xmlns:ns0='urn:properties'" w:xpath="/ns0:properties[1]/documentManagement[1]/ns3:Client[1]""#),
        "{xml}"
    );

    // Declared, the same binding is silent.
    let declared = home.write(
        "declared.docx",
        common::docx_with_body(&control.replace(
            "xmlns:ns0='urn:properties'",
            "xmlns:ns0='urn:properties' xmlns:ns3='urn:columns'",
        )),
    );
    let inspected = formwork_ops::inspect_template_file(&declared).unwrap();
    assert!(
        inspected.warnings.iter().all(|w| w.id != "TPL-30"),
        "{:#?}",
        inspected.warnings
    );
}

/// TPL-39: the check lists a SharePoint properties part an ONLYOFFICE save broke, which
/// each output gets repaired.
#[test]
fn tpl_39_the_check_lists_a_broken_sharepoint_part() {
    let home = Home::new();
    let store = home.store();
    let broken = home.write("broken.docx", common::with_broken_properties(template()));
    new_profile(
        &store,
        &broken,
        "broken",
        "Broken",
        &FamilyInfo::default(),
        false,
    )
    .unwrap();
    let check = formwork_ops::check_template(&store, "broken", None).unwrap();
    let found: Vec<_> = (check.problems.iter())
        .filter(|p| p.warning.id == "TPL-39")
        .collect();
    assert_eq!(found.len(), 1, "{:#?}", check.problems);
    assert_eq!(found[0].warning.text.key(), "TPL-39.broken");
    assert_eq!(found[0].fix, Some(formwork_ops::CheckFix::RepairProperties));
}

/// TPL-39: the repair writes the properties part well-formed into the stored template, keeps
/// every other part, and leaves a template that needs none unwritten.
#[test]
fn tpl_39_the_repair_fixes_the_stored_template_only() {
    let home = Home::new();
    let store = home.store();
    let broken_docx = common::with_broken_properties(template());
    let broken = home.write("broken.docx", broken_docx.clone());
    let clean = home.write("clean.docx", template());
    for (id, path) in [("broken", &broken), ("clean", &clean)] {
        new_profile(&store, path, id, id, &FamilyInfo::default(), false).unwrap();
    }
    let stored = |id: &str| {
        let package = store.load(id).unwrap();
        package.templates.values().next().unwrap().clone()
    };
    let before = stored("broken");
    assert!(formwork_ops::repair_template(&store, "broken", None).unwrap());
    let after = stored("broken");
    let check = formwork_ops::check_template(&store, "broken", None).unwrap();
    assert!(check.problems.iter().all(|p| p.warning.id != "TPL-39"));
    let part = |docx: &[u8], name: &str| {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(docx)).unwrap();
        let mut data = Vec::new();
        std::io::Read::read_to_end(&mut zip.by_name(name).unwrap(), &mut data).unwrap();
        data
    };
    let fixed = String::from_utf8(part(&after, "customXml/item1.xml")).unwrap();
    assert!(fixed.contains("<p:properties"), "{fixed}");
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(&before)).unwrap();
    let names: Vec<String> = (0..archive.len())
        .map(|n| archive.by_index(n).unwrap().name().unwrap().into_owned())
        .collect();
    for name in names.iter().filter(|n| *n != "customXml/item1.xml") {
        assert_eq!(part(&before, name), part(&after, name), "{name}");
    }
    assert!(!formwork_ops::repair_template(&store, "broken", None).unwrap());
    let untouched = stored("clean");
    assert!(!formwork_ops::repair_template(&store, "clean", None).unwrap());
    assert_eq!(stored("clean"), untouched);
}

#[test]
fn a_variant_template_is_exported_and_a_template_language_read() {
    let home = Home::new();
    let store = home.store();
    // A template whose default proofing language is German.
    let german = common::rewrite_parts(template(), |name, data| {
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
    assert_eq!(template_language(&german).unwrap(), "de");
    assert_eq!(
        template_language(&home.write("plain.docx", plain_docx())).unwrap(),
        "und"
    );

    add_variant(&store, CORP, "de", None, Some(&german)).unwrap();
    let out = home.work().join("de.docx");
    export_template(&store, CORP, Some("de-AT"), &out, false).unwrap();
    let package = store.load(CORP).unwrap();
    assert_eq!(
        fs::read(&out).unwrap(),
        package.templates["templates/de.docx"]
    );
    assert!(matches!(
        export_template(&store, CORP, Some("it"), &out, true),
        Err(Error::Profile(_))
    ));
}

/// A Formwork folder whose current profile folder holds `corp` and `memo`, and a new
/// folder that already holds another `memo`.
fn two_folders() -> (Home, ProfileStore, std::path::PathBuf) {
    let home = Home::new();
    let store = ProfileStore::in_home(home.root());
    let mut memo = common::corp_profile();
    memo.id = "memo".into();
    store.save(&common::package(memo.clone())).unwrap();
    let target = home.root().join("shared");
    memo.name = "Shared memo".into();
    ProfileStore::new(&target)
        .save(&common::package(memo))
        .unwrap();
    (home, store, target)
}

fn names(store: &ProfileStore) -> Vec<(String, String)> {
    let mut names: Vec<_> = store
        .list()
        .unwrap()
        .value
        .into_iter()
        .map(|family| (family.id, family.name))
        .collect();
    names.retain(|(id, _)| id != "default");
    names
}

#[test]
fn profiles_dir_used_as_is_changes_the_folder_and_reset_brings_back_the_default() {
    let (home, store, target) = two_folders();
    let change = set_profiles_dir(
        home.root(),
        Some(&target),
        FolderMode::UseAsIs,
        OnConflict::Ask,
    )
    .unwrap();
    assert_eq!(
        change,
        FolderChange::Changed {
            dir: target.clone(),
            copied: vec![],
        }
    );
    assert_eq!(store.dir().unwrap(), target);
    assert_eq!(names(&store), [("memo".into(), "Shared memo".into())]);

    set_profiles_dir(home.root(), None, FolderMode::UseAsIs, OnConflict::Ask).unwrap();
    assert_eq!(store.dir().unwrap(), home.root().join("profiles"));
    assert!(
        !fs::read_to_string(home.root().join("config.json"))
            .unwrap()
            .contains("profiles_dir")
    );
}

#[test]
fn profiles_dir_that_cannot_be_created_is_an_error_naming_it() {
    // D5: a folder under a file can be neither created nor written.
    let (home, store, _) = two_folders();
    let blocker = home.root().join("blocker");
    fs::write(&blocker, "a file").unwrap();
    let wanted = blocker.join("profiles");
    let error = set_profiles_dir(
        home.root(),
        Some(&wanted),
        FolderMode::Copy,
        OnConflict::Ask,
    )
    .unwrap_err();
    assert!(matches!(error, Error::Usage(_)), "{error:?}");
    let message = error.to_string();
    assert!(
        message.contains(&wanted.display().to_string()) && message.contains("choose another"),
        "{message}"
    );
    assert_eq!(store.dir().unwrap(), home.root().join("profiles"));
}

/// A folder that exists but cannot be written: the error names it, and only it.
#[cfg(unix)]
#[test]
fn profiles_dir_that_cannot_be_written_is_an_error_naming_only_it() {
    use std::os::unix::fs::PermissionsExt;
    let (home, store, _) = two_folders();
    let locked = home.root().join("locked");
    fs::create_dir(&locked).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
    if tempfile::tempfile_in(&locked).is_ok() {
        // Running as root: permissions do not stop a write.
        return;
    }
    let error = set_profiles_dir(
        home.root(),
        Some(&locked),
        FolderMode::UseAsIs,
        OnConflict::Ask,
    )
    .unwrap_err();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    let message = error.to_string();
    let path = locked.display().to_string();
    assert!(message.contains(&path), "{message}");
    assert!(!message.contains(&format!("{path}/")), "{message}");
    assert_eq!(store.dir().unwrap(), home.root().join("profiles"));
}

#[test]
fn profiles_dir_conflicts_are_reported_and_nothing_changes() {
    let (home, store, target) = two_folders();
    for mode in [FolderMode::Copy, FolderMode::Move] {
        let change = set_profiles_dir(home.root(), Some(&target), mode, OnConflict::Ask).unwrap();
        assert_eq!(
            change,
            FolderChange::Conflicts {
                ids: vec!["memo".into()]
            }
        );
        assert_eq!(store.dir().unwrap(), home.root().join("profiles"));
        assert!(!target.join("corp.formwork-profile").exists());
    }
}

#[test]
fn profiles_dir_copy_keeps_the_originals() {
    let (home, store, target) = two_folders();
    let before = names(&store);
    let change = set_profiles_dir(
        home.root(),
        Some(&target),
        FolderMode::Copy,
        OnConflict::Keep,
    )
    .unwrap();
    assert_eq!(
        change,
        FolderChange::Changed {
            dir: target.clone(),
            copied: vec![CORP.into(), "default".into()],
        }
    );
    // The new folder kept its memo; the old folder is untouched.
    assert_eq!(
        names(&store),
        [
            (CORP.into(), "Corporate".into()),
            ("memo".into(), "Shared memo".into())
        ]
    );
    assert_eq!(
        names(&ProfileStore::new(home.root().join("profiles"))),
        before
    );
}

#[test]
fn profiles_dir_move_deletes_the_originals_once_copied() {
    let (home, store, target) = two_folders();
    set_profiles_dir(
        home.root(),
        Some(&target),
        FolderMode::Move,
        OnConflict::Replace,
    )
    .unwrap();
    assert_eq!(
        names(&store),
        [
            (CORP.into(), "Corporate".into()),
            ("memo".into(), "Corporate".into())
        ]
    );
    let old: Vec<_> = fs::read_dir(home.root().join("profiles"))
        .unwrap()
        .collect();
    assert!(old.is_empty(), "{old:?}");
}

#[test]
fn profiles_dir_move_keeps_the_original_of_a_conflict_it_skips() {
    let (home, store, target) = two_folders();
    let change = set_profiles_dir(
        home.root(),
        Some(&target),
        FolderMode::Move,
        OnConflict::Keep,
    )
    .unwrap();
    assert_eq!(
        change,
        FolderChange::Changed {
            dir: target.clone(),
            copied: vec![CORP.into(), "default".into()],
        }
    );
    // The new folder kept its memo; the old memo, not moved, is still in the old folder.
    assert_eq!(
        names(&store),
        [
            (CORP.into(), "Corporate".into()),
            ("memo".into(), "Shared memo".into())
        ]
    );
    let old = home.root().join("profiles");
    assert!(old.join("memo.formwork-profile").is_file());
    assert!(!old.join("corp.formwork-profile").exists());
    assert!(!old.join("default.formwork-profile").exists());
}

#[test]
fn an_unreachable_profiles_dir_is_an_error_that_names_it() {
    let (home, store, target) = two_folders();
    set_profiles_dir(
        home.root(),
        Some(&target),
        FolderMode::UseAsIs,
        OnConflict::Ask,
    )
    .unwrap();
    fs::remove_dir_all(&target).unwrap();
    let input = home.write("doc.md", "---\ntitle: T\n---\nBody\n");
    for error in [
        store.list().map(drop).unwrap_err(),
        convert(&store, &request(&input)).map(drop).unwrap_err(),
    ] {
        assert!(
            error.to_string().contains(&target.display().to_string()),
            "{error}"
        );
    }
}
