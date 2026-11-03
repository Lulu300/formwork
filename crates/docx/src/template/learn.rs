//! Style learning: the direct formatting of the template's sample paragraphs goes into
//! their styles in the output, so generated content looks like the samples (TPL-16).

use std::ops::Range;

use formwork_core::Error;
use quick_xml::Reader;
use quick_xml::events::Event;

use super::props::related_part;
use super::toc;
use super::xml::{Element, numbering_instance, paragraphs, parse, splice};
use crate::package::{Package, REL_NUMBERING, REL_STYLES};

/// Children of `w:style`, in schema order.
pub(super) const STYLE_ORDER: &[&str] = &[
    "w:name",
    "w:aliases",
    "w:basedOn",
    "w:next",
    "w:link",
    "w:autoRedefine",
    "w:hidden",
    "w:uiPriority",
    "w:semiHidden",
    "w:unhideWhenUsed",
    "w:qFormat",
    "w:locked",
    "w:personal",
    "w:personalCompose",
    "w:personalReply",
    "w:rsid",
    "w:pPr",
    "w:rPr",
    "w:tblPr",
    "w:trPr",
    "w:tcPr",
    "w:tblStylePr",
];

/// Children of `w:pPr`, in schema order.
pub(super) const PPR_ORDER: &[&str] = &[
    "w:pStyle",
    "w:keepNext",
    "w:keepLines",
    "w:pageBreakBefore",
    "w:framePr",
    "w:widowControl",
    "w:numPr",
    "w:suppressLineNumbers",
    "w:pBdr",
    "w:shd",
    "w:tabs",
    "w:suppressAutoHyphens",
    "w:kinsoku",
    "w:wordWrap",
    "w:overflowPunct",
    "w:topLinePunct",
    "w:autoSpaceDE",
    "w:autoSpaceDN",
    "w:bidi",
    "w:adjustRightInd",
    "w:snapToGrid",
    "w:spacing",
    "w:ind",
    "w:contextualSpacing",
    "w:mirrorIndents",
    "w:suppressOverlap",
    "w:jc",
    "w:textDirection",
    "w:textAlignment",
    "w:textboxTightWrap",
    "w:outlineLvl",
    "w:divId",
    "w:cnfStyle",
    "w:rPr",
    "w:sectPr",
    "w:pPrChange",
];

/// Children of `w:rPr`, in schema order.
const RPR_ORDER: &[&str] = &[
    "w:rStyle",
    "w:rFonts",
    "w:b",
    "w:bCs",
    "w:i",
    "w:iCs",
    "w:caps",
    "w:smallCaps",
    "w:strike",
    "w:dstrike",
    "w:outline",
    "w:shadow",
    "w:emboss",
    "w:imprint",
    "w:noProof",
    "w:snapToGrid",
    "w:vanish",
    "w:webHidden",
    "w:color",
    "w:spacing",
    "w:w",
    "w:kern",
    "w:position",
    "w:sz",
    "w:szCs",
    "w:highlight",
    "w:u",
    "w:effect",
    "w:bdr",
    "w:shd",
    "w:fitText",
    "w:vertAlign",
    "w:rtl",
    "w:cs",
    "w:em",
    "w:lang",
    "w:eastAsianLayout",
    "w:specVanish",
    "w:oMath",
];

/// Paragraph properties a sample never passes on: they are not formatting.
const SKIPPED_PPR: &[&str] = &["w:pStyle", "w:rPr", "w:sectPr", "w:pPrChange"];
/// Run properties a sample never passes on: they are not formatting.
const SKIPPED_RPR: &[&str] = &["w:rStyle", "w:noProof", "w:webHidden", "w:rPrChange"];

/// What learning changed in the styles.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Learned {
    /// Names of the styles whose properties changed, in sample order.
    pub styles: Vec<String>,
    /// `numId` of each sample numbering left out: the numbering part does not define it.
    pub unknown_numbering: Vec<String>,
}

/// Element name and raw XML of one property.
pub(super) type Property = (String, String);

/// The direct formatting of the first sample paragraph of a style.
struct Sample {
    style: String,
    paragraph: Vec<Property>,
    run: Vec<Property>,
}

