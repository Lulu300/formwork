//! The template table of contents: where it is, and its entries rebuilt from the headings
//! with their numbers (TPL-10, TPL-16).

use std::collections::HashMap;
use std::ops::Range;

use formwork_core::{Error, Profile, Warning, message};

use super::headings::{Indent, heading_name};
use super::props::related_part;
use super::xml::{Element, Field, field_kind, fields, numbering_instance, parse, splice};
use crate::package::{Package, REL_NUMBERING, REL_STYLES};
use crate::write::xml::esc;
use crate::write::{StyleKey, TocEntry, mark_toc_dirty, style_id, toc_entries_xml};

/// The first TOC field of a part.
pub(crate) fn find<'a>(root: &'a Element, xml: &str) -> Option<Field<'a>> {
    fields(root, xml)
        .into_iter()
        .find(|f| field_kind(&f.instr).0 == "TOC")
}

/// The first TOC field of a part, with the paragraphs where it begins and ends.
pub(crate) fn locate<'a>(
    root: &'a Element,
    xml: &str,
) -> Option<(Field<'a>, &'a Element, &'a Element)> {
    let field = find(root, xml)?;
    let first = root.enclosing("w:p", field.begin.span.start)?;
    let last = root.enclosing("w:p", field.end.span.start)?;
    Some((field, first, last))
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
pub(crate) fn depth(instr: &str) -> u8 {
    instr
        .split("\\o")
        .nth(1)
        .and_then(|rest| {
            let range = rest.trim_start().strip_prefix('"')?.split('"').next()?;
            range.rsplit('-').next()?.trim().parse().ok()
        })
        .unwrap_or(3)
}

/// The field code `instr` listing `levels` heading levels: its `\o` range becomes
/// `"1-levels"`, and a code without one gets it after `TOC`.
fn with_depth(instr: &str, levels: u8) -> String {
    let range = format!(r#""1-{levels}""#);
    let Some(at) = instr.find("\\o") else {
        let after = instr.find("TOC").map_or(0, |at| at + "TOC".len());
        return format!(r"{} \o {range}{}", &instr[..after], &instr[after..]);
    };
    let switch = at + "\\o".len();
    let rest = &instr[switch..];
    let quoted = rest
        .trim_start()
        .strip_prefix('"')
        .and_then(|inner| inner.find('"').map(|end| end + 2))
        .map(|len| rest.len() - rest.trim_start().len() + len);
    match quoted {
        Some(len) => format!("{} {range}{}", &instr[..switch], &rest[len..]),
        // `\o` alone lists every level.
        None => format!("{} {range}{rest}", &instr[..switch]),
    }
}

/// The runs of a field code, `code`, with the instruction `instr`: the first `w:instrText`
/// holds it all, the others are emptied.
fn with_instruction(code: &str, instr: &str) -> Result<String, Error> {
    let root = parse(code)?;
    let texts: Vec<&Element> = root
        .descendants()
        .into_iter()
        .filter(|e| e.name == "w:instrText")
        .collect();
    let Some((first, others)) = texts.split_first() else {
        return Ok(code.to_owned());
    };
    let mut edits = vec![(
        first.span.clone(),
        format!(
            r#"<w:instrText xml:space="preserve">{}</w:instrText>"#,
            esc(instr)
        ),
    )];
    edits.extend(others.iter().map(|e| (e.inner.clone(), String::new())));
    Ok(splice(code, edits))
}

/// Rebuilds the entries of the TOC field in `xml` from `headings`, keeping the field code
/// and any enclosing content control (TPL-10). The TOC keeps its depth unless the layout
/// sets one, which goes into the field code; the `TOC n` styles of that depth the template
/// lacks are added from the defaults (TPL-15). `None` when there is no TOC.
pub(crate) fn rebuild(
    xml: &str,
    package: &mut Package,
    profile: &Profile,
    headings: &[TocEntry],
    warnings: &mut Vec<Warning>,
) -> Result<Option<String>, Error> {
    let root = parse(xml)?;
    let Some((field, first, last)) = locate(&root, xml) else {
        return Ok(None);
    };
    let code_end = code_range(&field).end;
    let range = first.span.start..last.span.end;
    if code_end > first.inner.end || parse(&xml[range.clone()]).is_err() {
        warnings.push(Warning::new(message::tpl_10_toc_layout()));
        return Ok(None);
    }
    let separate = match field.separate {
        Some(_) => "",
        None => r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>"#,
    };
    let levels = profile.layout.rules().toc_levels;
    let code = format!(
        "{}{separate}",
        mark_toc_dirty(profile, &code_with_depth(xml, &field, levels)?)
    );
    let end = field.end.raw(xml);
    let depth = levels.unwrap_or_else(|| depth(&field.instr));
    if levels.is_some() {
        for level in 1..=depth {
            style_id(package, profile, StyleKey::Toc(level), warnings)?;
        }
    }
    let entries = toc_entries_xml(package, profile, headings, depth)?;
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

/// The runs of the code of `field` in `xml`, from its `begin` to its `separate` (else its
/// `end`), listing `levels` heading levels when set: its `\o` range then says so.
fn code_with_depth(xml: &str, field: &Field, levels: Option<u8>) -> Result<String, Error> {
    let code = &xml[code_range(field)];
    let instr = levels.map(|levels| with_depth(&field.instr, levels));
    match instr {
        Some(instr) if instr != field.instr => with_instruction(code, &instr),
        _ => Ok(code.to_owned()),
    }
}

/// The main document `xml` with its TOC field listing `levels` heading levels, as a
/// conversion with `toc_levels` writes it: the first TOC outside `body`, the range the
/// generated body replaces, which is the one a conversion keeps (L5). `None` when the
/// template has no such TOC; the same text when it already lists them.
pub(crate) fn with_toc_depth(
    xml: &str,
    body: &Range<usize>,
    levels: u8,
) -> Result<Option<String>, Error> {
    let root = parse(xml)?;
    let Some(field) = fields(&root, xml).into_iter().find(|field| {
        field_kind(&field.instr).0 == "TOC" && !body.contains(&field.begin.span.start)
    }) else {
        return Ok(None);
    };
    let code = code_with_depth(xml, &field, Some(levels))?;
    Ok(Some(splice(xml, vec![(code_range(&field), code)])))
}

/// Byte range of the code of `field`: from its `begin` to its `separate`, else its `end`.
fn code_range(field: &Field) -> Range<usize> {
    let end = field.separate.map_or(field.end.span.start, |s| s.span.end);
    field.begin.span.start..end
}

/// One level of a list definition (`w:lvl`).
pub(crate) struct Level {
    start: u32,
    /// `w:numFmt`, e.g. `decimal` or `none`.
    pub format: String,
    text: String,
    /// `w:isLgl`: every counter shows as a decimal number.
    legal: bool,
    /// The indent the level gives its paragraphs.
    pub indent: Option<Indent>,
}

/// The list that numbers a paragraph style through its `w:numPr`.
pub(crate) struct StyleList {
    /// `numId` of the numbering instance.
    pub num_id: String,
    /// The abstract numbering id.
    list: String,
    /// The list levels, by index.
    pub levels: Vec<Option<Level>>,
    /// The style's level index.
    pub ilvl: usize,
}

/// The number Word shows before each heading whose style is numbered, as after an update
/// of the TOC (TPL-16). `None` for an unnumbered heading, or one whose number uses
/// another format than decimal counters (or `isLgl` ones): a TOC update fills it.
pub(crate) fn heading_numbers(
    package: &Package,
    profile: &Profile,
    headings: &[TocEntry],
) -> Result<Vec<Option<String>>, Error> {
    let mut numbers = vec![None; headings.len()];
    let (Some((_, styles_xml)), Some((_, numbering_xml))) = (
        related_part(package, REL_STYLES)?,
        related_part(package, REL_NUMBERING)?,
    ) else {
        return Ok(numbers);
    };
    let styles = parse(&styles_xml)?;
    let numbering = parse(&numbering_xml)?;
    // Per heading level: its list (abstract numbering id), levels and level index.
    let mut lists = Vec::new();
    for level in 1..=9 {
        let id = package.find_style_id(&heading_name(profile, level))?;
        lists.push(
            id.and_then(|id| style_list(&styles, &styles_xml, &numbering, &numbering_xml, &id)),
        );
    }
    let mut counters: HashMap<String, [Option<u32>; 9]> = HashMap::new();
    for (heading, number) in headings.iter().zip(&mut numbers) {
        let Some(StyleList {
            list, levels, ilvl, ..
        }) = usize::from(heading.level)
            .checked_sub(1)
            .and_then(|i| lists.get(i)?.as_ref())
        else {
            continue;
        };
        let counts = counters.entry(list.clone()).or_default();
        let Some(level) = levels.get(*ilvl).and_then(Option::as_ref) else {
            continue;
        };
        counts[*ilvl] = Some(counts[*ilvl].map_or(level.start, |n| n + 1));
        counts[*ilvl + 1..].fill(None);
        *number = format_number(levels, counts, level);
    }
    Ok(numbers)
}

/// The list of the paragraph style `style_id`, numbered by its own `w:numPr`.
pub(crate) fn style_list(
    styles: &Element,
    styles_xml: &str,
    numbering: &Element,
    numbering_xml: &str,
    style_id: &str,
) -> Option<StyleList> {
    let num_pr = styles
        .child("w:styles")?
        .children_named("w:style")
        .find(|s| s.attr(styles_xml, "w:styleId").as_deref() == Some(style_id))?
        .child("w:pPr")?
        .child("w:numPr")?;
    let num_id = num_pr.child_val(styles_xml, "w:numId")?;
    let ilvl: usize = num_pr
        .child_val(styles_xml, "w:ilvl")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let list = numbering_instance(numbering, numbering_xml, &num_id)?
        .child_val(numbering_xml, "w:abstractNumId")?;
    let definition = numbering
        .child("w:numbering")?
        .children_named("w:abstractNum")
        .find(|a| a.attr(numbering_xml, "w:abstractNumId").as_deref() == Some(&list))?;
    let mut levels: Vec<Option<Level>> = (0..9).map(|_| None).collect();
    for lvl in definition.children_named("w:lvl") {
        let Some(index) = lvl
            .attr(numbering_xml, "w:ilvl")
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|i| *i < 9)
        else {
            continue;
        };
        let val = |name: &str| lvl.child_val(numbering_xml, name);
        levels[index] = Some(Level {
            start: val("w:start").and_then(|v| v.parse().ok()).unwrap_or(0),
            format: val("w:numFmt").unwrap_or_else(|| "decimal".into()),
            text: val("w:lvlText").unwrap_or_default(),
            legal: lvl.child("w:isLgl").is_some(),
            indent: lvl
                .child("w:pPr")
                .and_then(|p| p.child("w:ind"))
                .map(|ind| Indent::read(ind, numbering_xml)),
        });
    }
    (ilvl < 9).then_some(StyleList {
        num_id,
        list,
        levels,
        ilvl,
    })
}

/// The `w:lvlText` of `level` with each `%n` replaced by counter `n`, when every counter
/// it shows is decimal, or `level` is legal (`w:isLgl`) and shows them all as decimal.
fn format_number(
    levels: &[Option<Level>],
    counts: &[Option<u32>; 9],
    level: &Level,
) -> Option<String> {
    if !(level.legal || level.format == "decimal") || level.text.is_empty() {
        return None;
    }
    let mut text = level.text.clone();
    for (n, shown) in levels.iter().enumerate() {
        let placeholder = format!("%{}", n + 1);
        if !text.contains(&placeholder) {
            continue;
        }
        let shown = shown.as_ref()?;
        if !(level.legal || shown.format == "decimal") {
            return None;
        }
        let count = counts[n].unwrap_or(shown.start);
        text = text.replace(&placeholder, &count.to_string());
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tpl_16_numbers_are_left_out_unless_counters_are_decimal() {
        let level = |format: &str, text: &str, legal| Level {
            start: 1,
            format: format.into(),
            text: text.into(),
            legal,
            indent: None,
        };
        let levels = vec![
            Some(level("upperRoman", "%1.", false)),
            Some(level("decimal", "%1.%2.", false)),
            Some(level("lowerLetter", "%1.%2.%3", true)),
        ];
        let counts = [
            Some(2),
            Some(3),
            Some(1),
            None,
            None,
            None,
            None,
            None,
            None,
        ];
        let format = |l: &Level| format_number(&levels, &counts, l);
        assert_eq!(format(levels[0].as_ref().unwrap()), None);
        assert_eq!(format(levels[1].as_ref().unwrap()), None);
        assert_eq!(
            format(&level("decimal", "%1.%2.", true)).as_deref(),
            Some("2.3.")
        );
        // `isLgl` shows the current level as decimal too.
        assert_eq!(
            format(levels[2].as_ref().unwrap()).as_deref(),
            Some("2.3.1")
        );
    }

    #[test]
    fn depth_comes_from_the_outline_switch() {
        assert_eq!(depth(r#" TOC \o "1-2" \h \z \u "#), 2);
        assert_eq!(depth(r#" TOC \h \z "#), 3);
    }

    #[test]
    fn lay_toc_levels_go_into_the_outline_switch() {
        assert_eq!(
            with_depth(r#" TOC \o "1-3" \h \z \u "#, 5),
            r#" TOC \o "1-5" \h \z \u "#
        );
        assert_eq!(with_depth(r#" TOC \o "2-3" "#, 1), r#" TOC \o "1-1" "#);
        assert_eq!(with_depth(" TOC \\h \\z ", 2), r#" TOC \o "1-2" \h \z "#);
        assert_eq!(with_depth(" TOC \\o \\h ", 4), r#" TOC \o "1-4" \h "#);
        for levels in [1, 4, 9] {
            assert_eq!(depth(&with_depth(r#" TOC \o "1-3" "#, levels)), levels);
        }
    }

    #[test]
    fn lay_a_split_field_code_is_rewritten_in_its_first_run() {
        let code = r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText> TOC \o "1-</w:instrText></w:r><w:r><w:instrText>3" \h </w:instrText></w:r>"#;
        assert_eq!(
            with_instruction(code, r#" TOC \o "1-2" \h "#).unwrap(),
            r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> TOC \o &quot;1-2&quot; \h </w:instrText></w:r><w:r><w:instrText></w:instrText></w:r>"#
        );
    }
}
