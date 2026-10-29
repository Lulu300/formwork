//! Warnings: every drop, fallback or guess is reported with its pitfall ID (SPEC §3.5).

use serde::Serialize;

/// A non-fatal problem found during a conversion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Warning {
    /// Pitfall ID from `docs/PITFALLS.md`, e.g. `INL-02`.
    pub id: &'static str,
    /// Human-readable explanation, in English.
    pub message: String,
    /// Where the problem is, when it can be pinned down.
    pub location: Option<Location>,
}

/// Position of a warning in the input file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Location {
    /// 1-based line in the Markdown source.
    Line(usize),
    /// A paragraph inside a DOCX part.
    Paragraph {
        /// Part path inside the DOCX zip.
        part: String,
        /// 1-based paragraph index in that part.
        index: usize,
    },
}

/// A value together with the warnings raised while producing it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Output<T> {
    /// The produced value.
    pub value: T,
    /// Warnings in the order they were raised.
    pub warnings: Vec<Warning>,
}

impl Warning {
    /// Creates a warning without a location.
    pub fn new(id: &'static str, message: impl Into<String>) -> Self {
        Self {
            id,
            message: message.into(),
            location: None,
        }
    }

    /// Sets the location of the warning.
    pub fn at(mut self, location: Location) -> Self {
        self.location = Some(location);
        self
    }
}
