//! The fonts of one compilation: the shipped ones, and the system fonts of the families a
//! theme names when Formwork does not ship them (SMP-03).

use std::fs;
use std::path::Path;

use typst::foundations::Bytes;
use typst::text::{Font, FontBook};

/// The extensions of the font files read from the shipped folder.
const FONT_EXTENSIONS: [&str; 4] = ["otf", "ttf", "otc", "ttc"];

/// Loaded fonts and their book.
pub(crate) struct Fonts {
    pub fonts: Vec<Font>,
    pub book: FontBook,
}

impl Fonts {
    /// The fonts of `folder` and its subfolders, plus the installed faces of each of the
    /// `wanted` families that the folder lacks. A folder without any font is an error:
    /// Typst would draw no text.
    pub fn load(folder: &Path, wanted: &[&str]) -> Result<Self, String> {
        let mut fonts = Vec::new();
        read_folder(folder, &mut fonts);
        if fonts.is_empty() {
            return Err(format!(
                "no font found in {}: the fonts shipped with Formwork are missing",
                folder.display()
            ));
        }
        let shipped = FontBook::from_fonts(&fonts);
        let lacking: Vec<String> = wanted
            .iter()
            .filter(|family| !shipped.contains_family(&family.to_lowercase()))
            .map(|family| family.to_lowercase())
            .collect();
        if !lacking.is_empty() {
            fonts.extend(system_faces(&lacking));
        }
        let book = FontBook::from_fonts(&fonts);
        Ok(Self { fonts, book })
    }

    /// The `wanted` families found in no loaded font.
    pub fn missing(&self, wanted: &[&str]) -> Vec<String> {
        wanted
            .iter()
            .filter(|family| !self.book.contains_family(&family.to_lowercase()))
            .map(|family| (*family).to_owned())
            .collect()
    }
}

/// Adds the faces of every font file in `folder` and its subfolders, in name order so that
/// the book is the same on every run. Unreadable files are skipped.
fn read_folder(folder: &Path, fonts: &mut Vec<Font>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    let mut paths: Vec<_> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            read_folder(&path, fonts);
            continue;
        }
        let is_font = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| FONT_EXTENSIONS.contains(&ext.to_lowercase().as_str()));
        if let (true, Ok(data)) = (is_font, fs::read(&path)) {
            fonts.extend(Font::iter(Bytes::new(data)));
        }
    }
}

/// The installed faces of the `families` (lowercase), read only for them.
fn system_faces(families: &[String]) -> Vec<Font> {
    let mut database = fontdb::Database::new();
    database.load_system_fonts();
    let mut fonts = Vec::new();
    for face in database.faces() {
        let wanted = face
            .families
            .iter()
            .any(|(name, _)| families.contains(&name.to_lowercase()));
        if !wanted {
            continue;
        }
        let data = match &face.source {
            fontdb::Source::File(path) => fs::read(path).ok(),
            fontdb::Source::Binary(data) => Some(data.as_ref().as_ref().to_vec()),
        };
        if let Some(font) = data.and_then(|data| Font::new(Bytes::new(data), face.index)) {
            fonts.push(font);
        }
    }
    fonts
}
