//! Tests of the layout rules and their reading and writing.

use super::*;

/// The YAML of the proposal (§4.1), every rule set.
const FULL: &str = "tables:\n  width: content\n  split_rows: false\nheadings:\n  \
                        page_break_before:\n  - 1\n  page_break_after:\n  - 2\n  \
                        keep_with_next: true\nwidow_control: true\ntoc_levels: 3\n";

#[test]
fn the_record_reads_and_writes_every_rule() {
    let record: Layout = serde_saphyr::from_str(FULL).unwrap();
    assert_eq!(record.tables.width, Some(TableWidth::Content));
    assert_eq!(record.tables.split_rows, Some(false));
    assert_eq!(
        record.headings.page_break_before,
        Some(HeadingLevels(vec![1]))
    );
    assert_eq!(record.toc_levels, Some(TocLevels(3)));
    assert_eq!(serde_saphyr::to_string(&record).unwrap(), FULL);

    // `[]` is a value: it removes the template's breaks.
    let none: Layout = serde_saphyr::from_str("headings: {page_break_before: []}\n").unwrap();
    assert_eq!(
        none.headings.page_break_before,
        Some(HeadingLevels(Vec::new()))
    );
    let again: Layout = serde_saphyr::from_str(&serde_saphyr::to_string(&none).unwrap()).unwrap();
    assert_eq!(again, none);
    assert_eq!(
        none.rules().page_break_before,
        [Toggle::Off; HEADING_LEVELS]
    );

    // Levels are kept in order; unknown keys are ignored, as in the rest of a profile,
    // so a Formwork that predates a heading rule (4.4 and `page_break_after`) still
    // reads the record.
    let unordered: Layout = serde_saphyr::from_str(
        "headings: {page_break_before: [3, 1], spacing: 2}\nmargins: wide\n",
    )
    .unwrap();
    assert_eq!(
        unordered.headings.page_break_before,
        Some(HeadingLevels(vec![1, 3]))
    );
    assert!(Layout::default().is_unset());
    assert!(!unordered.is_unset());
    let off = Layout {
        enabled: false,
        ..Layout::default()
    };
    assert_eq!(serde_saphyr::to_string(&off).unwrap(), "enabled: false\n");
    assert_eq!(
        serde_saphyr::from_str::<Layout>("enabled: false\n").unwrap(),
        off
    );
}

#[test]
fn unset_rules_leave_the_template_and_tables_fit_their_content() {
    let rules = Layout::default().rules();
    assert_eq!(rules.table_width, None);
    assert_eq!(
        rules,
        LayoutRules {
            table_width: None,
            ..LayoutRules::OFF
        }
    );

    let record: Layout = serde_saphyr::from_str(FULL).unwrap();
    let rules = record.rules();
    assert_eq!(rules.split_rows, Toggle::Off);
    assert_eq!(
        rules.page_break_before,
        [
            Toggle::On,
            Toggle::Off,
            Toggle::Off,
            Toggle::Off,
            Toggle::Off,
            Toggle::Off
        ]
    );
    assert_eq!(
        rules.page_break_after,
        [false, true, false, false, false, false]
    );
    assert_eq!(rules.keep_with_next, Toggle::On);
    assert_eq!(rules.widow_control, Toggle::On);
    assert_eq!(rules.toc_levels, Some(3));
    // `[]` breaks after no heading, as unset does: a template never does it (LAY-12).
    let none: Layout = serde_saphyr::from_str("headings: {page_break_after: []}\n").unwrap();
    assert_eq!(none.rules().page_break_after, [false; HEADING_LEVELS]);
    assert!(!none.is_unset());

    let page: Layout = serde_saphyr::from_str("tables: {width: page}\n").unwrap();
    assert_eq!(page.rules().table_width, Some(TableWidth::Page));
    // Turned off, nothing applies, the table width included.
    let off = Layout {
        enabled: false,
        ..record
    };
    assert_eq!(off.rules(), LayoutRules::OFF);
}

