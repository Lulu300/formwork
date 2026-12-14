//! The page break that starts the body on a new page after the TOC (TPL-18).

use std::ops::Range;

use formwork_core::profile::StyleRole;
use formwork_core::{Error, Profile};

use super::headings::heading_name;
use super::toc;
use super::xml::{Element, parse_outside};
use crate::model::Block;
use crate::package::Package;
use crate::read::{Styles, on_off};

/// What lies between the template TOC and the body (TPL-18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TocGap {
    /// No template TOC comes before the body.
    NoToc,
    /// Only empty paragraphs: the body follows the TOC, and a conversion adds a break.
    Empty,
    /// A page break, or a section break that starts a new page, which already starts the
    /// body on a new page.
    Break,
    /// Text or a table, with no break.
    Content,
}

/// What lies between the template TOC of `document_xml` and the body at the byte range
/// `body_range`, a run of whole elements of `w:body` as [`super::body_range`] gives it:
/// empty paragraphs, a page or section break, or other content. A continuous section break
/// is no break. What the body holds is not read.
pub(crate) fn follows_toc(document_xml: &str, body_range: &Range<usize>) -> Result<TocGap, Error> {
    let start = body_range.start;
    let root = parse_outside(document_xml, body_range.clone())?;
    let (Some(body), Some((_, _, last))) = (root.find("w:body"), toc::locate(&root, document_xml))
    else {
        return Ok(TocGap::NoToc);
    };
    let Some(index) = toc::block_index(body, document_xml) else {
        return Ok(TocGap::NoToc);
    };
    let blocks: Vec<&Element> = body.children[index..]
        .iter()
        .take_while(|block| block.span.end <= start)
        .collect();
    if blocks.is_empty() {
        return Ok(TocGap::NoToc);
    }
    let empty = blocks[1..].iter().all(|block| {
        block.name != "w:tbl"
            && block.name != "w:sdt"
            && block.plain_text(document_xml).trim().is_empty()
    });
    let sections = sections(body);
    // Rebuilding the TOC replaces the paragraph where its field ends: only later
    // paragraphs keep their breaks.
    let breaks = |e: &&Element| {
        e.span.start > last.span.end
            && match e.name.as_str() {
                "w:br" => e.attr(document_xml, "w:type").as_deref() == Some("page"),
                "w:pageBreakBefore" => on_off(e.attr(document_xml, "w:val").as_deref()),
                "w:sectPr" => {
                    sections.iter().any(|s| s.span == e.span)
                        && !next_section_is_continuous(&sections, e, body_range, document_xml)
                }
                _ => false,
            }
    };
    let broken = blocks
        .iter()
        .any(|block| block.descendants().iter().any(breaks));
    Ok(match (broken, empty) {
        (true, _) => TocGap::Break,
        (false, true) => TocGap::Empty,
        (false, false) => TocGap::Content,
    })
}

/// The section properties (`w:sectPr`) below `element`, in document order, without the
/// previous properties a tracked change keeps in `w:sectPrChange`.
pub(super) fn sections(element: &Element) -> Vec<&Element> {
    let descendants = element.descendants();
    let tracked: Vec<usize> = descendants
        .iter()
        .filter(|e| e.name == "w:sectPrChange")
        .flat_map(|change| change.children_named("w:sectPr"))
        .map(|old| old.span.start)
        .collect();
    descendants
        .into_iter()
        .filter(|e| e.name == "w:sectPr" && !tracked.contains(&e.span.start))
        .collect()
}

/// Whether the section that starts after the section break `section` (a `w:sectPr`) is
/// continuous, so the break starts no new page. That section's type is in the next of
/// `sections`, the one that ends it; those in the replaced `body_range` are dropped.
fn next_section_is_continuous(
    sections: &[&Element],
    section: &Element,
    body_range: &Range<usize>,
    xml: &str,
) -> bool {
    sections
        .iter()
        .filter(|e| !body_range.contains(&e.span.start))
        .find(|e| e.span.start > section.span.start)
        .and_then(|next| next.child_val(xml, "w:type"))
        .is_some_and(|kind| kind == "continuous")
}

