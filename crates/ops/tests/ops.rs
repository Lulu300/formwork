//! Each ops function on real files in a temporary home with synthetic profiles.

mod common;

use std::fs;
use std::path::Path;

use common::{
    CORP, Home, pixel_png, plain_docx, reviewed_docx, template, template_with_first_heading,
    template_without_styles,
};
use formwork_core::Profile;
use formwork_core::profile::{BodyStart, ProfileStore, Target};
use formwork_ops::{
    BumpRequest, ConvertRequest, Converted, Error, Format, Output, bump_version, check_file,
    convert, document_profile, export_profile, export_template, form, import_profile,
    inspect_template, new_blank_profile, new_profile, output_paths, profile_name, remove_profile,
    save_profile, update_profile,
};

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
    assert_eq!(
        out.value.output,
        home.work().join("Spec_ billing-V1.2.docx")
    );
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
    let form = form(&home.store(), &input, None).unwrap();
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

    let other = formwork_ops::form(&home.store(), &input, Some("default")).unwrap();
    assert_eq!((other.profile.as_str(), other.fields.len()), ("default", 0));

    let docx = home.write("doc.docx", template());
    assert!(matches!(
        formwork_ops::form(&home.store(), &docx, None),
        Err(Error::Unsupported(_))
    ));
}

#[test]
fn check_file_reports_pitfalls_and_missing_files() {
    let home = Home::new();
    let input = home.write("doc.md", "\n---\ntitle: A\n---\nBody\n");
    let ids: Vec<_> = check_file(&input).unwrap().iter().map(|w| w.id).collect();
    assert_eq!(ids, ["FMT-03"]);

    let missing = home.work().join("missing.md");
    match check_file(&missing) {
        Err(Error::Io(e)) => assert!(e.to_string().contains("missing.md"), "{e}"),
        other => panic!("expected an I/O error, got {other:?}"),
    }
}

