//! What a document says about itself, read without converting it: its summary for a
//! file list, and its language (V3 D19, D20).

use std::io::Cursor;
use std::path::Path;

use formwork_core::archive::{MAX_DOCX_PART_BYTES, docx_part_too_large, read_limited};
use formwork_core::family::{UNDETERMINED, primary_subtag, proofing_tag, template_lang};
use formwork_core::front_matter::{self, FrontMatter};
use formwork_core::profile::Options;
use formwork_core::{Error, metadata::EmbeddedMetadata};
use indexmap::IndexMap;
use quick_xml::Reader;
use quick_xml::escape::unescape;
use quick_xml::events::Event;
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
    /// The title: for Markdown, the one a conversion uses, the leading `# Heading` when
    /// the front matter has none (HDG-05).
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
    /// The profile variant a DOCX was made with, as the document proofs it: the language
    /// the conversion wrote (`en-GB` for `--lang en-GB`, TPL-14).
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

/// The language of a `.md` or `.docx` file, and where it comes from. In order: the front
/// matter `lang`; for a DOCX, the variant it records, with the region of its proofing
/// language (`en-GB`), then its embedded front matter `lang`, then its default proofing
/// language; else a guess from the text, when it has at least 20 words and the guess is
/// reliable. `None` when nothing tells. A guess only picks among the languages Formwork
/// writes dates in: English, French, German, Spanish, Italian, Dutch and Portuguese.
pub fn detect_language(path: &Path) -> Result<Option<DetectedLanguage>, Error> {
    Ok(Document::read(path)?.language())
}