/// Starts the body on a new page after each TOC: before the first block when
/// `template_toc` (the template TOC comes right before the body), and after each body
/// TOC. No break is added where one is already written, or where the block's style
/// starts a new page.
pub(crate) fn add_breaks(
    blocks: &mut Vec<Block>,
    template_toc: bool,
    package: &Package,
    profile: &Profile,
) -> Result<(), Error> {
    let styles = Styles::read(package, profile)?;
    for at in after_toc(blocks, template_toc).into_iter().rev() {
        if blocks[at] != Block::PageBreak && !starts_page(&blocks[at], package, profile, &styles)? {
            blocks.insert(at, Block::PageBreak);
        }
    }
    Ok(())
}

/// Removes the page breaks [`add_breaks`] writes, so they do not come back as
/// `<!-- pagebreak -->`. A break before a block whose style starts a new page is kept:
/// [`add_breaks`] never writes it.
pub(crate) fn remove_breaks(
    blocks: &mut Vec<Block>,
    template_toc: bool,
    package: &Package,
    profile: &Profile,
) -> Result<(), Error> {
    let styles = Styles::read(package, profile)?;
    for at in after_toc(blocks, template_toc).into_iter().rev() {
        let next_starts_page = match blocks.get(at + 1) {
            Some(next) => starts_page(next, package, profile, &styles)?,
            None => false,
        };
        if blocks[at] == Block::PageBreak && !next_starts_page {
            blocks.remove(at);
        }
    }
    Ok(())
}

/// Whether the generated body starts on a new page: its first block is a page break,
/// or its style starts a page, as the layout rules left it (LAY-07).
pub(crate) fn body_starts_page(
    blocks: &[Block],
    package: &Package,
    profile: &Profile,
) -> Result<bool, Error> {
    match blocks.first() {
        Some(Block::PageBreak) => Ok(true),
        Some(first) => starts_page(first, package, profile, &Styles::read(package, profile)?),
        None => Ok(false),
    }
}

/// Indexes of the blocks that follow a TOC, in order: the first block when
/// `template_toc`, and the block after each body TOC.
fn after_toc(blocks: &[Block], template_toc: bool) -> Vec<usize> {
    let body_tocs = blocks
        .iter()
        .enumerate()
        .filter(|(_, block)| **block == Block::Toc)
        .map(|(i, _)| i + 1);
    template_toc
        .then_some(0)
        .into_iter()
        .chain(body_tocs)
        .filter(|at| *at < blocks.len())
        .collect()
}