#[test]
fn check_markdown_lints_text_like_check_file() {
    let ids: Vec<_> = formwork_ops::check_markdown("\n---\ntitle: A\n---\nBody\n")
        .unwrap()
        .iter()
        .map(|w| w.id)
        .collect();
    assert_eq!(ids, ["FMT-03"]);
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

#[test]
fn profiles_are_created_exported_and_imported() {
    let home = Home::new();
    let template_path = home.write("Company Template.docx", template());
    let created = new_profile(&home.store(), &template_path, "company", "Company", false).unwrap();
    assert_eq!(created.value.id, "company");
    assert_eq!(created.value.template, "template.docx");
    assert_eq!(home.store().load("company").unwrap().profile, created.value);

    let mut edited = created.value.clone();
    edited.name = "Edited".into();
    let dotx = home.write("company.dotx", template());
    let saved = save_profile(&home.store(), &dotx, edited, true)
        .unwrap()
        .value;
    assert_eq!(saved.template, "template.dotx");
    assert_eq!(home.store().load("company").unwrap().profile.name, "Edited");

    let out = home.work().join("shared/company.formwork-profile");
    export_profile(&home.store(), "company", &out, false).unwrap();
    already_exists(export_profile(&home.store(), "company", &out, false), &out);
    export_profile(&home.store(), "company", &out, true).unwrap();
    assert!(matches!(
        export_profile(&home.store(), "nope", &home.work().join("x"), false),
        Err(Error::ProfileNotFound(_))
    ));

    let other = Home::new();
    let imported = import_profile(&other.store(), &out, false).unwrap();
    assert_eq!(imported, saved);
    assert_eq!(other.store().load("company").unwrap().profile, saved);

    let junk = home.write("junk.formwork-profile", "not a zip");
    assert!(matches!(
        import_profile(&home.store(), &junk, false),
        Err(Error::Profile(_))
    ));
}

#[test]
fn installed_profiles_are_replaced_only_with_force() {
    let home = Home::new();
    let template_path = home.write("template.docx", template());
    let store = home.store();
    let exists = |result: Result<_, Error>| {
        assert!(
            matches!(&result, Err(Error::ProfileExists(id)) if id == CORP),
            "{result:?}"
        );
    };
    exists(new_profile(&store, &template_path, CORP, "New", false).map(|_| ()));
    let corp = store.load(CORP).unwrap().profile;
    exists(save_profile(&store, &template_path, corp.clone(), false).map(|_| ()));
    let out = home.work().join("corp.formwork-profile");
    export_profile(&store, CORP, &out, false).unwrap();
    exists(import_profile(&store, &out, false).map(|_| ()));
    assert_eq!(store.load(CORP).unwrap().profile.name, "Corporate");

    new_profile(&store, &template_path, CORP, "New", true).unwrap();
    assert_eq!(store.load(CORP).unwrap().profile.name, "New");
    import_profile(&store, &out, true).unwrap();
    assert_eq!(store.load(CORP).unwrap().profile.name, "Corporate");

    // The built-in default is not installed: a first `default` needs no force.
    let fresh = ProfileStore::new(home.root().join("fresh"));
    new_profile(&fresh, &template_path, "default", "Mine", false).unwrap();
    assert_eq!(fresh.load("default").unwrap().profile.name, "Mine");
}

#[test]
fn wrd_09_a_plain_docx_converts_with_the_built_in_default() {
    let home = Home::new();
    let input = home.write("plain.docx", plain_docx());
    // An empty store: the built-in default, whose body start is a marker.
    let store = ProfileStore::new(home.root().join("empty"));
    let out = convert(&store, &request(&input)).unwrap();
    assert_eq!(out.value.profile, "default");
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

    // `first_h1` unset means `title`: the heading becomes the title, and comes back as it.
    let input = home.write(
        "heading.md",
        "---\nprofile: corp\n---\n# From heading\n\nBody\n",
    );
    let mut there = request(&input);
    there.output = Some(home.work().join("from-heading.docx"));
    let docx = converted(&home, &there).value.output;
    let back = converted(&home, &request(&docx)).value.output;
    let markdown = fs::read_to_string(back).unwrap();
    assert!(
        markdown.starts_with("---\ntitle: From heading\n"),
        "{markdown}"
    );
    assert!(!markdown.contains("# From heading"), "{markdown}");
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
    let installed = store.load("default").unwrap().template;
    remove_profile(&store, "default").unwrap();
    let built_in = store.load("default").unwrap();
    assert_ne!(built_in.template, installed);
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
    let created = new_profile(&home.store(), &path, "bare", "Bare", false).unwrap();
    assert!(created.warnings.iter().any(|w| w.id == "TPL-15"));
    let stored = home.store().load("bare").unwrap().template;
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
    let path = home.write("bare.docx", template_without_styles());
    let proposal = inspect_template(&path).unwrap().value;
    let profile = Profile {
        id: "bare".into(),
        name: "Bare".into(),
        ..proposal
    };
    let saved = save_profile(&home.store(), &path, profile, false).unwrap();
    assert!(saved.warnings.iter().any(|w| w.id == "TPL-15"));
    let stored = home.store().load("bare").unwrap().template;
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
        save_profile(&home.store(), &plain, profile, false)
            .unwrap()
            .warnings
            .is_empty()
    );
}