/// Merges the direct formatting of the sample paragraphs of `document` into their
/// styles in `package` (TPL-16). Sample paragraphs are those in `body`, the range the
/// generated body replaces, and the entries of the template TOC.
pub(crate) fn learn_styles(
    package: &mut Package,
    document: &str,
    body: &Range<usize>,
) -> Result<Learned, Error> {
    let mut learned = Learned::default();
    let Some((part, styles_xml)) = related_part(package, REL_STYLES)? else {
        return Ok(learned);
    };
    let root = parse(&styles_xml)?;
    let Some(styles) = root.child("w:styles") else {
        return Ok(learned);
    };
    let root_tag = &styles_xml[styles.span.start..styles.inner.start];
    let paragraph_styles: Vec<&Element> = styles
        .children_named("w:style")
        .filter(|s| s.attr(&styles_xml, "w:type").as_deref() == Some("paragraph"))
        .collect();
    let default = paragraph_styles
        .iter()
        .find(|s| s.attr(&styles_xml, "w:default").as_deref() == Some("1"))
        .and_then(|s| s.attr(&styles_xml, "w:styleId"))
        .unwrap_or_else(|| "Normal".into());
    let numbering = related_part(package, REL_NUMBERING)?.map(|(_, xml)| xml);
    let numbering_root = numbering.as_deref().map(parse).transpose()?;
    let known = |num_id: &str| match (&numbering_root, &numbering) {
        (Some(root), Some(xml)) => numbering_instance(root, xml, num_id).is_some(),
        _ => false,
    };

    let mut edits = Vec::new();
    for mut sample in samples(document, body, &default)? {
        let Some(style) = paragraph_styles
            .iter()
            .find(|s| s.attr(&styles_xml, "w:styleId").as_deref() == Some(&sample.style))
            .filter(|s| !s.children.is_empty())
        else {
            continue;
        };
        sample.paragraph.retain(|(name, raw)| {
            if name != "w:numPr" {
                return true;
            }
            // A list item sample would number every body paragraph.
            if sample.style == default {
                return false;
            }
            let num_id = numbering_id(raw).unwrap_or_default();
            let ok = known(&num_id);
            if !ok {
                learned.unknown_numbering.push(num_id);
            }
            ok
        });
        let portable = |(_, raw): &Property| declared(raw, root_tag);
        sample.paragraph.retain(portable);
        sample.run.retain(portable);

        let mut properties = Vec::new();
        for (name, direct, order) in [
            ("w:pPr", &sample.paragraph, PPR_ORDER),
            ("w:rPr", &sample.run, RPR_ORDER),
        ] {
            if direct.is_empty() {
                continue;
            }
            let current = style
                .child(name)
                .map_or_else(Vec::new, |e| children(e, &styles_xml));
            let inner = merge(current, direct, order);
            properties.push((name.to_owned(), format!("<{name}>{inner}</{name}>")));
        }
        let old = &styles_xml[style.inner.clone()];
        let new = merge(children(style, &styles_xml), &properties, STYLE_ORDER);
        if new != old {
            edits.push((style.inner.clone(), new));
            let name = style.child_val(&styles_xml, "w:name");
            learned.styles.push(name.unwrap_or(sample.style));
        }
    }
    if !edits.is_empty() {
        package.set_part(&part, splice(&styles_xml, edits).into_bytes());
    }
    Ok(learned)
}

/// The direct formatting of the first paragraph with text of each paragraph style, among
/// the paragraphs in `body` and the TOC entries. A paragraph without `w:pStyle` has `default`.
fn samples(document: &str, body: &Range<usize>, default: &str) -> Result<Vec<Sample>, Error> {
    let root = parse(document)?;
    let toc = toc::locate(&root, document).map(|(_, first, last)| first.span.start..last.span.end);
    let mut found: Vec<Sample> = Vec::new();
    for paragraph in paragraphs(&root, document) {
        let at = paragraph.element.span.start;
        if !(body.contains(&at) || toc.as_ref().is_some_and(|r| r.contains(&at))) {
            continue;
        }
        let Some(text_run) = paragraph
            .runs
            .iter()
            .find(|r| !paragraph.text[r.range.clone()].trim().is_empty())
        else {
            continue;
        };
        let ppr = paragraph.element.child("w:pPr");
        let style = ppr
            .and_then(|p| p.child_val(document, "w:pStyle"))
            .unwrap_or_else(|| default.to_owned());
        if found.iter().any(|s| s.style == style) {
            continue;
        }
        let rpr = paragraph
            .element
            .enclosing("w:r", text_run.element.span.start)
            .and_then(|r| r.child("w:rPr"));
        let direct = |e: Option<&Element>, skipped: &[&str]| {
            e.map_or_else(Vec::new, |e| children(e, document))
                .into_iter()
                .filter(|(name, _)| !skipped.contains(&name.as_str()))
                .collect()
        };
        found.push(Sample {
            style,
            paragraph: direct(ppr, SKIPPED_PPR),
            run: direct(rpr, SKIPPED_RPR),
        });
    }
    Ok(found)
}

