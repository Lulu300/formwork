//! The XML edits that remove, change or add a page number.

use std::ops::Range;

use formwork_core::Error;
use formwork_core::layout::{PageNumberFormat, PageNumberPosition};

use super::line::{Line, Walk, line_text};
use super::{Kind, Sections};
use crate::package::Package;
use crate::template::layout::set_inner;
use crate::template::learn::{PPR_ORDER, children, merge};
use crate::template::xml::{Edit, Element, parse, splice, text_element};
use crate::write::field_runs;

/// Children of `w:sectPr`, in schema order.
const SECTION_ORDER: &[&str] = &[
    "w:headerReference",
    "w:footerReference",
    "w:footnotePr",
    "w:endnotePr",
    "w:type",
    "w:pgSz",
    "w:pgMar",
    "w:paperSrc",
    "w:pgBorders",
    "w:lnNumType",
    "w:pgNumType",
    "w:cols",
    "w:formProt",
    "w:vAlign",
    "w:noEndnote",
    "w:titlePg",
    "w:textDirection",
    "w:bidi",
    "w:rtlGutter",
    "w:docGrid",
    "w:printerSettings",
    "w:sectPrChange",
];

/// The edit that removes the page number paragraph `line`: the paragraph goes, or is
/// left empty when its container would hold no block without it.
pub(super) fn removal(xml: &str, line: &Line) -> Result<Edit, Error> {
    let root = parse(xml)?;
    let paragraph = root
        .descendants()
        .into_iter()
        .find(|e| e.name == "w:p" && e.span == line.span)
        .ok_or_else(|| Error::Docx("a page number paragraph was lost".into()))?;
    let parent = root
        .descendants()
        .into_iter()
        .find(|e| e.children.iter().any(|c| std::ptr::eq(c, paragraph)));
    let blocks = parent.map_or(0, |parent| {
        parent
            .children
            .iter()
            .filter(|c| matches!(c.name.as_str(), "w:p" | "w:tbl" | "w:sdt"))
            .count()
    });
    let replacement = if blocks > 1 {
        String::new()
    } else {
        let ppr = paragraph.child("w:pPr").map_or("", |ppr| ppr.raw(xml));
        format!("<w:p>{ppr}</w:p>")
    };
    Ok((line.span.clone(), replacement))
}

/// The edits that give the page number paragraph `line` another `format` and `position`
/// (`None`: as it is). Another format replaces its content and keeps its tabs unless the
/// position changes too; another position sets the paragraph's alignment and drops the
/// tabs before the number.
pub(super) fn rewrite(
    xml: &str,
    line: &Line,
    format: Option<PageNumberFormat>,
    position: Option<PageNumberPosition>,
    lang: &str,
) -> Vec<Edit> {
    let Ok(root) = parse(&xml[line.span.clone()]) else {
        return Vec::new();
    };
    let Some(paragraph) = root.child("w:p") else {
        return Vec::new();
    };
    let offset = line.span.start;
    let local = &xml[line.span.clone()];
    let shift = |range: &Range<usize>| range.start + offset..range.end + offset;
    let ppr = paragraph.child("w:pPr");
    let mut edits = Vec::new();
    if let Some(position) = position {
        let jc = (
            "w:jc".to_owned(),
            format!(r#"<w:jc w:val="{}"/>"#, jc_value(position)),
        );
        match ppr {
            Some(ppr) => {
                let inner = merge(children(ppr, local), &[jc], PPR_ORDER);
                let (range, text) = set_inner(ppr, local, inner);
                edits.push((shift(&range), text));
            }
            None => {
                let at = paragraph.inner.start + offset;
                edits.push((at..at, format!("<w:pPr>{}</w:pPr>", jc.1)));
            }
        }
    }
    match format {
        Some(format) => {
            let start = ppr.map_or(paragraph.inner.start, |ppr| ppr.span.end) + offset;
            let end = paragraph.inner.end + offset;
            let tabs: String = if position.is_none() {
                line.tabs
                    .iter()
                    .map(|tab| format!("<w:r>{}{}</w:r>", line.rpr, &xml[tab.clone()]))
                    .collect()
            } else {
                String::new()
            };
            edits.push((start..end, tabs + &runs(format, lang, &line.rpr)));
        }
        None if position.is_some() => {
            edits.extend(line.tabs.iter().map(|tab| (tab.clone(), String::new())));
        }
        None => {}
    }
    edits
}

/// The `w:jc` value of a position.
pub(crate) fn jc_value(position: PageNumberPosition) -> &'static str {
    match position {
        PageNumberPosition::Left => "left",
        PageNumberPosition::Center => "center",
        PageNumberPosition::Right => "right",
    }
}