/// What a file tells about itself.
struct Document {
    /// The front matter, or for a plain Word file its title and author.
    front_matter: FrontMatter,
    /// The profile id it names.
    profile: Option<String>,
    /// The language a Formwork DOCX was made in: the variant it records, as its default
    /// proofing language writes it when that is in the variant's language (TPL-14).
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
            let (mut front_matter, body) = front_matter::parse(&markdown)?.value;
            // The title a conversion uses, the leading heading's too (HDG-05). The profile
            // is not loaded: its `first_h1` counts only when the document sets it.
            front_matter.title = formwork_docx::document_title(&markdown, &Options::default())?;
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
            Some(metadata) => Document::formwork(metadata, proofing_tag(&docx)),
            None => Document::plain(&docx)?,
        })
    }

    /// A DOCX made by Formwork: its embedded front matter, profile and source text, and the
    /// language it was made in: the variant it records, with the region of its default
    /// `proofing` language, which the conversion wrote (TPL-14).
    fn formwork(metadata: EmbeddedMetadata, proofing: Option<String>) -> Document {
        let front_matter = embedded_front_matter(&metadata).unwrap_or_default();
        let reference = metadata.profile;
        let variant = reference
            .as_ref()
            .and_then(|reference| reference.lang.clone());
        Document {
            profile: reference
                .as_ref()
                .map(|reference| reference.id.clone())
                .or_else(|| front_matter.profile.clone()),
            variant: variant.map(|variant| {
                proofing
                    .filter(|tag| primary_subtag(tag) == primary_subtag(&variant))
                    .unwrap_or(variant)
            }),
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
        let core = part(&mut zip, CORE_PART)?;
        let property = |element: &str| -> Result<Option<String>, Error> {
            let text = element_text(CORE_PART, &core, element, None)?;
            Ok(Some(text).filter(|text| !text.trim().is_empty()))
        };
        let front_matter = FrontMatter {
            title: property("dc:title")?,
            author: property("dc:creator")?.into_iter().collect(),
            ..FrontMatter::default()
        };
        let proofing = Some(template_lang(docx)).filter(|lang| lang != UNDETERMINED);
        let document = part(&mut zip, DOCUMENT_PART)?;
        Ok(Document {
            front_matter,
            profile: None,
            variant: None,
            proofing,
            text: element_text(DOCUMENT_PART, &document, "w:t", Some("w:p"))?,
        })
    }

    /// The language of the document, from the most reliable source that gives one. The
    /// variant a DOCX records comes before its embedded front matter `lang`, which only
    /// serves files written by 2.0.0 (SPEC §6.1); a Markdown file records no variant.
    fn language(&self) -> Option<DetectedLanguage> {
        let found = |lang: &Option<String>, source| {
            lang.clone().map(|lang| DetectedLanguage { lang, source })
        };
        found(&self.variant, LanguageSource::Variant)
            .or_else(|| found(&self.front_matter.lang, LanguageSource::FrontMatter))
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

/// The core properties part of a DOCX: title, author…
const CORE_PART: &str = "docProps/core.xml";
/// The main document part of a DOCX.
const DOCUMENT_PART: &str = "word/document.xml";

/// The text of a zip part, empty when the package has no such part. A part past
/// [`MAX_DOCX_PART_BYTES`] unpacked is an error.
fn part(zip: &mut ZipArchive<Cursor<&[u8]>>, name: &str) -> Result<String, Error> {
    part_within(zip, name, MAX_DOCX_PART_BYTES)
}

/// The text of a zip part as [`part`] reads it, at most `limit` bytes.
fn part_within(
    zip: &mut ZipArchive<Cursor<&[u8]>>,
    name: &str,
    limit: u64,
) -> Result<String, Error> {
    let Ok(entry) = zip.by_name(name) else {
        return Ok(String::new());
    };
    let size = entry.size();
    let data = read_limited(entry, size, limit)
        .map_err(|e| Error::Docx(format!("{name}: {e}")))?
        .ok_or_else(|| docx_part_too_large(name, limit))?;
    String::from_utf8(data).map_err(|e| Error::Docx(format!("{name}: {e}")))
}

/// The text inside every `element` of the XML part `name`, its entities and character
/// references decoded, with a line break after each `line_end` element.
fn element_text(
    name: &str,
    xml: &str,
    element: &str,
    line_end: Option<&str>,
) -> Result<String, Error> {
    let bad = |e: &dyn std::fmt::Display| Error::Docx(format!("{name}: {e}"));
    let mut reader = Reader::from_str(xml);
    let mut text = String::new();
    let mut inside = 0usize;
    loop {
        match reader.read_event().map_err(|e| bad(&e))? {
            Event::Start(e) if e.name().as_ref() == element => inside += 1,
            Event::End(e) if e.name().as_ref() == element => inside = inside.saturating_sub(1),
            Event::End(e) if Some(e.name().as_ref()) == line_end => text.push('\n'),
            Event::Text(t) if inside > 0 => text.push_str(&t),
            Event::CData(t) if inside > 0 => text.push_str(&t),
            Event::GeneralRef(r) if inside > 0 => {
                let entity = format!("&{};", &*r);
                text.push_str(&unescape(&entity).map_err(|e| bad(&e))?);
            }
            Event::Eof => return Ok(text),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use formwork_core::archive::MEGABYTE;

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
    fn element_text_decodes_entities_and_character_references() {
        let xml = r#"<w:p><w:r><w:t>A &amp; B&#233;&#x2019;</w:t></w:r><w:r><w:tab/><w:t xml:space="preserve"> c</w:t></w:r></w:p><w:p><w:r><w:t>D</w:t></w:r></w:p>"#;
        let text = element_text("x.xml", xml, "w:t", Some("w:p")).unwrap();
        assert_eq!(text, "A & Bé\u{2019} c\nD\n");
        assert!(element_text("x.xml", "<a><b></a>", "b", None).is_err());
    }

    /// A part past the cap is an error naming it, read no further than the cap; a missing
    /// part is empty.
    #[test]
    fn a_part_past_the_cap_fails_naming_it() {
        use std::io::Write;
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file(DOCUMENT_PART, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&[b'0'; MEGABYTE as usize + 1]).unwrap();
        let docx = writer.finish().unwrap().into_inner();
        let mut zip = ZipArchive::new(Cursor::new(docx.as_slice())).unwrap();
        let error = part_within(&mut zip, DOCUMENT_PART, MEGABYTE).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("word/document.xml is larger than 1 MB unpacked"),
            "{error}"
        );
        assert_eq!(part_within(&mut zip, CORE_PART, MEGABYTE).unwrap(), "");
    }
}
