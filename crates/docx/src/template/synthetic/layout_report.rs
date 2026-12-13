//! Tests of the layout report: what a template already does for each layout rule, on
//! small synthetic templates. All content is made up.

use formwork_core::Profile;
use formwork_core::layout::{
    LayoutReport, OutsideBody, PaddingReport, RuleReport, RuleSource, TemplateState, ValueReport,
};
use formwork_core::profile::{Body, BodyStart, StyleRole};

use super::{NAMESPACES, build, p, profile, template};
use crate::template_layout;

/// A TOC field listing `levels` (`\o "1-n"`), else without `\o`.
fn toc(levels: Option<u8>) -> String {
    let outline = levels.map_or_else(String::new, |n| format!(r#"\o "1-{n}" "#));
    format!(
        r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> TOC {outline}\h </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>Entry</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#
    )
}

/// A paragraph in the style `id`.
fn styled(id: &str, text: &str) -> String {
    format!(r#"<w:p><w:pPr><w:pStyle w:val="{id}"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#)
}

/// A one-cell sample table of `width` type (`auto`, `pct`, `dxa`, or none), its rows
/// given as `w:trPr` content.
fn sample_table(width: Option<&str>, rows: &[&str]) -> String {
    let width = width.map_or_else(String::new, |kind| {
        format!(r#"<w:tblPr><w:tblW w:w="0" w:type="{kind}"/></w:tblPr>"#)
    });
    let rows: String = rows
        .iter()
        .map(|trpr| {
            format!(
                "<w:tr><w:trPr>{trpr}</w:trPr><w:tc>{}</w:tc></w:tr>",
                p("x")
            )
        })
        .collect();
    format!(r#"<w:tbl>{width}<w:tblGrid><w:gridCol w:w="3000"/></w:tblGrid>{rows}</w:tbl>"#)
}

/// A paragraph style with its `w:basedOn` and `w:pPr` content.
fn style(id: &str, name: &str, based_on: Option<&str>, ppr: &str) -> String {
    let based_on = based_on.map_or_else(String::new, |base| {
        format!(r#"<w:basedOn w:val="{base}"/>"#)
    });
    format!(
        r#"<w:style w:type="paragraph" w:styleId="{id}"><w:name w:val="{name}"/>{based_on}<w:pPr>{ppr}</w:pPr></w:style>"#
    )
}

/// A styles part: `Normal` with `normal` as its `w:pPr`, `defaults` as the `w:pPr` of the
/// document defaults, then `styles`.
fn styles(defaults: &str, normal: &str, styles: &[String]) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles {NAMESPACES}><w:docDefaults><w:pPrDefault><w:pPr>{defaults}</w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:pPr>{normal}</w:pPr></w:style>{}</w:styles>"#,
        styles.concat()
    )
}

/// Plain `heading 1` and `heading 2` styles.
fn plain_headings() -> Vec<String> {
    vec![
        style("Heading1", "heading 1", Some("Normal"), ""),
        style("Heading2", "heading 2", Some("Normal"), ""),
    ]
}

fn profile_for(start: BodyStart) -> Profile {
    Profile {
        id: "layout".into(),
        name: "Layout".into(),
        template: Some("template.docx".into()),
        output_name: None,
        body: Body { start },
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

/// The report on a template of body `body`, styles `styles` and numbering `numbering`.
fn report_with(
    body: &str,
    styles: &str,
    numbering: Option<&str>,
    profile: &Profile,
) -> LayoutReport {
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document {NAMESPACES}><w:body>{body}<w:sectPr/></w:body></w:document>"#
    );
    template_layout(&build(&document, styles, numbering), profile).unwrap()
}

/// The report on a template whose body follows a TOC of three levels.
fn report(body: &str, styles: &str) -> LayoutReport {
    report_with(
        &format!("{}{body}", toc(Some(3))),
        styles,
        None,
        &profile_for(BodyStart::AfterToc),
    )
}

fn rule(state: TemplateState, sources: Vec<RuleSource>) -> RuleReport {
    RuleReport { state, sources }
}

fn named(name: &str) -> RuleSource {
    RuleSource::Style { name: name.into() }
}

#[test]
fn a_template_that_says_nothing_leaves_every_rule_unset() {
    let report = report_with(
        &p("Text"),
        &styles("", "", &plain_headings()),
        None,
        &profile_for(BodyStart::ReplaceAll),
    );
    assert_eq!(
        report,
        LayoutReport {
            cell_padding: word_padding(),
            ..LayoutReport::default()
        }
    );
    assert_eq!(report.toc_levels, None);
}

#[test]
fn heading_rules_come_from_the_style_that_sets_them_along_based_on() {
    let headings = vec![
        style(
            "Heading1",
            "heading 1",
            Some("Normal"),
            "<w:keepNext/><w:keepLines/><w:pageBreakBefore/>",
        ),
        // Inherits all from heading 1.
        style("Heading2", "heading 2", Some("Heading1"), ""),
        // Turns the break off again.
        style(
            "Heading3",
            "heading 3",
            Some("Heading2"),
            r#"<w:pageBreakBefore w:val="0"/>"#,
        ),
    ];
    let inherited = report(&p("Text"), &styles("", "", &headings));
    let on = rule(TemplateState::On, vec![named("heading 1")]);
    assert_eq!(inherited.page_break_before[0], on);
    assert_eq!(inherited.page_break_before[1], on);
    assert_eq!(
        inherited.page_break_before[2],
        rule(TemplateState::Off, vec![named("heading 3")])
    );
    assert_eq!(inherited.page_break_before[3], RuleReport::default());
    assert_eq!(inherited.keep_with_next, on);

    // A heading style that does not keep with next makes the rule mixed.
    let mut mixed = headings.clone();
    mixed.push(style("Heading4", "heading 4", Some("Normal"), ""));
    assert_eq!(
        report(&p("Text"), &styles("", "", &mixed)).keep_with_next,
        rule(TemplateState::Mixed, vec![named("heading 1")])
    );

    // The rule keeps the lines together too: keep with next alone is only part of it, and
    // keep with next turned off is off whatever the lines do.
    let lines_split = vec![style(
        "Heading1",
        "heading 1",
        Some("Normal"),
        r#"<w:keepNext/><w:keepLines w:val="0"/>"#,
    )];
    assert_eq!(
        report(&p("Text"), &styles("", "", &lines_split)).keep_with_next,
        rule(TemplateState::Mixed, vec![named("heading 1")])
    );
    let next_off = vec![style(
        "Heading1",
        "heading 1",
        Some("Normal"),
        r#"<w:keepNext w:val="0"/><w:keepLines/>"#,
    )];
    assert_eq!(
        report(&p("Text"), &styles("", "", &next_off)).keep_with_next,
        rule(TemplateState::Off, vec![named("heading 1")])
    );
}

#[test]
fn widow_control_comes_from_the_body_style_else_the_document_defaults() {
    let defaults = report(&p("Text"), &styles("<w:widowControl/>", "", &[]));
    assert_eq!(
        defaults.widow_control,
        rule(TemplateState::On, vec![RuleSource::DocDefaults])
    );
    let normal = report(
        &p("Text"),
        &styles("<w:widowControl/>", r#"<w:widowControl w:val="0"/>"#, &[]),
    );
    assert_eq!(
        normal.widow_control,
        rule(TemplateState::Off, vec![named("Normal")])
    );
}

#[test]
fn table_rules_come_from_the_sample_tables_of_the_body() {
    let hint = |state| rule(state, vec![RuleSource::SampleTable]);
    let plain = styles("", "", &[]);
    let keep = "<w:cantSplit/>";
    let auto = report(&sample_table(Some("auto"), &[keep, keep]), &plain);
    assert_eq!(auto.table_width, hint(TemplateState::On));
    assert_eq!(auto.split_rows, hint(TemplateState::Off));
    // No `w:tblW` is an automatic width.
    let missing = report(&sample_table(None, &[""]), &plain);
    assert_eq!(missing.table_width, hint(TemplateState::On));
    assert_eq!(missing.split_rows, RuleReport::default());

    let pct = report(
        &sample_table(Some("pct"), &[r#"<w:cantSplit w:val="0"/>"#]),
        &plain,
    );
    assert_eq!(pct.table_width, hint(TemplateState::Off));
    assert_eq!(pct.split_rows, hint(TemplateState::On));
    let both = format!(
        "{}{}",
        sample_table(Some("dxa"), &[keep]),
        sample_table(Some("auto"), &[""])
    );
    let mixed = report(&both, &plain);
    assert_eq!(mixed.table_width, hint(TemplateState::Mixed));
    assert_eq!(mixed.split_rows, hint(TemplateState::Mixed));

    // A table outside the body is no sample.
    let cover = report_with(
        &format!(
            "{}{}{}",
            sample_table(Some("pct"), &[keep]),
            toc(None),
            p("Text")
        ),
        &plain,
        None,
        &profile_for(BodyStart::AfterToc),
    );
    assert_eq!(cover.table_width, RuleReport::default());
    assert_eq!(cover.split_rows, RuleReport::default());
}

#[test]
fn lay_09_the_table_style_comes_before_the_sample_tables() {
    let table_style = |props: &str| {
        format!(
            r#"<w:style w:type="table" w:styleId="TableGrid"><w:name w:val="Table Grid"/>{props}</w:style>"#
        )
    };
    // Samples that fit their content and may split, under a 100 % wide style that keeps
    // rows whole: what an unset width and split rows write is the style's.
    let sample = sample_table(Some("auto"), &[r#"<w:cantSplit w:val="0"/>"#]);
    let wide = table_style(
        r#"<w:tblPr><w:tblW w:w="5000" w:type="pct"/></w:tblPr><w:trPr><w:cantSplit/></w:trPr>"#,
    );
    let found = report(&sample, &styles("", "", &[wide]));
    assert_eq!(
        found.table_width,
        rule(TemplateState::Off, vec![named("Table Grid")])
    );
    assert_eq!(
        found.split_rows,
        rule(TemplateState::Off, vec![named("Table Grid")])
    );
    // A style that says nothing leaves the samples to speak.
    let plain = report(&sample, &styles("", "", &[table_style("")]));
    assert_eq!(
        plain.table_width,
        rule(TemplateState::On, vec![RuleSource::SampleTable])
    );
}

#[test]
fn toc_levels_and_the_break_after_the_toc_come_from_the_template_toc() {
    let plain = styles("", "", &[]);
    let after_toc = profile_for(BodyStart::AfterToc);
    let report_of = |body: &str| report_with(body, &plain, None, &after_toc);
    let deep = report_of(&format!("{}{}", toc(Some(2)), p("Text")));
    assert_eq!(deep.toc_levels, Some(2));
    assert_eq!(deep.page_break_after_toc, RuleReport::default());
    assert_eq!(
        report_of(&format!("{}{}", toc(None), p("Text"))).toc_levels,
        Some(3)
    );

    // A page break between the TOC and the body.
    let marker = profile_for(BodyStart::Marker);
    let broken = format!(
        r#"{}<w:p><w:r><w:br w:type="page"/></w:r></w:p>{}"#,
        toc(None),
        p("{{body}}")
    );
    assert_eq!(
        report_with(&broken, &plain, None, &marker).page_break_after_toc,
        rule(TemplateState::On, vec![RuleSource::PageBreak])
    );
    // Text between the TOC and the body, with no break, starts no new page.
    let text = format!("{}{}{}", toc(None), p("Fixed text"), p("{{body}}"));
    assert_eq!(
        report_with(&text, &plain, None, &marker).page_break_after_toc,
        RuleReport::default()
    );
    // A TOC after the body is no TOC before it.
    let after = format!("{}{}", p("{{body}}"), toc(None));
    let after = report_with(&after, &plain, None, &marker);
    assert_eq!(after.page_break_after_toc, RuleReport::default());
    assert_eq!(after.toc_levels, Some(3));
}

#[test]
fn lay_02_heading_paragraphs_outside_the_body_are_listed() {
    let headings = vec![
        style("Heading1", "heading 1", Some("Normal"), ""),
        style("CoverTitle", "Cover Title", Some("Heading1"), ""),
        style("TOCHeading", "TOC Heading", Some("Heading1"), ""),
        style("Heading2", "heading 2", Some("Normal"), ""),
    ];
    let cover = format!(
        "{}{}{}",
        styled("CoverTitle", "Acme  annual report"),
        styled("Heading2", "Scope"),
        styled("TOCHeading", "Contents")
    );
    let body = format!(
        "{cover}{}{}",
        toc(None),
        styled("Heading1", "Sample heading")
    );
    let report = report_with(
        &body,
        &styles("", "", &headings),
        None,
        &profile_for(BodyStart::AfterToc),
    );
    let outside = |level, style: &str, text: &str| OutsideBody {
        level,
        style: style.into(),
        text: text.into(),
    };
    assert_eq!(
        report.outside_body,
        [
            outside(1, "Cover Title", "Acme annual report"),
            outside(2, "heading 2", "Scope"),
            outside(1, "TOC Heading", "Contents"),
        ]
    );
}

#[test]
fn the_report_sees_the_styles_learned_from_the_samples() {
    // The sample heading breaks the page by direct formatting (TPL-16).
    let sample = r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/><w:pageBreakBefore/></w:pPr><w:r><w:t>Sample</w:t></w:r></w:p>"#;
    let plain = styles("", "", &plain_headings());
    let learned = report(sample, &plain);
    assert_eq!(
        learned.page_break_before[0],
        rule(TemplateState::On, vec![named("heading 1")])
    );
    let mut profile = profile_for(BodyStart::AfterToc);
    profile.options.styles_from_samples = Some(false);
    let body = format!("{}{sample}", toc(Some(3)));
    let unlearned = report_with(&body, &plain, None, &profile);
    assert_eq!(unlearned.page_break_before[0], RuleReport::default());
}

#[test]
fn hdg_08_deeper_headings_take_the_rules_of_the_last_numbered_one() {
    let numbered = |ilvl: u8, extra: &str| {
        format!(
            r#"<w:keepNext/><w:keepLines/>{extra}<w:numPr><w:ilvl w:val="{ilvl}"/><w:numId w:val="1"/></w:numPr>"#
        )
    };
    let headings = vec![
        style("Heading1", "heading 1", Some("Normal"), &numbered(0, "")),
        style(
            "Heading2",
            "heading 2",
            Some("Normal"),
            &numbered(1, "<w:pageBreakBefore/>"),
        ),
    ];
    let levels: String = (0..6)
        .map(|ilvl| {
            format!(
                r#"<w:lvl w:ilvl="{ilvl}"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/></w:lvl>"#
            )
        })
        .collect();
    let numbering = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:numbering {NAMESPACES}><w:abstractNum w:abstractNumId="0">{levels}</w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num></w:numbering>"#
    );
    let report = report_with(
        &p("Text"),
        &styles("", "", &headings),
        Some(&numbering),
        &profile_for(BodyStart::ReplaceAll),
    );
    assert_eq!(report.page_break_before[0], RuleReport::default());
    for level in 3..=6 {
        assert_eq!(
            report.page_break_before[level - 1],
            rule(TemplateState::On, vec![named(&format!("heading {level}"))]),
            "level {level}"
        );
    }
    // Every heading, extended ones included, keeps with next.
    assert_eq!(report.keep_with_next.state, TemplateState::On);
    assert_eq!(report.keep_with_next.sources.len(), 6);
    let numbered = rule(TemplateState::On, vec![named("heading 1")]);
    assert_eq!(report.heading_numbering, numbered);
    // The report is on the template without the numbering rule (LAY-18).
    let mut off = profile_for(BodyStart::ReplaceAll);
    off.layout.headings.numbering = Some(false);
    let report = report_with(
        &p("Text"),
        &styles("", "", &headings),
        Some(&numbering),
        &off,
    );
    assert_eq!(report.heading_numbering, numbered);
}

#[test]
fn lay_17_body_values_come_from_formwork_body_else_the_body_style_else_the_defaults() {
    let defaults = r#"<w:spacing w:after="120" w:line="276" w:lineRule="auto"/>"#;
    let normal = r#"<w:ind w:left="720" w:hanging="357"/><w:jc w:val="center"/>"#;
    let without = report_with(
        &p("Text"),
        &styles(defaults, normal, &plain_headings()),
        None,
        &profile_for(BodyStart::ReplaceAll),
    );
    let value = |value: &str, source: RuleSource| ValueReport {
        value: Some(value.into()),
        sources: vec![source],
    };
    assert_eq!(without.first_line_indent, value("-0.63cm", named("Normal")));
    assert_eq!(without.line_spacing, value("1.15", RuleSource::DocDefaults));
    assert_eq!(
        without.justify,
        rule(TemplateState::Off, vec![named("Normal")])
    );
    assert_eq!(without.heading_numbering, RuleReport::default());

    // A template baked with the body rules: its `Formwork Body` comes first.
    let mut all = plain_headings();
    all.push(style(
        "CorpsFormwork",
        "Formwork Body",
        Some("Normal"),
        r#"<w:spacing w:line="240" w:lineRule="exact"/><w:jc w:val="both"/>"#,
    ));
    let baked = report_with(
        &p("Text"),
        &styles(defaults, normal, &all),
        None,
        &profile_for(BodyStart::ReplaceAll),
    );
    let body = || named("Formwork Body");
    assert_eq!(baked.first_line_indent, without.first_line_indent);
    assert_eq!(baked.line_spacing, value("exact 12pt", body()));
    assert_eq!(baked.justify, rule(TemplateState::On, vec![body()]));
}

#[test]
fn lay_02_outside_body_follows_the_styles_the_rules_reach() {
    let all = vec![
        style("Heading1", "heading 1", Some("Normal"), ""),
        style("Chapter", "Chapter", Some("Normal"), ""),
        style("Quote", "Quote", Some("Heading1"), ""),
    ];
    let cover = format!(
        "{}{}{}",
        styled("Heading1", "Built-in"),
        styled("Chapter", "Mapped"),
        styled("Quote", "Quoted")
    );
    let body = format!("{cover}{}{}", toc(None), p("Text"));
    let outside = |profile: &Profile| {
        report_with(&body, &styles("", "", &all), None, profile)
            .outside_body
            .into_iter()
            .map(|o| (o.level, o.text))
            .collect::<Vec<_>>()
    };
    // A `Quote` based on `heading 1` takes its rules too.
    let plain = profile_for(BodyStart::AfterToc);
    assert_eq!(
        outside(&plain),
        [(1, "Built-in".to_owned()), (1, "Quoted".to_owned())]
    );
    // Mapped to `Chapter`, level 1 rules no longer reach the built-in style.
    let mut mapped = plain;
    mapped.styles.insert(StyleRole::Heading1, "Chapter".into());
    assert_eq!(outside(&mapped), [(1, "Mapped".to_owned())]);
}

#[test]
fn widow_control_of_a_missing_body_style_comes_from_normal() {
    let mut profile = profile_for(BodyStart::AfterToc);
    profile.styles.insert(StyleRole::Body, "Body Text".into());
    let body = format!("{}{}", toc(None), p("Text"));
    let with_default = styles("<w:widowControl/>", r#"<w:widowControl w:val="0"/>"#, &[]);
    // LibreOffice marks no default style: the added body style is based on `Normal` anyway.
    let without_default = with_default.replace(r#" w:default="1""#, "");
    for styles in [with_default, without_default] {
        assert_eq!(
            report_with(&body, &styles, None, &profile).widow_control,
            rule(TemplateState::Off, vec![named("Normal")])
        );
    }
}

#[test]
fn a_width_without_a_type_spans_the_page() {
    let table = r#"<w:tbl><w:tblPr><w:tblW w:w="9000"/></w:tblPr><w:tblGrid><w:gridCol w:w="9000"/></w:tblGrid><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#;
    assert_eq!(
        report(table, &styles("", "", &[])).table_width,
        rule(TemplateState::Off, vec![RuleSource::SampleTable])
    );
}

#[test]
fn tpl_18_a_continuous_section_after_the_toc_is_no_break() {
    // A section's type is in the `w:sectPr` that ends it: here the one after the body.
    let section = |kind: &str| format!("<w:p><w:pPr><w:sectPr>{kind}</w:sectPr></w:pPr></w:p>");
    let continuous = section(r#"<w:type w:val="continuous"/>"#);
    let marker = profile_for(BodyStart::Marker);
    let plain = styles("", "", &[]);
    let gap = |after: &str| {
        let body = format!("{}{}{}{after}", toc(None), section(""), p("{{body}}"));
        report_with(&body, &plain, None, &marker).page_break_after_toc
    };
    assert_eq!(gap(&continuous), RuleReport::default());
    assert_eq!(
        gap(""),
        rule(TemplateState::On, vec![RuleSource::PageBreak])
    );
}

#[test]
fn the_synthetic_template_reports_its_toc_and_nothing_else() {
    let report = template_layout(&template(), &profile()).unwrap();
    assert_eq!(
        report,
        LayoutReport {
            toc_levels: Some(2),
            cell_padding: word_padding(),
            ..LayoutReport::default()
        }
    );
}

/// Word's own cell padding, which a template that sets none gives (LAY-15).
fn word_padding() -> ValueReport<PaddingReport> {
    padding("0.19cm", "0cm", vec![])
}

fn padding(
    horizontal: &str,
    vertical: &str,
    sources: Vec<RuleSource>,
) -> ValueReport<PaddingReport> {
    ValueReport {
        value: Some(PaddingReport {
            horizontal: horizontal.into(),
            vertical: vertical.into(),
        }),
        sources,
    }
}

/// A table style named `Table Grid`, the profile's, with `tbl_pr` and `extra`.
fn table_style(based_on: Option<&str>, tbl_pr: &str, extra: &str) -> String {
    let based_on = based_on.map_or_else(String::new, |base| {
        format!(r#"<w:basedOn w:val="{base}"/>"#)
    });
    format!(
        r#"<w:style w:type="table" w:styleId="TableGrid"><w:name w:val="Table Grid"/>{based_on}<w:tblPr>{tbl_pr}</w:tblPr>{extra}</w:style>"#
    )
}

#[test]
fn lay_14_a_picture_paragraph_without_the_rule_follows_the_body_style_alignment() {
    let none = report(&p("x"), &styles("", "", &[]));
    assert_eq!(none.image_align, ValueReport::default());
    let centred = report(&p("x"), &styles("", r#"<w:jc w:val="center"/>"#, &[]));
    assert_eq!(
        centred.image_align,
        ValueReport {
            value: Some("center".into()),
            sources: vec![named("Normal")]
        }
    );
    // `end` is right; the document defaults count too.
    let defaults = report(&p("x"), &styles(r#"<w:jc w:val="end"/>"#, "", &[]));
    assert_eq!(defaults.image_align.value.as_deref(), Some("right"));
    assert_eq!(defaults.image_align.sources, [RuleSource::DocDefaults]);
}

#[test]
fn lay_19_the_report_says_whether_the_template_has_the_caption_style() {
    assert!(!report(&p("x"), &styles("", "", &[])).caption_style);
    // Found by name, whatever the case and the id (TPL-15).
    let caption =
        r#"<w:style w:type="paragraph" w:styleId="Legende"><w:name w:val="Caption"/></w:style>"#;
    assert!(report(&p("x"), &styles("", "", &[caption.to_owned()])).caption_style);
}

#[test]
fn lay_15_the_cell_padding_comes_from_the_table_style_chain_then_the_default_table_style() {
    let mar = |sides: &str| format!("<w:tblCellMar>{sides}</w:tblCellMar>");
    let base = r#"<w:style w:type="table" w:default="1" w:styleId="TableNormal"><w:name w:val="Normal Table"/><w:tblPr><w:tblCellMar><w:top w:w="57" w:type="dxa"/><w:left w:w="200" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style>"#;
    let with = |own: String| report(&p("x"), &styles("", "", &[base.to_owned(), own]));
    // The style sets the sides pair by pair; the other pair comes from the default style.
    let own = table_style(None, &mar(r#"<w:left w:w="283" w:type="dxa"/>"#), "");
    assert_eq!(
        with(own).cell_padding,
        padding(
            "0.5cm",
            "0.1cm",
            vec![named("Table Grid"), named("Normal Table")]
        )
    );
    // Along `basedOn`.
    let chained = table_style(Some("TableNormal"), "", "");
    assert_eq!(
        with(chained).cell_padding,
        padding("0.35cm", "0.1cm", vec![named("Normal Table")])
    );
}

#[test]
fn lay_16_a_table_style_that_draws_a_border_makes_the_default_borders_a_no_op() {
    let drawn = |tbl_pr: &str, extra: &str| {
        report(
            &p("x"),
            &styles("", "", &[table_style(None, tbl_pr, extra)]),
        )
        .table_borders
    };
    let single = r#"<w:tblBorders><w:top w:val="single" w:sz="4" w:space="0" w:color="auto"/></w:tblBorders>"#;
    let on = rule(TemplateState::On, vec![named("Table Grid")]);
    assert_eq!(drawn(single, ""), on);
    // A conditional format counts too, in its table or cell borders.
    let first_row =
        |inner: &str| format!(r#"<w:tblStylePr w:type="firstRow">{inner}</w:tblStylePr>"#);
    let cell =
        first_row(r#"<w:tcPr><w:tcBorders><w:bottom w:val="single"/></w:tcBorders></w:tcPr>"#);
    assert_eq!(drawn("", &cell), on);
    // Borders set to `nil` draw nothing, and so does a style without any.
    let nil = r#"<w:tblBorders><w:top w:val="nil"/></w:tblBorders>"#;
    assert_eq!(drawn(nil, ""), RuleReport::default());
    assert_eq!(drawn("", ""), RuleReport::default());
}
