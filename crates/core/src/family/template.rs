//! What is read from a Word template before it joins a profile: whether it is one, and its
//! proofing language.

use std::io::{Cursor, Read, Seek};
use std::sync::LazyLock;

use regex::Regex;
use zip::ZipArchive;

use super::UNDETERMINED;
use super::read::{check_entry, read_entry};
use crate::Error;
use crate::archive::MAX_DOCX_PART_BYTES;

/// The default proofing language of a template, reduced to its primary subtag (`fr-FR` →
/// `fr`), as [`proofing_tag`] finds it, else [`UNDETERMINED`].
pub fn template_lang(docx: &[u8]) -> String {
    proofing_tag(docx).map_or_else(|| UNDETERMINED.to_owned(), |tag| primary_subtag(&tag))
}

/// The default proofing language of a Word file, as written (`fr-FR`): the `w:lang` of its
/// `Normal` style (the default paragraph style) in `word/styles.xml`, else the one of the
/// default run properties. Word users set the proofing language on `Normal`, and often
/// leave English in the defaults. A styles part past [`MAX_DOCX_PART_BYTES`] counts as
/// missing.
pub fn proofing_tag(docx: &[u8]) -> Option<String> {
    static STYLE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?s)<w:style\b([^>]*)>(.*?)</w:style>").expect("valid regex")
    });
    static PARAGRAPH: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"\sw:type="paragraph""#).expect("valid regex"));
    static DEFAULT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"\sw:default="(?:1|true|on)""#).expect("valid regex"));
    static DEFAULTS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?s)<w:rPrDefault\b.*?</w:rPrDefault>").expect("valid regex")
    });
    static LANG: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"<w:lang\b[^>]*?\sw:val="([^"]*)""#).expect("valid regex"));
    let styles = ZipArchive::new(Cursor::new(docx))
        .ok()
        .and_then(|mut zip| {
            let entry = zip.by_name("word/styles.xml").ok()?;
            let size = entry.size();
            let xml = crate::archive::read_limited(entry, size, MAX_DOCX_PART_BYTES).ok()??;
            String::from_utf8(xml).ok()
        })?;
    let normal = STYLE
        .captures_iter(&styles)
        .find(|style| PARAGRAPH.is_match(&style[1]) && DEFAULT.is_match(&style[1]))
        .and_then(|style| style.get(2))
        .map(|body| body.as_str());
    let defaults = DEFAULTS.find(&styles).map(|defaults| defaults.as_str());
    [normal, defaults]
        .into_iter()
        .flatten()
        .find_map(|xml| LANG.captures(xml))
        .map(|lang| lang[1].to_owned())
}

/// The primary subtag of a language tag, lower case: `fr-FR` → `fr`. A tag that does not
/// start with two or three letters is [`UNDETERMINED`].
pub fn primary_subtag(tag: &str) -> String {
    let primary = tag.trim().split(['-', '_']).next().unwrap_or_default();
    let valid =
        (2..=3).contains(&primary.len()) && primary.chars().all(|c| c.is_ascii_alphabetic());
    if valid {
        primary.to_ascii_lowercase()
    } else {
        UNDETERMINED.to_owned()
    }
}

/// `data` when it is a zip, as a `.docx` or `.dotx` template is.
pub(super) fn checked_template(path: &str, data: Vec<u8>) -> Result<Vec<u8>, Error> {
    if ZipArchive::new(Cursor::new(&data)).is_err() {
        return Err(not_a_template(path));
    }
    Ok(data)
}

/// The error of a template `path` that is not a zip.
fn not_a_template(path: &str) -> Error {
    Error::Profile(format!("template {path} is not a .docx or .dotx file"))
}

/// Fails as [`checked_template`] of [`read_entry`] does, without inflating the template
/// `path` of `archive`: a template stored as is, as Formwork writes it, has its own zip
/// directory read in place, the few bytes at its end. A compressed template, or one whose
/// sizes disagree, is read whole as a load reads it. Damaged bytes inside a stored
/// template, which its CRC-32 tells only when it is read whole, fail only a load.
pub(super) fn check_template<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    path: &str,
) -> Result<(), Error> {
    check_entry(archive, path)?;
    match archive.by_name_seek(path) {
        Ok(entry) if entry.size() == entry.compressed_size() => match ZipArchive::new(entry) {
            Ok(_) => Ok(()),
            Err(_) => Err(not_a_template(path)),
        },
        _ => checked_template(path, read_entry(archive, path)?).map(drop),
    }
}
