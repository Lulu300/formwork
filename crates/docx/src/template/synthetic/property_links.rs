//! Tests of the standard document properties (core, extended, cover page) and of the
//! properties linked to the fields that show them (TPL-40): the synthetic template's title
//! sits in a content control on the cover and in a copy in the header.

use std::path::Path;

use formwork_core::diagram::NoRenderer;
use formwork_core::profile::Target;
use formwork_core::{Profile, ProfilePackage, Warning};

use super::binding::{edited, with_header_paragraph};
use super::{FRONT_MATTER, document, p, part, template, template_with};
use crate::package::Package;
use crate::template::binding::Stores;
use crate::template::props::{self, COVER_STORE_ID, Standard};
use crate::{
    LinkBlock, add_property_fields, binding_warning, docx_to_markdown, inspect, markdown_to_docx,
    property_links,
};

/// A content control tagged `title`, showing the template's sample title.
fn title_control(id: u32) -> String {
    format!(
        r#"<w:p><w:sdt><w:sdtPr><w:alias w:val="Title"/><w:tag w:val="title"/><w:id w:val="{id}"/><w:text/></w:sdtPr><w:sdtContent><w:r><w:t>Document title</w:t></w:r></w:sdtContent></w:sdt></w:p>"#
    )
}

/// The synthetic template with the title in a content control on the cover and in the
/// header.
fn titled_template() -> Vec<u8> {
    let cover = document().replace(&p("TITRE"), &title_control(11));
    with_header_paragraph(&template_with(&cover), &title_control(12))
}

/// The profile a new profile gets from `template`, with `linked` properties.
fn profile(template: &[u8], linked: &[&str]) -> Profile {
    let mut profile = inspect(template).unwrap().value;
    add_property_fields(&mut profile, template).unwrap();
    profile.linked_properties = linked.iter().map(|name| (*name).to_owned()).collect();
    profile
}

/// `template` converted from [`FRONT_MATTER`] with `profile`, and the warnings.
fn convert(template: Vec<u8>, profile: Profile) -> (Vec<u8>, Vec<Warning>) {
    let package = ProfilePackage::new(profile, template).unwrap();
    let markdown = format!("{FRONT_MATTER}\nText.\n");
    let output = markdown_to_docx(
        &markdown,
        Path::new("."),
        &package,
        &[],
        false,
        None,
        &NoRenderer,
    )
    .unwrap();
    (output.value, output.warnings)
}

#[test]
fn tpl_40_each_store_is_written_and_read_where_its_binding_points() {
    let mut package = Package::open(&template()).unwrap();
    for (name, value) in [
        ("Title", "A title"),
        ("status", "Draft"),
        ("Company", "ACME & Co"),
        ("Manager", "Jane Doe"),
        ("Abstract", "What it is about"),
        ("CompanyEmail", "info@example.com"),
        ("Client", "A client"),
    ] {
        props::set_property(&mut package, name, value).unwrap();
        assert_eq!(
            props::property(&package, name).unwrap().as_deref(),
            Some(value)
        );
    }
    // The extended and cover page parts are created as Word writes them.
    let app = part(&package, "docProps/app.xml");
    assert!(app.contains("<Company>ACME &amp; Co</Company><Manager>Jane Doe</Manager>"));
    let cover = part(&package, "customXml/item2.xml");
    assert!(cover.contains(
        r#"<CoverPageProperties xmlns="http://schemas.microsoft.com/office/2006/coverPageProps"><PublishDate/><Abstract>What it is about</Abstract>"#
    ));
    assert!(part(&package, "customXml/itemProps2.xml").contains(COVER_STORE_ID));
    assert!(part(&package, "docProps/custom.xml").contains("A client"));
    // A control bound as Word binds the property reads the same value from its store.
    let stores = Stores::load(&package).unwrap();
    for (name, value) in [
        ("Title", "A title"),
        ("Status", "Draft"),
        ("Manager", "Jane Doe"),
        ("Abstract", "What it is about"),
    ] {
        let (store, _, xpath) = Standard::of(name).unwrap().binding();
        assert_eq!(stores.get(store, &xpath).as_deref(), Some(value), "{name}");
    }
    assert_eq!(Standard::of("Client"), None);
    assert!(props::property(&package, "Category").unwrap().is_none());
}

#[test]
fn tpl_40_a_linked_title_binds_its_controls_and_fills_the_property() {
    let template = titled_template();
    let profile = profile(&template, &["Title"]);
    // The title control's field keeps its key; the property field reads the same key.
    assert_eq!(
        profile.fields["title-2"]
            .target
            .as_ref()
            .unwrap()
            .to_string(),
        "prop:Title"
    );
    let (output, warnings) = convert(template, profile);
    assert_eq!(warnings, []);
    let package = Package::open(&output).unwrap();
    let binding = r#"<w:dataBinding w:prefixMappings="xmlns:ns0='http://purl.org/dc/elements/1.1/' xmlns:ns1='http://schemas.openxmlformats.org/package/2006/metadata/core-properties' " w:xpath="/ns1:coreProperties[1]/ns0:title[1]" w:storeItemID="{6C3C8BC8-F283-45AE-878A-BAB7291924A1}"/>"#;
    for (name, id) in [("word/document.xml", 11), ("word/header1.xml", 12)] {
        let xml = part(&package, name);
        let control = format!(
            r#"<w:tag w:val="title"/><w:id w:val="{id}"/>{binding}<w:text/></w:sdtPr><w:sdtContent><w:r><w:t xml:space="preserve">Spécifications</w:t>"#
        );
        assert!(xml.contains(&control), "{name}: {xml}");
    }
    assert!(part(&package, "docProps/core.xml").contains("<dc:title>Spécifications</dc:title>"));
    // Every prefix of the path is declared (TPL-30).
    assert_eq!(binding_warning(&output).unwrap(), None);
}

