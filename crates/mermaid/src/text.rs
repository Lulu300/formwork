//! Real SVG text that Word and LibreOffice place the same way (V4-D9).
//!
//! Mermaid places labels with per-character `dy` lists, `em` offsets and
//! `dominant-baseline`, which LibreOffice and Word resolve differently (WP-50 §2). Here
//! each label becomes plain `<text>` elements, one per line and style, each at its
//! resolved alphabetic baseline and centred on the width `usvg` laid out with the same
//! font: no `dy`, no `tspan`, no baseline keyword.

use std::collections::HashMap;

use usvg::fontdb::{self, Database};
use usvg::tiny_skia_path::Point;
use usvg::{Node, Paint, Text, Transform, Tree};

/// One line of glyphs in one style, drawn as one `<text>`.
struct Run {
    /// Moves the run's own space (1 unit = 1 px, origin at the first glyph on the
    /// baseline) to the text's space.
    frame: Transform,
    /// The glyphs: text, start and end along the baseline.
    glyphs: Vec<(String, f32, f32)>,
    size: f32,
    face: fontdb::ID,
    color: String,
    opacity: f32,
}

/// The `<text>` elements that draw `text`, in `family`, or `None` when the text uses
/// something plain SVG text cannot carry the same way (a stroke, a gradient, a
/// decoration, a rotated glyph, a glyph outside the font) or does not read back as its
/// source.
pub(crate) fn elements(text: &Text, metrics: &mut Metrics, family: &str) -> Option<String> {
    let mut runs: Vec<Run> = Vec::new();
    for span in text.layouted().iter().filter(|span| span.visible) {
        let fill = span.fill.as_ref()?;
        let Paint::Color(color) = fill.paint() else {
            return None;
        };
        let decorated =
            span.underline.is_some() || span.overline.is_some() || span.line_through.is_some();
        if span.stroke.is_some() || decorated {
            return None;
        }
        let color = format!("#{:02x}{:02x}{:02x}", color.red, color.green, color.blue);
        let opacity = fill.opacity().get();
        for glyph in &span.positioned_glyphs {
            if glyph.id.0 == 0 {
                return None;
            }
            let (units_per_em, advance) = metrics.of(glyph.font, glyph.id.0)?;
            let scale = glyph.font_size() / units_per_em;
            let frame = glyph.transform().pre_scale(1.0 / scale, 1.0 / scale);
            if !upright(frame) {
                return None;
            }
            let advance = advance * scale;
            let origin = Point::from_xy(frame.tx, frame.ty);
            let continued = runs.last_mut().filter(|run| {
                run.face == glyph.font
                    && run.size == glyph.font_size()
                    && run.color == color
                    && run.opacity == opacity
            });
            if let Some(run) = continued
                && let Some(at) = run.along(origin)
            {
                run.glyphs.push((glyph.text.clone(), at, at + advance));
                continue;
            }
            runs.push(Run {
                frame,
                glyphs: vec![(glyph.text.clone(), 0.0, advance)],
                size: glyph.font_size(),
                face: glyph.font,
                color: color.clone(),
                opacity,
            });
        }
    }
    let laid_out: String = runs
        .iter()
        .flat_map(|run| run.glyphs.iter().map(|g| g.0.as_str()))
        .collect();
    let source: String = text.chunks().iter().map(|chunk| chunk.text()).collect();
    if squeezed(&laid_out) != squeezed(&source) {
        return None;
    }
    Some(
        runs.iter()
            .filter_map(|run| run.element(metrics.fonts, family))
            .collect(),
    )
}

