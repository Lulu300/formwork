//! Turns merman's SVG into one Word and LibreOffice draw the same way, and that is safe to
//! embed: parsed and written again by `usvg`, with no CSS, no scripts, no external
//! references, no images and no filters (WP-50 §2 and §5).

use std::ops::Range;
use std::sync::Arc;

use usvg::{ImageHrefResolver, Options, Tree, WriteOptions, fontdb, roxmltree};

use crate::fonts::TextFont;
use crate::text;

/// The SVG namespace, which every element `usvg` writes is in.
const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";

/// The safe SVG of merman's `svg`, with its text in `font`. Real text that plain SVG
/// text cannot carry the same way is drawn as outlines of the same font instead.
pub(crate) fn clean(svg: &str, font: &TextFont) -> Result<Vec<u8>, String> {
    let tree = parse(svg, font)?;
    let real = match font {
        TextFont::Real { family, .. } => with_real_text(&tree, family),
        TextFont::Outlines => None,
    };
    let out = match real {
        Some(out) => out,
        None => without_filters_and_css(&tree.to_string(&write_options(false)))?,
    };
    Ok(out.into_bytes())
}

/// The SVG of `tree` with its text as plain `<text>` elements in `family` (see
/// [`text`](crate::text)), or `None` when some text cannot be written that way.
fn with_real_text(tree: &Tree, family: &str) -> Option<String> {
    let written = without_filters_and_css(&tree.to_string(&write_options(true))).ok()?;
    let document = roxmltree::Document::parse(&written).ok()?;
    let elements: Vec<_> = document
        .descendants()
        .filter(|n| n.has_tag_name((SVG_NAMESPACE, "text")))
        .collect();
    let nodes = text::nodes(tree);
    if elements.len() != nodes.len() {
        return None;
    }
    let mut edits = Vec::with_capacity(nodes.len());
    for (element, node) in elements.iter().zip(nodes) {
        edits.push((
            element.range(),
            text::elements(node, tree.fontdb(), family)?,
        ));
    }
    Some(splice(&written, edits))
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
fn parse(svg: &str, font: &TextFont) -> Result<Tree, String> {
    let mut fonts = fontdb::Database::new();
    for face in font.faces() {
        fonts.load_font_data(face);
    }
    // Any family the SVG names, generic or not, falls back to this font.
    let family = fonts
        .faces()
        .next()
        .and_then(|face| face.families.first())
        .map(|(name, _)| name.clone())
        .ok_or("the font file holds no usable font")?;
    fonts.set_serif_family(&family);
    fonts.set_sans_serif_family(&family);
    fonts.set_monospace_family(&family);
    fonts.set_cursive_family(&family);
    fonts.set_fantasy_family(&family);
    let options = Options {
        font_family: family,
        fontdb: Arc::new(fonts),
        image_href_resolver: ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..Options::default()
    };
    Tree::from_str(svg, &options).map_err(|e| format!("invalid SVG from the renderer: {e}"))
}

/// `svg` without its filters, which make Word drop the group (WP-50 §2), and without
/// the `style` attributes `usvg` writes for blend modes, which Word ignores: no CSS is
/// left.
fn without_filters_and_css(svg: &str) -> Result<String, String> {
    let document = roxmltree::Document::parse(svg).map_err(|e| e.to_string())?;
    let mut cuts = Vec::new();
    let is_filter = |n: &roxmltree::Node| n.has_tag_name((SVG_NAMESPACE, "filter"));
    for node in document.descendants().filter(|n| n.is_element()) {
        if is_filter(&node) {
            cuts.push((node.range(), String::new()));
            continue;
        }
        if node.ancestors().any(|a| is_filter(&a)) {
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
    Ok(splice(svg, cuts))
}

/// `text` with each byte range replaced by its text. The ranges do not overlap.
fn splice(text: &str, mut edits: Vec<(Range<usize>, String)>) -> String {
    edits.sort_by_key(|(range, _)| range.start);
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (range, replacement) in edits {
        out.push_str(&text[at..range.start]);
        out.push_str(&replacement);
        at = range.end;
    }
    out.push_str(&text[at..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn real() -> TextFont {
        TextFont::Real {
            family: "Acme Sans".to_string(),
            data: include_bytes!("../fonts/LiberationSans-Regular.ttf").to_vec(),
        }
    }

    fn cleaned(body: &str) -> String {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100">{body}</svg>"#
        );
        String::from_utf8(clean(&svg, &real()).unwrap()).unwrap()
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
    fn filters_and_css_are_removed() {
        let out = cleaned(concat!(
            r#"<filter id="s"><feDropShadow dx="2" dy="2"/></filter>"#,
            r#"<rect width="50" height="20" filter="url(#s)" style="mix-blend-mode:multiply"/>"#,
        ));
        assert!(!out.contains("filter") && !out.contains("style"), "{out}");
        assert!(out.contains("<path"), "{out}");
    }
}
