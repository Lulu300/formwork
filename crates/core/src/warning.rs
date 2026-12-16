//! Warnings: every drop, fallback or guess is reported with its pitfall ID (SPEC §3.5).

use serde::{Deserialize, Deserializer, Serialize};

use crate::message::{Language, Text};

/// A non-fatal problem found during a conversion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Warning {
    /// Pitfall ID from `docs/pitfalls/`, e.g. `INL-02`.
    pub id: &'static str,
    /// Human-readable explanation: English, unless [`Warning::in_language`] changed it.
    pub message: String,
    /// Where the problem is, when it can be pinned down.
    pub location: Option<Location>,
    /// The catalog message, serialized as `key` and `args`, to show it in another language.
    #[serde(flatten)]
    pub text: Text,
}

/// Position of a warning in the input file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Output<T> {
    /// The produced value.
    pub value: T,
    /// Warnings in the order they were raised.
    pub warnings: Vec<Warning>,
}

/// Reads a warning back from its JSON, e.g. the answer of a CLI helper: its ID is the one
/// its catalog key starts with, as [`Warning::new`] sets it.
impl<'de> Deserialize<'de> for Warning {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Wire {
            message: String,
            location: Option<Location>,
            #[serde(flatten)]
            text: Text,
        }
        let wire = Wire::deserialize(deserializer)?;
        Ok(Self {
            id: wire.text.id(),
            message: wire.message,
            location: wire.location,
            text: wire.text,
        })
    }
}

impl Warning {
    /// Creates a warning without a location from a catalog message whose key starts with
    /// the pitfall ID, e.g. `message::img_01_not_found(src)`.
    pub fn new(text: Text) -> Self {
        Self {
            id: text.id(),
            message: text.render(Language::En),
            location: None,
            text,
        }
    }

    /// Sets the location of the warning.
    pub fn at(mut self, location: Location) -> Self {
        self.location = Some(location);
        self
    }

    /// The warning with its message in `language`.
    pub fn in_language(mut self, language: Language) -> Self {
        self.message = self.text.render(language);
        self
    }
}

impl<T> Output<T> {
    /// The output with every warning message in `language`.
    pub fn in_language(mut self, language: Language) -> Self {
        self.warnings = self
            .warnings
            .into_iter()
            .map(|w| w.in_language(language))
            .collect();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message;

    /// Warnings and their value read back from their JSON as they were written, in the
    /// language they were rendered in, with their location.
    #[test]
    fn an_output_reads_back_from_its_json() {
        let output = Output {
            value: 7,
            warnings: vec![
                Warning::new(message::img_01_not_found("a.png")).at(Location::Line(3)),
                Warning::new(message::img_01_not_found("b.png"))
                    .at(Location::Paragraph {
                        part: "word/document.xml".into(),
                        index: 2,
                    })
                    .in_language(Language::Fr),
            ],
        };
        let json = serde_json::to_string(&output).unwrap();
        let read: Output<i32> = serde_json::from_str(&json).unwrap();
        assert_eq!(read, output);
        assert_eq!(read.warnings[0].id, "IMG-01");
    }
}
