//! Tests of the page numbers in the footer (`page_numbers:`, LAY-05 to LAY-08): what a
//! template shows, and what a conversion writes, on small synthetic templates. All content
//! is made up.

use std::path::Path;

use formwork_core::diagram::NoRenderer;
use formwork_core::layout::{
    PageNumberPart, PageNumberPosition, TemplatePageFormat, TemplatePageNumber,
};
use formwork_core::profile::{Body, BodyStart};
use formwork_core::{Profile, ProfilePackage, Warning, message};

use super::super::page_numbers::detect;
use super::{NAMESPACES, build, field, p, part, run};
use crate::package::{Package, REL_BASE};
use crate::{docx_to_markdown, markdown_to_docx, template_layout};

const MAIN: &str = "word/document.xml";
const MARKDOWN: &str = "Some text.\n";
/// The marker the generated body replaces.
pub(super) const MARKER: &str = "<w:p><w:r><w:t>{{body}}</w:t></w:r></w:p>";
/// A paragraph with a page break.
pub(super) const PAGE_BREAK: &str = r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#;
/// A page size, the end of every section's properties.
const PAGE_SIZE: &str = r#"<w:pgSz w:w="11906" w:h="16838"/>"#;

/// Normal, and a footer style with a centre and a right tab stop, as Word's own.
fn styles() -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles {NAMESPACES}><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style><w:style w:type="paragraph" w:styleId="Pieddepage"><w:name w:val="footer"/><w:basedOn w:val="Normal"/><w:pPr><w:tabs><w:tab w:val="center" w:pos="4536"/><w:tab w:val="right" w:pos="9072"/></w:tabs></w:pPr></w:style></w:styles>"#
    )
}

/// A `PAGE` field.
fn page() -> String {
    field(" PAGE ", &run("1"))
}

/// A `NUMPAGES` field.
fn total() -> String {
    field(" NUMPAGES ", &run("1"))
}

/// A footer paragraph with `ppr` as its properties and `content` as its runs.
fn line(ppr: &str, content: &str) -> String {
    format!("<w:p><w:pPr>{ppr}</w:pPr>{content}</w:p>")
}

/// A centred `Page X sur Y`.
fn centred_page_of_total() -> String {
    line(
        r#"<w:pStyle w:val="Pieddepage"/><w:jc w:val="center"/>"#,
        &format!("{}{}{}{}", run("Page "), page(), run(" sur "), total()),
    )
}

/// `X / Y` after two tabs, which the footer style puts on its right stop.
fn tabbed_of_total() -> String {
    line(
        r#"<w:pStyle w:val="Pieddepage"/>"#,
        &format!(
            "<w:r><w:tab/><w:tab/></w:r>{}{}{}",
            page(),
            run(" / "),
            total()
        ),
    )
}

/// A header or a footer part.
fn part_xml(root: &str, content: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><{root} {NAMESPACES}>{content}</{root}>"#
    )
}

pub(super) fn footer(content: &str) -> String {
    part_xml("w:ftr", content)
}

/// A template whose main document holds `body`, then the body section's properties
/// `section` (before its page size). Each of `parts` is a header (`word/header…`) or a
/// footer linked from the main document; `@name` in `body` and `section` stands for the
/// relationship id of the part `word/name.xml`. `settings` is the settings part content.
pub(super) fn template(
    body: &str,
    section: &str,
    parts: &[(&str, String)],
    settings: &str,
) -> Vec<u8> {
    // `w:titlePg` comes after the page size in the section properties.
    let title = if section.contains("<w:titlePg/>") {
        "<w:titlePg/>"
    } else {
        ""
    };
    let references = section.replace("<w:titlePg/>", "");
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document {NAMESPACES}><w:body>{body}<w:sectPr>{references}{PAGE_SIZE}{title}</w:sectPr></w:body></w:document>"#
    );
    let mut package = Package::open(&build(&document, &styles(), None)).unwrap();
    let mut document = document;
    for (name, xml) in parts {
        let kind = if name.starts_with("header") {
            "header"
        } else {
            "footer"
        };
        let id = package
            .add_part(
                &format!("word/{name}.xml"),
                &format!(
                    "application/vnd.openxmlformats-officedocument.wordprocessingml.{kind}+xml"
                ),
                MAIN,
                &format!("{REL_BASE}/{kind}"),
                xml.clone().into_bytes(),
            )
            .unwrap();
        document = document.replace(&format!("@{name}\""), &format!("{id}\""));
    }
    if !settings.is_empty() {
        package
            .add_part(
                "word/settings.xml",
                "application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml",
                MAIN,
                &format!("{REL_BASE}/settings"),
                format!(r#"<w:settings {NAMESPACES}>{settings}</w:settings>"#).into_bytes(),
            )
            .unwrap();
    }
    package.set_part(MAIN, document.into_bytes());
    package.save().unwrap()
}

