//! The template table of contents: where it is, and its entries rebuilt from the headings (TPL-10).

use formwork_core::{Error, Warning};

use super::xml::{Element, Field, field_kind, fields, parse, splice};
use crate::package::Package;
use crate::write::{TocEntry, toc_entries_xml};

/// The first TOC field of a part.
pub(crate) fn find<'a>(root: &'a Element, xml: &str) -> Option<Field<'a>> {
    fields(root, xml)
        .into_iter()
        .find(|f| field_kind(&f.instr).0 == "TOC")
}

/// Index of the body child that holds the TOC: a `Table of Contents` content control,
/// else the block where the TOC field ends.
pub(crate) fn block_index(body: &Element, xml: &str) -> Option<usize> {
    let gallery = body.children.iter().position(|block| {
        block.name == "w:sdt"
            && block
                .child("w:sdtPr")
                .and_then(|pr| pr.child("w:docPartObj"))
                .and_then(|obj| obj.child_val(xml, "w:docPartGallery"))
                .is_some_and(|g| g == "Table of Contents")
    });
    gallery.or_else(|| {
        let end = find(body, xml)?.end.span.start;
        body.children.iter().position(|b| b.span.contains(&end))
    })
}

/// TOC levels listed by a field code: the upper bound of `\o "1-3"`, else 3.
fn depth(instr: &str) -> u8 {
    instr
        .split("\\o")
        .nth(1)
        .and_then(|rest| {
            let range = rest.trim_start().strip_prefix('"')?.split('"').next()?;
            range.rsplit('-').next()?.trim().parse().ok()
        })
        .unwrap_or(3)
}

/// Rebuilds the entries of the TOC field in `xml` from `headings`, keeping the field code,
/// its depth and any enclosing content control (TPL-10). `None` when there is no TOC.
pub(crate) fn rebuild(
    xml: &str,
    package: &Package,
    headings: &[TocEntry],
    warnings: &mut Vec<Warning>,
) -> Result<Option<String>, Error> {
    let root = parse(xml)?;
    let Some(field) = find(&root, xml) else {
        return Ok(None);
    };
    let (Some(first), Some(last)) = (
        root.enclosing("w:p", field.begin.span.start),
        root.enclosing("w:p", field.end.span.start),
    ) else {
        return Ok(None);
    };
    let code_end = field.separate.map_or(field.end.span.start, |s| s.span.end);
    let range = first.span.start..last.span.end;
    if code_end > first.inner.end || parse(&xml[range.clone()]).is_err() {
        warnings.push(Warning::new(
            "TPL-10",
            "the template TOC has an unusual layout; its entries are kept as they are",
        ));
        return Ok(None);
    }
    let separate = match field.separate {
        Some(_) => "",
        None => r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>"#,
    };
    let code = format!("{}{separate}", &xml[field.begin.span.start..code_end]);
    let end = field.end.raw(xml);
    let entries = toc_entries_xml(package, headings, depth(&field.instr))?;
    let entries_root = parse(&entries)?;
    let paragraphs: Vec<&Element> = entries_root.children_named("w:p").collect();
    let toc = match (paragraphs.first(), paragraphs.last()) {
        (Some(head), Some(tail)) => {
            let after_ppr = head.child("w:pPr").map_or(head.inner.start, |p| p.span.end);
            splice(
                &entries,
                vec![
                    (after_ppr..after_ppr, code),
                    (tail.inner.end..tail.inner.end, end.to_owned()),
                ],
            )
        }
        _ => {
            let ppr = first.child("w:pPr").map_or("", |p| p.raw(xml));
            format!("<w:p>{ppr}{code}{end}</w:p>")
        }
    };
    Ok(Some(splice(xml, vec![(range, toc)])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_comes_from_the_outline_switch() {
        assert_eq!(depth(r#" TOC \o "1-2" \h \z \u "#), 2);
        assert_eq!(depth(r#" TOC \h \z "#), 3);
    }
}