#[test]
fn invalid_rules_fail_with_a_clear_error() {
    for (yaml, error) in [
        (
            "headings: {page_break_before: [0]}\n",
            "heading level 0 is not between 1 and 6",
        ),
        (
            "headings: {page_break_before: [1, 7]}\n",
            "heading level 7 is not between 1 and 6",
        ),
        (
            "headings: {page_break_before: [2, 1, 2]}\n",
            "page_break_before: heading level 2 is listed twice",
        ),
        (
            "headings: {page_break_after: [0]}\n",
            "page_break_after: heading level 0 is not between 1 and 6",
        ),
        (
            "headings: {page_break_after: [3, 3]}\n",
            "page_break_after: heading level 3 is listed twice",
        ),
        ("toc_levels: 0\n", "toc_levels: 0 is not between 1 and 9"),
        ("toc_levels: 10\n", "toc_levels: 10 is not between 1 and 9"),
        ("tables: {width: wide}\n", "wide"),
    ] {
        let message = serde_saphyr::from_str::<Layout>(yaml)
            .unwrap_err()
            .to_string();
        assert!(message.contains(error), "{yaml}: {message}");
    }
}

/// Every 4.7 rule set, as Formwork writes it.
const FULL_4_7: &str = "tables:\n  cell_padding:\n    horizontal: 0.25cm\n    vertical: 2pt\n  \
                            borders: horizontal\nimages:\n  max_width: 80\n  align: center\n  \
                            captions: true\nbody:\n  first_line_indent: 1.5cm\n  justify: true\n  \
                            line_spacing: 1.15\nheadings:\n  numbering: false\n";

#[test]
fn the_4_7_rules_read_write_and_resolve() {
    let record: Layout = serde_saphyr::from_str(FULL_4_7).unwrap();
    assert_eq!(serde_saphyr::to_string(&record).unwrap(), FULL_4_7);
    let rules = record.rules();
    assert_eq!(rules.image_max_width, 80);
    assert_eq!(rules.image_align, Some(ImageAlign::Center));
    assert!(rules.captions);
    // 0.25 cm is 141.7 twips, 2 pt is 40.
    assert_eq!(
        rules.cell_padding,
        Padding {
            horizontal: Some(142),
            vertical: Some(40)
        }
    );
    assert_eq!(rules.table_borders, Some(TableBorders::Horizontal));
    assert_eq!(
        rules.body,
        BodyRules {
            first_line_indent: Some(850),
            justify: Toggle::On,
            line_spacing: Some(276),
        }
    );
    assert!(!rules.body.is_unset());
    assert_eq!(rules.heading_numbering, Toggle::Off);

    // Lengths come back as written, in their unit, without trailing zeros; a bare 0
    // needs none.
    for (written, read) in [
        ("1.50cm", "1.5cm"),
        ("12 pt", "12pt"),
        ("0.5in", "0.5in"),
        ("5mm", "5mm"),
        ("0", "0cm"),
        ("0.05cm", "0.05cm"),
    ] {
        let yaml = format!("body: {{first_line_indent: {written}}}\n");
        let record: Layout = serde_saphyr::from_str(&yaml).unwrap();
        let indent = record.body.first_line_indent.unwrap();
        assert_eq!(indent.to_string(), read, "{written}");
    }
    let single: Layout = serde_saphyr::from_str("body: {line_spacing: 1}\n").unwrap();
    assert_eq!(single.rules().body.line_spacing, Some(240));
    assert_eq!(
        serde_saphyr::from_str::<Layout>(&serde_saphyr::to_string(&single).unwrap()).unwrap(),
        single
    );

    // `captions: false` is the same as unset: a template never captions (LAY-19).
    let no_captions: Layout = serde_saphyr::from_str("images: {captions: false}\n").unwrap();
    assert!(!no_captions.is_unset());
    assert!(!no_captions.rules().captions);
    // Turned off, none applies.
    let off = Layout {
        enabled: false,
        ..record
    };
    assert_eq!(off.rules(), LayoutRules::OFF);
}

#[test]
fn a_4_6_record_resolves_as_in_4_6() {
    let record: Layout = serde_saphyr::from_str(FULL).unwrap();
    assert!(record.images.is_unset() && record.body.is_unset());
    assert!(record.tables.cell_padding.is_unset());
    assert_eq!(serde_saphyr::to_string(&record).unwrap(), FULL);
    let rules = record.rules();
    assert_eq!(
        (
            rules.image_max_width,
            rules.image_align,
            rules.captions,
            rules.cell_padding,
            rules.table_borders,
            rules.body,
            rules.heading_numbering,
        ),
        (
            LayoutRules::OFF.image_max_width,
            LayoutRules::OFF.image_align,
            LayoutRules::OFF.captions,
            LayoutRules::OFF.cell_padding,
            LayoutRules::OFF.table_borders,
            LayoutRules::OFF.body,
            LayoutRules::OFF.heading_numbering,
        )
    );
}

