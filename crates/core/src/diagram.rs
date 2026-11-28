//! The contract between the writers and a diagram renderer (V4-D9): a batch of diagram
//! sources goes in, one SVG or one refusal per source comes out, in order.
//!
//! Only the CLI links the Mermaid renderer itself; the app reaches it through the CLI, so
//! the writers only see this trait.

use std::path::PathBuf;

/// One diagram to draw: its source and the font its text should use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramRequest {
    /// The Mermaid source, without the fence.
    pub source: String,
    /// The font asked for the diagram's text.
    pub font: DiagramFont,
}

/// The font a diagram's text should use, usually the template's body font.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramFont {
    /// The font family name, as the document's readers have it installed.
    pub family: String,
    /// The font file of that family, when the caller found one. Without it, or when the
    /// font's licence forbids embedding, the renderer draws the text as outlines with its
    /// own font.
    pub file: Option<PathBuf>,
}

/// What became of one [`DiagramRequest`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagramResult {
    /// A self-contained SVG, safe to embed: no scripts, no CSS, no external references.
    Svg(Vec<u8>),
    /// The diagram could not be drawn, with a short English reason.
    Refused(String),
}

/// Something that draws diagrams.
pub trait DiagramRenderer {
    /// Draws each request and returns one result per request, in the same order. Never
    /// panics: any failure is a [`DiagramResult::Refused`].
    fn render(&self, requests: &[DiagramRequest]) -> Vec<DiagramResult>;
}
