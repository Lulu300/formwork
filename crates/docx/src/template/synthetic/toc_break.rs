//! Tests of the page break that starts the body after the TOC (TPL-18), on variants of
//! the synthetic template. All content is made up.

use std::path::Path;

use formwork_core::profile::{BodyStart, FirstH1};
use formwork_core::{Profile, ProfilePackage};

use super::{document, part, profile, template_with};
use crate::diagram::testing::NoDiagrams;
use crate::package::Package;
use crate::{docx_to_markdown, markdown_to_docx};

const PAGE_BREAK: &str = r#"<w:br w:type="page"/>"#;
const MARKDOWN: &str = "# Introduction\n\nText.\n\n## Scope\n\nMore text.\n";
/// Where the TOC field ends in the synthetic template.
const TOC_END: &str = r#"<w:r><w:fldChar w:fldCharType="end"/></w:r></w:p></w:sdtContent></w:sdt>"#;

/// The synthetic template with `edit` applied to its main document, and its profile
/// with `body.start` as given.
fn package(edit: impl Fn(String) -> String, start: BodyStart) -> ProfilePackage {
    let template = template_with(&edit(document()));
    let mut profile: Profile = profile();
    profile.id = "toc-break".into();
    profile.body.start = start;
    // The leading `# Introduction` stays a heading (HDG-05).
    profile.options.first_h1 = Some(FirstH1::Keep);
    ProfilePackage::new(profile, template).unwrap()
}

/// The synthetic template without its TOC.
fn without_toc(document: String) -> String {
    let start = document.find("<w:sdt><w:sdtPr><w:docPartObj>").unwrap();
    let end = start + document[start..].find("</w:sdt>").unwrap() + "</w:sdt>".len();
    format!("{}{}", &document[..start], &document[end..])
}

/// The main document of the output of `markdown`.
fn convert(package: &ProfilePackage, markdown: &str) -> String {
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
    part(&Package::open(&output.value).unwrap(), "word/document.xml")
}

/// The Markdown read back from the output of `markdown`.
fn round_trip(package: &ProfilePackage, markdown: &str) -> String {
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
    docx_to_markdown(&output.value, &package.profile, Path::new("back.md"))
        .unwrap()
        .value
        .markdown
}

