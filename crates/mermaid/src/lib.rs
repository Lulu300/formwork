//! Mermaid diagrams to safe SVG, with merman (V4-D9). The only crate that depends on
//! `merman`, so that the renderer can be replaced behind it; only the CLI links it.

mod fonts;
mod svg;
mod text;

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::time::{Duration, Instant};

use formwork_core::diagram::{DiagramFont, DiagramRenderer, DiagramRequest, DiagramResult};
use merman::svg::SvgPipeline;
use merman::{
    MermaidEngine, OperationControl, RenderOutput, RenderRequest, Renderer,
    SourcePresentationConfig, SvgEnvironment, SvgRequest,
};

use crate::fonts::LoadedFont;

/// How long one diagram may take to lay out and draw. An unoptimised build on a loaded
/// machine is far slower, hence the wide margin there.
const DEADLINE: Duration = Duration::from_secs(if cfg!(debug_assertions) { 30 } else { 2 });

/// Draws Mermaid diagrams in process, following Mermaid 12.3.0.
#[derive(Debug, Default, Clone, Copy)]
pub struct MermaidRenderer;

impl DiagramRenderer for MermaidRenderer {
    fn render(&self, requests: &[DiagramRequest]) -> Vec<DiagramResult> {
        requests.iter().map(|r| render_one(r, DEADLINE)).collect()
    }
}

/// Draws one diagram within `deadline`, font reading and cleaning included. A panic
/// inside the renderer is a refusal too, where panics unwind (not in release builds,
/// which abort).
fn render_one(request: &DiagramRequest, deadline: Duration) -> DiagramResult {
    let deadline = Deadline::after(deadline);
    let drawn = catch_unwind(AssertUnwindSafe(|| draw(request, deadline)))
        .unwrap_or_else(|_| Err("the renderer crashed".to_string()));
    match drawn {
        Ok((svg, notes)) => DiagramResult::Svg { svg, notes },
        Err(reason) => DiagramResult::Refused(reason),
    }
}

/// The safe SVG of a diagram, with what did not come out as asked, or why it cannot be
/// drawn.
fn draw(request: &DiagramRequest, deadline: Deadline) -> Result<(Vec<u8>, Vec<String>), String> {
    let control = OperationControl::new().with_deadline(deadline.left()?);
    let font = loaded_font(&request.font, &control)?;
    let svg_request = SvgRequest {
        environment: SvgEnvironment::deterministic()
            .with_native_font_context(font.measuring(&control))
            .map_err(|e| format!("unusable font: {e}"))?,
        pipeline: Some(SvgPipeline::resvg_safe()),
        ..SvgRequest::default()
    };
    let output = renderer(font.text.family())
        .render(RenderRequest::svg(&request.source, control, svg_request))
        .map_err(|e| one_line(&e.to_string()))?;
    let RenderOutput::Svg(Some(svg)) = output else {
        return Err("no Mermaid diagram found".to_string());
    };
    let (svg, note) = svg::clean(svg.svg(), &font, deadline)?;
    let mut notes = font.notes.clone();
    notes.extend(note);
    Ok((svg, notes))
}

thread_local! {
    /// The font of the last diagram drawn on this thread. The diagrams of a conversion
    /// share one font and the helper draws them one call at a time, so its files are read
    /// and parsed once per conversion. This assumes the only caller is the short-lived
    /// helper process (`render-diagrams`, through `formwork_ops::diagram::serve`): an
    /// in-process caller would keep one font set, up to two font files, alive for the
    /// life of its thread. A file replaced at the same path is read again once another
    /// font was asked for in between.
    static LAST_FONT: RefCell<Option<Rc<LoadedFont>>> = const { RefCell::new(None) };
}

/// The loaded fonts of `request`: those of the last diagram when it asked for the same,
/// else read within the time `control` allows.
fn loaded_font(
    request: &DiagramFont,
    control: &OperationControl,
) -> Result<Rc<LoadedFont>, String> {
    let last = LAST_FONT.with_borrow(|last| last.clone().filter(|font| font.answers(request)));
    if let Some(font) = last {
        return Ok(font);
    }
    let font = Rc::new(LoadedFont::load(request, control)?);
    LAST_FONT.set(Some(Rc::clone(&font)));
    Ok(font)
}

/// The moment a diagram must be done by.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Deadline(Instant);

impl Deadline {
    /// The deadline `limit` from now.
    pub(crate) fn after(limit: Duration) -> Self {
        Self(Instant::now() + limit)
    }

    /// The time left, or a refusal once the deadline has passed.
    fn left(self) -> Result<Duration, String> {
        let left = self.0.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(DEADLINE_EXCEEDED.to_string());
        }
        Ok(left)
    }

    /// A refusal once the deadline has passed.
    pub(crate) fn check(self) -> Result<(), String> {
        self.left().map(|_| ())
    }
}

/// The refusal of a diagram past its deadline.
const DEADLINE_EXCEEDED: &str = "drawing cancelled: deadline_exceeded";

/// merman set up as Formwork draws: Mermaid's default theme, strict security, SVG text
/// labels (Word and resvg draw no `foreignObject`), in `family`. A `%%{init}%%` in the
/// source may still pick another theme; it cannot loosen the security level.
fn renderer(family: &str) -> Renderer {
    let site = SourcePresentationConfig::from_value(serde_json::json!({
        "theme": "default",
        "securityLevel": "strict",
        "htmlLabels": false,
        "flowchart": { "htmlLabels": false },
        "fontFamily": family,
    }));
    Renderer::new().with_presentation_engine(MermaidEngine::new().with_site_config(site))
}

/// The first line of an error message, which is enough for a warning.
fn one_line(message: &str) -> String {
    message
        .lines()
        .next()
        .unwrap_or_default()
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_diagram_past_its_deadline_is_refused() {
        let request = DiagramRequest {
            source: "flowchart TD\n  A[Acme] --> B[Orbis]".to_string(),
            font: DiagramFont {
                family: "Arial".to_string(),
                file: None,
                bold_file: None,
            },
        };
        let DiagramResult::Refused(reason) = render_one(&request, Duration::ZERO) else {
            panic!("a zero deadline still drew the diagram");
        };
        assert!(reason.contains("deadline"), "{reason}");
    }
}