#[test]
fn invalid_4_7_rules_name_their_key() {
    for (yaml, error) in [
        (
            "images: {max_width: 5}\n",
            "max_width: 5 is not between 10 and 100",
        ),
        (
            "images: {max_width: 101}\n",
            "max_width: 101 is not between 10 and 100",
        ),
        (
            "images: {max_width: 1000}\n",
            "max_width: 1000 is not between 10 and 100",
        ),
        ("images: {align: justify}\n", "justify"),
        (
            "body: {first_line_indent: 6cm}\n",
            "first_line_indent: 6cm is not between 0 and 5cm",
        ),
        (
            "body: {first_line_indent: \"1,5cm\"}\n",
            "first_line_indent: `1,5cm` is not a length",
        ),
        (
            "body: {first_line_indent: 2}\n",
            "first_line_indent: `2` is not a length",
        ),
        (
            "body: {first_line_indent: 1.255cm}\n",
            "first_line_indent: `1.255cm` is not a length",
        ),
        (
            "body: {first_line_indent: -1cm}\n",
            "first_line_indent: `-1cm` is not a length",
        ),
        (
            "body: {line_spacing: 0.5}\n",
            "line_spacing: 0.5 is not between 1 and 3",
        ),
        (
            "body: {line_spacing: 1.125}\n",
            "line_spacing: 1.125 has more than two decimals",
        ),
        (
            "tables: {cell_padding: {horizontal: 3cm}}\n",
            "cell_padding.horizontal: 3cm is not between 0 and 2cm",
        ),
        (
            "tables: {cell_padding: {vertical: 1em}}\n",
            "cell_padding.vertical: `1em` is not a length",
        ),
        ("tables: {borders: double}\n", "double"),
    ] {
        let message = serde_saphyr::from_str::<Layout>(yaml)
            .unwrap_err()
            .to_string();
        assert!(message.contains(error), "{yaml}: {message}");
    }
}

#[test]
fn each_4_7_rule_counts_in_the_profile_hash() {
    let package = crate::family::built_in_default().unwrap();
    let hash = package.hash().unwrap();
    let mut changed = package.clone();
    let variant = changed.family.variants.values_mut().next().unwrap();
    variant.layout = serde_saphyr::from_str("images: {captions: true}\n").unwrap();
    let captions = changed.hash().unwrap();
    assert_ne!(captions, hash);
    let variant = changed.family.variants.values_mut().next().unwrap();
    variant.layout = serde_saphyr::from_str("body: {first_line_indent: 1cm}\n").unwrap();
    assert_ne!(changed.hash().unwrap(), captions);
    assert_ne!(changed.hash().unwrap(), hash);
    let variant = changed.family.variants.values_mut().next().unwrap();
    variant.layout = Layout::default();
    assert_eq!(changed.hash().unwrap(), hash);
}

#[test]
fn lay_20_lay_21_rules_read_write_and_resolve_off_when_unset() {
    let yaml = "tables:\n  align_numbers: true\nlists:\n  keep_with_intro: true\n";
    let record: Layout = serde_saphyr::from_str(yaml).unwrap();
    assert_eq!(serde_saphyr::to_string(&record).unwrap(), yaml);
    let rules = record.rules();
    assert!(rules.align_numbers && rules.keep_list_intro);
    // Unset and `false` are the same: no template does either.
    let unset = Layout::default().rules();
    assert!(!unset.align_numbers && !unset.keep_list_intro);
    let off: Layout =
        serde_saphyr::from_str("tables: {align_numbers: false}\nlists: {keep_with_intro: false}\n")
            .unwrap();
    assert!(!off.is_unset());
    assert!(!off.rules().align_numbers && !off.rules().keep_list_intro);
    // Turned off, neither applies.
    let disabled = Layout {
        enabled: false,
        ..record
    };
    assert_eq!(disabled.rules(), LayoutRules::OFF);
}

