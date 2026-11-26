//! The page break that starts the body on a new page after the TOC (TPL-18).

use formwork_core::profile::StyleRole;
use formwork_core::{Error, Profile};

use super::headings::heading_name;
use super::toc;
use super::xml::{Element, parse};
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
    /// A page or section break, which already starts the body on a new page.
    Break,
    /// Text or a table, with no break.
    Content,
}

/// What lies between the template TOC of `document_xml` and the body starting at byte
/// `start`: empty paragraphs, a page or section break, or other content.
pub(crate) fn follows_toc(document_xml: &str, start: usize) -> Result<TocGap, Error> {
    let root = parse(document_xml)?;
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
    // Rebuilding the TOC replaces the paragraph where its field ends: only later
    // paragraphs keep their breaks.
    let breaks = |e: &&Element| {
        e.span.start > last.span.end
            && match e.name.as_str() {
                "w:br" => e.attr(document_xml, "w:type").as_deref() == Some("page"),
                "w:pageBreakBefore" => on_off(e.attr(document_xml, "w:val").as_deref()),
                "w:sectPr" => true,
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
fn starts_page(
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
        follows_toc(&xml, xml.find("<w:p><w:r><w:t>{{body}}").unwrap()).unwrap()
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
            follows_toc(&xml, xml.find("<w:p/>").unwrap()).unwrap(),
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
