//! Each ops function on real files in a temporary home with synthetic profiles.

mod common;

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use common::{CORP, Home, pixel_png, template};
use formwork_core::profile::Target;
use formwork_ops::{
    BumpRequest, ConvertRequest, Converted, Error, Format, Output, bump_version, check_file,
    convert, export_profile, form, import_profile, inspect_template, new_profile, save_profile,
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
        Err(Error::Io(e)) => {
            assert_eq!(e.kind(), ErrorKind::AlreadyExists);
            assert!(e.to_string().contains(&path.display().to_string()), "{e}");
        }
        other => panic!("expected AlreadyExists, got {other:?}"),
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
fn write_back_sets_explicit_values_and_keeps_the_body() {
    let home = Home::new();
    let body = "\n# Heading  \r\n\nText with trailing spaces   \r\n\n<!-- toc -->\r\n";
    let original =
        format!("---\r\ntitle: Old\r\nprofile: corp\r\nversion: \"1.0\"\r\n---\r\n{body}");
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
    let rewritten = fs::read_to_string(&input).unwrap();
    assert!(rewritten.ends_with(body), "{rewritten:?}");
    assert!(
        rewritten.starts_with("---\r\ntitle: New\r\n"),
        "{rewritten:?}"
    );
    assert!(rewritten.contains("client: ACME\r\n"), "{rewritten:?}");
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
        same.to = Some(Format::Docx);
        match convert(&home.store(), &same) {
            Err(Error::Unsupported(message)) => assert!(message.contains("same.md"), "{message}"),
            other => panic!("expected Unsupported, got {other:?}"),
        }
    }
    assert_eq!(fs::read_to_string(&input).unwrap(), original);

    let docx = home.write("same.docx", template());
    let mut same = request(&docx);
    same.output = Some(docx.clone());
    same.force = true;
    same.to = Some(Format::Md);
    assert!(matches!(
        convert(&home.store(), &same),
        Err(Error::Unsupported(_))
    ));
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
    same.to = Some(Format::Md);
    assert!(matches!(
        convert(&home.store(), &same),
        Err(Error::Unsupported(_))
    ));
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
fn bump_version_rewrites_the_front_matter_only() {
    let home = Home::new();
    let body = "\nBody  with  spaces\n\n- item\n";
    let input = home.write(
        "doc.md",
        format!("---\nauthor: [Ann, Bob]\nversion: \"1.09\"\nprofile: corp\n---\n{body}"),
    );
    let bump = BumpRequest {
        changes: "Fix typos".into(),
        ..BumpRequest::default()
    };
    assert_eq!(bump_version(&home.store(), &input, &bump).unwrap(), "1.10");
    let text = fs::read_to_string(&input).unwrap();
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    assert!(text.ends_with(body), "{text}");
    assert!(text.contains(&format!("date: {today}\n")), "{text}");
    assert!(
        text.contains("author: Ann\n    changes: Fix typos\n"),
        "{text}"
    );

    // The first version follows the profile format; an explicit author wins.
    let first = home.write("first.md", "---\nprofile: corp\n---\nBody\n");
    let bump = BumpRequest {
        changes: "Creation".into(),
        author: Some("Eve".into()),
        major: false,
    };
    assert_eq!(bump_version(&home.store(), &first, &bump).unwrap(), "1.00");
    assert!(fs::read_to_string(&first).unwrap().contains("author: Eve"));

    // A document with a version needs no profile, even one that is not installed.
    let foreign = home.write("foreign.md", "---\nversion: \"2.0\"\nprofile: gone\n---\n");
    assert_eq!(bump_version(&home.store(), &foreign, &bump).unwrap(), "2.1");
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
    let created = new_profile(&home.store(), &template_path, "company", "Company").unwrap();
    assert_eq!(created.value.id, "company");
    assert_eq!(created.value.template, "template.docx");
    assert_eq!(home.store().load("company").unwrap().profile, created.value);

    let mut edited = created.value.clone();
    edited.name = "Edited".into();
    let dotx = home.write("company.dotx", template());
    let saved = save_profile(&home.store(), &dotx, edited).unwrap();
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
    let imported = import_profile(&other.store(), &out).unwrap();
    assert_eq!(imported, saved);
    assert_eq!(other.store().load("company").unwrap().profile, saved);

    let junk = home.write("junk.formwork-profile", "not a zip");
    assert!(matches!(
        import_profile(&home.store(), &junk),
        Err(Error::Profile(_))
    ));
}
