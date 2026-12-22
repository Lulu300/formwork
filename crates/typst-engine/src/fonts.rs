//! The fonts of one compilation: those shipped inside the CLI, and the installed faces
//! of the families a theme names when Formwork does not ship them (SMP-03), or that cover
//! characters the shipped fonts lack (SMP-08).

use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::PathBuf;

use formwork_fonts::SHIPPED;
use formwork_typst_writer::cjk_families;
use typst::foundations::Bytes;
use typst::text::{Font, FontBook, FontInfo};
use unicode_script::{Script, UnicodeScript};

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
    /// The characters of the text that no loaded font covers (SMP-08).
    pub uncovered: BTreeSet<char>,
    /// The installed fonts, read only when the shipped ones do not suffice.
    system: Option<fontdb::Database>,
    /// The installed font files read so far, each once for all its faces.
    files: HashMap<PathBuf, Bytes>,
}

impl Fonts {
    /// The shipped fonts, plus the installed faces of each `wanted` family they lack and
    /// installed faces for the characters of `text` they do not cover, Chinese, Japanese
    /// and Korean ones first for the document's language tag `lang`.
    pub(crate) fn load(wanted: &[&str], text: &str, lang: &str) -> Self {
        let mut loaded = Self::shipped();
        loaded.add(wanted, text, lang);
        loaded
    }

    /// The fonts shipped with Formwork.
    fn shipped() -> Self {
        let fonts: Vec<Font> = SHIPPED
            .iter()
            .flat_map(|data| Font::iter(Bytes::new(*data)))
            .collect();
        let book = FontBook::from_fonts(&fonts);
        Self {
            fonts,
            book,
            uncovered: BTreeSet::new(),
            system: None,
            files: HashMap::new(),
        }
    }

    /// Adds the installed faces of each `wanted` family the fonts lack, then those that
    /// cover the characters of `text` the fonts lack, for the language tag `lang`.
    fn add(&mut self, wanted: &[&str], text: &str, lang: &str) {
        let lacking: Vec<String> = self
            .missing(wanted)
            .iter()
            .map(|f| f.to_lowercase())
            .collect();
        if !lacking.is_empty() {
            self.add_families(&lacking);
        }
        let uncovered = self.not_covered(text);
        if !uncovered.is_empty() {
            self.uncovered = self.add_coverage(uncovered, lang);
        }
    }

    /// The `wanted` families found in no loaded font.
    pub(crate) fn missing(&self, wanted: &[&str]) -> Vec<String> {
        wanted
            .iter()
            .filter(|family| !self.book.contains_family(&family.to_lowercase()))
            .map(|family| (*family).to_owned())
            .collect()
    }

