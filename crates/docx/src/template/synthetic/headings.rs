//! Tests on a synthetic template whose styles number `Heading 1`…`4` from one list, with
//! indents that grow by level, while `Heading 5` keeps an unrelated look and `Heading 6`
//! is missing (HDG-04, HDG-08). All content is made up.

use std::path::Path;

use formwork_core::profile::{Body, BodyStart};
use formwork_core::{Profile, ProfilePackage, Warning};

use super::{NAMESPACES, build, part, style_xml, texts};
use crate::package::Package;
use crate::template::toc::heading_numbers;
use crate::write::{HEADINGS, TocEntry, default_heading_list};
use crate::{docx_to_markdown, inspect, markdown_to_docx};
use formwork_core::diagram::NoRenderer;

/// Run properties of the numbered headings.
const LOOK: &str =
    r#"<w:rFonts w:ascii="Sans" w:hAnsi="Sans"/><w:b/><w:color w:val="112233"/><w:sz w:val="24"/>"#;

/// Paragraph properties of the numbered heading at `ilvl`, numbered when `num_id` is set.
fn heading_ppr(ilvl: u8, num_id: Option<&str>) -> String {
    let numbering = num_id.map_or_else(String::new, |id| {
        format!(r#"<w:numPr><w:ilvl w:val="{ilvl}"/><w:numId w:val="{id}"/></w:numPr>"#)
    });
    // Heading 4 has its own indent; the others take the one of their list level.
    let indent = if ilvl == 3 {
        r#"<w:ind w:left="1300" w:hanging="400"/>"#
    } else {
        ""
    };
    format!(
        r#"<w:keepNext/>{numbering}<w:spacing w:before="240"/>{indent}<w:outlineLvl w:val="{ilvl}"/>"#
    )
}

/// `Normal`, `Heading 1`…`4` numbered from list `num_id` when set, and an unrelated `Heading 5`.
fn styles(num_id: Option<&str>) -> String {
    let headings: String = (0..4)
        .map(|ilvl| {
            format!(
                r#"<w:style w:type="paragraph" w:styleId="Heading{}"><w:name w:val="heading {}"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:uiPriority w:val="9"/><w:qFormat/><w:pPr>{}</w:pPr><w:rPr>{LOOK}</w:rPr></w:style>"#,
                ilvl + 1,
                ilvl + 1,
                heading_ppr(ilvl, num_id)
            )
        })
        .collect();
    let unrelated = r#"<w:style w:type="paragraph" w:styleId="Heading5"><w:name w:val="heading 5"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:link w:val="Heading5Char"/><w:uiPriority w:val="9"/><w:semiHidden/><w:unhideWhenUsed/><w:qFormat/><w:pPr><w:keepNext/><w:keepLines/><w:spacing w:before="40"/><w:outlineLvl w:val="4"/></w:pPr><w:rPr><w:rFonts w:asciiTheme="majorHAnsi"/><w:color w:val="2F5496" w:themeColor="accent1"/><w:sz w:val="18"/></w:rPr></w:style>"#;
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles {NAMESPACES}><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>{headings}{unrelated}</w:styles>"#
    )
}

/// List 1 with `levels` decimal levels `1.`, `1.1.`…, indented 300 twips more at each level.
fn numbering(levels: u8) -> String {
    let levels: String = (0..levels)
        .map(|ilvl| {
            let text: String = (1..=ilvl + 1).map(|n| format!("%{n}.")).collect();
            format!(
                r#"<w:lvl w:ilvl="{ilvl}"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="{text}"/><w:pPr><w:ind w:left="{}" w:hanging="300"/></w:pPr></w:lvl>"#,
                300 * (u32::from(ilvl) + 1)
            )
        })
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:numbering {NAMESPACES}><w:abstractNum w:abstractNumId="0">{levels}</w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num></w:numbering>"#
    )
}

/// The template; its headings are numbered when the list has `levels` levels.
fn template(levels: Option<u8>) -> Vec<u8> {
    template_with(levels, &styles(levels.map(|_| "1")))
}

/// The template with other styles.
fn template_with(levels: Option<u8>, styles: &str) -> Vec<u8> {
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document {NAMESPACES}><w:body><w:p/><w:sectPr><w:pgSz w:w="11906" w:h="16838"/></w:sectPr></w:body></w:document>"#
    );
    let numbering = levels.map(numbering);
    build(&document, styles, numbering.as_deref())
}

