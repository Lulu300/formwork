//! The fonts of one compilation: those shipped inside the CLI, and the installed faces
//! of the families a theme names when Formwork does not ship them (SMP-03), or that cover
//! characters the shipped fonts lack (SMP-08).

use std::collections::BTreeSet;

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
    fn add_coverage(&mut self, mut missing: BTreeSet<char>) {
        // macOS's Last Resort font covers every character with placeholder boxes.
        let ids: Vec<fontdb::ID> = self
            .system()
            .faces()
            .filter(|face| !face.families.iter().any(|(name, _)| is_last_resort(name)))
            .map(|face| face.id)
            .collect();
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

    /// Adds the installed face `id` to the fonts and the book.
    fn add_face(&mut self, id: fontdb::ID) -> Option<Font> {
        let font = self
            .system()
            .with_face_data(id, |data, index| {
                Font::new(Bytes::new(data.to_vec()), index)
            })
            .flatten()?;
        self.book.push(font.info().clone());
        self.fonts.push(font.clone());
        Some(font)
    }
}

/// The names of the scripts of `characters`, sorted, for the SMP-08 warning: signs and
/// emoji, common to every script, are "symbols", and characters of no script "other
/// characters".
pub(crate) fn scripts(characters: &BTreeSet<char>) -> Vec<String> {
    let names: BTreeSet<&str> = characters
        .iter()
        .map(|c| match c.script() {
            Script::Common | Script::Inherited => "symbols",
            Script::Unknown => "other characters",
            script => script.full_name(),
        })
        .collect();
    names.into_iter().map(str::to_owned).collect()
}