#[test]
fn page_numbers_read_and_write_each_setting() {
    let yaml = "enabled: true\nformat: page_of_total\nposition: center\n";
    let record: PageNumbers = serde_saphyr::from_str(yaml).unwrap();
    assert_eq!(
        record,
        PageNumbers {
            enabled: Some(true),
            format: Some(PageNumberFormat::PageOfTotal),
            position: Some(PageNumberPosition::Center),
        }
    );
    assert_eq!(serde_saphyr::to_string(&record).unwrap(), yaml);
    let of_total: PageNumbers = serde_saphyr::from_str("format: of_total\n").unwrap();
    assert_eq!(of_total.format, Some(PageNumberFormat::OfTotal));
    assert!(PageNumbers::default().is_unset() && !of_total.is_unset());
    let message = serde_saphyr::from_str::<PageNumbers>("position: middle\n")
        .unwrap_err()
        .to_string();
    assert!(message.contains("middle"), "{message}");
    assert_eq!(TemplatePageFormat::Custom.known(), None);
    assert_eq!(
        TemplatePageFormat::OfTotal.known(),
        Some(PageNumberFormat::OfTotal)
    );
}

#[test]
fn the_report_reads_as_json() {
    let mut report = LayoutReport::default();
    report.page_break_before[0] = RuleReport {
        state: TemplateState::On,
        sources: vec![RuleSource::Style {
            name: "heading 1".into(),
        }],
    };
    report.outside_body.push(OutsideBody {
        level: 1,
        style: "heading 1".into(),
        text: "Cover title".into(),
    });
    report.page_numbers = Some(TemplatePageNumber {
        part: PageNumberPart::Footer,
        format: TemplatePageFormat::Custom,
        position: PageNumberPosition::Right,
        text: "Pg. 3 – Acme".into(),
        alone: true,
    });
    let json = serde_json::to_value(&report).unwrap();
    assert_eq!(
        json["page_numbers"],
        serde_json::json!({ "part": "footer", "format": "custom", "position": "right", "text": "Pg. 3 – Acme", "alone": true })
    );
    assert_eq!(
        json["page_break_before"][0],
        serde_json::json!({ "state": "on", "sources": [{ "kind": "style", "name": "heading 1" }] })
    );
    assert_eq!(json["table_width"]["state"], "unset");
    assert_eq!(json["toc_levels"], serde_json::Value::Null);
    assert_eq!(json["outside_body"][0]["text"], "Cover title");
    let again: LayoutReport = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(again, report);
    // A report of Formwork 4.0 has no page numbers.
    let mut older = json;
    older.as_object_mut().unwrap().remove("page_numbers");
    let older: LayoutReport = serde_json::from_value(older).unwrap();
    assert_eq!(older.page_numbers, None);
}

#[test]
fn lay_17_lay_18_lay_19_reports_read_without_their_fields_and_give_lengths_in_cm() {
    let mut report = LayoutReport {
        first_line_indent: ValueReport {
            value: Some(report_length(-357)),
            sources: vec![RuleSource::DocDefaults],
        },
        ..LayoutReport::default()
    };
    report.heading_numbering.state = TemplateState::On;
    report.caption_style = true;
    let json = serde_json::to_value(&report).unwrap();
    assert_eq!(
        json["first_line_indent"],
        serde_json::json!({ "value": "-0.63cm", "sources": [{ "kind": "doc_defaults" }] })
    );
    assert_eq!(json["line_spacing"]["value"], serde_json::Value::Null);
    assert_eq!(json["heading_numbering"]["state"], "on");
    // A report of Formwork 4.6 has none of the 4.7 fields.
    let mut older = json;
    for key in [
        "first_line_indent",
        "line_spacing",
        "justify",
        "heading_numbering",
        "caption_style",
    ] {
        older.as_object_mut().unwrap().remove(key);
    }
    let older: LayoutReport = serde_json::from_value(older).unwrap();
    assert_eq!(older.heading_numbering, RuleReport::default());
    assert!(!older.caption_style);
    assert_eq!(report_length(567), "1cm");
    assert_eq!(report_length(108), "0.19cm");
    assert_eq!(report_length(0), "0cm");
}