fn profile_package(template: Vec<u8>) -> ProfilePackage {
    let profile = Profile {
        id: "headings".into(),
        name: "Headings".into(),
        template: Some("template.docx".into()),
        output_name: None,
        body: Body {
            start: BodyStart::ReplaceAll,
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
    };
    ProfilePackage::new(profile, template).unwrap()
}

const MARKDOWN: &str = "# One\n\n## Two\n\n### Three\n\n#### Four\n\n##### Five\n\n###### Six\n";

/// The output of `markdown` and its warnings.
fn convert(package: &ProfilePackage, markdown: &str) -> (Package, Vec<Warning>) {
    let output = markdown_to_docx(
        markdown,
        Path::new("."),
        package,
        &[],
        true,
        None,
        &NoRenderer,
    )
    .unwrap();
    (Package::open(&output.value).unwrap(), output.warnings)
}

/// The child element `name` of a raw style, e.g. its `w:pPr`.
fn child(style: &str, name: &str) -> String {
    let start = style.find(&format!("<{name}>")).unwrap();
    let end = style.find(&format!("</{name}>")).unwrap() + name.len() + 3;
    style[start..end].to_owned()
}

#[test]
fn hdg_08_deep_headings_continue_the_numbered_chain() {
    let package = profile_package(template(Some(9)));
    let (output, warnings) = convert(&package, MARKDOWN);
    let messages: Vec<&str> = warnings.iter().map(|w| w.message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "heading 5 takes the look of heading 4 and level 5 of its numbering",
            "heading 6 takes the look of heading 4 and level 6 of its numbering",
        ]
    );
    assert!(warnings.iter().all(|w| w.id == "HDG-08"));

    let styles = part(&output, "word/styles.xml");
    let five = style_xml(&styles, "Heading5");
    // Heading 4 sits at 1300, 400 twips deeper than heading 3 (900, from its list level).
    assert_eq!(
        child(&five, "w:pPr"),
        r#"<w:pPr><w:keepNext/><w:numPr><w:ilvl w:val="4"/><w:numId w:val="1"/></w:numPr><w:spacing w:before="240"/><w:ind w:left="1700" w:hanging="400"/><w:outlineLvl w:val="4"/></w:pPr>"#
    );
    assert_eq!(child(&five, "w:rPr"), format!("<w:rPr>{LOOK}</w:rPr>"));
    assert!(five.contains(r#"<w:link w:val="Heading5Char"/>"#));

    let six = style_xml(&styles, "Heading6");
    assert!(six.starts_with(
        r#"<w:style w:type="paragraph" w:styleId="Heading6"><w:name w:val="heading 6"/><w:basedOn w:val="Normal"/>"#
    ));
    assert!(child(&six, "w:pPr").contains(
        r#"<w:numPr><w:ilvl w:val="5"/><w:numId w:val="1"/></w:numPr><w:spacing w:before="240"/><w:ind w:left="2100" w:hanging="400"/><w:outlineLvl w:val="5"/>"#
    ));
    assert_eq!(child(&six, "w:rPr"), format!("<w:rPr>{LOOK}</w:rPr>"));

    // TOC numbers cover the deep headings.
    let entries: Vec<TocEntry> = (1..=6)
        .map(|level| TocEntry {
            level,
            content: Vec::new(),
            bookmark: String::new(),
        })
        .collect();
    let numbers = heading_numbers(&output, &profile_package(Vec::new()).profile, &entries).unwrap();
    assert_eq!(numbers[4].as_deref(), Some("1.1.1.1.1."));
    assert_eq!(numbers[5].as_deref(), Some("1.1.1.1.1.1."));

    // The profile template is unchanged, and the headings come back at their level.
    assert_eq!(package.template, Some(template(Some(9))));
    let docx = markdown_to_docx(
        MARKDOWN,
        Path::new("."),
        &package,
        &[],
        true,
        None,
        &NoRenderer,
    )
    .unwrap();
    let back = docx_to_markdown(&docx.value, &package.profile, Path::new("back.md")).unwrap();
    assert!(
        back.value.markdown.contains("##### Five\n\n###### Six\n"),
        "{}",
        back.value.markdown
    );
}

#[test]
fn hdg_08_inspect_reports_each_deep_level() {
    let warnings = inspect(&template(Some(9))).unwrap().warnings;
    let deep: Vec<&str> = warnings
        .iter()
        .filter(|w| w.id == "HDG-08")
        .map(|w| w.message.as_str())
        .collect();
    assert_eq!(deep.len(), 2);
    assert!(deep[0].starts_with("heading 5 takes the look of heading 4"));
}

#[test]
fn hdg_08_a_short_list_leaves_deep_headings_unnumbered() {
    let (output, warnings) = convert(&profile_package(template(Some(4))), MARKDOWN);
    assert_eq!(
        warnings[0].message,
        "heading 5 takes the look of heading 4 without number: level 5 of its list is missing or unnumbered"
    );
    assert_eq!(warnings.len(), 2);
    let styles = part(&output, "word/styles.xml");
    for id in ["Heading5", "Heading6"] {
        let style = style_xml(&styles, id);
        assert!(
            style.contains(r#"<w:numId w:val="0"/>"#) && style.contains(LOOK),
            "{style}"
        );
    }
}

#[test]
fn hdg_08_deep_headings_inherit_from_the_base_of_the_last_numbered_heading() {
    // Heading 4 takes part of its look from heading 3, a numbered heading.
    let styles = styles(Some("1")).replacen(
        r#"<w:name w:val="heading 4"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:name w:val="heading 4"/><w:basedOn w:val="Heading3"/>"#,
        1,
    );
    let (output, _) = convert(&profile_package(template_with(Some(4), &styles)), MARKDOWN);
    let styles = part(&output, "word/styles.xml");
    for id in ["Heading5", "Heading6"] {
        let style = style_xml(&styles, id);
        assert!(
            style.contains(r#"<w:basedOn w:val="Heading3"/>"#),
            "{style}"
        );
        // The numbering of heading 3 does not reach the unnumbered deep headings.
        assert!(style.contains(r#"<w:numId w:val="0"/>"#), "{style}");
    }
}

#[test]
fn hdg_08_nested_deep_headings_are_extended() {
    let package = profile_package(template(Some(9)));
    let (output, warnings) = convert(
        &package,
        "> ##### Quoted

- item

  ###### Listed
",
    );
    let deep = warnings.iter().filter(|w| w.id == "HDG-08").count();
    assert_eq!(deep, 2, "{warnings:?}");
    let styles = part(&output, "word/styles.xml");
    assert!(style_xml(&styles, "Heading5").contains(r#"<w:ilvl w:val="4"/>"#));
    assert!(style_xml(&styles, "Heading6").contains(r#"<w:ilvl w:val="5"/>"#));
}

#[test]
fn hdg_08_templates_without_a_chain_are_unchanged() {
    let package = profile_package(template(None));
    let (output, warnings) = convert(&package, MARKDOWN);
    assert!(warnings.iter().all(|w| w.id != "HDG-08"), "{warnings:?}");
    let before = part(
        &Package::open(package.word_template().unwrap()).unwrap(),
        "word/styles.xml",
    );
    let after = part(&output, "word/styles.xml");
    assert_eq!(
        style_xml(&after, "Heading5"),
        style_xml(&before, "Heading5")
    );

    // Only the levels the body uses are extended.
    let (output, warnings) = convert(&profile_package(template(Some(9))), "# One\n");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(!part(&output, "word/styles.xml").contains("heading 6"));
}

#[test]
fn hdg_04_manual_numbers_are_stripped_by_default_with_a_chain() {
    let heading = |levels: Option<u8>, options: &str| {
        let markdown = format!("{options}## 1.2 Scope\n");
        let (output, _) = convert(&profile_package(template(levels)), &markdown);
        texts(&output, "word/document.xml").concat()
    };
    let option = |value: bool| format!("---\nformwork:\n  strip_heading_numbers: {value}\n---\n");
    assert_eq!(heading(Some(9), ""), "Scope");
    assert_eq!(heading(None, ""), "1.2 Scope");
    assert_eq!(heading(Some(9), &option(false)), "1.2 Scope");
    assert_eq!(heading(None, &option(true)), "Scope");
}

/// The template whose heading styles are named `Société N` instead of `heading N`, and
/// a profile that maps the heading roles to them.
fn company_package() -> ProfilePackage {
    let mut styles = styles(Some("1"));
    for level in 1..=5 {
        styles = styles.replace(
            &format!(r#"w:val="heading {level}""#),
            &format!(r#"w:val="Société {level}""#),
        );
    }
    let mut package = profile_package(template_with(Some(9), &styles));
    package.profile.styles = HEADINGS
        .into_iter()
        .zip(1..)
        .map(|(role, level)| (role, format!("Société {level}")))
        .collect();
    package
}

#[test]
fn hdg_08_the_chain_follows_the_heading_styles_a_profile_maps() {
    let package = company_package();
    let (output, warnings) = convert(&package, MARKDOWN);
    let messages: Vec<&str> = warnings.iter().map(|w| w.message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "Société 5 takes the look of Société 4 and level 5 of its numbering",
            "Société 6 takes the look of Société 4 and level 6 of its numbering",
        ]
    );
    let styles = part(&output, "word/styles.xml");
    assert!(style_xml(&styles, "Heading5").contains(r#"<w:numId w:val="1"/>"#));
    assert!(styles.contains(r#"<w:name w:val="Société 6"/>"#));
    // Without the mapping the template has no heading styles: no chain.
    let unmapped = profile_package(package.word_template().unwrap().to_vec());
    assert!(
        convert(&unmapped, MARKDOWN)
            .1
            .iter()
            .all(|w| w.id != "HDG-08")
    );
}

#[test]
fn hdg_04_manual_numbers_are_stripped_with_a_chain_of_mapped_styles() {
    let (output, _) = convert(&company_package(), "## 1.2 Scope\n");
    assert_eq!(texts(&output, "word/document.xml").concat(), "Scope");
}

/// A body TOC lists the numbers of numbered headings, as the template TOC does, each
/// followed by a left tab stop past the number at the indent of Formwork's `TOC n`
/// styles (0, 220, 440), so the dot leader runs from the title to the page number.
#[test]
fn tpl_16_a_body_toc_shows_the_heading_numbers_before_a_tab_stop() {
    let package = profile_package(template(Some(9)));
    let (output, _) = convert(&package, "<!-- toc -->\n\n# One\n\n## Two\n\n### Three\n");
    let document = part(&output, "word/document.xml");
    for (number, text, tab) in [
        ("1.", "One", 440),
        ("1.1.", "Two", 880),
        ("1.1.1.", "Three", 1320),
    ] {
        let entry = format!(
            r#"<w:t xml:space="preserve">{number}</w:t><w:tab/><w:t xml:space="preserve">{text}</w:t>"#
        );
        let at = document
            .find(&entry)
            .unwrap_or_else(|| panic!("{entry} missing"));
        let paragraph = &document[document[..at].rfind("<w:p>").unwrap()..at];
        let tab = format!(r#"<w:tabs><w:tab w:val="left" w:pos="{tab}"/><w:tab w:val="right""#);
        assert!(paragraph.contains(&tab), "{tab} missing in {paragraph}");
    }
    // Unnumbered headings keep the dot leader tab alone.
    let (plain, _) = convert(&profile_package(template(None)), "<!-- toc -->\n\n# One\n");
    let document = part(&plain, "word/document.xml");
    assert!(document.contains(r#"<w:tabs><w:tab w:val="right" w:leader="dot""#));
    assert!(!document.contains(r#"<w:tab w:val="left""#));
}

/// A TOC style with a hanging indent, itself or through `w:basedOn`, places the title
/// after the number at that indent: its entries get no tab stop, as Word writes them. A
/// style whose own `w:ind` has no hanging indent gets one.
#[test]
fn tpl_16_a_toc_style_with_a_hanging_indent_places_the_title_itself() {
    let toc = |level: u8, ppr: &str| {
        let based_on = if level == 1 { "Normal" } else { "TOC1" };
        format!(
            r#"<w:style w:type="paragraph" w:styleId="TOC{level}"><w:name w:val="toc {level}"/><w:basedOn w:val="{based_on}"/><w:pPr>{ppr}</w:pPr></w:style>"#
        )
    };
    let styles = styles(Some("1")).replace(
        "</w:styles>",
        &format!(
            "{}{}{}</w:styles>",
            toc(1, r#"<w:ind w:left="567" w:hanging="567"/>"#),
            toc(2, ""),
            toc(3, r#"<w:ind w:left="440"/>"#),
        ),
    );
    let package = profile_package(template_with(Some(9), &styles));
    let (output, _) = convert(&package, "<!-- toc -->\n\n# One\n\n## Two\n\n### Three\n");
    let document = part(&output, "word/document.xml");
    for (number, text, tab) in [
        ("1.", "One", None),
        ("1.1.", "Two", None),
        ("1.1.1.", "Three", Some(1320)),
    ] {
        let entry = format!(
            r#"<w:t xml:space="preserve">{number}</w:t><w:tab/><w:t xml:space="preserve">{text}</w:t>"#
        );
        let at = document
            .find(&entry)
            .unwrap_or_else(|| panic!("{entry} missing"));
        let paragraph = &document[document[..at].rfind("<w:p>").unwrap()..at];
        let tabs = match tab {
            Some(tab) => {
                format!(r#"<w:tabs><w:tab w:val="left" w:pos="{tab}"/><w:tab w:val="right""#)
            }
            None => r#"<w:tabs><w:tab w:val="right""#.to_owned(),
        };
        assert!(paragraph.contains(&tabs), "{tabs} missing in {paragraph}");
    }
}

/// `package` with `layout.headings.numbering` set to `on`.
fn numbering_rule(mut package: ProfilePackage, on: bool) -> ProfilePackage {
    package.profile.layout =
        serde_json::from_value(serde_json::json!({ "headings": { "numbering": on } })).unwrap();
    package
}

/// The TOC numbers of one heading of each level 1 to 6 in `output`.
fn toc_numbers(output: &Package) -> Vec<Option<String>> {
    let entries: Vec<TocEntry> = (1..=6)
        .map(|level| TocEntry {
            level,
            content: Vec::new(),
            bookmark: String::new(),
        })
        .collect();
    heading_numbers(output, &profile_package(Vec::new()).profile, &entries).unwrap()
}

#[test]
fn lay_18_numbering_off_leaves_no_chain() {
    let package = numbering_rule(profile_package(template(Some(9))), false);
    let markdown = "# One\n\n## 1.2 Scope\n\n##### Five\n";
    let (output, warnings) = convert(&package, markdown);
    // No chain: no deep heading is numbered (HDG-08), and nothing warns.
    assert!(warnings.is_empty(), "{warnings:?}");
    let styles = part(&output, "word/styles.xml");
    for ilvl in 0..4 {
        let style = style_xml(&styles, &format!("Heading{}", ilvl + 1));
        assert_eq!(
            child(&style, "w:pPr"),
            format!("<w:pPr>{}</w:pPr>", heading_ppr(ilvl, None)).replace(
                "<w:keepNext/>",
                r#"<w:keepNext/><w:numPr><w:numId w:val="0"/></w:numPr>"#
            )
        );
    }
    // `heading 5` was not numbered (LAY-05).
    let template_styles = part(
        &Package::open(package.word_template().unwrap()).unwrap(),
        "word/styles.xml",
    );
    assert_eq!(
        style_xml(&styles, "Heading5"),
        style_xml(&template_styles, "Heading5")
    );
    // Manual numbers stay (HDG-04) and the TOC shows none (TPL-16).
    assert!(texts(&output, "word/document.xml").contains(&"1.2 Scope".to_owned()));
    assert!(toc_numbers(&output).iter().all(Option::is_none));
    let back = docx_to_markdown(
        &markdown_to_docx(
            markdown,
            Path::new("."),
            &package,
            &[],
            true,
            None,
            &NoRenderer,
        )
        .unwrap()
        .value,
        &package.profile,
        Path::new("back.md"),
    )
    .unwrap();
    assert!(back.value.markdown.contains("## 1.2 Scope\n"));
}

#[test]
fn lay_18_numbering_on_numbers_a_template_without_a_chain() {
    let package = numbering_rule(profile_package(template(None)), true);
    let (output, warnings) = convert(&package, &format!("{MARKDOWN}\n## 1.2 Scope\n"));
    // `heading 6`, used and missing, is added (TPL-15); the chain has six levels, so
    // HDG-08 has nothing to extend, and the manual number is stripped (HDG-04).
    let ids: Vec<&str> = warnings.iter().map(|w| w.id).collect();
    assert_eq!(ids, ["TPL-15", "HDG-04"], "{warnings:?}");
    let numbering = part(&output, "word/numbering.xml");
    assert!(numbering.contains(&default_heading_list(&[
        Some("Heading1"),
        Some("Heading2"),
        Some("Heading3"),
        Some("Heading4"),
        Some("Heading5"),
        Some("Heading6"),
    ])));
    let styles = part(&output, "word/styles.xml");
    for ilvl in 0..6 {
        let style = style_xml(&styles, &format!("Heading{}", ilvl + 1));
        assert!(
            style.contains(&format!(
                r#"<w:numPr><w:ilvl w:val="{ilvl}"/><w:numId w:val="1"/></w:numPr>"#
            )),
            "{style}"
        );
    }
    assert!(!texts(&output, "word/document.xml").contains(&"1.2 Scope".to_owned()));
    assert_eq!(toc_numbers(&output)[2].as_deref(), Some("1.1.1."));
    // Used by no heading, `heading 6` is added without a warning.
    let (_, warnings) = convert(&package, "# One\n");
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn lay_05_lay_18_numbering_on_keeps_a_numbered_chain() {
    let numbered = profile_package(template(Some(9)));
    let (plain, plain_warnings) = convert(&numbered, MARKDOWN);
    let (output, warnings) = convert(&numbering_rule(numbered, true), MARKDOWN);
    assert_eq!(
        part(&output, "word/styles.xml"),
        part(&plain, "word/styles.xml")
    );
    assert_eq!(
        part(&output, "word/numbering.xml"),
        part(&plain, "word/numbering.xml")
    );
    assert_eq!(warnings, plain_warnings);
}
