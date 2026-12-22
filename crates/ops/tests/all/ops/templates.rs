//! Word templates: what an inspection proposes, what an install adds, and what the check finds.

use std::fs;

use formwork_core::Profile;
use formwork_core::profile::{BodyStart, Target};
use formwork_ops::{
    FamilyInfo, Mapping, add_variant, inspect_template, new_profile, save_mapping, save_profile,
};

use crate::common::{
    self, CORP, DOCUMENT_MAIN, Home, TEMPLATE_MAIN, dotx_template, installed, main_content_type,
    template, template_with_first_heading, template_without_styles,
};
use crate::ops::{converted, request};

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