/// A reference to the `kind` part `name` for `page` type pages.
pub(super) fn reference(kind: &str, page: &str, name: &str) -> String {
    format!(r#"<w:{kind}Reference w:type="{page}" r:id="@{name}"/>"#)
}

/// A template with a cover paragraph, then the body marker, and the body section's
/// default footer `content`.
fn with_footer(content: &str) -> Vec<u8> {
    template(
        &format!("{}{MARKER}", p("Cover title")),
        &reference("footer", "default", "footer1"),
        &[("footer1", footer(content))],
        "",
    )
}

pub(super) fn profile() -> Profile {
    Profile {
        id: "numbers".into(),
        name: "Numbers".into(),
        template: Some("template.docx".into()),
        output_name: None,
        body: Body {
            start: BodyStart::Marker,
        },
        fields: Default::default(),
        version_table: None,
        styles: Default::default(),
        options: Default::default(),
        typography: Default::default(),
        layout: Default::default(),
        page_numbers: Default::default(),
        align_proofing: false,
        option_aliases: Default::default(),
        linked_properties: Default::default(),
    }
}

/// What the template shows.
pub(super) fn detected(template: &[u8]) -> Option<TemplatePageNumber> {
    template_layout(template, &profile()).unwrap().page_numbers
}

/// The output of `template` with the `page_numbers` settings, in the language `lang`, and
/// its warnings.
fn convert_with(
    template: Vec<u8>,
    settings: serde_json::Value,
    lang: &str,
) -> (Package, Vec<Warning>) {
    let mut profile = profile();
    profile.page_numbers = serde_json::from_value(settings).unwrap();
    convert_markdown(template, profile, lang, MARKDOWN)
}

/// The output of `template` for `markdown` with `profile`, in the language `lang`, and
/// its warnings.
pub(super) fn convert_markdown(
    template: Vec<u8>,
    profile: Profile,
    lang: &str,
    markdown: &str,
) -> (Package, Vec<Warning>) {
    let mut package = ProfilePackage::new(profile, template).unwrap();
    package.lang = lang.into();
    let output = markdown_to_docx(
        markdown,
        Path::new("."),
        &package,
        &[],
        true,
        None,
        &NoRenderer,
    )
    .unwrap();
    (Package::open(&output.value).unwrap(), output.warnings)
}

/// The output of `template` with the `page_numbers` settings, in English, with no warning.
fn convert(template: Vec<u8>, settings: serde_json::Value) -> Package {
    let (output, warnings) = convert_with(template, settings, "en");
    assert_eq!(warnings, []);
    output
}

/// What the output's last section shows.
fn shown(output: &Package) -> Option<TemplatePageNumber> {
    let xml = part(output, MAIN);
    let at = xml.rfind("<w:sectPr").unwrap();
    detect(output, MAIN, &(at..at), &profile()).unwrap()
}

/// The part names of the output's last section references of `kind` (`header`, `footer`)
/// and `page` type.
fn referenced(output: &Package, kind: &str, page: &str) -> Option<String> {
    let xml = part(output, MAIN);
    let section = &xml[xml.rfind("<w:sectPr").unwrap()..];
    let pattern = format!(r#"<w:{kind}Reference w:type="{page}" r:id=""#);
    let start = section.find(&pattern)? + pattern.len();
    let id = &section[start..start + section[start..].find('"').unwrap()];
    output
        .relationships(MAIN)
        .unwrap()
        .into_iter()
        .find(|rel| rel.id == id)
        .map(|rel| rel.target)
}

fn number(
    part: PageNumberPart,
    format: TemplatePageFormat,
    position: PageNumberPosition,
    text: &str,
    alone: bool,
) -> Option<TemplatePageNumber> {
    Some(TemplatePageNumber {
        part,
        format,
        position,
        text: text.into(),
        alone,
    })
}

// Detection

#[test]
fn a_template_without_a_page_field_shows_no_number() {
    assert_eq!(detected(&with_footer(&p("Acme"))), None);
    assert_eq!(detected(&template(MARKER, "", &[], "")), None);
}

#[test]
fn a_centred_page_of_total_is_found_in_either_language() {
    assert_eq!(
        detected(&with_footer(&centred_page_of_total())),
        number(
            PageNumberPart::Footer,
            TemplatePageFormat::PageOfTotal,
            PageNumberPosition::Center,
            "Page 3 sur 12",
            true
        )
    );
    let english = line(
        r#"<w:jc w:val="right"/>"#,
        &format!("{}{}{}{}", run("page "), page(), run(" OF "), total()),
    );
    let found = detected(&with_footer(&english)).unwrap();
    assert_eq!(
        (found.format, found.position),
        (TemplatePageFormat::PageOfTotal, PageNumberPosition::Right)
    );
}

#[test]
fn a_number_after_tabs_takes_the_position_of_its_tab_stop() {
    assert_eq!(
        detected(&with_footer(&format!("{}{}", p("Acme"), tabbed_of_total()))),
        number(
            PageNumberPart::Footer,
            TemplatePageFormat::OfTotal,
            PageNumberPosition::Right,
            "3 / 12",
            true
        )
    );
    // One tab: the centre stop. A positional tab says where it goes itself.
    let centre = line(
        r#"<w:pStyle w:val="Pieddepage"/>"#,
        &format!("<w:r><w:tab/></w:r>{}", page()),
    );
    let found = detected(&with_footer(&centre)).unwrap();
    assert_eq!(
        (found.format, found.position),
        (TemplatePageFormat::Number, PageNumberPosition::Center)
    );
    let positional = line(
        "",
        &format!(
            r#"<w:r><w:ptab w:relativeTo="margin" w:alignment="right" w:leader="none"/></w:r>{}"#,
            page()
        ),
    );
    assert_eq!(
        detected(&with_footer(&positional)).unwrap().position,
        PageNumberPosition::Right
    );
}

#[test]
fn another_text_is_a_custom_format_shown_as_it_reads() {
    let custom = line("", &format!("{}{}{}", run("Pg. "), page(), run(" – Acme")));
    assert_eq!(
        detected(&with_footer(&custom)),
        number(
            PageNumberPart::Footer,
            TemplatePageFormat::Custom,
            PageNumberPosition::Left,
            "Pg. 3 – Acme",
            true
        )
    );
}

#[test]
fn a_number_sharing_its_line_is_not_alone() {
    let shared = line(
        r#"<w:pStyle w:val="Pieddepage"/>"#,
        &format!(
            "{}<w:r><w:tab/><w:tab/></w:r>{}{}",
            run("Acme confidential"),
            run("Page "),
            page()
        ),
    );
    let found = detected(&with_footer(&shared)).unwrap();
    assert!(!found.alone);
    assert_eq!(found.text, "Acme confidential Page 3");
    assert_eq!(found.position, PageNumberPosition::Right);
    // Another field on the line shares it too.
    let dated = line(
        "",
        &format!("{}{}", page(), field(" DATE ", &run("1/1/2026"))),
    );
    assert!(!detected(&with_footer(&dated)).unwrap().alone);
}

#[test]
fn a_number_in_the_header_is_found_when_the_footer_has_none() {
    let found = template(
        MARKER,
        &format!(
            "{}{}",
            reference("header", "default", "header2"),
            reference("footer", "default", "footer1")
        ),
        &[
            ("header2", part_xml("w:hdr", &centred_page_of_total())),
            ("footer1", footer(&p("Acme"))),
        ],
        "",
    );
    assert_eq!(detected(&found).unwrap().part, PageNumberPart::Header);
}

#[test]
fn a_different_first_page_shows_the_default_footer_on_the_others() {
    let first_only = template(
        MARKER,
        &format!(
            "{}{}<w:titlePg/>",
            reference("footer", "default", "footer1"),
            reference("footer", "first", "footer2")
        ),
        &[
            ("footer1", footer(&p("Acme"))),
            ("footer2", footer(&centred_page_of_total())),
        ],
        "",
    );
    // Only the first page has a number: the others show none.
    assert_eq!(detected(&first_only), None);
    let others = template(
        MARKER,
        &format!(
            "{}{}<w:titlePg/>",
            reference("footer", "default", "footer1"),
            reference("footer", "first", "footer2")
        ),
        &[
            ("footer1", footer(&centred_page_of_total())),
            ("footer2", footer(&p("Acme"))),
        ],
        "",
    );
    assert!(detected(&others).is_some());
}

/// A cover in its own section with `cover` as its section properties, then the body
/// section with `section`.
fn cover_section(cover: &str, section: &str, parts: &[(&str, String)]) -> Vec<u8> {
    let body = format!(
        "{}<w:p><w:pPr><w:sectPr>{cover}{PAGE_SIZE}</w:sectPr></w:pPr></w:p>{MARKER}",
        p("Cover title")
    );
    template(&body, section, parts, "")
}

#[test]
fn a_cover_section_lends_its_footer_to_the_body_section_without_one() {
    let inherited = cover_section(
        &reference("footer", "default", "footer1"),
        "",
        &[("footer1", footer(&centred_page_of_total()))],
    );
    assert!(detected(&inherited).is_some());
    let own = cover_section(
        &reference("footer", "default", "footer1"),
        &reference("footer", "default", "footer2"),
        &[
            ("footer1", footer(&centred_page_of_total())),
            ("footer2", footer(&p("Acme"))),
        ],
    );
    assert_eq!(detected(&own), None);
}

// Writing

#[test]
fn a_template_without_a_number_gets_one_in_a_new_footer() {
    let (output, warnings) = convert_with(
        template(MARKER, "", &[], ""),
        serde_json::json!({ "enabled": true }),
        "fr",
    );
    assert_eq!(warnings, []);
    assert_eq!(
        shown(&output),
        number(
            PageNumberPart::Footer,
            TemplatePageFormat::PageOfTotal,
            PageNumberPosition::Right,
            "Page 3 sur 12",
            true
        )
    );
    let footer = referenced(&output, "footer", "default").unwrap();
    let xml = part(&output, &footer);
    // Real fields with cached values, in the template's footer style.
    for piece in [
        r#"<w:instrText xml:space="preserve"> PAGE </w:instrText>"#,
        r#"<w:instrText xml:space="preserve"> NUMPAGES </w:instrText>"#,
        r#"<w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t xml:space="preserve">1</w:t>"#,
        r#"<w:pStyle w:val="Pieddepage"/>"#,
    ] {
        assert!(xml.contains(piece), "{piece}\n{xml}");
    }
    // Without `enabled: true`, a template without a number keeps none.
    let output = convert(
        template(MARKER, "", &[], ""),
        serde_json::json!({ "format": "number" }),
    );
    assert_eq!(shown(&output), None);
}

#[test]
fn a_new_number_follows_the_footer_content_and_the_chosen_settings() {
    let output = convert(
        with_footer(&p("Acme")),
        serde_json::json!({ "enabled": true, "format": "of_total", "position": "center" }),
    );
    let xml = part(&output, "word/footer1.xml");
    let acme = xml.find("Acme").unwrap();
    assert!(xml.find("PAGE").unwrap() > acme, "{xml}");
    assert_eq!(
        shown(&output),
        number(
            PageNumberPart::Footer,
            TemplatePageFormat::OfTotal,
            PageNumberPosition::Center,
            "3 / 12",
            true
        )
    );
    // English words outside French.
    let output = convert(
        with_footer(&p("Acme")),
        serde_json::json!({ "enabled": true }),
    );
    assert_eq!(shown(&output).unwrap().text, "Page 3 of 12");
}

#[test]
fn a_number_alone_is_rewritten_for_another_format_or_position() {
    let template = with_footer(&format!("{}{}", p("Acme"), tabbed_of_total()));
    let output = convert(template.clone(), serde_json::json!({ "format": "number" }));
    // The format changes; the tabs keep the number on the right.
    assert_eq!(
        shown(&output),
        number(
            PageNumberPart::Footer,
            TemplatePageFormat::Number,
            PageNumberPosition::Right,
            "3",
            true
        )
    );
    let output = convert(template.clone(), serde_json::json!({ "position": "left" }));
    assert_eq!(
        shown(&output),
        number(
            PageNumberPart::Footer,
            TemplatePageFormat::OfTotal,
            PageNumberPosition::Left,
            "3 / 12",
            true
        )
    );
    let xml = part(&output, "word/footer1.xml");
    assert!(!xml.contains("<w:tab/>"), "{xml}");
    assert!(xml.contains(r#"<w:jc w:val="left"/>"#), "{xml}");
    // The other paragraph stays.
    assert!(xml.contains("Acme"));
}

#[test]
fn enabled_false_removes_only_the_number_paragraph() {
    let output = convert(
        with_footer(&format!("{}{}", p("Acme"), centred_page_of_total())),
        serde_json::json!({ "enabled": false }),
    );
    assert_eq!(shown(&output), None);
    let xml = part(&output, "word/footer1.xml");
    assert!(xml.contains("Acme") && !xml.contains("PAGE"), "{xml}");
    // A footer left with no paragraph keeps an empty one, as a footer needs.
    let output = convert(
        with_footer(&centred_page_of_total()),
        serde_json::json!({ "enabled": false }),
    );
    let xml = part(&output, "word/footer1.xml");
    assert!(
        xml.contains(
            r#"<w:p><w:pPr><w:pStyle w:val="Pieddepage"/><w:jc w:val="center"/></w:pPr></w:p>"#
        ),
        "{xml}"
    );
}

#[test]
fn layout_off_leaves_the_page_numbers_too() {
    let template = with_footer(&centred_page_of_total());
    let mut profile = profile();
    profile.page_numbers = serde_json::from_value(serde_json::json!({ "enabled": false })).unwrap();
    profile.layout.enabled = false;
    let package = ProfilePackage::new(profile, template.clone()).unwrap();
    let output = markdown_to_docx(
        MARKDOWN,
        Path::new("."),
        &package,
        &[],
        true,
        None,
        &NoRenderer,
    )
    .unwrap();
    let output = Package::open(&output.value).unwrap();
    let before = Package::open(&template).unwrap();
    assert_eq!(
        part(&output, "word/footer1.xml"),
        part(&before, "word/footer1.xml")
    );
}

#[test]
fn lay_05_settings_the_template_already_follows_change_nothing() {
    let template = with_footer(&centred_page_of_total());
    let output = convert(
        template.clone(),
        serde_json::json!({ "enabled": true, "format": "page_of_total", "position": "center" }),
    );
    let before = Package::open(&template).unwrap();
    assert_eq!(
        part(&output, "word/footer1.xml"),
        part(&before, "word/footer1.xml")
    );
}

#[test]
fn lay_06_a_number_sharing_its_line_is_never_changed() {
    let shared = line("", &format!("{}<w:r><w:tab/></w:r>{}", run("Acme"), page()));
    let template = with_footer(&shared);
    for settings in [
        serde_json::json!({ "enabled": false }),
        serde_json::json!({ "format": "of_total" }),
        serde_json::json!({ "position": "right" }),
    ] {
        let (output, warnings) = convert_with(template.clone(), settings, "en");
        assert_eq!(
            warnings,
            [Warning::new(message::lay_06_shared_line("Acme 3"))]
        );
        let before = Package::open(&template).unwrap();
        assert_eq!(
            part(&output, "word/footer1.xml"),
            part(&before, "word/footer1.xml")
        );
    }
    // A setting it already follows needs no warning.
    let output = convert(
        template,
        serde_json::json!({ "enabled": true, "format": "number" }),
    );
    assert!(!shown(&output).unwrap().alone);
}

#[test]
fn lay_07_a_cover_never_gets_a_number() {
    // The template's different first page: the number goes only in the default footer.
    let titled = template(
        &format!("{}{MARKER}", p("Cover title")),
        &format!(
            "{}{}<w:titlePg/>",
            reference("footer", "default", "footer1"),
            reference("footer", "first", "footer2")
        ),
        &[
            ("footer1", footer(&p("Acme"))),
            ("footer2", footer(&p("Cover footer"))),
        ],
        "",
    );
    let output = convert(titled, serde_json::json!({ "enabled": true }));
    assert!(part(&output, "word/footer1.xml").contains("PAGE"));
    assert!(!part(&output, "word/footer2.xml").contains("PAGE"));

    // A cover section whose footer the body section shows too: the body gets a copy.
    let inherited = cover_section(
        &reference("footer", "default", "footer1"),
        "",
        &[("footer1", footer(&p("Acme")))],
    );
    let output = convert(inherited, serde_json::json!({ "enabled": true }));
    assert!(!part(&output, "word/footer1.xml").contains("PAGE"));
    let copy = referenced(&output, "footer", "default").unwrap();
    assert_ne!(copy, "word/footer1.xml");
    let xml = part(&output, &copy);
    assert!(xml.contains("Acme") && xml.contains("PAGE"), "{xml}");

    // Both sections name the same footer: the same.
    let shared = cover_section(
        &reference("footer", "default", "footer1"),
        &reference("footer", "default", "footer1"),
        &[("footer1", footer(&p("Acme")))],
    );
    let output = convert(shared, serde_json::json!({ "enabled": true }));
    assert!(!part(&output, "word/footer1.xml").contains("PAGE"));
    assert_ne!(
        referenced(&output, "footer", "default").as_deref(),
        Some("word/footer1.xml")
    );

    // A cover in the body's only section: its first page gets copies of the header and
    // the footer, without the number.
    let one_section = template(
        &format!("{}{PAGE_BREAK}{MARKER}", p("Cover title")),
        &format!(
            "{}{}",
            reference("header", "default", "header2"),
            reference("footer", "default", "footer1")
        ),
        &[
            ("header2", part_xml("w:hdr", &p("Acme header"))),
            ("footer1", footer(&p("Acme"))),
        ],
        "",
    );
    let output = convert(one_section, serde_json::json!({ "enabled": true }));
    let main = part(&output, MAIN);
    assert!(main.contains("<w:titlePg/>"), "{main}");
    let first_header = referenced(&output, "header", "first").unwrap();
    assert!(part(&output, &first_header).contains("Acme header"));
    let first_footer = referenced(&output, "footer", "first").unwrap();
    let xml = part(&output, &first_footer);
    assert!(xml.contains("Acme") && !xml.contains("PAGE"), "{xml}");
    assert!(part(&output, "word/footer1.xml").contains("PAGE"));

    // A body at the top of the document has no cover: page 1 is numbered too.
    let output = convert(
        with_footer_no_cover(),
        serde_json::json!({ "enabled": true }),
    );
    assert!(!part(&output, MAIN).contains("titlePg"));
    // Nor has a title on the body's first page, with no page break before the body.
    let output = convert(
        with_footer(&p("Acme")),
        serde_json::json!({ "enabled": true }),
    );
    assert!(!part(&output, MAIN).contains("titlePg"));
    // A paragraph that starts a page by its own properties makes a cover.
    let breaking = template(
        &format!(
            r#"{}<w:p><w:pPr><w:pageBreakBefore/></w:pPr></w:p>{MARKER}"#,
            p("Cover title")
        ),
        &reference("footer", "default", "footer1"),
        &[("footer1", footer(&p("Acme")))],
        "",
    );
    let output = convert(breaking, serde_json::json!({ "enabled": true }));
    assert!(part(&output, MAIN).contains("<w:titlePg/>"));
}

#[test]
fn lay_07_a_section_after_the_body_keeps_its_footer_without_the_number() {
    // Cover, then the body section with its own footer, then a back section without one,
    // which shows the body's footer by inheritance.
    let body_section = |references: &str| {
        format!(
            "{}<w:p><w:pPr><w:sectPr>{}{PAGE_SIZE}</w:sectPr></w:pPr></w:p>{MARKER}<w:p><w:pPr><w:sectPr>{references}{PAGE_SIZE}</w:sectPr></w:pPr></w:p>{}",
            p("Cover title"),
            reference("footer", "default", "footer2"),
            p("Back cover")
        )
    };
    let back = template(
        &body_section(&reference("footer", "default", "footer1")),
        "",
        &[
            ("footer1", footer(&p("Acme internal"))),
            ("footer2", footer(&p("Cover footer"))),
        ],
        "",
    );
    let output = convert(back, serde_json::json!({ "enabled": true }));
    // The back section now names the footer it showed, which has no number.
    assert_eq!(
        referenced(&output, "footer", "default").as_deref(),
        Some("word/footer1.xml")
    );
    assert!(!part(&output, "word/footer1.xml").contains("PAGE"));
    // The body's section shows a numbered copy.
    let xml = part(&output, MAIN);
    let body = &xml[..xml.rfind("<w:sectPr").unwrap()];
    let body = &body[body.rfind("<w:sectPr").unwrap()..];
    let id = body
        .split(r#"r:id=""#)
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    let copy = output
        .relationships(MAIN)
        .unwrap()
        .into_iter()
        .find(|rel| rel.id == id)
        .unwrap()
        .target;
    assert_ne!(copy, "word/footer1.xml");
    assert!(part(&output, &copy).contains("PAGE"));

    // Without any footer, the back section gets an empty one.
    let bare = template(
        &body_section(""),
        "",
        &[("footer2", footer(&p("Cover footer")))],
        "",
    );
    let output = convert(bare, serde_json::json!({ "enabled": true }));
    let blank = referenced(&output, "footer", "default").unwrap();
    assert!(!part(&output, &blank).contains("PAGE"));
}

#[test]
fn lay_06_a_number_in_a_content_control_or_a_text_box_is_never_changed() {
    let control = line(
        "",
        &format!(
            "{}<w:sdt><w:sdtPr><w:tag w:val=\"page\"/></w:sdtPr><w:sdtContent>{}</w:sdtContent></w:sdt>",
            run("Page "),
            page()
        ),
    );
    let template = with_footer(&control);
    let found = detected(&template).unwrap();
    assert!(!found.alone, "{found:?}");
    // Found: no second number is added.
    let output = convert(template.clone(), serde_json::json!({ "enabled": true }));
    assert_eq!(part(&output, "word/footer1.xml").matches("PAGE").count(), 1);
    let (output, warnings) = convert_with(
        template.clone(),
        serde_json::json!({ "enabled": false }),
        "en",
    );
    assert_eq!(
        warnings,
        [Warning::new(message::lay_06_shared_line("Page 3"))]
    );
    let before = Package::open(&template).unwrap();
    assert_eq!(
        part(&output, "word/footer1.xml"),
        part(&before, "word/footer1.xml")
    );

    let text_box = format!(
        "<w:p><w:r><w:pict><v:shape><v:textbox><w:txbxContent>{}</w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:p>",
        centred_page_of_total()
    );
    let (_, warnings) = convert_with(
        with_footer(&text_box),
        serde_json::json!({ "format": "number" }),
        "en",
    );
    assert_eq!(
        warnings,
        [Warning::new(message::lay_06_text_box("Page 3 sur 12"))]
    );
}

#[test]
fn lay_07_a_template_without_section_properties_warns() {
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document {NAMESPACES}><w:body>{MARKER}</w:body></w:document>"#
    );
    let (_, warnings) = convert_with(
        build(&document, &styles(), None),
        serde_json::json!({ "enabled": true }),
        "en",
    );
    assert_eq!(warnings, [Warning::new(message::lay_07_no_section())]);
    // Without a footer, "off" already holds.
    let (_, warnings) = convert_with(
        build(&document, &styles(), None),
        serde_json::json!({ "enabled": false }),
        "en",
    );
    assert_eq!(warnings, []);
}

/// A cover title, then the body with no page break in the template, and a default footer.
fn title_then_body(styles: &str) -> Vec<u8> {
    let template = template(
        &format!("{}{MARKER}", p("Cover title")),
        &reference("footer", "default", "footer1"),
        &[("footer1", footer(&p("Acme")))],
        "",
    );
    let mut package = Package::open(&template).unwrap();
    package.set_part("word/styles.xml", styles.as_bytes().to_vec());
    package.save().unwrap()
}

#[test]
fn lay_07_a_body_whose_first_heading_starts_a_page_follows_a_cover() {
    const MARKDOWN: &str = "# Report\n\n# Part one\n\nText.\n";
    let numbers = serde_json::json!({ "enabled": true });
    // The template's heading 1 style starts a page (t9b).
    let breaking = styles().replace(
        "</w:styles>",
        r#"<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:pPr><w:pageBreakBefore/></w:pPr></w:style></w:styles>"#,
    );
    let mut with_numbers = profile();
    with_numbers.page_numbers = serde_json::from_value(numbers).unwrap();
    let (output, _) = convert_markdown(
        title_then_body(&breaking),
        with_numbers.clone(),
        "en",
        MARKDOWN,
    );
    assert!(part(&output, MAIN).contains("<w:titlePg/>"));
    // The profile's own layout rule breaks before level 1 (t9r).
    let mut ruled = with_numbers.clone();
    ruled.layout =
        serde_json::from_value(serde_json::json!({ "headings": { "page_break_before": [1] } }))
            .unwrap();
    let (output, _) = convert_markdown(title_then_body(&styles()), ruled, "en", MARKDOWN);
    assert!(part(&output, MAIN).contains("<w:titlePg/>"));
    // Without either, the title shares the body's first page, which is numbered.
    let (output, _) = convert_markdown(title_then_body(&styles()), with_numbers, "en", MARKDOWN);
    assert!(!part(&output, MAIN).contains("titlePg"));
}

#[test]
fn lay_07_a_next_section_with_its_own_first_page_keeps_what_it_showed() {
    // The cover in the body's section, then a back section with a different first page
    // and no first-page header or footer: before, it showed none.
    let body = format!(
        "{}{PAGE_BREAK}{MARKER}<w:p><w:pPr><w:sectPr>{}{}{PAGE_SIZE}</w:sectPr></w:pPr></w:p>{}",
        p("Cover title"),
        reference("header", "default", "header2"),
        reference("footer", "default", "footer1"),
        p("Back cover")
    );
    let back = template(
        &body,
        "<w:titlePg/>",
        &[
            ("header2", part_xml("w:hdr", &p("Acme header"))),
            ("footer1", footer(&p("Acme"))),
        ],
        "",
    );
    let output = convert(back, serde_json::json!({ "enabled": true }));
    for kind in ["header", "footer"] {
        let first = referenced(&output, kind, "first").unwrap();
        let xml = part(&output, &first);
        assert!(
            !xml.contains("Acme") && !xml.contains("PAGE"),
            "{kind}: {xml}"
        );
    }
}

/// A template whose body is the whole document, with a default footer.
fn with_footer_no_cover() -> Vec<u8> {
    template(
        MARKER,
        &reference("footer", "default", "footer1"),
        &[("footer1", footer(&p("Acme")))],
        "",
    )
}

#[test]
fn lay_07_even_pages_get_the_number_too() {
    let even = template(
        MARKER,
        &format!(
            "{}{}",
            reference("footer", "default", "footer1"),
            reference("footer", "even", "footer2")
        ),
        &[
            ("footer1", footer(&p("Odd"))),
            ("footer2", footer(&p("Even"))),
        ],
        "<w:evenAndOddHeaders/>",
    );
    let output = convert(even, serde_json::json!({ "enabled": true }));
    assert!(part(&output, "word/footer1.xml").contains("PAGE"));
    assert!(part(&output, "word/footer2.xml").contains("PAGE"));
}

#[test]
fn lay_08_a_custom_number_replaced_warns_with_its_text() {
    let custom = line("", &format!("{}{}{}", run("Pg. "), page(), run(" – Acme")));
    let (output, warnings) = convert_with(
        with_footer(&custom),
        serde_json::json!({ "format": "page_of_total" }),
        "fr",
    );
    assert_eq!(
        warnings,
        [Warning::new(message::lay_08_custom_replaced(
            "Pg. 3 – Acme",
            "Page 3 sur 12"
        ))]
    );
    assert_eq!(shown(&output).unwrap().text, "Page 3 sur 12");
    // Moving it keeps its text, with no warning.
    let output = convert(
        with_footer(&custom),
        serde_json::json!({ "position": "center" }),
    );
    assert_eq!(shown(&output).unwrap().text, "Pg. 3 – Acme");
}

#[test]
fn page_numbers_leave_the_markdown_round_trip_unchanged() {
    let output = convert(
        with_footer(&p("Acme")),
        serde_json::json!({ "enabled": true }),
    );
    let read = docx_to_markdown(&output.save().unwrap(), &profile(), Path::new("doc.md"));
    let markdown = read.unwrap().value.markdown;
    assert!(markdown.ends_with(MARKDOWN), "{markdown}");
}
