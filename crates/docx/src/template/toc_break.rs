//! The page break that starts the body on a new page after the TOC (TPL-18).

use formwork_core::profile::StyleRole;
use formwork_core::{Error, Profile};

use super::headings::heading_name;
use super::props::related_part;
use super::toc;
use super::xml::{Element, parse};
use crate::model::Block;
use crate::package::{Package, REL_STYLES};
use crate::read::on_off;

/// Whether the body starting at byte `start` of `document_xml` comes right after the
/// template TOC, with only empty paragraphs between them and no page or section break
/// that already starts a new page.
pub(crate) fn follows_toc(document_xml: &str, start: usize) -> Result<bool, Error> {
    let root = parse(document_xml)?;
    let (Some(body), Some((_, _, last))) = (root.find("w:body"), toc::locate(&root, document_xml))
    else {
        return Ok(false);
    };
    let Some(index) = toc::block_index(body, document_xml) else {
        return Ok(false);
    };
    let blocks: Vec<&Element> = body.children[index..]
        .iter()
        .take_while(|block| block.span.end <= start)
        .collect();
    if blocks.is_empty() {
        return Ok(false);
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
    Ok(empty && !broken)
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
    for at in after_toc(blocks, template_toc).into_iter().rev() {
        if blocks[at] != Block::PageBreak && !starts_page(&blocks[at], package, profile)? {
            blocks.insert(at, Block::PageBreak);
        }
    }
    Ok(())
}

/// Removes the page breaks [`add_breaks`] writes, so they do not come back as
/// `<!-- pagebreak -->`.
pub(crate) fn remove_breaks(blocks: &mut Vec<Block>, template_toc: bool) {
    for at in after_toc(blocks, template_toc).into_iter().rev() {
        if blocks[at] == Block::PageBreak {
            blocks.remove(at);
        }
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

/// Whether the paragraph style of `block` sets `w:pageBreakBefore`, itself or through
/// the styles it is based on. Only headings and body paragraphs are checked.
fn starts_page(block: &Block, package: &Package, profile: &Profile) -> Result<bool, Error> {
    let name = match block {
        Block::Heading { level, .. } => heading_name(usize::from(*level)),
        Block::Paragraph(_) => profile.style(StyleRole::Body).to_owned(),
        _ => return Ok(false),
    };
    let (Some(mut id), Some((_, xml))) = (
        package.find_style_id(&name)?,
        related_part(package, REL_STYLES)?,
    ) else {
        return Ok(false);
    };
    let root = parse(&xml)?;
    let styles: Vec<&Element> = root
        .child("w:styles")
        .map(|s| s.children_named("w:style").collect())
        .unwrap_or_default();
    // Each style is visited at most once, even if `w:basedOn` loops.
    for _ in 0..styles.len() {
        let Some(style) = styles
            .iter()
            .find(|s| s.attr(&xml, "w:styleId").as_deref() == Some(id.as_str()))
        else {
            break;
        };
        if let Some(on) = style
            .child("w:pPr")
            .and_then(|p| p.child("w:pageBreakBefore"))
        {
            return Ok(on_off(on.attr(&xml, "w:val").as_deref()));
        }
        match style.child_val(&xml, "w:basedOn") {
            Some(base) => id = base,
            None => break,
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(body: &str) -> String {
        format!(r#"<w:document xmlns:w="w"><w:body>{body}<w:sectPr/></w:body></w:document>"#)
    }

    const TOC: &str = r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>TOC</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>Entry</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>{tail}</w:p>"#;

    /// Whether the body that starts at the `{{body}}` paragraph follows the TOC.
    fn follows(before: &str, tail: &str) -> bool {
        let xml = document(&format!(
            "{}{before}<w:p><w:r><w:t>{{{{body}}}}</w:t></w:r></w:p>",
            TOC.replace("{tail}", tail)
        ));
        follows_toc(&xml, xml.find("<w:p><w:r><w:t>{{body}}").unwrap()).unwrap()
    }

    #[test]
    fn tpl_18_the_body_follows_the_toc_across_empty_paragraphs_only() {
        assert!(follows("", ""));
        assert!(follows("<w:p/><w:p><w:r><w:t> </w:t></w:r></w:p>", ""));
        assert!(!follows("<w:p><w:r><w:t>Text</w:t></w:r></w:p>", ""));
        let xml = document(&format!("<w:p/>{}", TOC.replace("{tail}", "")));
        assert!(
            !follows_toc(&xml, xml.find("<w:p/>").unwrap()).unwrap(),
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
    fn tpl_18_breaks_follow_each_toc_and_come_off_on_reading() {
        let heading = Block::Heading {
            level: 1,
            content: Vec::new(),
        };
        let mut blocks = vec![heading.clone(), Block::Toc, heading.clone(), Block::Toc];
        assert_eq!(after_toc(&blocks, true), [0, 2]);
        assert_eq!(after_toc(&blocks, false), [2]);
        blocks.insert(2, Block::PageBreak);
        blocks.insert(0, Block::PageBreak);
        remove_breaks(&mut blocks, true);
        assert_eq!(blocks, [heading.clone(), Block::Toc, heading, Block::Toc]);
    }
}