/// A complex field with its code and a cached result, which Word and LibreOffice update
/// as they lay out the pages, each run with the properties `rpr`.
fn cached_field(rpr: &str, code: &str, cached: &str) -> String {
    let (begin, end) = field_runs(code, rpr);
    format!("{begin}<w:r>{rpr}{}</w:r>{end}", text_element(cached))
}

/// The runs of a page number in `format`, in the variant language `lang`.
pub(super) fn runs(format: PageNumberFormat, lang: &str, rpr: &str) -> String {
    let text = |text: &str| format!("<w:r>{rpr}{}</w:r>", text_element(text));
    let page = cached_field(rpr, "PAGE", "1");
    let total = cached_field(rpr, "NUMPAGES", "1");
    match format {
        PageNumberFormat::Number => page,
        PageNumberFormat::OfTotal => [page, text(" / "), total].concat(),
        PageNumberFormat::PageOfTotal => {
            let (label, of) = page_words(lang);
            [
                text(&format!("{label} ")),
                page,
                text(&format!(" {of} ")),
                total,
            ]
            .concat()
        }
    }
}

/// The words of `page_of_total` in the language `lang`: French, else English.
fn page_words(lang: &str) -> (&'static str, &'static str) {
    let primary = lang.split(['-', '_']).next().unwrap_or_default();
    if primary.eq_ignore_ascii_case("fr") {
        ("Page", "sur")
    } else {
        ("Page", "of")
    }
}

/// The text runs show, the fields as page 3 of 12: what a report or a warning names.
pub(super) fn runs_text(runs: &str) -> String {
    let wrapped = format!("<w:p>{runs}</w:p>");
    let Ok(root) = parse(&wrapped) else {
        return String::new();
    };
    let mut walk = Walk::default();
    if let Some(paragraph) = root.child("w:p") {
        walk.element(paragraph, &wrapped);
    }
    line_text(&walk.tokens)
}

/// A new page number paragraph, in the footer style `style` when the template has one.
pub(super) fn new_paragraph(
    style: Option<&str>,
    format: PageNumberFormat,
    position: PageNumberPosition,
    lang: &str,
) -> String {
    let style = style.map_or_else(String::new, |id| {
        format!(r#"<w:pStyle w:val="{}"/>"#, crate::write::xml::esc(id))
    });
    format!(
        r#"<w:p><w:pPr>{style}<w:jc w:val="{}"/></w:pPr>{}</w:p>"#,
        jc_value(position),
        runs(format, lang, "")
    )
}

/// Adds `paragraph` at the end of the footer of each page type the body's numbered pages
/// show (LAY-07). A footer that other pages show too is copied first, so that only the
/// body's section gets the number, and a section without a footer gets one. The section
/// after the body's, when it would show the body's footer by inheritance, gets a
/// reference to the footer it showed before. When `cover` shares the body's section, its
/// first page gets a header and a footer of its own, copies of the template's, with no
/// number.
pub(super) fn add(
    package: &mut Package,
    main: &str,
    sections: &Sections,
    paragraph: &str,
    cover: bool,
) -> Result<(), Error> {
    let mut references: Vec<(Kind, &str, String)> = Vec::new();
    let mut next_references: Vec<(Kind, &str, String)> = Vec::new();
    if cover {
        for kind in [Kind::Header, Kind::Footer] {
            if sections
                .reference(sections.section(), kind, "first")
                .is_some()
            {
                continue;
            }
            if let Some(shown) = sections.shown(kind, "default") {
                let (_, id) = copy(package, main, &shown.part, kind)?;
                references.push((kind, "first", id));
                // A next section with its own first page would show the copy instead.
                if sections.next_title_page() && sections.inheriting(kind, "first").is_some() {
                    let before = match sections.shown(kind, "first") {
                        Some(shown) => shown.id,
                        None => new_part(package, main, kind, "<w:p/>")?.1,
                    };
                    next_references.push((kind, "first", before));
                }
            }
        }
    }
    for page in sections.page_types() {
        let kind = Kind::Footer;
        let shown = sections.shown(kind, page);
        if sections.inheriting(kind, page).is_some() {
            let id = match &shown {
                Some(shown) => shown.id.clone(),
                None => new_part(package, main, kind, "<w:p/>")?.1,
            };
            next_references.push((kind, page, id));
        }
        let part = match shown {
            Some(shown) if shown.own && !sections.shared(&shown.part, kind, page) => shown.part,
            Some(shown) => {
                let (copy, id) = copy(package, main, &shown.part, kind)?;
                references.push((kind, page, id));
                copy
            }
            None => {
                let (name, id) = new_part(package, main, kind, "")?;
                references.push((kind, page, id));
                name
            }
        };
        package.append_to_part(&part, paragraph)?;
    }
    let mut edits = Vec::new();
    if !references.is_empty() || cover {
        edits.push(section_edit(
            sections,
            sections.section(),
            &references,
            cover,
        ));
    }
    if let Some(next) = sections.list.get(sections.body + 1)
        && !next_references.is_empty()
    {
        edits.push(section_edit(sections, next, &next_references, false));
    }
    if !edits.is_empty() {
        edits.extend(namespace_edit(sections.xml));
        package.set_part(main, splice(sections.xml, edits).into_bytes());
    }
    Ok(())
}

/// Adds a `kind` part holding `content`, linked from the main document `main`. Returns
/// its name and relationship id.
fn new_part(
    package: &mut Package,
    main: &str,
    kind: Kind,
    content: &str,
) -> Result<(String, String), Error> {
    let name = new_part_name(package, main, kind);
    let root = match kind {
        Kind::Header => "w:hdr",
        Kind::Footer => "w:ftr",
    };
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><{root} xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">{content}</{root}>"#
    );
    let id = package.add_part(
        &name,
        &kind.content_type(),
        main,
        &kind.rel_type(),
        xml.into_bytes(),
    )?;
    Ok((name, id))
}

