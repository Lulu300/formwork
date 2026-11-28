//! Mermaid diagrams to safe SVG, with merman (V4-D9). The only crate that depends on
//! `merman`, so that the renderer can be replaced behind it; only the CLI links it.

mod fonts;
mod svg;
mod text;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

use formwork_core::diagram::{DiagramRenderer, DiagramRequest, DiagramResult};
use merman::svg::SvgPipeline;
use merman::svg::export::{NativeFontContext, NativeFontLimits};
use merman::{
    MermaidEngine, OperationControl, RenderOutput, RenderRequest, Renderer,
    SourcePresentationConfig, SvgEnvironment, SvgRequest,
};

use crate::fonts::TextFont;

/// How long one diagram may take to lay out and draw.
const DEADLINE: Duration = Duration::from_secs(2);

/// Draws Mermaid diagrams in process, following Mermaid 12.3.0.
#[derive(Debug, Default, Clone, Copy)]
pub struct MermaidRenderer;

impl DiagramRenderer for MermaidRenderer {
    fn render(&self, requests: &[DiagramRequest]) -> Vec<DiagramResult> {
        requests.iter().map(|r| render_one(r, DEADLINE)).collect()
    }
}

/// Draws one diagram within `deadline`. A panic inside the renderer is a refusal too,
/// where panics unwind (not in release builds, which abort).
fn render_one(request: &DiagramRequest, deadline: Duration) -> DiagramResult {
    let font = TextFont::for_request(&request.font);
    let drawn = catch_unwind(AssertUnwindSafe(|| draw(&request.source, &font, deadline)))
        .unwrap_or_else(|_| Err("the renderer crashed".to_string()));
    match drawn {
        Ok(svg) => DiagramResult::Svg(svg),
        Err(reason) => DiagramResult::Refused(reason),
    }
}

/// The safe SVG of `source`, or why it cannot be drawn.
fn draw(source: &str, font: &TextFont, deadline: Duration) -> Result<Vec<u8>, String> {
    let control = OperationControl::new().with_deadline(deadline);
    let measuring =
        NativeFontContext::from_font_bytes(font.faces(), NativeFontLimits::default(), &control)
            .map_err(|e| format!("unusable font: {e}"))?;
    let request = SvgRequest {
        environment: SvgEnvironment::deterministic()
            .with_native_font_context(measuring)
            .map_err(|e| format!("unusable font: {e}"))?,
        pipeline: Some(SvgPipeline::resvg_safe()),
        ..SvgRequest::default()
    };
    let output = renderer(font.family())
        .render(RenderRequest::svg(source, control, request))
        .map_err(|e| one_line(&e.to_string()))?;
    let RenderOutput::Svg(Some(svg)) = output else {
        return Err("no Mermaid diagram found".to_string());
    };
    svg::clean(svg.svg(), font)
}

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
    use formwork_core::diagram::DiagramFont;

    use super::*;

    #[test]
    fn a_diagram_past_its_deadline_is_refused() {
        let request = DiagramRequest {
            source: "flowchart TD\n  A[Acme] --> B[Orbis]".to_string(),
            font: DiagramFont {
                family: "Arial".to_string(),
                file: None,
            },
        };
        let DiagramResult::Refused(reason) = render_one(&request, Duration::ZERO) else {
            panic!("a zero deadline still drew the diagram");
        };
        assert!(reason.contains("deadline"), "{reason}");
    }
}
