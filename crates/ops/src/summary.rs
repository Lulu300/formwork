//! What a document says about itself, read without converting it: its summary for a
//! file list, and its language (V3 D19, D20).

use std::io::{Cursor, Read};
use std::path::Path;
use std::sync::LazyLock;

use formwork_core::family::{UNDETERMINED, template_lang};
use formwork_core::front_matter::{self, FrontMatter};
use formwork_core::{Error, metadata::EmbeddedMetadata};
use indexmap::IndexMap;
use regex::Regex;
use serde::Serialize;
use whatlang::{Detector, Lang};
use zip::ZipArchive;

use crate::Format;
use crate::convert::embedded_front_matter;
use crate::files::{format_of, read, read_text};

/// What a Markdown or Word file says about itself: from the front matter of a Markdown
/// file, or from the metadata Formwork embeds in a DOCX (the document properties of a
/// plain Word file).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct DocumentSummary {
    /// The title.
    pub title: Option<String>,
    /// The authors.
    pub author: Vec<String>,
    /// The document date, as written (ISO for a Formwork document).
    pub date: Option<String>,
    /// The version, as written.
    pub version: Option<String>,
    /// The profile the file names; it may not be installed.
    pub profile: Option<String>,
    /// The language and where it comes from ([`detect_language`]).
    pub lang: Option<DetectedLanguage>,
    /// Every front matter key that holds a text, with its text, lists joined with `, `.
    pub fields: IndexMap<String, String>,
}

/// The language of a document and where Formwork found it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DetectedLanguage {
    /// The language tag, e.g. `fr-FR` as written in a front matter, or `fr`.
    pub lang: String,
    /// Where it comes from; [`LanguageSource::Guess`] may be wrong.
    pub source: LanguageSource,
}

/// Where the language of a document comes from, most reliable first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LanguageSource {
    /// The front matter `lang` of a Markdown file, or the one embedded in a DOCX.
    FrontMatter,
    /// The profile variant a DOCX was made with.
    Variant,
    /// The default proofing language of a DOCX without Formwork metadata.
    Proofing,
    /// A guess from the text: only for a text long enough to tell.
    Guess,
}

/// The fewest words a text needs for a language guess.
const MIN_GUESS_WORDS: usize = 20;

/// Reads the summary of a `.md` or `.docx` file, without converting it, fast enough for a
/// folder listing. Any other file is [`Error::Unsupported`].
pub fn document_summary(path: &Path) -> Result<DocumentSummary, Error> {
    let document = Document::read(path)?;
    let front_matter = &document.front_matter;
    Ok(DocumentSummary {
        title: front_matter.title.clone(),
        author: front_matter.author.clone(),
        date: front_matter.date.clone(),
        version: front_matter.version.clone(),
        profile: document.profile.clone(),
        lang: document.language(),
        fields: front_matter.values().into_iter().collect(),
    })
}

/// The language of a `.md` or `.docx` file, and its source: the front matter `lang`, else
/// for a DOCX the variant it records, its embedded front matter `lang` or its default
/// proofing language, else a guess from the text when it has at least 20 words and the
/// guess is reliable. `None` when nothing tells. A guess only picks among the languages
/// Formwork writes dates in: English, French, German, Spanish, Italian, Dutch and
/// Portuguese.
pub fn detect_language(path: &Path) -> Result<Option<DetectedLanguage>, Error> {
    Ok(Document::read(path)?.language())
}

/// What a file tells about itself.
struct Document {
    /// The front matter, or for a plain Word file its title and author.
    front_matter: FrontMatter,
    /// The profile id it names.
    profile: Option<String>,
    /// The variant language a DOCX records.
    variant: Option<String>,
    /// The default proofing language of a plain Word file.
    proofing: Option<String>,
    /// Its text, for a language guess.
    text: String,
}

impl Document {
    fn read(path: &Path) -> Result<Document, Error> {
        if format_of(path)? == Format::Md {
            let markdown = read_text(path)?;
            let (front_matter, body) = front_matter::parse(&markdown)?.value;
            return Ok(Document {
                profile: front_matter.profile.clone(),
                text: body.to_owned(),
                front_matter,
                variant: None,
                proofing: None,
            });
        }
        let docx = read(path)?;
        Ok(match formwork_docx::read_metadata(&docx)? {
            Some(metadata) => Document::formwork(metadata),
            None => Document::plain(&docx)?,
        })
    }

    /// A DOCX made by Formwork: its embedded front matter, profile and source text.
    fn formwork(metadata: EmbeddedMetadata) -> Document {
        let front_matter = embedded_front_matter(&metadata).unwrap_or_default();
        let reference = metadata.profile;
        Document {
            profile: reference
                .as_ref()
                .map(|reference| reference.id.clone())
                .or_else(|| front_matter.profile.clone()),
            variant: reference.and_then(|reference| reference.lang),
            front_matter,
            proofing: None,
            text: metadata.source,
        }
    }