/// Adds a copy of the `kind` part `part`, linked from the main document `main`. Returns
/// its name and relationship id.
fn copy(
    package: &mut Package,
    main: &str,
    part: &str,
    kind: Kind,
) -> Result<(String, String), Error> {
    let name = new_part_name(package, main, kind);
    let id = package.copy_part(part, &name, &kind.content_type(), main, &kind.rel_type())?;
    Ok((name, id))
}

/// A name for a new `kind` part next to the main document `main`, e.g. `word/footer4.xml`.
fn new_part_name(package: &Package, main: &str, kind: Kind) -> String {
    let folder = main.rsplit_once('/').map_or("", |(folder, _)| folder);
    (1..)
        .map(|n| {
            if folder.is_empty() {
                format!("{}{n}.xml", kind.word())
            } else {
                format!("{folder}/{}{n}.xml", kind.word())
            }
        })
        .find(|name| package.part(name).is_none())
        .expect("a free part name")
}

/// The edit of the main document that gives `section` the `references` (kind, page type,
/// relationship id), each replacing its own of the same kind and type, and a different
/// first page when `title_page`.
fn section_edit<'a>(
    sections: &Sections<'a>,
    section: &'a Element,
    references: &[(Kind, &str, String)],
    title_page: bool,
) -> Edit {
    let xml = sections.xml;
    let mut kids = children(section, xml);
    for (kind, page, id) in references {
        let raw = format!(r#"<{} w:type="{page}" r:id="{id}"/>"#, kind.reference());
        let own = sections.reference(section, *kind, page);
        match own.and_then(|own| section.children.iter().position(|c| std::ptr::eq(c, own))) {
            Some(index) => kids[index].1 = raw,
            None => {
                let at = kids
                    .iter()
                    .rposition(|(name, _)| name.ends_with("Reference"))
                    .map_or(0, |index| index + 1);
                kids.insert(at, (kind.reference(), raw));
            }
        }
    }
    let title: &[(String, String)] = if title_page {
        &[("w:titlePg".to_owned(), "<w:titlePg/>".to_owned())]
    } else {
        &[]
    };
    set_inner(section, xml, merge(kids, title, SECTION_ORDER))
}

/// The edit that declares the relationships namespace on the document element of the
/// main document `xml`, which the references need; `None` when it is declared.
fn namespace_edit(xml: &str) -> Option<Edit> {
    let start = xml.find("<w:document")?;
    let end = start + xml[start..].find('>')?;
    if xml[start..end].contains("xmlns:r=") {
        return None;
    }
    let declaration =
        r#" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
    Some((end..end, declaration.to_owned()))
}
