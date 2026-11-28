//! The font a diagram measures and draws its text with (V4-D9): the caller's font as real
//! text when its licence allows embedding, otherwise the bundled Liberation Sans, drawn as
//! outlines.

use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use formwork_core::diagram::DiagramFont;
use ttf_parser::{Face, Permissions};

/// Liberation Sans, with Arial's metrics, under the SIL Open Font License (`fonts/LICENSE`).
const BUNDLED_FAMILY: &str = "Liberation Sans";
const BUNDLED_REGULAR: &[u8] = include_bytes!("../fonts/LiberationSans-Regular.ttf");
const BUNDLED_BOLD: &[u8] = include_bytes!("../fonts/LiberationSans-Bold.ttf");

/// The largest font file read. A larger one, or anything but a regular file (a FIFO
/// would block the read), is not used.
const MAX_FONT_BYTES: u64 = 64 * 1024 * 1024;

/// How a diagram's text ends up in the SVG.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TextFont {
    /// SVG text in the caller's family, measured with its font files.
    Real {
        /// The family the SVG names, as the caller gave it.
        family: String,
        /// The caller's regular font file, then the bold one when usable.
        faces: Vec<Vec<u8>>,
    },
    /// Paths drawn from the bundled font.
    Outlines,
}

impl TextFont {
    /// The text mode for `font`, with what did not come out as asked: real text when its
    /// regular file is usable, outlines otherwise. A usable file is a regular file of at
    /// most 64 MB whose OS/2 `fsType` allows embedding (installable, editable, or preview
    /// and print).
    pub(crate) fn for_request(font: &DiagramFont) -> (Self, Vec<String>) {
        let Some(regular) = &font.file else {
            // A bold face alone cannot draw the regular labels: say why it is ignored.
            let notes = font
                .bold_file
                .iter()
                .map(|_| {
                    "text outlined: a bold font file was given without a regular one".to_owned()
                })
                .collect();
            return (Self::Outlines, notes);
        };
        let regular = match usable(regular) {
            Ok(data) => data,
            Err(reason) => {
                let note = format!("text outlined: the font file {reason}");
                return (Self::Outlines, vec![note]);
            }
        };
        let mut faces = vec![regular];
        let mut notes = Vec::new();
        match font.bold_file.as_deref().map(usable) {
            Some(Ok(bold)) => faces.push(bold),
            Some(Err(reason)) => notes.push(format!(
                "bold labels drawn in the regular face: the bold font file {reason}"
            )),
            None => {}
        }
        let family = font.family.clone();
        (Self::Real { family, faces }, notes)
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
            Self::Real { faces, .. } => faces.clone(),
            Self::Outlines => vec![BUNDLED_REGULAR.to_vec(), BUNDLED_BOLD.to_vec()],
        }
    }
}

/// The bytes of the font file at `path`, or why it cannot be used, worded to follow
/// "the font file".
fn usable(path: &Path) -> Result<Vec<u8>, String> {
    let shown = path.display();
    let metadata = fs::metadata(path).map_err(|e| format!("{shown} cannot be read: {e}"))?;
    if !metadata.is_file() {
        return Err(format!("{shown} is not a regular file"));
    }
    if metadata.len() > MAX_FONT_BYTES {
        return Err(format!("{shown} is larger than 64 MB"));
    }
    let mut data = Vec::new();
    File::open(path)
        .and_then(|file| file.take(MAX_FONT_BYTES + 1).read_to_end(&mut data))
        .map_err(|e| format!("{shown} cannot be read: {e}"))?;
    if data.len() as u64 > MAX_FONT_BYTES {
        return Err(format!("{shown} is larger than 64 MB"));
    }
    if !embeddable(&data) {
        return Err(format!(
            "{shown} is not a font whose licence allows embedding"
        ));
    }
    Ok(data)
}

/// Whether the font's licence lets a document carry text in it: an OS/2 table whose
/// `fsType` is not "restricted license embedding".
fn embeddable(data: &[u8]) -> bool {
    Face::parse(data, 0)
        .ok()
        .and_then(|face| face.permissions())
        .is_some_and(|permissions| permissions != Permissions::Restricted)
}