    /// A plain Word file: the title and author of its document properties, its proofing
    /// language and the text of its paragraphs.
    fn plain(docx: &[u8]) -> Result<Document, Error> {
        let mut zip = ZipArchive::new(Cursor::new(docx))
            .map_err(|e| Error::Docx(format!("not a zip file: {e}")))?;
        static PROPERTY: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"<dc:(title|creator)>([^<]*)</dc:").expect("valid regex"));
        let core = part(&mut zip, "docProps/core.xml");
        let property = |name: &str| {
            PROPERTY
                .captures_iter(&core)
                .find(|caps| &caps[1] == name)
                .map(|caps| unescape(&caps[2]))
                .filter(|text| !text.trim().is_empty())
        };
        let front_matter = FrontMatter {
            title: property("title"),
            author: property("creator").into_iter().collect(),
            ..FrontMatter::default()
        };
        let proofing = Some(template_lang(docx)).filter(|lang| lang != UNDETERMINED);
        Ok(Document {
            front_matter,
            profile: None,
            variant: None,
            proofing,
            text: paragraph_text(&part(&mut zip, "word/document.xml")),
        })
    }

    /// The language of the document, from the most reliable source that gives one.
    fn language(&self) -> Option<DetectedLanguage> {
        let found = |lang: &Option<String>, source| {
            lang.clone().map(|lang| DetectedLanguage { lang, source })
        };
        found(&self.front_matter.lang, LanguageSource::FrontMatter)
            .or_else(|| found(&self.variant, LanguageSource::Variant))
            .or_else(|| found(&self.proofing, LanguageSource::Proofing))
            .or_else(|| {
                guess_language(&self.text).map(|lang| DetectedLanguage {
                    lang: lang.to_owned(),
                    source: LanguageSource::Guess,
                })
            })
    }
}

/// The language a text is written in, as a two-letter code, when it has enough words for
/// a reliable guess among the languages Formwork writes dates in.
fn guess_language(text: &str) -> Option<&'static str> {
    const LANGUAGES: [(Lang, &str); 7] = [
        (Lang::Eng, "en"),
        (Lang::Fra, "fr"),
        (Lang::Deu, "de"),
        (Lang::Spa, "es"),
        (Lang::Ita, "it"),
        (Lang::Nld, "nl"),
        (Lang::Por, "pt"),
    ];
    let words = text
        .split_whitespace()
        .filter(|word| word.chars().any(char::is_alphabetic))
        .count();
    if words < MIN_GUESS_WORDS {
        return None;
    }
    let detector = Detector::with_allowlist(LANGUAGES.iter().map(|(lang, _)| *lang).collect());
    let info = detector.detect(text).filter(|info| info.is_reliable())?;
    LANGUAGES
        .iter()
        .find(|(lang, _)| *lang == info.lang())
        .map(|(_, code)| *code)
}

/// The text of a zip part, empty when it is missing.
fn part(zip: &mut ZipArchive<Cursor<&[u8]>>, name: &str) -> String {
    let mut text = String::new();
    if let Ok(mut entry) = zip.by_name(name) {
        // A part that is not UTF-8 reads as empty: it only feeds a summary.
        let _ = entry.read_to_string(&mut text);
    }
    text
}

/// The text of the `<w:t>` runs of a WordprocessingML part, one line per paragraph.
fn paragraph_text(xml: &str) -> String {
    static RUN_OR_END: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"<w:t(?:\s[^>]*)?>([^<]*)</w:t>|</w:p>").expect("valid regex")
    });
    RUN_OR_END
        .captures_iter(xml)
        .map(|caps| {
            caps.get(1)
                .map_or_else(|| "\n".to_owned(), |run| unescape(run.as_str()))
        })
        .collect()
}

/// Replaces the five predefined XML entities.
fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRENCH: &str = "Le présent document décrit la migration du service de facturation \
        vers la nouvelle plateforme. Il précise les étapes, les responsables et les risques \
        identifiés par l'équipe, ainsi que les mesures prévues pour les réduire.";
    const ENGLISH: &str = "This document describes how the billing service moves to the new \
        platform. It lists the steps, the people in charge and the risks the team found, \
        with the measures planned to reduce them before the end of the year.";

    #[test]
    fn a_guess_needs_enough_words() {
        assert_eq!(guess_language(FRENCH), Some("fr"));
        assert_eq!(guess_language(ENGLISH), Some("en"));
        let short: String = FRENCH
            .split_whitespace()
            .take(MIN_GUESS_WORDS - 1)
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(guess_language(&short), None);
        assert_eq!(
            guess_language("1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21"),
            None
        );
    }

    #[test]
    fn paragraph_text_reads_runs_and_entities() {
        let xml = r#"<w:p><w:r><w:t>A &amp; B</w:t></w:r><w:r><w:tab/><w:t xml:space="preserve"> c</w:t></w:r></w:p><w:p><w:r><w:t>D</w:t></w:r></w:p>"#;
        assert_eq!(paragraph_text(xml), "A & B c\nD\n");
    }
}