/// The text nodes of the drawing of `tree`, not those of its clip paths, masks or
/// patterns, in the order the `usvg` writer writes them.
pub(crate) fn nodes(tree: &Tree) -> Vec<&Text> {
    fn walk<'a>(group: &'a usvg::Group, out: &mut Vec<&'a Text>) {
        for node in group.children() {
            match node {
                Node::Group(group) => walk(group, out),
                Node::Text(text) => out.push(text),
                Node::Path(_) | Node::Image(_) => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(tree.root(), &mut out);
    out
}

impl Run {
    /// Where `origin` falls along the run's baseline, when it continues the run: on the
    /// same baseline, about where the last glyph ends (kerning moves it a little).
    fn along(&self, mut origin: Point) -> Option<f32> {
        self.frame.invert()?.map_point(&mut origin);
        let end = self.glyphs.last().map_or(0.0, |g| g.2);
        let continues = origin.y.abs() < 0.01 && (origin.x - end).abs() < 0.3 * self.size;
        continues.then_some(origin.x)
    }

    /// The run as one `<text>`, centred on its laid out width, without the spaces at its
    /// ends; `None` for a run of spaces.
    fn element(&self, fonts: &Database, family: &str) -> Option<String> {
        let blank = |g: &&(String, f32, f32)| g.0.trim().is_empty();
        let first = self.glyphs.iter().position(|g| !blank(&g))?;
        let last = self.glyphs.iter().rposition(|g| !blank(&g))?;
        let shown = &self.glyphs[first..=last];
        let content: String = shown.iter().map(|g| g.0.as_str()).collect();
        let centre = (shown[0].1 + shown[shown.len() - 1].2) / 2.0;
        let position = format!(
            r#"x="{}" y="{}""#,
            number(self.frame.tx + centre),
            number(self.frame.ty)
        );
        let mut style = String::new();
        if let Some(face) = fonts.face(self.face) {
            if face.weight.0 >= 600 {
                style.push_str(r#" font-weight="bold""#);
            }
            if face.style != fontdb::Style::Normal {
                style.push_str(r#" font-style="italic""#);
            }
        }
        if self.opacity < 1.0 {
            style.push_str(&format!(r#" fill-opacity="{}""#, number(self.opacity)));
        }
        Some(format!(
            r#"<text {position} text-anchor="middle" font-family="{}" font-size="{}"{style} fill="{}">{}</text>"#,
            escape(family),
            number(self.size),
            self.color,
            escape(&content)
        ))
    }
}

/// Whether `frame` only moves: no rotation, skew or scale, which a plain `<text>` with
/// `x` and `y` cannot carry.
fn upright(frame: Transform) -> bool {
    let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
    near(frame.sx, 1.0) && near(frame.sy, 1.0) && near(frame.kx, 0.0) && near(frame.ky, 0.0)
}

/// The units per em and glyph advances of the faces of one layout, each face parsed once.
pub(crate) struct Metrics<'a> {
    fonts: &'a Database,
    faces: HashMap<fontdb::ID, Option<ttf_parser::Face<'a>>>,
}

impl<'a> Metrics<'a> {
    /// The metrics of the faces of `fonts`, each parsed when first asked for.
    pub(crate) fn new(fonts: &'a Database) -> Self {
        Self {
            fonts,
            faces: HashMap::new(),
        }
    }

    /// The units per em of `face` and the advance of its glyph `glyph`, in font units.
    /// Only fonts loaded from memory are read, as are all the fonts of a diagram.
    fn of(&mut self, face: fontdb::ID, glyph: u32) -> Option<(f32, f32)> {
        let fonts = self.fonts;
        let parsed = self.faces.entry(face).or_insert_with(|| {
            let info = fonts.face(face)?;
            let data = match &info.source {
                fontdb::Source::Binary(data) => data,
                // A diagram's fonts are never loaded from files.
                #[allow(
                    unreachable_patterns,
                    reason = "file sources exist only when another crate enables fontdb's fs feature"
                )]
                _ => return None,
            };
            ttf_parser::Face::parse((**data).as_ref(), info.index).ok()
        });
        let parsed = parsed.as_ref()?;
        let glyph = ttf_parser::GlyphId(u16::try_from(glyph).ok()?);
        Some((
            f32::from(parsed.units_per_em()),
            f32::from(parsed.glyph_hor_advance(glyph)?),
        ))
    }
}

/// `text` without white space, to compare what was laid out with its source.
fn squeezed(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

/// A coordinate with at most three decimals, as SVG numbers are written.
fn number(value: f32) -> String {
    let rounded = (value * 1000.0).round() / 1000.0;
    // `-0` would differ between runs that should give the same bytes.
    format!("{}", rounded + 0.0)
}

/// `text` safe inside an XML element or a double-quoted attribute.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_face_is_parsed_once_with_the_metrics_of_each_glyph() {
        let data = include_bytes!("../fonts/LiberationSans-Regular.ttf");
        let mut fonts = Database::new();
        fonts.load_font_data(data.to_vec());
        let id = fonts.faces().next().unwrap().id;
        let face = ttf_parser::Face::parse(data, 0).unwrap();
        let mut metrics = Metrics::new(&fonts);
        for glyph in 0..=face.number_of_glyphs() {
            let expected = face
                .glyph_hor_advance(ttf_parser::GlyphId(glyph))
                .map(|advance| (f32::from(face.units_per_em()), f32::from(advance)));
            assert_eq!(metrics.of(id, u32::from(glyph)), expected, "glyph {glyph}");
        }
        assert_eq!(metrics.faces.len(), 1);
    }
}