/// The child elements of `element`, as properties.
pub(super) fn children(element: &Element, xml: &str) -> Vec<Property> {
    element
        .children
        .iter()
        .map(|c| (c.name.clone(), c.raw(xml).to_owned()))
        .collect()
}

/// `current` with each `direct` property replacing the one with the same name, or
/// inserted at its place in the schema `order`. Unknown names sort last.
pub(super) fn merge(mut current: Vec<Property>, direct: &[Property], order: &[&str]) -> String {
    let rank = |name: &str| order.iter().position(|o| *o == name).unwrap_or(order.len());
    for (name, raw) in direct {
        if let Some(existing) = current.iter_mut().find(|(n, _)| n == name) {
            existing.1.clone_from(raw);
            continue;
        }
        let at = current
            .iter()
            .position(|(n, _)| rank(n) > rank(name))
            .unwrap_or(current.len());
        current.insert(at, (name.clone(), raw.clone()));
    }
    current.into_iter().map(|(_, raw)| raw).collect()
}

/// The `numId` of a raw `w:numPr`.
fn numbering_id(raw: &str) -> Option<String> {
    let root = parse(raw).ok()?;
    root.child("w:numPr")?.child_val(raw, "w:numId")
}

/// Whether every namespace prefix in `raw` is declared on the styles root tag, so the
/// property stays valid once moved into the styles part.
fn declared(raw: &str, root_tag: &str) -> bool {
    let mut reader = Reader::from_str(raw);
    loop {
        let start = match reader.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) => e,
            Ok(Event::Eof) => return true,
            Ok(_) => continue,
            Err(_) => return false,
        };
        let mut names = vec![start.name().as_ref().to_vec()];
        names.extend(
            start
                .attributes()
                .flatten()
                .map(|a| a.key.as_ref().to_vec()),
        );
        for name in names {
            let name = String::from_utf8_lossy(&name);
            if let Some((prefix, _)) = name.split_once(':')
                && prefix != "xml"
                && !root_tag.contains(&format!("xmlns:{prefix}="))
            {
                return false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn properties(names: &[&str]) -> Vec<Property> {
        names
            .iter()
            .map(|n| (n.to_string(), format!("<{n}/>")))
            .collect()
    }

    #[test]
    fn tpl_16_merge_replaces_by_name_and_keeps_schema_order() {
        let current = vec![
            (
                "w:rFonts".to_owned(),
                r#"<w:rFonts w:ascii="Serif"/>"#.to_owned(),
            ),
            ("w:sz".to_owned(), "<w:sz/>".to_owned()),
            ("w14:ligatures".to_owned(), "<w14:ligatures/>".to_owned()),
        ];
        let mut direct = properties(&["w:u", "w:b"]);
        direct.push(("w:rFonts".into(), r#"<w:rFonts w:ascii="Sans"/>"#.into()));
        assert_eq!(
            merge(current, &direct, RPR_ORDER),
            r#"<w:rFonts w:ascii="Sans"/><w:b/><w:sz/><w:u/><w14:ligatures/>"#
        );
    }

    #[test]
    fn tpl_16_undeclared_prefixes_are_not_moved() {
        let root = r#"<w:styles xmlns:w="w" xmlns:w14="w14">"#;
        assert!(declared(r#"<w14:ligatures w14:val="none"/>"#, root));
        assert!(declared(r#"<w:t xml:space="preserve"/>"#, root));
        assert!(!declared(r#"<w15:x/>"#, root));
        assert!(!declared(r#"<w:x w16:y="1"/>"#, root));
    }
}
