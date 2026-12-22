//! A drawn diagram as inline SVG, with ids of its own and a size that scales.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

/// An `id` attribute in an SVG.
static SVG_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\bid="([^"]+)""#).expect("valid regex"));

/// A `#` reference in an SVG, up to the end of the token it sits in: `url(#id)`,
/// `href="#id"`, `xlink:href="#id"`.
static SVG_REF: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"#[^"'()\s<>]+"#).expect("valid regex"));

/// The `width` and `height` attributes of an SVG root.
static SVG_WIDTH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\swidth="([0-9.]+)(px)?""#).expect("valid regex"));

static SVG_HEIGHT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\sheight="([0-9.]+)(px)?""#).expect("valid regex"));

/// A diagram's SVG ready to sit in the page: without its XML declaration, and with its ids
/// and their references prefixed by the diagram's number, so that two diagrams never share
/// an id, nor a diagram and a heading.
pub(super) fn inline_svg(svg: &str, number: usize) -> String {
    let start = svg.find("<svg").unwrap_or(0);
    let svg = with_view_box(svg[start..].trim_end());
    let ids: HashSet<&str> = SVG_ID
        .captures_iter(&svg)
        .map(|captures| captures.get(1).expect("one group").as_str())
        .collect();
    if ids.is_empty() {
        return svg;
    }
    let scoped = SVG_ID.replace_all(&svg, |captures: &regex::Captures| {
        format!("id=\"fw-d{number}-{}\"", &captures[1])
    });
    SVG_REF
        .replace_all(&scoped, |captures: &regex::Captures| {
            let token = &captures[0][1..];
            match names_id(token, &ids) {
                true => format!("#fw-d{number}-{token}"),
                false => captures[0].to_owned(),
            }
        })
        .into_owned()
}

/// Whether the reference `token` (after its `#`) starts with one of `ids`, which must end
/// where the id's characters end.
fn names_id(token: &str, ids: &HashSet<&str>) -> bool {
    token
        .char_indices()
        .map(|(i, c)| i + c.len_utf8())
        .any(|end| {
            ids.contains(&token[..end])
                && !token[end..]
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '-')
        })
}

/// An SVG whose root gives a size but no `viewBox`, given one, so that the page can scale
/// it to the column instead of cropping it.
pub(super) fn with_view_box(svg: &str) -> String {
    let root_end = svg.find('>').unwrap_or(svg.len());
    let root = &svg[..root_end];
    if root.contains("viewBox") {
        return svg.to_owned();
    }
    let size = |pattern: &Regex| {
        pattern
            .captures(root)
            .map(|captures| captures[1].to_owned())
    };
    match (size(&SVG_WIDTH), size(&SVG_HEIGHT)) {
        (Some(width), Some(height)) => format!(
            "<svg viewBox=\"0 0 {width} {height}\"{}",
            &svg["<svg".len().min(svg.len())..]
        ),
        _ => svg.to_owned(),
    }
}