    /// The characters of `text` that no loaded font covers, white space and controls
    /// apart.
    fn not_covered(&self, text: &str) -> BTreeSet<char> {
        let infos: Vec<&FontInfo> = (0..).map_while(|index| self.book.info(index)).collect();
        let mut characters: BTreeSet<char> = text
            .chars()
            .filter(|c| !c.is_whitespace() && !c.is_control())
            .collect();
        characters.retain(|c| {
            !infos
                .iter()
                .any(|info| info.coverage.contains(u32::from(*c)))
        });
        characters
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

    /// Adds installed faces until the `missing` characters are covered, or no face is left:
    /// the characters still missing. The faces are tried in a fixed order
    /// ([`fallback_order`]) for the language tag `lang`, so that machines with the same
    /// fonts make the same PDF.
    fn add_coverage(&mut self, mut missing: BTreeSet<char>, lang: &str) -> BTreeSet<char> {
        let ids = fallback_order(self.system(), lang);
        for id in ids {
            if missing.is_empty() {
                break;
            }
            let covers = self
                .system()
                .with_face_data(id, |data, index| {
                    let info = FontInfo::new(data, index)?;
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
        missing
    }

    /// Adds the installed face `id` to the fonts and the book. Its file is read once, for
    /// all the faces of a collection, and handed to Typst as it is. A memory map would
    /// avoid the copy, but fontdb offers it only through an `unsafe` function, which
    /// Formwork's crates do not call.
    fn add_face(&mut self, id: fontdb::ID) -> Option<Font> {
        let face = self.system().face(id)?;
        let (source, index) = (face.source.clone(), face.index);
        let data = match source {
            fontdb::Source::File(path) | fontdb::Source::SharedFile(path, _) => self.file(path)?,
            fontdb::Source::Binary(data) => Bytes::new((*data).as_ref().to_vec()),
        };
        let font = Font::new(data, index)?;
        self.book.push(font.info().clone());
        self.fonts.push(font.clone());
        Some(font)
    }

    /// The bytes of the installed font file at `path`, read on first use.
    fn file(&mut self, path: PathBuf) -> Option<Bytes> {
        match self.files.entry(path) {
            Entry::Occupied(known) => Some(known.get().clone()),
            Entry::Vacant(new) => {
                let data = Bytes::new(fs::read(new.key()).ok()?);
                Some(new.insert(data).clone())
            }
        }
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

/// The installed faces in the order they are tried for missing characters for the
/// language tag `lang`: its Chinese, Japanese or Korean families first ([`cjk_families`],
/// by prefix),
/// then the preferred families, then regular upright faces, then by family, file and
/// index. macOS's Last Resort font, which draws a box for any character, is left out.
fn fallback_order(database: &fontdb::Database, lang: &str) -> Vec<fontdb::ID> {
    let cjk = cjk_families(lang);
    let mut faces: Vec<_> = database
        .faces()
        .filter_map(|face| {
            let family = face.families.first()?.0.clone();
            if face.families.iter().any(|(name, _)| is_last_resort(name)) {
                return None;
            }
            let rank = |families: &[&str]| {
                families
                    .iter()
                    .position(|prefix| family.starts_with(prefix))
                    .unwrap_or(families.len())
            };
            let preferred = (rank(cjk), rank(&PREFERRED));
            let regular = face.style == fontdb::Style::Normal
                && face.weight == fontdb::Weight::NORMAL
                && face.stretch == fontdb::Stretch::Normal;
            let path = match &face.source {
                fontdb::Source::File(path) | fontdb::Source::SharedFile(path, _) => path.clone(),
                fontdb::Source::Binary(_) => PathBuf::new(),
            };
            Some(((preferred, !regular, family, path, face.index), face.id))
        })
        .collect();
    faces.sort_by(|a, b| a.0.cmp(&b.0));
    faces.into_iter().map(|(_, id)| id).collect()
}

/// The most characters the SMP-08 warning shows of each script, and of no script.
const SHOWN_CHARACTERS: usize = 5;

/// What the SMP-08 warning names for `characters`, the same in every language: a few
/// characters of each script, in the order of their first character, then the
/// characters common to all scripts (signs, emoji) as they are, and those of no script
/// (private use, unassigned) as `U+…` codes, a few of each.
pub(crate) fn scripts(characters: &BTreeSet<char>) -> Vec<String> {
    let mut scripts: Vec<(Script, String, usize)> = Vec::new();
    let mut others = Vec::new();
    for c in characters {
        match c.script() {
            Script::Common | Script::Inherited => others.push(c.to_string()),
            Script::Unknown => others.push(format!("U+{:04X}", u32::from(*c))),
            script => match scripts.iter_mut().find(|(known, ..)| *known == script) {
                Some((_, shown, count)) => {
                    *count += 1;
                    if *count <= SHOWN_CHARACTERS {
                        shown.push(*c);
                    }
                }
                None => scripts.push((script, c.to_string(), 1)),
            },
        }
    }
    if others.len() > SHOWN_CHARACTERS {
        others.truncate(SHOWN_CHARACTERS);
        others.push("…".to_owned());
    }
    scripts
        .into_iter()
        .map(|(_, shown, count)| match count > SHOWN_CHARACTERS {
            true => format!("{shown}…"),
            false => shown,
        })
        .chain(others)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smp_08_shows_a_few_characters_of_each_script_in_any_language() {
        let characters: BTreeSet<char> =
            ['中', '文', 'ع', '✅', '\u{10FFFD}'].into_iter().collect();
        assert_eq!(scripts(&characters), ["ع", "中文", "✅", "U+10FFFD"]);
        let han: BTreeSet<char> = ('\u{4E00}'..'\u{4E10}').collect();
        assert_eq!(scripts(&han), ["一丁丂七丄…"]);
        let many: BTreeSet<char> = ('\u{E000}'..'\u{E010}').collect();
        assert_eq!(scripts(&many).len(), SHOWN_CHARACTERS + 1);
    }

    /// A font collection (`.ttc`) of the OpenType fonts `fonts`.
    fn collection(fonts: &[&[u8]]) -> Vec<u8> {
        let count = u32::try_from(fonts.len()).unwrap();
        let mut out = [b"ttcf".as_slice(), &[0, 1, 0, 0], &count.to_be_bytes()].concat();
        let mut start = out.len() + 4 * fonts.len();
        let mut bodies = Vec::new();
        for font in fonts {
            out.extend(u32::try_from(start).unwrap().to_be_bytes());
            // Table offsets count from the start of the collection.
            let mut body = font.to_vec();
            let tables = usize::from(u16::from_be_bytes([font[4], font[5]]));
            for table in 0..tables {
                let at = 12 + 16 * table + 8;
                let offset = u32::from_be_bytes(body[at..at + 4].try_into().unwrap());
                let moved = offset + u32::try_from(start).unwrap();
                body[at..at + 4].copy_from_slice(&moved.to_be_bytes());
            }
            body.resize(body.len().next_multiple_of(4), 0);
            start += body.len();
            bodies.push(body);
        }
        out.extend(bodies.concat());
        out
    }

    /// No fonts loaded yet, and as installed fonts a collection of two shipped faces.
    fn with_installed_collection(folder: &std::path::Path) -> Fonts {
        let path = folder.join("formwork-test.ttc");
        fs::write(&path, collection(&[SHIPPED[3], SHIPPED[12]])).unwrap();
        let mut database = fontdb::Database::new();
        database.load_font_file(&path).unwrap();
        assert_eq!(database.len(), 2, "two faces in the collection");
        Fonts {
            fonts: Vec::new(),
            book: FontBook::new(),
            uncovered: BTreeSet::new(),
            system: Some(database),
            files: HashMap::new(),
        }
    }

    #[test]
    fn the_faces_of_a_collection_share_one_read_of_its_file() {
        let folder = tempfile::tempdir().unwrap();
        let mut fonts = with_installed_collection(folder.path());
        let ids: Vec<fontdb::ID> = fonts.system().faces().map(|face| face.id).collect();
        let added: Vec<Font> = ids
            .into_iter()
            .filter_map(|id| fonts.add_face(id))
            .collect();
        assert_eq!(added.len(), 2);
        assert_eq!(added[1].index(), 1);
        assert_eq!(fonts.files.len(), 1);
        assert_eq!(added[0].data().as_ptr(), added[1].data().as_ptr());
    }

    #[test]
    fn smp_08_the_characters_left_uncovered_are_found_in_one_scan() {
        let folder = tempfile::tempdir().unwrap();
        let mut fonts = with_installed_collection(folder.path());
        let text = "Acme Acme \u{10FFFD} \u{10FFFD}";
        fonts.add(&[], text, "en");
        // A face of the collection now covers the Latin letters, and a fresh scan of the
        // loaded fonts misses exactly what the coverage step left.
        assert_eq!(fonts.fonts.len(), 1);
        assert_eq!(fonts.uncovered, fonts.not_covered(text));
        assert_eq!(scripts(&fonts.uncovered), ["U+10FFFD"]);
    }

    #[test]
    fn fallback_faces_come_in_a_fixed_order() {
        let mut database = fontdb::Database::new();
        for data in SHIPPED {
            database.load_font_data(data.to_vec());
        }
        let order = fallback_order(&database, "en");
        assert_eq!(order, fallback_order(&database, "en"));
        let first = database.face(order[0]).unwrap();
        assert_eq!(first.style, fontdb::Style::Normal);
        assert_eq!(first.weight, fontdb::Weight::NORMAL);
    }
}