/// Whether the paragraph style of `block` starts a new page, read from `styles`. Only
/// headings and body paragraphs are checked.
pub(super) fn starts_page(
    block: &Block,
    package: &Package,
    profile: &Profile,
    styles: &Styles,
) -> Result<bool, Error> {
    let name = match block {
        Block::Heading { level, .. } => heading_name(profile, usize::from(*level)),
        Block::Paragraph(_) => profile.style(StyleRole::Body).to_owned(),
        _ => return Ok(false),
    };
    Ok(package
        .find_style_id(&name)?
        .is_some_and(|id| styles.starts_page(&id)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(body: &str) -> String {
        format!(r#"<w:document xmlns:w="w"><w:body>{body}<w:sectPr/></w:body></w:document>"#)
    }

    const TOC: &str = r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>TOC</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>Entry</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>{tail}</w:p>"#;

    /// What lies between the TOC and the body that starts at the `{{body}}` paragraph.
    fn gap(before: &str, tail: &str) -> TocGap {
        let xml = document(&format!(
            "{}{before}<w:p><w:r><w:t>{{{{body}}}}</w:t></w:r></w:p>",
            TOC.replace("{tail}", tail)
        ));
        let start = xml.find("<w:p><w:r><w:t>{{body}}").unwrap();
        follows_toc(&xml, &(start..xml.rfind("<w:sectPr").unwrap())).unwrap()
    }

    /// Whether the body follows the TOC, so a conversion adds a break.
    fn follows(before: &str, tail: &str) -> bool {
        gap(before, tail) == TocGap::Empty
    }

    #[test]
    fn tpl_18_the_body_follows_the_toc_across_empty_paragraphs_only() {
        assert!(follows("", ""));
        assert!(follows("<w:p/><w:p><w:r><w:t> </w:t></w:r></w:p>", ""));
        assert!(!follows("<w:p><w:r><w:t>Text</w:t></w:r></w:p>", ""));
        let xml = document(&format!("<w:p/>{}", TOC.replace("{tail}", "")));
        assert_eq!(
            follows_toc(
                &xml,
                &(xml.find("<w:p/>").unwrap()..xml.rfind("<w:sectPr").unwrap())
            )
            .unwrap(),
            TocGap::NoToc,
            "body before the TOC"
        );
    }

    #[test]
    fn tpl_18_a_template_break_after_the_toc_is_enough() {
        let page = r#"<w:r><w:br w:type="page"/></w:r>"#;
        assert!(follows("", page), "lost when the TOC is rebuilt");
        assert!(!follows(&format!("<w:p/><w:p>{page}</w:p>"), ""));
        assert!(!follows("<w:p><w:pPr><w:sectPr/></w:pPr></w:p>", ""));
        assert!(!follows(
            "<w:p><w:pPr><w:pageBreakBefore/></w:pPr></w:p>",
            ""
        ));
        assert!(follows(
            r#"<w:p><w:pPr><w:pageBreakBefore w:val="0"/></w:pPr></w:p>"#,
            ""
        ));
        assert!(follows("<w:p><w:r><w:br/></w:r></w:p>", ""), "a line break");
    }

    #[test]
    fn tpl_18_the_gap_tells_a_break_from_content() {
        let page = r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#;
        assert_eq!(gap(page, ""), TocGap::Break);
        assert_eq!(
            gap("<w:p><w:r><w:t>Text</w:t></w:r></w:p>", ""),
            TocGap::Content
        );
        assert_eq!(
            gap(&format!("<w:p><w:r><w:t>Text</w:t></w:r></w:p>{page}"), ""),
            TocGap::Break
        );
        assert_eq!(gap("<w:p/>", ""), TocGap::Empty);
    }

    #[test]
    fn tpl_18_a_continuous_section_break_starts_no_page() {
        // The type of a section is in the `w:sectPr` that ends it.
        let section = r#"<w:p><w:pPr><w:sectPr/></w:pPr></w:p>"#;
        let body = "<w:p><w:r><w:t>{{body}}</w:t></w:r></w:p>";
        let gap_with = |last: &str| {
            let xml = format!(
                r#"<w:document xmlns:w="w"><w:body>{}{section}{body}{last}</w:body></w:document>"#,
                TOC.replace("{tail}", "")
            );
            let start = xml.find(body).unwrap();
            follows_toc(&xml, &(start..xml.rfind("<w:sectPr").unwrap())).unwrap()
        };
        assert_eq!(
            gap_with("<w:sectPr/>"),
            TocGap::Break,
            "next page by default"
        );
        assert_eq!(
            gap_with(r#"<w:sectPr><w:type w:val="continuous"/></w:sectPr>"#),
            TocGap::Empty
        );
        assert_eq!(
            gap_with(r#"<w:sectPr><w:type w:val="evenPage"/></w:sectPr>"#),
            TocGap::Break
        );
    }

    #[test]
    fn tpl_18_the_previous_section_of_a_tracked_change_is_no_section() {
        let tracked = r#"<w:p><w:pPr><w:sectPr><w:sectPrChange w:id="1" w:author="A"><w:sectPr/></w:sectPrChange></w:sectPr></w:pPr></w:p>"#;
        let body = "<w:p><w:r><w:t>{{body}}</w:t></w:r></w:p>";
        let last = r#"<w:sectPr><w:type w:val="continuous"/></w:sectPr>"#;
        let xml = format!(
            r#"<w:document xmlns:w="w"><w:body>{}{tracked}{body}{last}</w:body></w:document>"#,
            TOC.replace("{tail}", "")
        );
        let range = xml.find(body).unwrap()..xml.rfind("<w:sectPr>").unwrap();
        assert_eq!(follows_toc(&xml, &range).unwrap(), TocGap::Empty);
    }

    #[test]
    fn tpl_18_breaks_go_after_each_toc() {
        let heading = Block::Heading {
            level: 1,
            content: Vec::new(),
        };
        let blocks = vec![heading.clone(), Block::Toc, heading, Block::Toc];
        assert_eq!(after_toc(&blocks, true), [0, 2]);
        assert_eq!(after_toc(&blocks, false), [2]);
    }
}
