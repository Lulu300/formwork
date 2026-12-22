//! Tests of the bake (L5, LAY-09 to LAY-12): the layout rules a template can carry, written
//! into it, the rules that stay in the profile, the language alignment, and a conversion
//! with the baked template that gives the same document. All content is made up.

use formwork_core::layout::{
    PageNumberPart, PageNumberPosition, PageNumbers, TableWidth, TemplatePageFormat,
};
use formwork_core::{Error, Profile};

use super::page_numbers::{
    MARKER, PAGE_BREAK, convert_markdown, detected, footer, profile, reference, template,
};
use super::{NAMESPACES, field, p, part, style_xml};
use crate::package::Package;
use crate::{BakeChange, BakeReport, Baked, KeptReason, KeptRule, LayoutKey, StyleProperty};
use crate::{StyleLanguage, bake_template};

const STYLES: &str = "word/styles.xml";
const MARKDOWN: &str =
    "# Introduction\n\nText.\n\n## Scope\n\nMore text.\n\n### Details\n\nLast.\n";

/// The styles of the bake template: `Normal` in French, `heading 1` and `heading 2` based
/// on it, `toc 1`, a footer style, and `extra` styles.
fn styles(extra: &str) -> String {
    let style = |attrs: &str, id: &str, name: &str, inner: &str| {
        format!(
            r#"<w:style w:type="paragraph"{attrs} w:styleId="{id}"><w:name w:val="{name}"/>{inner}</w:style>"#
        )
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles {NAMESPACES}><w:docDefaults><w:rPrDefault><w:rPr><w:lang w:val="fr-FR"/></w:rPr></w:rPrDefault></w:docDefaults>{}{}{}{}{}{extra}</w:styles>"#,
        style(
            r#" w:default="1""#,
            "Normal",
            "Normal",
            r#"<w:rPr><w:lang w:val="fr-FR"/></w:rPr>"#
        ),
        style("", "Titre1", "heading 1", r#"<w:basedOn w:val="Normal"/>"#),
        style("", "Titre2", "heading 2", r#"<w:basedOn w:val="Titre1"/>"#),
        style("", "TM1", "toc 1", ""),
        style("", "Pieddepage", "footer", r#"<w:basedOn w:val="Normal"/>"#),
    )
}

/// A template with a cover, a page break, a TOC of two levels, a page break, then the
/// body marker; its body section shows a footer with a fixed text and no page number.
/// `cover_break: false` leaves out the break after the cover and the TOC, so the body may
/// start on the cover page.
fn acme(cover_break: bool, extra_styles: &str) -> Vec<u8> {
    acme_with_footer(cover_break, extra_styles, &p("Acme"))
}

/// [`acme`] with `footer` as the content of its footer.
fn acme_with_footer(cover_break: bool, extra_styles: &str, footer_content: &str) -> Vec<u8> {
    let toc = format!(
        "<w:p>{}</w:p>",
        field(r#" TOC \o "1-2" \h \z \u "#, &super::run("Entry"))
    );
    let body = if cover_break {
        format!("{}{PAGE_BREAK}{toc}{PAGE_BREAK}{MARKER}", p("Acme report"))
    } else {
        format!("{}{MARKER}", p("Acme report"))
    };
    let bytes = template(
        &body,
        &reference("footer", "default", "footer1"),
        &[("footer1", footer(footer_content))],
        "",
    );
    let mut package = Package::open(&bytes).unwrap();
    package.set_part(STYLES, styles(extra_styles).into_bytes());
    package.save().unwrap()
}

/// The profile of the bake template with the `layout` and `page_numbers` records.
fn with_rules(layout: serde_json::Value, numbers: serde_json::Value) -> Profile {
    Profile {
        layout: serde_json::from_value(layout).unwrap(),
        page_numbers: serde_json::from_value(numbers).unwrap(),
        ..profile()
    }
}

/// The bake of `template` with `profile`, in French, with no warning.
fn baked(template: &[u8], profile: &Profile) -> Baked {
    let output = bake_template(template, profile, "fr", &[]).unwrap();
    assert_eq!(output.warnings, []);
    output.value
}

fn kept(rule: LayoutKey, reason: KeptReason) -> KeptRule {
    KeptRule { rule, reason }
}

fn style(style: &str, property: StyleProperty, on: bool) -> BakeChange {
    BakeChange::Style {
        style: style.into(),
        property,
        on,
    }
}

/// The text of a part of `template`.
fn part_of(template: &[u8], name: &str) -> String {
    part(&Package::open(template).unwrap(), name)
}

#[test]
fn lay_bake_writes_the_style_and_settings_rules_into_the_template() {
    let profile = with_rules(
        serde_json::json!({
            "headings": { "page_break_before": [1], "keep_with_next": true },
            "widow_control": false
        }),
        serde_json::json!({}),
    );
    let Baked { template, report } = baked(&acme(true, ""), &profile);
    assert_eq!(
        report.changes,
        [
            style("heading 1", StyleProperty::PageBreakBefore, true),
            style("heading 1", StyleProperty::KeepWithNext, true),
            style("heading 1", StyleProperty::KeepLines, true),
            // Based on `heading 1`, it would inherit the break (LAY-03).
            style("heading 2", StyleProperty::PageBreakBefore, false),
            BakeChange::DocDefaults { on: false },
        ]
    );
    let styles = part_of(&template, STYLES);
    assert!(
        style_xml(&styles, "Titre1")
            .contains("<w:pPr><w:keepNext/><w:keepLines/><w:pageBreakBefore/></w:pPr>")
    );
    assert!(style_xml(&styles, "Titre2").contains(r#"<w:pageBreakBefore w:val="0"/>"#));
    assert!(
        styles
            .contains(r#"<w:pPrDefault><w:pPr><w:widowControl w:val="0"/></w:pPr></w:pPrDefault>"#)
    );
    // The template now does it all: the rules leave the profile.
    assert_eq!(
        report.removed,
        [
            LayoutKey::PageBreakBefore,
            LayoutKey::KeepWithNext,
            LayoutKey::WidowControl
        ]
    );
    assert_eq!(report.kept, []);
    assert!(report.layout.is_unset());
    assert!(report.languages.is_empty());
}

#[test]
fn lay_bake_writes_the_toc_depth_and_its_styles() {
    let profile = with_rules(
        serde_json::json!({ "toc_levels": 3 }),
        serde_json::json!({}),
    );
    let Baked { template, report } = baked(&acme(true, ""), &profile);
    assert_eq!(
        report.changes,
        [
            BakeChange::TocLevels { levels: 3 },
            BakeChange::TocStyle {
                style: "TOC 2".into()
            },
            BakeChange::TocStyle {
                style: "TOC 3".into()
            },
        ]
    );
    assert!(part_of(&template, "word/document.xml").contains(r#"TOC \o &quot;1-3&quot; \h"#));
    assert_eq!(report.removed, [LayoutKey::TocLevels]);
    assert_eq!(report.layout.toc_levels, None);

    // Without a template TOC, the depth shapes Formwork's own TOC: it stays.
    let report = baked(&acme(false, ""), &profile).report;
    assert_eq!(report.changes, []);
    assert!(
        report
            .kept
            .contains(&kept(LayoutKey::TocLevels, KeptReason::NoTemplateToc))
    );
}

#[test]
fn lay_bake_writes_the_page_numbers_into_the_footer() {
    let profile = with_rules(
        serde_json::json!({}),
        serde_json::json!({ "enabled": true, "format": "of_total", "position": "center" }),
    );
    let Baked { template, report } = baked(&acme(true, ""), &profile);
    assert_eq!(report.changes, [BakeChange::PageNumbers]);
    assert_eq!(report.removed, [LayoutKey::PageNumbers]);
    assert_eq!(report.page_numbers, PageNumbers::default());
    let shown = detected(&template).unwrap();
    assert_eq!(
        (shown.part, shown.format, shown.position, shown.alone),
        (
            PageNumberPart::Footer,
            TemplatePageFormat::OfTotal,
            PageNumberPosition::Center,
            true
        )
    );
    // The cover keeps a first page of its own, without the number (LAY-07).
    assert!(part_of(&template, "word/document.xml").contains("<w:titlePg/>"));

    // A cover with no break after it: whether page 1 is a cover depends on the document.
    let report = baked(&acme(false, ""), &profile).report;
    assert_eq!(report.changes, []);
    assert_eq!(
        report.kept,
        [kept(LayoutKey::PageNumbers, KeptReason::DependsOnDocument)]
    );
    assert!(!report.page_numbers.is_unset());
}

#[test]
fn lay_09_lay_11_lay_12_the_rules_the_template_cannot_carry_and_those_still_needed_stay() {
    let profile = with_rules(
        serde_json::json!({
            "tables": { "width": "page", "split_rows": false },
            "headings": { "page_break_after": [2], "keep_with_next": false }
        }),
        serde_json::json!({}),
    );
    let report = baked(&acme(true, ""), &profile).report;
    // Without the profile's table style, Formwork adds its own: the table rules stay
    // (LAY-09). The heading styles it lacks get Formwork's own, which keep with next
    // (TPL-15).
    assert_eq!(
        report.kept,
        [
            kept(LayoutKey::TableWidth, KeptReason::NoTableStyle),
            kept(LayoutKey::SplitRows, KeptReason::NoTableStyle),
            kept(LayoutKey::PageBreakAfter, KeptReason::BreakAfter),
            kept(LayoutKey::KeepWithNext, KeptReason::StillNeeded),
        ]
    );
    assert_eq!(report.removed, []);
    assert_eq!(report.layout, profile.layout);
    // Turned off, nothing is baked.
    let mut off = profile.clone();
    off.layout.enabled = false;
    let report = baked(&acme(true, ""), &off).report;
    assert_eq!(report.changes, []);
    assert!(
        report
            .kept
            .iter()
            .all(|rule| rule.reason == KeptReason::TurnedOff)
    );
    assert_eq!(report.kept.len(), 4);
}

#[test]
fn lay_06_a_page_number_that_shares_its_line_stays_in_the_profile() {
    let shared = format!(
        "<w:p>{}<w:r><w:tab/></w:r>{}{}</w:p>",
        super::run("Acme"),
        super::run("Page "),
        field(" PAGE ", &super::run("1"))
    );
    let template = acme_with_footer(true, "", &shared);
    let profile = with_rules(
        serde_json::json!({}),
        serde_json::json!({ "format": "of_total" }),
    );
    let output = bake_template(&template, &profile, "fr", &[]).unwrap();
    let ids: Vec<&str> = output.warnings.iter().map(|w| w.id).collect();
    assert_eq!(ids, ["LAY-06"]);
    let report = output.value.report;
    assert_eq!(report.changes, []);
    assert!(
        report
            .kept
            .contains(&kept(LayoutKey::PageNumbers, KeptReason::NotApplied))
    );
    assert_eq!(report.page_numbers, profile.page_numbers);
}

/// Styles in other languages: an English heading style, a code style, a no-proof style
/// and a style based on it, and a Dutch quote with two styles based on it, one of them the
/// profile's code style with no language of its own.
const OTHER_LANGUAGES: &str = r#"<w:style w:type="paragraph" w:styleId="Titre3"><w:name w:val="heading 3"/><w:rPr><w:lang w:val="en-US" w:eastAsia="ja-JP"/></w:rPr></w:style><w:style w:type="character" w:styleId="CodeChar"><w:name w:val="Code Char"/><w:rPr><w:lang w:val="en-US"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Verbatim"><w:name w:val="Verbatim"/><w:rPr><w:noProof/><w:lang w:val="en-US"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Listing"><w:name w:val="Listing"/><w:basedOn w:val="Verbatim"/><w:rPr><w:lang w:val="de-DE"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Quote"><w:name w:val="Quote"/><w:rPr><w:lang w:val="nl-NL"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="QuoteChild"><w:name w:val="Quote Child"/><w:basedOn w:val="Quote"/></w:style><w:style w:type="paragraph" w:styleId="CodeBlock"><w:name w:val="Code Block"/><w:basedOn w:val="Quote"/><w:pPr><w:spacing w:after="0"/></w:pPr></w:style>"#;

/// A style in another language than French, as the report lists it.
fn language(style: &str, lang: &str, aligned: bool) -> StyleLanguage {
    StyleLanguage {
        style: style.into(),
        lang: lang.into(),
        to: "fr-FR".into(),
        aligned,
        inherited: Vec::new(),
        kept: Vec::new(),
    }
}

#[test]
fn lay_10_styles_in_another_language_are_listed_and_aligned_on_request() {
    let template = acme(true, OTHER_LANGUAGES);
    let quote = |aligned| StyleLanguage {
        inherited: vec!["Quote Child".into()],
        kept: vec!["Code Block".into()],
        ..language("Quote", "nl-NL", aligned)
    };
    // Code and no-proof styles are never proposed; nothing changes unasked.
    let report = baked(&template, &profile()).report;
    assert_eq!(
        report.languages,
        [language("heading 3", "en-US", false), quote(false)]
    );
    assert_eq!(report.changes, []);

    let output = bake_template(&template, &profile(), "fr", &["Heading 3".into()]).unwrap();
    let BakeReport {
        changes, languages, ..
    } = output.value.report;
    assert_eq!(
        changes,
        [BakeChange::Language {
            style: "heading 3".into(),
            from: "en-US".into(),
            to: "fr-FR".into()
        }]
    );
    assert_eq!(languages[0], language("heading 3", "en-US", true));
    let styles = part_of(&output.value.template, STYLES);
    // The East Asian language stays.
    assert!(style_xml(&styles, "Titre3").contains(r#"<w:lang w:val="fr-FR" w:eastAsia="ja-JP"/>"#));
    assert!(style_xml(&styles, "Quote").contains(r#"<w:lang w:val="nl-NL"/>"#));

    // A code style cannot be asked for.
    let error = bake_template(&template, &profile(), "fr", &["Code Char".into()]).unwrap_err();
    assert!(matches!(&error, Error::Usage(_)), "{error:?}");
    assert!(error.to_string().contains("heading 3, Quote"), "{error}");
    // In an English variant, the French `Normal` and the Dutch quote are the other ones.
    let report = bake_template(&template, &profile(), "en", &[])
        .unwrap()
        .value
        .report;
    let styles: Vec<(&str, &str)> = report
        .languages
        .iter()
        .map(|l| (l.style.as_str(), l.to.as_str()))
        .collect();
    assert_eq!(styles, [("Normal", "en-US"), ("Quote", "en-US")]);
}

#[test]
fn lay_10_a_code_style_based_on_an_aligned_style_keeps_its_language() {
    let template = acme(true, OTHER_LANGUAGES);
    let output = bake_template(&template, &profile(), "fr", &["Quote".into()]).unwrap();
    let report = output.value.report;
    assert_eq!(
        report.changes,
        [
            BakeChange::LanguageKept {
                style: "Code Block".into(),
                lang: "nl-NL".into()
            },
            BakeChange::Language {
                style: "Quote".into(),
                from: "nl-NL".into(),
                to: "fr-FR".into()
            }
        ]
    );
    let styles = part_of(&output.value.template, STYLES);
    assert!(style_xml(&styles, "Quote").contains(r#"<w:lang w:val="fr-FR"/>"#));
    // The code style gets its language written in its run properties, after its paragraph
    // properties; the other style inherits the new one.
    assert!(style_xml(&styles, "CodeBlock").contains(
        r#"<w:pPr><w:spacing w:after="0"/></w:pPr><w:rPr><w:lang w:val="nl-NL"/></w:rPr>"#
    ));
    assert!(!style_xml(&styles, "QuoteChild").contains("w:lang"));
}

#[test]
fn lay_11_a_conversion_with_the_baked_template_gives_the_same_document() {
    let profile = with_rules(
        serde_json::json!({
            "headings": { "page_break_before": [1], "page_break_after": [2], "keep_with_next": true },
            "widow_control": true,
            "toc_levels": 3,
            "tables": { "split_rows": false }
        }),
        serde_json::json!({ "enabled": true, "format": "page_of_total" }),
    );
    let template = acme(true, "");
    let Baked {
        template: baked_template,
        report,
    } = baked(&template, &profile);
    assert_eq!(
        report.removed.len(),
        5,
        "every rule but the table ones and the breaks after headings leaves the profile: {report:?}"
    );
    assert_eq!(
        report.layout.headings.page_break_after,
        profile.layout.headings.page_break_after
    );
    let after = Profile {
        layout: report.layout.clone(),
        page_numbers: report.page_numbers.clone(),
        ..profile.clone()
    };
    let (before, warned) = convert_markdown(template, profile, "fr", MARKDOWN);
    let (now, warnings) = convert_markdown(baked_template, after, "fr", MARKDOWN);
    // The TOC styles the bake added are no longer missing (TPL-15).
    assert!(warnings.len() < warned.len());
    assert!(warnings.iter().all(|warning| warned.contains(warning)));
    let names: Vec<String> = before
        .part_names()
        .filter(|name| name.starts_with("word/") && name.ends_with(".xml"))
        .map(str::to_owned)
        .collect();
    assert!(names.iter().any(|name| name.starts_with("word/footer")));
    for name in names {
        let [now, before] = [&now, &before].map(|output| in_any_order(&part(output, &name)));
        assert_eq!(now, before, "{name} differs");
    }
}

#[test]
fn lay_11_lay_17_lay_18_the_body_rules_and_the_numbering_leave_the_profile() {
    let profile = with_rules(
        serde_json::json!({
            "body": { "first_line_indent": "1cm", "justify": true, "line_spacing": 1.5 },
            "headings": { "numbering": true }
        }),
        serde_json::json!({}),
    );
    let template = acme(true, "");
    let Baked {
        template: baked_template,
        report,
    } = baked(&template, &profile);
    assert_eq!(
        report.changes,
        [
            BakeChange::BodyStyle,
            BakeChange::HeadingNumbering { on: true }
        ]
    );
    let styles = part_of(&baked_template, STYLES);
    assert!(style_xml(&styles, "FormworkBody").contains(
        r#"<w:pPr><w:spacing w:line="360" w:lineRule="auto"/><w:ind w:firstLine="567"/><w:jc w:val="both"/></w:pPr>"#
    ));
    assert!(style_xml(&styles, "Titre1").contains(r#"<w:ilvl w:val="0"/>"#));
    assert!(
        part_of(&baked_template, "word/numbering.xml").contains(r#"<w:pStyle w:val="Titre2"/>"#)
    );
    assert_eq!(
        report.removed,
        [
            LayoutKey::FirstLineIndent,
            LayoutKey::Justify,
            LayoutKey::LineSpacing,
            LayoutKey::HeadingNumbering
        ]
    );
    assert!(report.layout.is_unset());
    // The same document from the baked template without the rules (LAY-11).
    let after = Profile {
        layout: report.layout.clone(),
        ..profile.clone()
    };
    let (before, _) = convert_markdown(template, profile, "fr", MARKDOWN);
    let (now, _) = convert_markdown(baked_template, after, "fr", MARKDOWN);
    for name in ["word/document.xml", STYLES, "word/numbering.xml"] {
        let [now, before] = [&now, &before].map(|output| in_any_order(&part(output, name)));
        assert_eq!(now, before, "{name} differs");
    }

    // Turned off, the numbering of a template without numbers is no change, and leaves.
    let off = with_rules(
        serde_json::json!({ "headings": { "numbering": false } }),
        serde_json::json!({}),
    );
    let Baked { template, report } = baked(&acme(true, ""), &off);
    assert_eq!(report.changes, []);
    assert_eq!(report.removed, [LayoutKey::HeadingNumbering]);
    assert_eq!(template, acme(true, ""));
}

/// The text of a part, its style definitions in name order: the bake adds the TOC styles
/// to the template, before the styles a conversion adds.
fn in_any_order(xml: &str) -> Vec<String> {
    let mut pieces: Vec<String> = xml
        .split("<w:style ")
        .map(|piece| piece.trim_end_matches("</w:styles>").to_owned())
        .collect();
    pieces[1..].sort();
    pieces
}

/// A table style `Table Grid` with an indent, Word's cell margins and a look.
const TABLE_GRID: &str = r#"<w:style w:type="table" w:styleId="TableGrid"><w:name w:val="Table Grid"/><w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar><w:tblLook w:val="04A0"/></w:tblPr></w:style>"#;

/// A Markdown document with a table.
const TABLE_MARKDOWN: &str = "# Prices\n\n| Item | Price |\n|---|---|\n| Pen | 1.20 |\n";

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one scenario: each step starts from the state the one before left"
)]
fn lay_09_lay_15_lay_16_the_table_rules_go_into_the_table_style_and_the_rest_stays() {
    let profile = with_rules(
        serde_json::json!({
            "tables": {
                "width": "page", "split_rows": false, "borders": "horizontal",
                "cell_padding": { "horizontal": "0.4cm" }, "align_numbers": true
            },
            "images": { "max_width": 50, "align": "center", "captions": true },
            "lists": { "keep_with_intro": true }
        }),
        serde_json::json!({}),
    );
    let template = acme(true, TABLE_GRID);
    let Baked {
        template: baked_template,
        report,
    } = baked(&template, &profile);
    let style = || "Table Grid".to_owned();
    assert_eq!(
        report.changes,
        [
            BakeChange::TableWidth {
                style: style(),
                width: TableWidth::Page
            },
            BakeChange::SplitRows {
                style: style(),
                split: false
            },
            BakeChange::CellPadding { style: style() },
            BakeChange::TableBorders { style: style() },
        ]
    );
    let table_rules = [
        LayoutKey::TableWidth,
        LayoutKey::SplitRows,
        LayoutKey::CellPadding,
        LayoutKey::TableBorders,
    ];
    assert_eq!(report.removed, table_rules);
    assert_eq!(
        report.kept,
        [
            kept(LayoutKey::ImageMaxWidth, KeptReason::Images),
            kept(LayoutKey::ImageAlign, KeptReason::Images),
            // No template part carries the captions either (LAY-19).
            kept(LayoutKey::Captions, KeptReason::Images),
            // The number columns and the lists depend on each document (LAY-20, LAY-21).
            kept(LayoutKey::AlignNumbers, KeptReason::Tables),
            kept(LayoutKey::KeepWithIntro, KeptReason::Lists),
        ]
    );
    assert_eq!(report.layout.tables.width, None);
    assert_eq!(report.layout.tables.borders, None);
    assert_eq!(report.layout.images.captions, Some(true));
    // Each property at its place in schema order; the margins keep their other sides.
    let styles = part_of(&baked_template, STYLES);
    let grid = style_xml(&styles, "TableGrid");
    assert!(
        grid.contains(r#"<w:tblW w:w="5000" w:type="pct"/><w:tblInd w:w="0" w:type="dxa"/><w:tblBorders><w:top w:val="single" w:sz="4" w:space="0" w:color="auto"/><w:left w:val="nil"/>"#),
        "{grid}"
    );
    assert!(
        grid.contains(r#"</w:tblBorders><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="227" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="227" w:type="dxa"/></w:tblCellMar><w:tblLook"#),
        "{grid}"
    );
    assert!(
        grid.contains("</w:tblPr><w:trPr><w:cantSplit/></w:trPr>"),
        "{grid}"
    );
    // A second bake finds a style that does it all: nothing to change, the rules are gone.
    let again = baked(&baked_template, &profile).report;
    assert_eq!(again.changes, []);
    assert_eq!(again.removed, table_rules);

    // A conversion from the baked template without the rules gives the same tables: full
    // width and whole rows written on each, the padding and borders from the style (LAY-11).
    let after = Profile {
        layout: report.layout.clone(),
        ..profile.clone()
    };
    let (before, _) = convert_markdown(template, profile, "fr", TABLE_MARKDOWN);
    let (now, _) = convert_markdown(baked_template.clone(), after, "fr", TABLE_MARKDOWN);
    let document = part(&now, "word/document.xml");
    assert!(document.contains(r#"<w:tblW w:w="5000" w:type="pct"/>"#));
    assert_eq!(document.matches("<w:cantSplit/>").count(), 2);
    let padding = r#"<w:tblCellMar><w:left w:w="227" w:type="dxa"/><w:right w:w="227" w:type="dxa"/></w:tblCellMar>"#;
    let borders = crate::write::default_borders(formwork_core::layout::TableBorders::Horizontal);
    let written = part(&before, "word/document.xml");
    assert!(written.contains(padding) && written.contains(&borders));
    assert_eq!(document, written.replace(padding, "").replace(&borders, ""));

    // The other way round, the style follows: auto width, rows that split.
    let other = with_rules(
        serde_json::json!({ "tables": { "width": "content", "split_rows": true } }),
        serde_json::json!({}),
    );
    let Baked { template, report } = baked(&baked_template, &other);
    assert_eq!(
        report.changes,
        [
            BakeChange::TableWidth {
                style: style(),
                width: TableWidth::Content
            },
            BakeChange::SplitRows {
                style: style(),
                split: true
            },
        ]
    );
    assert_eq!(
        report.removed,
        [LayoutKey::TableWidth, LayoutKey::SplitRows]
    );
    let grid = style_xml(&part_of(&template, STYLES), "TableGrid");
    assert!(
        grid.contains(r#"<w:tblW w:w="0" w:type="auto"/>"#),
        "{grid}"
    );
    assert!(
        grid.contains(r#"<w:trPr><w:cantSplit w:val="0"/></w:trPr>"#),
        "{grid}"
    );
}

#[test]
fn lay_09_a_template_without_the_table_style_keeps_the_table_rules() {
    let profile = with_rules(
        serde_json::json!({ "tables": {
            "width": "page", "split_rows": false, "borders": "grid",
            "cell_padding": { "vertical": "0.1cm" }
        } }),
        serde_json::json!({}),
    );
    let report = baked(&acme(true, ""), &profile).report;
    assert_eq!(report.changes, []);
    assert_eq!(
        report.kept,
        [
            kept(LayoutKey::TableWidth, KeptReason::NoTableStyle),
            kept(LayoutKey::SplitRows, KeptReason::NoTableStyle),
            kept(LayoutKey::CellPadding, KeptReason::NoTableStyle),
            kept(LayoutKey::TableBorders, KeptReason::NoTableStyle),
        ]
    );
    assert_eq!(report.layout, profile.layout);
}