#[test]
fn tpl_18_the_body_starts_on_a_new_page_after_the_template_toc() {
    let package = package(|d| d, BodyStart::AfterToc);
    let document = convert(&package, MARKDOWN);
    assert_eq!(document.matches(PAGE_BREAK).count(), 1);
    let at = document.find(PAGE_BREAK).unwrap();
    assert!(document.find("Table of Contents").unwrap() < at);
    assert!(
        at < document
            .find(r#"<w:t xml:space="preserve">Text.</w:t>"#)
            .unwrap()
    );
    assert!(!round_trip(&package, MARKDOWN).contains("<!-- pagebreak -->"));
}

#[test]
fn tpl_18_a_marker_after_empty_paragraphs_follows_the_toc() {
    let marker = |d: String| {
        d.replacen(
            TOC_END,
            &format!("{TOC_END}<w:p/><w:p><w:r><w:t>{{{{body}}}}</w:t></w:r></w:p>"),
            1,
        )
    };
    let package = package(marker, BodyStart::Marker);
    assert_eq!(convert(&package, MARKDOWN).matches(PAGE_BREAK).count(), 1);
    assert!(!round_trip(&package, MARKDOWN).contains("<!-- pagebreak -->"));

    let text = |d: String| {
        d.replacen(TOC_END, &format!("{TOC_END}<w:p><w:r><w:t>Note</w:t></w:r></w:p><w:p><w:r><w:t>{{{{body}}}}</w:t></w:r></w:p>"), 1)
    };
    let package = self::package(text, BodyStart::Marker);
    assert_eq!(convert(&package, MARKDOWN).matches(PAGE_BREAK).count(), 0);
}

#[test]
fn tpl_18_a_body_toc_is_followed_by_a_page_break() {
    let package = package(without_toc, BodyStart::ReplaceAll);
    for markdown in [
        format!("---\ntoc: true\n---\n\n{MARKDOWN}"),
        format!("<!-- toc -->\n\n{MARKDOWN}"),
    ] {
        let document = convert(&package, &markdown);
        assert_eq!(document.matches(PAGE_BREAK).count(), 1, "{markdown}");
        let toc = document.find("TOC \\o").unwrap();
        let at = document.find(PAGE_BREAK).unwrap();
        assert!(toc < at && at < document.find("Text.").unwrap());
    }
    let markdown = format!("<!-- toc -->\n\n{MARKDOWN}");
    let back = round_trip(&package, &markdown);
    assert!(back.contains("<!-- toc -->\n\n# Introduction"), "{back}");
}

#[test]
fn tpl_18_no_double_break() {
    // An explicit page break right after the TOC.
    let package = self::package(|d| d, BodyStart::AfterToc);
    let explicit = format!("<!-- pagebreak -->\n\n{MARKDOWN}");
    assert_eq!(convert(&package, &explicit).matches(PAGE_BREAK).count(), 1);
    let body_toc = self::package(without_toc, BodyStart::ReplaceAll);
    let explicit = format!("<!-- toc -->\n\n<!-- pagebreak -->\n\n{MARKDOWN}");
    assert_eq!(convert(&body_toc, &explicit).matches(PAGE_BREAK).count(), 1);

    // A page break in the template right after the TOC, inside its content control.
    let broken = |d: String| {
        let end = TOC_END.replacen(
            "</w:p>",
            &format!("</w:p><w:p><w:r>{PAGE_BREAK}</w:r></w:p>"),
            1,
        );
        d.replacen(TOC_END, &end, 1)
    };
    let package = self::package(broken, BodyStart::AfterToc);
    assert_eq!(convert(&package, MARKDOWN).matches(PAGE_BREAK).count(), 1);
    assert!(!round_trip(&package, MARKDOWN).contains("<!-- pagebreak -->"));

    // A sample `Heading 1` that starts a new page: its style learns it (TPL-16).
    let sample = r#"<w:pPr><w:pStyle w:val="Titre1"/></w:pPr>"#;
    let starts_page = |d: String| {
        d.replacen(
            sample,
            r#"<w:pPr><w:pStyle w:val="Titre1"/><w:pageBreakBefore/></w:pPr>"#,
            1,
        )
    };
    let package = self::package(starts_page, BodyStart::AfterToc);
    let document = convert(&package, MARKDOWN);
    assert_eq!(document.matches(PAGE_BREAK).count(), 0);
    assert!(!round_trip(&package, MARKDOWN).contains("<!-- pagebreak -->"));

    // There, an explicit break is not one Formwork adds: it is read back.
    let explicit = format!("<!-- pagebreak -->\n\n{MARKDOWN}");
    assert_eq!(convert(&package, &explicit).matches(PAGE_BREAK).count(), 1);
    let back = round_trip(&package, &explicit);
    assert!(
        back.contains("<!-- pagebreak -->\n\n# Introduction"),
        "{back}"
    );
    assert_eq!(convert(&package, &back).matches(PAGE_BREAK).count(), 1);
}

#[test]
fn tpl_18_the_option_turns_the_break_off() {
    let mut package = package(|d| d, BodyStart::AfterToc);
    let off = format!("---\nformwork:\n  page_break_after_toc: false\n---\n\n{MARKDOWN}");
    assert_eq!(convert(&package, &off).matches(PAGE_BREAK).count(), 0);
    // An explicit break stays when the option is off.
    let explicit = off.replace("# Introduction", "<!-- pagebreak -->\n\n# Introduction");
    assert!(round_trip(&package, &explicit).contains("<!-- pagebreak -->"));

    package.profile.options.page_break_after_toc = Some(false);
    assert_eq!(convert(&package, MARKDOWN).matches(PAGE_BREAK).count(), 0);
    let on = format!("---\nformwork:\n  page_break_after_toc: true\n---\n\n{MARKDOWN}");
    assert_eq!(convert(&package, &on).matches(PAGE_BREAK).count(), 1);
}

#[test]
fn tpl_18_no_toc_means_no_break() {
    let package = package(without_toc, BodyStart::ReplaceAll);
    assert_eq!(convert(&package, MARKDOWN).matches(PAGE_BREAK).count(), 0);
}
