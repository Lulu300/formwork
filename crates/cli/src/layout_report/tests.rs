//! Tests of the layout report as text.

use super::*;

fn rule(state: TemplateState, sources: Vec<RuleSource>) -> RuleReport {
    RuleReport { state, sources }
}

#[test]
fn the_layout_text_names_each_state_and_source() {
    let mut report = LayoutReport {
        table_width: rule(
            TemplateState::Off,
            vec![RuleSource::Style {
                name: "Table Grid".into(),
            }],
        ),
        widow_control: rule(TemplateState::Mixed, vec![RuleSource::DocDefaults]),
        page_break_after_toc: rule(TemplateState::On, vec![RuleSource::PageBreak]),
        toc_levels: Some(2),
        ..LayoutReport::default()
    };
    report.page_break_before = std::array::from_fn(|_| rule(TemplateState::Off, Vec::new()));
    let text = layout_text(&report, Some("fr"));
    for line in [
        "\n# Layout: what the template of the fr variant already does",
        "\n#   tables.width: page (style \"Table Grid\"), a hint only\n",
        "\n#   tables.split_rows: unset\n",
        "\n#   tables.align_numbers: never: only the Markdown aligns the columns of the \
         tables Formwork writes (LAY-20)\n",
        "\n#   lists.keep_with_intro: never: no style can tell the paragraph that \
         introduces a list (LAY-21)\n",
        "\n#   headings.page_break_before: level 1 off; level 2 off; level 3 off; \
         level 4 off; level 5 off; level 6 off\n",
        "\n#   headings.page_break_after: never: no style can break after a paragraph \
         (LAY-12)\n",
        "\n#   widow_control: mixed (document defaults)\n",
        "\n#   toc_levels: 2\n",
        "\n#   options.page_break_after_toc: on (page break)\n",
        "\n#   page_numbers: none on the body's pages\n",
        "\n#   images.caption_style: no caption style in the template: Formwork adds its own (LAY-19)\n",
    ] {
        assert!(text.contains(line), "{line}\n{text}");
    }
    assert!(
        text.lines()
            .skip(1)
            .all(|line| line.starts_with('#') || line.is_empty())
    );
}

#[test]
fn the_layout_text_names_the_page_numbers_and_a_shared_line() {
    let mut report = LayoutReport {
        page_numbers: Some(formwork_core::layout::TemplatePageNumber {
            part: formwork_core::layout::PageNumberPart::Footer,
            format: formwork_core::layout::TemplatePageFormat::OfTotal,
            position: formwork_core::layout::PageNumberPosition::Right,
            text: "3 / 12".into(),
            alone: true,
        }),
        ..LayoutReport::default()
    };
    let line = "\n#   page_numbers: of_total in the footer, right: \"3 / 12\"\n";
    assert!(layout_text(&report, None).contains(line));
    report.page_numbers.as_mut().unwrap().alone = false;
    assert!(
        layout_text(&report, None).contains("; it shares its line, so Formwork never changes it\n")
    );
}
