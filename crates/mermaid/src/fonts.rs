//! The font a diagram measures and draws its text with (V4-D9): the caller's font as real
//! text when its licence allows embedding, otherwise the bundled Liberation Sans, drawn as
//! outlines.

use std::fs;

use formwork_core::diagram::DiagramFont;
use ttf_parser::{Face, Permissions};

/// Liberation Sans, with Arial's metrics, under the SIL Open Font License (`fonts/LICENSE`).
const BUNDLED_FAMILY: &str = "Liberation Sans";
const BUNDLED_REGULAR: &[u8] = include_bytes!("../fonts/LiberationSans-Regular.ttf");
const BUNDLED_BOLD: &[u8] = include_bytes!("../fonts/LiberationSans-Bold.ttf");

/// How a diagram's text ends up in the SVG.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TextFont {
    /// SVG text in the caller's family, measured with its font file.
    Real {
        /// The family the SVG names, as the caller gave it.
        family: String,
        /// The caller's font file.
        data: Vec<u8>,
    },
    /// Paths drawn from the bundled font.
    Outlines,
}

impl TextFont {
    /// The text mode for `font`: real text when its file can be read and its OS/2
    /// `fsType` allows embedding (installable, editable, or preview and print), outlines
    /// otherwise.
    pub(crate) fn for_request(font: &DiagramFont) -> Self {
        let Some(data) = font.file.as_ref().and_then(|path| fs::read(path).ok()) else {
            return Self::Outlines;
        };
        if embeddable(&data) {
            Self::Real {
                family: font.family.clone(),
                data,
            }
        } else {
            Self::Outlines
        }
    }

    /// The family name the diagram's layout asks for.
    pub(crate) fn family(&self) -> &str {
        match self {
            Self::Real { family, .. } => family,
            Self::Outlines => BUNDLED_FAMILY,
        }
    }

    /// The font files that measure and draw the text.
    pub(crate) fn faces(&self) -> Vec<Vec<u8>> {
        match self {
            Self::Real { data, .. } => vec![data.clone()],
            Self::Outlines => vec![BUNDLED_REGULAR.to_vec(), BUNDLED_BOLD.to_vec()],
        }
    }
}

/// Whether the font's licence lets a document carry text in it: an OS/2 table whose
/// `fsType` is not "restricted license embedding".
fn embeddable(data: &[u8]) -> bool {
    Face::parse(data, 0)
        .ok()
        .and_then(|face| face.permissions())
        .is_some_and(|permissions| permissions != Permissions::Restricted)
}
