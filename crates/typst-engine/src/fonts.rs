//! The fonts of one compilation: those shipped inside the CLI, and the installed faces
//! of the families a theme names when Formwork does not ship them (SMP-03), or that cover
//! characters the shipped fonts lack (SMP-08).

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use typst::foundations::Bytes;
use typst::text::{Font, FontBook, FontInfo};
use unicode_script::{Script, UnicodeScript};

/// The fonts shipped with Formwork, built into the CLI: `assets/fonts`, SIL Open Font
/// License (`assets/fonts/SOURCES.md`).
const SHIPPED: [&[u8]; 26] = [
    include_bytes!("../../../assets/fonts/ibm-plex-mono/IBMPlexMono-Bold.otf"),
    include_bytes!("../../../assets/fonts/ibm-plex-mono/IBMPlexMono-Italic.otf"),
    include_bytes!("../../../assets/fonts/ibm-plex-mono/IBMPlexMono-Regular.otf"),
    include_bytes!("../../../assets/fonts/ibm-plex-sans/IBMPlexSans-Bold.otf"),
    include_bytes!("../../../assets/fonts/ibm-plex-sans/IBMPlexSans-BoldItalic.otf"),
    include_bytes!("../../../assets/fonts/ibm-plex-sans/IBMPlexSans-Italic.otf"),
    include_bytes!("../../../assets/fonts/ibm-plex-sans/IBMPlexSans-Regular.otf"),
    include_bytes!("../../../assets/fonts/ibm-plex-serif/IBMPlexSerif-Bold.otf"),
    include_bytes!("../../../assets/fonts/ibm-plex-serif/IBMPlexSerif-BoldItalic.otf"),
    include_bytes!("../../../assets/fonts/ibm-plex-serif/IBMPlexSerif-Italic.otf"),
    include_bytes!("../../../assets/fonts/ibm-plex-serif/IBMPlexSerif-Regular.otf"),
    include_bytes!("../../../assets/fonts/inter/Inter-Bold.ttf"),
    include_bytes!("../../../assets/fonts/inter/Inter-BoldItalic.ttf"),
    include_bytes!("../../../assets/fonts/inter/Inter-Italic.ttf"),
    include_bytes!("../../../assets/fonts/inter/Inter-Regular.ttf"),
    include_bytes!("../../../assets/fonts/inter/Inter-SemiBold.ttf"),
    include_bytes!("../../../assets/fonts/libertinus/LibertinusMath-Regular.otf"),
    include_bytes!("../../../assets/fonts/libertinus/LibertinusMono-Regular.otf"),
    include_bytes!("../../../assets/fonts/libertinus/LibertinusSerif-Bold.otf"),
    include_bytes!("../../../assets/fonts/libertinus/LibertinusSerif-BoldItalic.otf"),
    include_bytes!("../../../assets/fonts/libertinus/LibertinusSerif-Italic.otf"),
    include_bytes!("../../../assets/fonts/libertinus/LibertinusSerif-Regular.otf"),
    include_bytes!("../../../assets/fonts/source-serif-4/SourceSerif4-Bold.otf"),
    include_bytes!("../../../assets/fonts/source-serif-4/SourceSerif4-BoldIt.otf"),
    include_bytes!("../../../assets/fonts/source-serif-4/SourceSerif4-It.otf"),
    include_bytes!("../../../assets/fonts/source-serif-4/SourceSerif4-Regular.otf"),
];

/// Whether `family` is macOS's placeholder font, which draws a box for any character;
/// its names vary in spacing and case.
fn is_last_resort(family: &str) -> bool {
    let compact: String = family.chars().filter(char::is_ascii_alphanumeric).collect();
    compact.eq_ignore_ascii_case("lastresort")
}

/// Loaded fonts and their book.
pub(crate) struct Fonts {
    pub fonts: Vec<Font>,
    pub book: FontBook,
    /// The installed fonts, read only when the shipped ones do not suffice.
    system: Option<fontdb::Database>,
}

impl Fonts {
    /// The shipped fonts, plus the installed faces of each `wanted` family they lack and
    /// installed faces for the characters of `text` they do not cover.
    pub fn load(wanted: &[&str], text: &str) -> Self {
        let fonts: Vec<Font> = SHIPPED
            .iter()
            .flat_map(|data| Font::iter(Bytes::new(*data)))
            .collect();
        let book = FontBook::from_fonts(&fonts);
        let mut loaded = Self {
            fonts,
            book,
            system: None,
        };
        let lacking: Vec<String> = loaded
            .missing(wanted)
            .iter()
            .map(|f| f.to_lowercase())
            .collect();
        if !lacking.is_empty() {
            loaded.add_families(&lacking);
        }
        let uncovered = loaded.uncovered(text);
        if !uncovered.is_empty() {
            loaded.add_coverage(uncovered);
        }
        loaded
    }

    /// The `wanted` families found in no loaded font.
    pub fn missing(&self, wanted: &[&str]) -> Vec<String> {
        wanted
            .iter()
            .filter(|family| !self.book.contains_family(&family.to_lowercase()))
            .map(|family| (*family).to_owned())
            .collect()
    }

    /// The characters of `text` that no loaded font covers, white space and controls
    /// apart.
    pub fn uncovered(&self, text: &str) -> BTreeSet<char> {
        let infos: Vec<&FontInfo> = (0..).map_while(|index| self.book.info(index)).collect();
        text.chars()
            .filter(|c| !c.is_whitespace() && !c.is_control())
            .filter(|c| {
                !infos
                    .iter()
                    .any(|info| info.coverage.contains(u32::from(*c)))
            })
            .collect()
    }

    /// The installed fonts, read once.
    fn system(&mut self) -> &fontdb::Database {
        self.system.get_or_insert_with(|| {
            let mut database = fontdb::Database::new();
            database.load_system_fonts();
            database
        })
    }