#[test]
fn tpl_40_wrd_11_a_linked_title_reads_back_from_its_control_or_its_property() {
    let template = titled_template();
    let profile = profile(&template, &["Title"]);
    let (output, _) = convert(template, profile.clone());
    let read = |docx: &[u8]| {
        let back = docx_to_markdown(docx, &profile, Path::new("b.md")).unwrap();
        let ids: Vec<&str> = back.warnings.iter().map(|w| w.id).collect();
        assert!(ids.contains(&"WRD-11"), "{ids:?}");
        back.value.markdown
    };
    // Edited on the cover where the binding is not followed (ONLYOFFICE).
    let docx = edited(
        &output,
        &[("word/document.xml", ">Spécifications<", ">Nouveau titre<")],
    );
    assert!(read(&docx).contains("title: Nouveau titre\n"));
    // Edited in the properties (LibreOffice's dialog), the controls left as they were.
    let docx = edited(
        &output,
        &[(
            "docProps/core.xml",
            ">Spécifications<",
            ">Titre des propriétés<",
        )],
    );
    assert!(read(&docx).contains("title: Titre des propriétés\n"));
}

#[test]
fn tpl_40_a_link_formwork_cannot_make_warns_and_fills_as_before() {
    let template = titled_template();
    let profile = profile(&template, &["Client", "Company", "Manager"]);
    let (output, warnings) = convert(template, profile);
    let keys: Vec<&str> = warnings.iter().map(|w| w.text.key()).collect();
    assert_eq!(
        keys,
        ["TPL-40.custom", "TPL-40.no-control", "TPL-40.no-control"],
        "{warnings:#?}"
    );
    let package = Package::open(&output).unwrap();
    assert!(!part(&package, "word/document.xml").contains("w:dataBinding"));
    assert!(part(&package, "docProps/custom.xml").contains("ACME &amp; Co"));
}

/// The link state of each property of `names` with `profile` in `template`, by name.
fn states(
    template: &[u8],
    profile: &Profile,
    names: &[&str],
) -> Vec<(String, bool, Option<LinkBlock>)> {
    let names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
    let states = property_links(template, profile, &names).unwrap();
    (states.into_iter())
        .map(|state| (state.property, state.linked, state.blocked))
        .collect()
}

#[test]
fn tpl_40_each_reason_a_link_cannot_be_made_is_reported_per_property() {
    let template = titled_template();
    let mut profile = profile(&template, &["author"]);
    let no_control = |key: &str| Some(LinkBlock::NoControl { key: key.into() });
    assert_eq!(
        states(&template, &profile, &["Title", "Author", "Client"]),
        [
            ("Title".into(), false, None),
            // Linked under another case, but no control shows `author`.
            ("Author".into(), true, no_control("author")),
            ("Client".into(), false, Some(LinkBlock::Custom)),
        ]
    );
    // The property field disabled: no field writes the property.
    profile.fields["title-2"].disabled = true;
    let blocked = |profile: &Profile| states(&template, profile, &["Title"])[0].2.clone();
    assert_eq!(blocked(&profile), Some(LinkBlock::NoField));
    profile.fields["title-2"].disabled = false;
    // A field shows `title` in a control the template does not have.
    profile.fields["title"].target = Some(Target::ContentControl("gone".into()));
    assert_eq!(blocked(&profile), no_control("title"));
    // Its control bound to other data cannot take the binding.
    profile.fields["title"].target = Some(Target::ContentControl("title".into()));
    let bound = template_with(&document().replace(
        &p("TITRE"),
        &title_control(11).replace(
            "<w:text/>",
            r#"<w:dataBinding w:xpath="/root[1]/title[1]" w:storeItemID="{11111111-2222-3333-4444-555555555555}"/><w:text/>"#,
        ),
    ));
    let control = Some(LinkBlock::Control {
        control: "Title".into(),
    });
    assert_eq!(states(&bound, &profile, &["Title"])[0].2, control);
}

#[test]
fn tpl_40_a_link_whose_control_is_not_in_the_template_warns() {
    let template = titled_template();
    let mut profile = profile(&template, &["Title"]);
    profile.fields["title"].target = Some(Target::ContentControl("gone".into()));
    let (output, warnings) = convert(template, profile);
    let keys: Vec<&str> = warnings.iter().map(|w| w.text.key()).collect();
    assert!(keys.contains(&"TPL-40.no-control"), "{warnings:#?}");
    let package = Package::open(&output).unwrap();
    assert!(!part(&package, "word/document.xml").contains("w:dataBinding"));
}
