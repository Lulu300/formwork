//! Tests of the layout rules a conversion writes into the output's styles and TOC
//! (V4-D3, LAY-01…05), on variants of the synthetic template. All content is made up.

use std::path::Path;

use formwork_core::profile::{BodyStart, FirstH1, StyleRole};
use formwork_core::{Profile, ProfilePackage};

use super::{build, document, part, profile, style_xml, styles};
use crate::diagram::testing::NoDiagrams;
use crate::package::Package;
use crate::{docx_to_markdown, markdown_to_docx};

const MARKDOWN: &str =
    "# Introduction\n\nText.\n\n## Scope\n\nMore text.\n\n### Details\n\nLast.\n";
const PAGE_BREAK: &str = r#"<w:br w:type="page"/>"#;
/// The `heading 1` and `heading 2` styles of the synthetic template.
const HEADING_1: &str =
    r#"<w:style w:type="paragraph" w:styleId="Titre1"><w:name w:val="heading 1"/></w:style>"#;
const HEADING_2: &str =
    r#"<w:style w:type="paragraph" w:styleId="Titre2"><w:name w:val="heading 2"/></w:style>"#;
/// The run defaults of the synthetic template.
const RUN_DEFAULTS: &str = "</w:rPrDefault>";

/// A template whose `heading 2` is based on `heading 1`.
fn derived_heading(styles: String) -> String {
    styles.replace(
        HEADING_2,
        r#"<w:style w:type="paragraph" w:styleId="Titre2"><w:name w:val="heading 2"/><w:basedOn w:val="Titre1"/></w:style>"#,
    )
}

/// A template whose `heading 1` starts a new page.
fn breaking_heading(styles: String) -> String {
    styles.replace(
        HEADING_1,
        r#"<w:style w:type="paragraph" w:styleId="Titre1"><w:name w:val="heading 1"/><w:pPr><w:pageBreakBefore/></w:pPr></w:style>"#,
    )
}

/// A template whose document defaults turn widow control off.
fn no_widow_control(styles: String) -> String {
    styles.replace(
        RUN_DEFAULTS,
        r#"</w:rPrDefault><w:pPrDefault><w:pPr><w:widowControl w:val="0"/></w:pPr></w:pPrDefault>"#,
    )
}

/// The synthetic template with `edit` applied to its styles, and its profile with the
/// `layout` record.
fn package(edit: impl Fn(String) -> String, layout: serde_json::Value) -> ProfilePackage {
    let template = build(&document(), &edit(styles()), None);
    let mut profile: Profile = profile();
    profile.body.start = BodyStart::AfterToc;
    // The leading `# Introduction` stays a heading (HDG-05).
    profile.options.first_h1 = Some(FirstH1::Keep);
    profile.layout = serde_json::from_value(layout).unwrap();
    ProfilePackage::new(profile, template).unwrap()
}

/// The output of `package` for `markdown`.
fn convert(package: &ProfilePackage, markdown: &str) -> Package {
    let output = markdown_to_docx(
        markdown,
        Path::new("."),
        package,
        &[],
        true,
        None,
        &NoDiagrams,
    )
    .unwrap();
    Package::open(&output.value).unwrap()
}

/// The styles part of the output of `package`.
fn output_styles(package: &ProfilePackage) -> String {
    part(&convert(package, MARKDOWN), "word/styles.xml")
}

/// The Markdown read back from the output, with and without its metadata.
fn read_back(package: &ProfilePackage) -> [String; 2] {
    let output = markdown_to_docx(
        MARKDOWN,
        Path::new("."),
        package,
        &[],
        true,
        None,
        &NoDiagrams,
    )
    .unwrap()
    .value;
    let plain = strip_metadata(&output);
    [output, plain].map(|bytes| {
        docx_to_markdown(&bytes, &package.profile, Path::new("back.md"))
            .unwrap()
            .value
            .markdown
    })
}

/// The DOCX without its Formwork metadata, as a plain Word file (WRD-09).
fn strip_metadata(docx: &[u8]) -> Vec<u8> {
    let mut package = Package::open(docx).unwrap();
    let names: Vec<String> = package.part_names().map(str::to_owned).collect();
    for name in names {
        if let Some(xml) = package.part_str(&name).map(str::to_owned)
            && xml.contains("urn:formwork:v1")
        {
            package.set_part(
                &name,
                xml.replace("urn:formwork:v1", "urn:example:other")
                    .into_bytes(),
            );
        }
    }
    package.save().unwrap()
}

/// A layout record that sets no rule: the template stays as it is, and only the default
/// table width applies.
fn unset() -> serde_json::Value {
    serde_json::json!({})
}