    /// Adds the installed faces of the `families` (lowercase).
    fn add_families(&mut self, families: &[String]) {
        let system = self.system();
        let ids: Vec<fontdb::ID> = system
            .faces()
            .filter(|face| {
                face.families
                    .iter()
                    .any(|(name, _)| families.contains(&name.to_lowercase()))
            })
            .map(|face| face.id)
            .collect();
        for id in ids {
            self.add_face(id);
        }
    }

    /// Adds installed faces until the `missing` characters are covered, or no face is left.
    /// The faces are tried in a fixed order ([`fallback_order`]), so that machines with
    /// the same fonts make the same PDF.
    fn add_coverage(&mut self, mut missing: BTreeSet<char>) {
        let ids = fallback_order(self.system());
        for id in ids {
            if missing.is_empty() {
                break;
            }
            let covers = self
                .system()
                .with_face_data(id, |data, index| {
                    let info = FontInfo::iter(data).nth(index as usize)?;
                    Some(
                        missing
                            .iter()
                            .any(|c| info.coverage.contains(u32::from(*c))),
                    )
                })
                .flatten()
                .unwrap_or(false);
            if covers && let Some(font) = self.add_face(id) {
                missing.retain(|c| !font.info().coverage.contains(u32::from(*c)));
            }
        }
    }

    /// Adds the installed face `id` to the fonts and the book. Its file is read once and
    /// handed to Typst as it is. A memory map would avoid the copy, but fontdb offers it
    /// only through an `unsafe` function, which Formwork's crates do not call.
    fn add_face(&mut self, id: fontdb::ID) -> Option<Font> {
        let system = self.system();
        let face = system.face(id)?;
        let index = face.index;
        let data = match &face.source {
            fontdb::Source::File(path) => fs::read(path).ok()?,
            fontdb::Source::Binary(data) => data.as_ref().as_ref().to_vec(),
        };
        let font = Font::new(Bytes::new(data), index)?;
        self.book.push(font.info().clone());
        self.fonts.push(font.clone());
        Some(font)
    }
}

/// The families tried first for characters the shipped fonts lack, by prefix: the broad
/// families each OS ships for CJK, other scripts and emoji.
const PREFERRED: [&str; 12] = [
    "Noto Sans",
    "Noto Serif",
    "Noto Color Emoji",
    "PingFang",
    "Hiragino",
    "Apple SD Gothic Neo",
    "Apple Color Emoji",
    "Microsoft YaHei",
    "Yu Gothic",
    "Malgun Gothic",
    "Segoe UI",
    "Arial Unicode MS",
];

/// The installed faces in the order they are tried for missing characters: preferred
/// families first, then regular upright faces, then by family, file and index. macOS's
/// Last Resort font, which draws a box for any character, is left out.
fn fallback_order(database: &fontdb::Database) -> Vec<fontdb::ID> {
    let mut faces: Vec<_> = database
        .faces()
        .filter_map(|face| {
            let family = face.families.first()?.0.clone();
            if face.families.iter().any(|(name, _)| is_last_resort(name)) {
                return None;
            }
            let preferred = PREFERRED
                .iter()
                .position(|prefix| family.starts_with(prefix))
                .unwrap_or(PREFERRED.len());
            let regular = face.style == fontdb::Style::Normal
                && face.weight == fontdb::Weight::NORMAL
                && face.stretch == fontdb::Stretch::Normal;
            let path = match &face.source {
                fontdb::Source::File(path) => path.clone(),
                fontdb::Source::Binary(_) => PathBuf::new(),
            };
            Some(((preferred, !regular, family, path, face.index), face.id))
        })
        .collect();
    faces.sort_by(|a, b| a.0.cmp(&b.0));
    faces.into_iter().map(|(_, id)| id).collect()
}

/// The most characters of no particular script that the SMP-08 warning shows.
const SHOWN_CHARACTERS: usize = 5;

/// What the SMP-08 warning names for `characters`, in any language: the name of each
/// script, sorted, then the characters common to all scripts (signs, emoji) as they are,
/// and those of no script (private use, unassigned) as `U+…` codes, a few of each.
pub(crate) fn scripts(characters: &BTreeSet<char>) -> Vec<String> {
    let mut scripts = BTreeSet::new();
    let mut others = Vec::new();
    for c in characters {
        match c.script() {
            Script::Common | Script::Inherited => others.push(c.to_string()),
            Script::Unknown => others.push(format!("U+{:04X}", u32::from(*c))),
            script => {
                scripts.insert(script.full_name().to_owned());
            }
        }
    }
    if others.len() > SHOWN_CHARACTERS {
        others.truncate(SHOWN_CHARACTERS);
        others.push("…".to_owned());
    }
    scripts.into_iter().chain(others).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smp_08_names_scripts_then_a_few_characters() {
        let characters: BTreeSet<char> = ['中', 'ع', '✅', '\u{10FFFD}'].into_iter().collect();
        assert_eq!(scripts(&characters), ["Arabic", "Han", "✅", "U+10FFFD"]);
        let many: BTreeSet<char> = ('\u{E000}'..'\u{E010}').collect();
        assert_eq!(scripts(&many).len(), SHOWN_CHARACTERS + 1);
    }

    #[test]
    fn fallback_faces_come_in_a_fixed_order() {
        let mut database = fontdb::Database::new();
        for data in SHIPPED {
            database.load_font_data(data.to_vec());
        }
        let order = fallback_order(&database);
        assert_eq!(order, fallback_order(&database));
        let first = database.face(order[0]).unwrap();
        assert_eq!(first.style, fontdb::Style::Normal);
        assert_eq!(first.weight, fontdb::Weight::NORMAL);
    }
}