#[test]
fn tpl_09_a_template_with_a_heading_but_no_marker_or_toc_starts_its_body_there() {
    let home = Home::new();
    let path = home.write("headed.docx", template_with_first_heading());
    let created = new_profile(&home.store(), &path, "headed", "Headed", false).unwrap();
    assert_eq!(created.value.body.start, BodyStart::FirstHeading);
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
fn a_blank_profile_is_a_copy_of_the_built_in_default_under_a_new_id() {
    let home = Home::new();
    let store = ProfileStore::new(home.root().join("fresh"));
    let built_in = store.load("default").unwrap();

    let created = new_blank_profile(&store, "memo", "Memo", false).unwrap();
    assert_eq!(
        (created.id.as_str(), created.name.as_str()),
        ("memo", "Memo")
    );
    assert_eq!(created.fields, built_in.profile.fields);
    let stored = store.load("memo").unwrap();
    assert_eq!(stored.template, built_in.template);
    assert_eq!(stored.profile, created);
    assert!(!store.is_installed("default").unwrap());

    assert!(matches!(
        new_blank_profile(&store, "memo", "Other", false),
        Err(Error::ProfileExists(id)) if id == "memo"
    ));
    new_blank_profile(&store, "memo", "Other", true).unwrap();
    assert_eq!(store.load("memo").unwrap().profile.name, "Other");

    // Replacing the built-in default keeps its name when the caller leaves it empty.
    let name = profile_name("default", None, "default");
    let replaced = new_blank_profile(&store, "default", &name, false).unwrap();
    assert_eq!(replaced.name, "Default");
    assert!(store.is_installed("default").unwrap());
}

#[test]
fn update_profile_keeps_the_template_and_what_the_screen_does_not_show() {
    let home = Home::new();
    let store = home.store();
    let template_path = home.write("company.dotx", template());
    let mut created = new_profile(&store, &template_path, "company", "Company", false)
        .unwrap()
        .value;
    created.options.date_format = Some("dd/MM/yyyy".into());
    save_profile(&store, &template_path, created.clone(), true).unwrap();
    let before = store.load("company").unwrap();

    let mut edited = created.clone();
    edited.name = "Edited".into();
    edited.template = "ignored.docx".into();
    edited.fields.shift_remove("title");
    let saved = update_profile(&store, edited.clone()).unwrap();

    assert_eq!(saved.template, "template.dotx");
    let after = store.load("company").unwrap();
    assert_eq!(after.template, before.template);
    assert_eq!(after.profile, saved);
    assert_eq!(after.profile.name, "Edited");
    assert_eq!(after.profile.options, created.options);
    assert_eq!(after.profile.body, created.body);
    assert_eq!(after.profile.version_table, created.version_table);
    assert_eq!(after.profile.styles, created.styles);
    assert!(!after.profile.fields.contains_key("title"));

    let mut unknown = edited;
    unknown.id = "nope".into();
    assert!(matches!(
        update_profile(&store, unknown),
        Err(Error::ProfileNotFound(_))
    ));
}

#[test]
fn update_profile_installs_the_built_in_default_on_its_first_edit() {
    let store = ProfileStore::new(Home::new().root().join("fresh"));
    let mut default = store.load("default").unwrap().profile;
    default.output_name = Some("{title}".into());
    update_profile(&store, default).unwrap();
    assert!(store.is_installed("default").unwrap());
    assert_eq!(
        store
            .load("default")
            .unwrap()
            .profile
            .output_name
            .as_deref(),
        Some("{title}")
    );
}

#[test]
fn invalid_fields_are_refused_and_nothing_is_saved() {
    let home = Home::new();
    let store = home.store();
    let corp = store.load(CORP).unwrap().profile;

    let mut empty_key = corp.clone();
    let title = empty_key.fields["title"].clone();
    empty_key.fields.insert(" ".into(), title);
    let mut no_target = corp.clone();
    no_target.fields.get_mut("title").unwrap().target = None;

    for bad in [empty_key, no_target] {
        let result = update_profile(&store, bad.clone());
        assert!(matches!(result, Err(Error::Profile(_))), "{result:?}");
        let path = home.write("t.docx", template());
        let result = save_profile(&store, &path, bad, true);
        assert!(matches!(result, Err(Error::Profile(_))), "{result:?}");
    }
    assert_eq!(store.load(CORP).unwrap().profile, corp);
}

#[test]
fn a_template_is_exported_unless_the_file_exists() {
    let home = Home::new();
    let store = home.store();
    let out = home.work().join("shared/corp.docx");
    export_template(&store, CORP, &out, false).unwrap();
    assert_eq!(fs::read(&out).unwrap(), store.load(CORP).unwrap().template);

    already_exists(export_template(&store, CORP, &out, false), &out);
    fs::write(&out, "old").unwrap();
    export_template(&store, CORP, &out, true).unwrap();
    assert_ne!(fs::read(&out).unwrap(), b"old");
    assert!(matches!(
        export_template(&store, "nope", &home.work().join("x.docx"), false),
        Err(Error::ProfileNotFound(_))
    ));
}
