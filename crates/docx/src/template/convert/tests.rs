//! Tests of the title and the headings of a conversion.

use super::prepare::first_h1;
use super::*;
use crate::parse_markdown;
use crate::write::plain_text;
use formwork_core::FrontMatter;
use formwork_core::profile::FirstH1;

/// The title and the number of body blocks after `first_h1`.
fn after_first_h1(
    markdown: &str,
    title: Option<&str>,
    option: Option<FirstH1>,
) -> (Option<String>, usize) {
    let mut blocks = parse_markdown(markdown).value;
    let mut fm = FrontMatter {
        title: title.map(Into::into),
        ..FrontMatter::default()
    };
    first_h1(&mut blocks, &mut fm, option);
    (fm.title, blocks.len())
}

#[test]
fn hdg_05_title_takes_the_heading_out_only_when_redundant() {
    let doc = "# My *title*\n\nText\n";
    for option in [None, Some(FirstH1::Title)] {
        // No title: the heading becomes the title.
        assert_eq!(
            after_first_h1(doc, None, option),
            (Some("My title".into()), 1)
        );
        // The same text: a duplicate, removed.
        assert_eq!(
            after_first_h1(doc, Some("My title"), option),
            (Some("My title".into()), 1)
        );
        // A different heading stays in the body.
        assert_eq!(
            after_first_h1(doc, Some("Other"), option),
            (Some("Other".into()), 2)
        );
    }
    // Only a leading level-1 heading counts.
    assert_eq!(after_first_h1("Text\n\n# H\n", None, None), (None, 2));
    assert_eq!(after_first_h1("## H\n", None, None), (None, 1));
}

#[test]
fn hdg_05_heading_keeps_the_heading_and_keep_changes_nothing() {
    let doc = "# Heading\n\nText\n";
    let heading = Some(FirstH1::Heading);
    assert_eq!(
        after_first_h1(doc, None, heading),
        (Some("Heading".into()), 2)
    );
    assert_eq!(
        after_first_h1(doc, Some("Heading"), heading),
        (Some("Heading".into()), 2)
    );
    assert_eq!(after_first_h1(doc, None, Some(FirstH1::Keep)), (None, 2));
    assert_eq!(
        after_first_h1(doc, Some("Heading"), Some(FirstH1::Keep)),
        (Some("Heading".into()), 2)
    );
}

#[test]
fn hdg_04_manual_heading_numbers_are_stripped() {
    let mut blocks = parse_markdown("## 1.2 Scope\n\n# 2024 plan\n\n## 1.2.\n").value;
    let warnings = strip_heading_numbers(&mut blocks);
    assert_eq!(warnings.len(), 1);
    assert_eq!(
        warnings[0].message,
        "The manual number `1.2` is removed from the heading `Scope`; the template numbers headings itself"
    );
    let texts: Vec<String> = blocks
        .iter()
        .map(|b| match b {
            Block::Heading { content, .. } => plain_text(content),
            _ => String::new(),
        })
        .collect();
    assert_eq!(texts, ["Scope", "2024 plan", "1.2."]);
}

#[test]
fn body_toc_yields_to_the_template_toc() {
    let mut blocks = vec![Block::Toc, Block::PageBreak];
    place_toc(&mut blocks, true, true);
    assert_eq!(blocks, [Block::PageBreak]);
    place_toc(&mut blocks, false, true);
    assert_eq!(blocks, [Block::Toc, Block::PageBreak]);
}
