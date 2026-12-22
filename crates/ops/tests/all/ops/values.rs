//! Field values: from the request and the front matter to the form, the DOCX and back.

use std::fs;

use formwork_core::FamilyPackage;
use formwork_core::profile::{Field, Target};
use formwork_ops::{Error, convert, form};

use crate::common::{self, CORP, Home, template};
use crate::ops::{converted, ids, request};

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
