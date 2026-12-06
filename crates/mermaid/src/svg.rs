//! Turns merman's SVG into one Word and LibreOffice draw the same way, and that is safe to
//! embed: parsed and written again by `usvg`, with no CSS, no scripts, no external
//! references, no images and no filters (WP-50 §2 and §5).

use formwork_core::edit::{Edit, splice};

use usvg::{ImageHrefResolver, Options, Tree, WriteOptions, roxmltree};

use crate::Deadline;
use crate::fonts::{LoadedFont, TextFont};
use crate::text;

/// The SVG namespace, which every element `usvg` writes is in.
const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";

/// The safe SVG of merman's `svg`, with its text in `font`, and a note when real text
/// had to be outlined: text plain SVG text cannot carry the same way is drawn as
/// outlines of the same font instead. Fails once `deadline` has passed.
pub(crate) fn clean(
    svg: &str,
    font: &LoadedFont,
    deadline: Deadline,
) -> Result<(Vec<u8>, Option<String>), String> {
    let tree = parse(svg, font)?;
    deadline.check()?;
    if let TextFont::Real { family, .. } = &font.text
        && let Some(out) = with_real_text(&tree, family, deadline)?
    {
        return Ok((out.into_bytes(), None));
    }
    let out = without_filters_and_css(&tree.to_string(&write_options(false)))?;
    deadline.check()?;
    let note = matches!(font.text, TextFont::Real { .. })
        .then(|| "text outlined: some labels cannot be kept as plain SVG text".to_string());
    Ok((out.into_bytes(), note))
}

/// The SVG of `tree` with its text as plain `<text>` elements in `family` (see
/// [`text`](crate::text)), or `None` when some text cannot be written that way. Fails
/// once `deadline` has passed.
fn with_real_text(tree: &Tree, family: &str, deadline: Deadline) -> Result<Option<String>, String> {
    let written = tree.to_string(&write_options(true));
    deadline.check()?;
    let Ok(document) = roxmltree::Document::parse(&written) else {
        return Ok(None);
    };
    let elements: Vec<_> = document
        .descendants()
        .filter(|n| n.has_tag_name((SVG_NAMESPACE, "text")) && !in_filter(n))
        .collect();
    let nodes = text::nodes(tree);
    if elements.len() != nodes.len() {
        return Ok(None);
    }
    let mut metrics = text::Metrics::new(tree.fontdb());
    let mut edits = filters_and_css(&document);
    for (element, node) in elements.iter().zip(nodes) {
        deadline.check()?;
        let Some(replacement) = text::elements(node, &mut metrics, family) else {
            return Ok(None);
        };
        edits.push((element.range(), replacement));
    }
    Ok(Some(splice(&written, edits)))
}

/// How `usvg` writes the cleaned SVG: compact, text kept or turned into paths.
fn write_options(preserve_text: bool) -> WriteOptions {
    WriteOptions {
        preserve_text,
        indent: usvg::Indent::None,
        ..WriteOptions::default()
    }
}

/// The `usvg` tree of `svg`, its text laid out with `font` alone and every image refused.
fn parse(svg: &str, font: &LoadedFont) -> Result<Tree, String> {
    let (fonts, family) = font.drawing.clone()?;
    let options = Options {
        font_family: family,
        fontdb: fonts,
        image_href_resolver: ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..Options::default()
    };
    Tree::from_str(svg, &options).map_err(|e| format!("invalid SVG from the renderer: {e}"))
}

/// `svg` without its filters and CSS (see [`filters_and_css`]).
fn without_filters_and_css(svg: &str) -> Result<String, String> {
    let document = roxmltree::Document::parse(svg).map_err(|e| e.to_string())?;
    Ok(splice(svg, filters_and_css(&document)))
}

/// The cuts that remove the filters of `document`, which make Word drop the group
/// (WP-50 §2), and the `style` attributes `usvg` writes for blend modes, which Word
/// ignores: no CSS is left. A `<text>` is left whole, as it is replaced whole.
fn filters_and_css(document: &roxmltree::Document) -> Vec<Edit> {
    let mut cuts = Vec::new();
    for node in document.descendants().filter(|n| n.is_element()) {
        if is_filter(&node) {
            cuts.push((node.range(), String::new()));
            continue;
        }
        if in_filter(&node)
            || node
                .ancestors()
                .any(|a| a.has_tag_name((SVG_NAMESPACE, "text")))
        {
            continue;
        }
        for attribute in node
            .attributes()
            .filter(|a| matches!(a.name(), "filter" | "style"))
        {
            // The space before the attribute goes with it.
            let range = attribute.range();
            cuts.push((range.start - 1..range.end, String::new()));
        }
    }
    cuts
}

/// Whether `node` is a filter.
fn is_filter(node: &roxmltree::Node) -> bool {
    node.has_tag_name((SVG_NAMESPACE, "filter"))
}

/// Whether `node` lies inside a filter, which is cut whole.
fn in_filter(node: &roxmltree::Node) -> bool {
    node.ancestors().skip(1).any(|a| is_filter(&a))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn real() -> LoadedFont {
        let font = formwork_core::diagram::DiagramFont {
            family: "Acme Sans".to_string(),
            file: Some(
                concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/fonts/LiberationSans-Regular.ttf"
                )
                .into(),
            ),
            bold_file: None,
        };
        LoadedFont::load(&font, &merman::OperationControl::new()).unwrap()
    }

    fn cleaned(body: &str) -> String {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100">{body}</svg>"#
        );
        let deadline = Deadline::after(std::time::Duration::from_secs(60));
        String::from_utf8(clean(&svg, &real(), deadline).unwrap().0).unwrap()
    }

    #[test]
    fn a_central_baseline_becomes_an_explicit_alphabetic_one() {
        let out = cleaned(
            r#"<text x="100" y="50" text-anchor="middle" dominant-baseline="central" font-size="20">Orbis</text>"#,
        );
        let y: f32 = out
            .split(r#" y=""#)
            .nth(1)
            .unwrap()
            .split('"')
            .next()
            .unwrap()
            .parse()
            .unwrap();
        // The baseline sits below the centre line, by about a third of the font size.
        assert!(y > 55.0 && y < 60.0, "{out}");
        assert!(out.contains(r#"x="100""#), "{out}");
        assert!(!out.contains("dominant-baseline"), "{out}");
    }

    #[test]
    fn real_text_plain_svg_cannot_carry_is_outlined() {
        let out = cleaned(r#"<text x="10" y="50" stroke="red">Globex</text>"#);
        assert!(!out.contains("<text"), "{out}");
        assert!(out.contains("<path"), "{out}");
    }

    #[test]
    fn the_deadline_covers_the_cleaning() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg"><text y="20">Acme</text></svg>"#;
        let expired = Deadline::after(std::time::Duration::ZERO);
        let refused = clean(svg, &real(), expired).unwrap_err();
        assert!(refused.contains("deadline_exceeded"), "{refused}");
    }

    #[test]
    fn filters_and_css_are_removed() {
        let out = cleaned(concat!(
            r#"<filter id="s"><feDropShadow dx="2" dy="2"/></filter>"#,
            r#"<rect width="50" height="20" filter="url(#s)" style="mix-blend-mode:multiply"/>"#,
        ));
        assert!(!out.contains("filter") && !out.contains("style"), "{out}");
        assert!(out.contains("<path"), "{out}");
    }
}