#[test]
fn lay_01_page_breaks_go_on_the_heading_styles_only() {
    let package = package(
        |s| s,
        serde_json::json!({ "headings": { "page_break_before": [1] } }),
    );
    let output = convert(&package, MARKDOWN);
    let styles = part(&output, "word/styles.xml");
    assert!(style_xml(&styles, "Titre1").contains("<w:pPr><w:pageBreakBefore/></w:pPr>"));
    // `heading 2` breaks nowhere already: nothing to write (LAY-05).
    assert_eq!(style_xml(&styles, "Titre2"), HEADING_2);
    let document = part(&output, "word/document.xml");
    assert!(!document.contains("pageBreakBefore"), "LAY-01");
    // TPL-18 sees the style: the first heading starts the page, no break is added.
    assert_eq!(document.matches(PAGE_BREAK).count(), 0);
    let plain = package_without_rules();
    assert_eq!(read_back(&package), read_back(&plain));
    assert!(!read_back(&package)[1].contains("<!-- pagebreak -->"));
}

/// The synthetic package with no style rule.
fn package_without_rules() -> ProfilePackage {
    package(|s| s, unset())
}

#[test]
fn lay_03_a_derived_heading_keeps_its_own_rule() {
    let package = package(
        derived_heading,
        serde_json::json!({ "headings": { "page_break_before": [1] } }),
    );
    let styles = output_styles(&package);
    assert!(style_xml(&styles, "Titre1").contains("<w:pageBreakBefore/>"));
    assert!(
        style_xml(&styles, "Titre2").contains(r#"<w:pPr><w:pageBreakBefore w:val="0"/></w:pPr>"#)
    );
    // The other way round, `heading 1` stays as it is.
    let package = self::package(
        derived_heading,
        serde_json::json!({ "headings": { "page_break_before": [2] } }),
    );
    let styles = output_styles(&package);
    assert!(!style_xml(&styles, "Titre1").contains("pageBreakBefore"));
    assert!(style_xml(&styles, "Titre2").contains("<w:pageBreakBefore/>"));
}

#[test]
fn lay_05_a_rule_the_template_follows_adds_nothing() {
    let rule = serde_json::json!({ "headings": { "page_break_before": [1] } });
    let package = package(breaking_heading, rule);
    let styles = output_styles(&package);
    assert_eq!(
        styles,
        output_styles(&self::package(breaking_heading, unset()))
    );
    assert_eq!(styles.matches("pageBreakBefore").count(), 1);

    // `[]` removes the template's break: the page break after the TOC comes back
    // (TPL-18), and is not read back.
    let package = self::package(
        breaking_heading,
        serde_json::json!({ "headings": { "page_break_before": [] } }),
    );
    let output = convert(&package, MARKDOWN);
    let styles = part(&output, "word/styles.xml");
    assert!(style_xml(&styles, "Titre1").contains(r#"<w:pageBreakBefore w:val="0"/>"#));
    assert_eq!(styles.matches("pageBreakBefore").count(), 1);
    let document = part(&output, "word/document.xml");
    assert_eq!(document.matches(PAGE_BREAK).count(), 1);
    for back in read_back(&package) {
        assert!(!back.contains("<!-- pagebreak -->"), "{back}");
    }
}

#[test]
fn lay_keep_with_next_reaches_every_heading_style_once() {
    let on = package(
        |s| s,
        serde_json::json!({ "headings": { "keep_with_next": true } }),
    );
    let styles = output_styles(&on);
    for id in ["Titre1", "Titre2"] {
        assert!(
            style_xml(&styles, id).contains("<w:pPr><w:keepNext/><w:keepLines/></w:pPr>"),
            "{id}"
        );
    }
    // `heading 3`, added from the Formwork defaults, keeps with next already.
    let added = style_xml(&styles, "Heading3");
    assert_eq!(added.matches("keepNext").count(), 1, "{added}");
    assert_eq!(read_back(&on), read_back(&package_without_rules()));

    let off = package(
        |s| s,
        serde_json::json!({ "headings": { "keep_with_next": false } }),
    );
    let styles = output_styles(&off);
    assert_eq!(style_xml(&styles, "Titre1"), HEADING_1, "already off");
    let added = style_xml(&styles, "Heading3");
    assert!(
        added.contains(r#"<w:keepNext w:val="0"/><w:keepLines/>"#),
        "{added}"
    );
    assert_eq!(read_back(&off), read_back(&package_without_rules()));
}

#[test]
fn lay_widow_control_goes_into_the_document_defaults() {
    let on = serde_json::json!({ "widow_control": true });
    let styles = output_styles(&package(|s| s, on.clone()));
    assert!(styles.contains(
        r#"</w:rPrDefault><w:pPrDefault><w:pPr><w:widowControl/></w:pPr></w:pPrDefault></w:docDefaults>"#
    ));
    let styles = output_styles(&package(no_widow_control, on));
    assert!(styles.contains("<w:pPrDefault><w:pPr><w:widowControl/></w:pPr></w:pPrDefault>"));
    assert_eq!(styles.matches("widowControl").count(), 1);

    // Already off in the template: nothing to write (LAY-05).
    let off = serde_json::json!({ "widow_control": false });
    let package = package(no_widow_control, off.clone());
    assert_eq!(
        output_styles(&package),
        output_styles(&self::package(no_widow_control, unset()))
    );
    // A body style that turns it on itself is turned off too.
    let normal = |styles: String| {
        styles.replace(
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"<w:name w:val="Normal"/><w:pPr><w:widowControl/></w:pPr></w:style>"#,
        )
    };
    let styles = output_styles(&self::package(normal, off));
    assert!(style_xml(&styles, "Normal").contains(r#"<w:widowControl w:val="0"/>"#));
    assert!(styles.contains(r#"<w:pPrDefault><w:pPr><w:widowControl w:val="0"/>"#));
    assert_eq!(read_back(&package), read_back(&package_without_rules()));
}

#[test]
fn lay_widow_control_reaches_a_body_style_the_template_lacks() {
    let normal_off = |styles: String| {
        styles.replace(
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"<w:name w:val="Normal"/><w:pPr><w:widowControl w:val="0"/></w:pPr></w:style>"#,
        )
    };
    let mut package = package(normal_off, serde_json::json!({ "widow_control": true }));
    package
        .profile
        .styles
        .insert(StyleRole::Body, "Body Text".into());
    let styles = output_styles(&package);
    // `Body Text` is added based on `Normal`, which now turns widow control on.
    assert!(style_xml(&styles, "BodyText").contains(r#"<w:basedOn w:val="Normal"/>"#));
    assert!(style_xml(&styles, "Normal").contains("<w:pPr><w:widowControl/></w:pPr>"));
    assert!(styles.contains("<w:pPrDefault><w:pPr><w:widowControl/></w:pPr></w:pPrDefault>"));
    assert_eq!(styles.matches(r#"w:widowControl w:val="0""#).count(), 0);
}

#[test]
fn lay_toc_levels_change_the_template_toc_depth() {
    let toc = |package: &ProfilePackage| part(&convert(package, MARKDOWN), "word/document.xml");
    let kept = toc(&package_without_rules());
    assert!(kept.contains(r#" TOC \o "1-2" \h \z \u "#), "TPL-10");
    assert!(!kept.contains(r#"w:anchor="details""#));
    let deeper = package(|s| s, serde_json::json!({ "toc_levels": 3 }));
    let document = toc(&deeper);
    assert!(document.contains(r#" TOC \o &quot;1-3&quot; \h \z \u "#));
    assert!(document.contains(r#"w:anchor="details""#));
    assert!(document.contains(r#"<w:docPartGallery w:val="Table of Contents"/>"#));
    assert_eq!(read_back(&deeper), read_back(&package_without_rules()));
    // The template has `toc 1` only: the deeper entries get the default `TOC n` styles.
    let output = convert(&deeper, MARKDOWN);
    let styles = part(&output, "word/styles.xml");
    for id in ["TOC2", "TOC3"] {
        assert!(styles.contains(&format!(r#"w:styleId="{id}""#)), "{id}");
    }
    let details = document.find(r#"w:anchor="details""#).unwrap();
    let entry = &document[document[..details].rfind("<w:p>").unwrap()..details];
    assert!(entry.contains(r#"<w:pStyle w:val="TOC3"/>"#), "{entry}");
    let added = |package: &ProfilePackage| {
        let output = markdown_to_docx(
            MARKDOWN,
            Path::new("."),
            package,
            &[],
            true,
            None,
            &NoDiagrams,
        );
        let warnings = output.unwrap().warnings;
        warnings.iter().filter(|w| w.id == "TPL-15").count()
    };
    assert_eq!(added(&deeper), added(&package_without_rules()) + 2);
    // Without the rule, no style is added.
    let kept = part(
        &convert(&package_without_rules(), MARKDOWN),
        "word/styles.xml",
    );
    assert!(!kept.contains(r#"w:styleId="TOC2""#));
}

#[test]
fn lay_a_layout_turned_off_leaves_the_styles_as_they_are() {
    let every_rule = serde_json::json!({
        "enabled": false,
        "tables": { "width": "content", "split_rows": false },
        "headings": { "page_break_before": [1], "keep_with_next": true },
        "widow_control": true,
        "toc_levels": 3
    });
    let off = convert(&package(|s| s, every_rule), MARKDOWN);
    let unset = convert(&package_without_rules(), MARKDOWN);
    assert_eq!(
        part(&off, "word/styles.xml"),
        part(&unset, "word/styles.xml")
    );
    assert!(part(&off, "word/document.xml").contains(r#" TOC \o "1-2" \h \z \u "#));
}
