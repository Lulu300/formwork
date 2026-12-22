//! DOCX package layer: zip parts, relationships, metadata part, styles and numbering (WP-05).
//!
//! [`Package`] keeps every part as raw bytes. Parts nobody touches are written back
//! unchanged, so foreign parts such as SharePoint custom XML survive (TPL-13).
//! Phase 2 edits XML as strings or events; there is no object model here.

mod metadata;
mod relationships;
mod styles;
#[cfg(test)]
mod tests;

pub(crate) use self::metadata::read_metadata;
pub(crate) use self::relationships::Relationship;

use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read, Write};
use std::sync::OnceLock;

use formwork_core::archive::{
    MAX_DOCX_BYTES, MAX_DOCX_PART_BYTES, MEGABYTE, docx_part_too_large, read_limited,
};
use formwork_core::{Error, message};
use quick_xml::escape::unescape;
use quick_xml::events::{BytesStart, Event};
use sha2::{Digest, Sha256};

use self::relationships::{relative_target, rels_name};
use crate::write::xml::esc;

const CONTENT_TYPES: &str = "[Content_Types].xml";

const ROOT_RELS: &str = "_rels/.rels";

/// Magic bytes of an OLE2 container, i.e. a legacy `.doc` file (WRD-10).
const OLE_MAGIC: [u8; 4] = [0xD0, 0xCF, 0x11, 0xE0];

/// The deflate level of the parts a saved package compresses: about twice as fast as the
/// default level 6 on a large body, for a third more bytes, where level 1 gives two thirds
/// more.
const FAST_DEFLATE: i64 = 2;

/// Namespace of relationship ids (`r:id`) and base of relationship types.
pub(crate) const REL_BASE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// Relationship type of a custom XML part.
pub(crate) const REL_CUSTOM_XML: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXml";

/// Relationship type of the styles part.
pub(crate) const REL_STYLES: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles";

/// Relationship type of the numbering part.
pub(crate) const REL_NUMBERING: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering";

/// Relationship type of the main document part.
pub(crate) const REL_OFFICE_DOCUMENT: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";

/// Media formats that are compressed already: saving stores them as they are instead of
/// deflating them again.
const COMPRESSED_MEDIA: [&str; 5] = ["png", "jpg", "jpeg", "gif", "webp"];

/// The UTF-8 byte order mark.
const UTF8_BOM: &[u8] = b"\xEF\xBB\xBF";

/// Whether a part holds XML: `.xml` parts and `.rels` relationships.
fn is_xml(name: &str) -> bool {
    name.ends_with(".xml") || name.ends_with(".rels")
}

/// An open DOCX (or DOCM) package held in memory.
///
/// Part names have no leading slash, e.g. `word/document.xml`. Two packages are equal when
/// they hold the same parts with the same bytes, in the same order.
#[derive(Debug, Clone)]
pub(crate) struct Package {
    /// Parts in archive order: name and uncompressed bytes.
    parts: Vec<(String, Vec<u8>)>,
    /// Position of each part in `parts`. Names are unique: when an archive repeats one, the
    /// zip reader keeps a single entry, with the data of the last.
    index: HashMap<String, usize>,
    /// What is read from the parts again and again, kept until they change.
    cache: Cache,
}

impl PartialEq for Package {
    fn eq(&self, other: &Self) -> bool {
        self.parts == other.parts
    }
}

/// What a [`Package`] reads from its parts at every link, list, footnote or style lookup,
/// kept until a part it comes from changes, so that writing a body stays linear in its
/// size instead of reading and rewriting whole parts each time.
#[derive(Debug, Clone, Default)]
struct Cache {
    /// Name of the main document part.
    main: OnceLock<String>,
    /// Relationships of the main document part, in order.
    main_rels: OnceLock<Vec<Relationship>>,
    /// The styles part and what it says of style names.
    styles: OnceLock<(String, StyleIds)>,
    /// Next free `rIdN` number of each `.rels` part that relationships were added to.
    next_rel: HashMap<String, u32>,
    /// The numbering part, as numbering instances are added to it.
    numbering: Option<Numbering>,
}

/// The style ids of a styles part by lower-case built-in name, the first style with a name
/// winning, as far as the part reads: `error` is what stopped the reading, if anything did.
#[derive(Debug, Clone, Default)]
struct StyleIds {
    ids: HashMap<String, String>,
    error: Option<String>,
}

/// What adding a numbering instance needs of the numbering part.
#[derive(Debug, Clone)]
struct Numbering {
    /// Name of the numbering part.
    part: String,
    /// The next free `w:numId`.
    next_num: u32,
    /// The `w:abstractNumId` values the part has.
    abstracts: HashSet<String>,
}

impl Package {
    /// Opens a package from the bytes of a `.docx` or `.docm` file. A UTF-8 byte order
    /// mark at the start of an XML part is dropped (ENC-01).
    ///
    /// A legacy `.doc` file fails with [`Error::Unsupported`] (WRD-10); anything
    /// else that is not an Office package fails with [`Error::Docx`], as does a part past
    /// [`MAX_DOCX_PART_BYTES`] or parts past [`MAX_DOCX_BYTES`] in all, unpacked.
    pub(crate) fn open(bytes: &[u8]) -> Result<Self, Error> {
        Self::open_within(bytes, Budget::docx())
    }

    /// Opens a package as [`Package::open`] does, unpacking no more than `budget` allows.
    fn open_within(bytes: &[u8], mut budget: Budget) -> Result<Self, Error> {
        let mut zip = archive(bytes)?;
        let mut package = Self {
            parts: Vec::with_capacity(zip.len()),
            index: HashMap::with_capacity(zip.len()),
            cache: Cache::default(),
        };
        for i in 0..zip.len() {
            let file = zip.by_index(i).map_err(zip_err)?;
            if file.is_dir() {
                continue;
            }
            let name = file.name().map_err(zip_err)?.into_owned();
            let size = file.size();
            let data = read_part(file, size, &name, &mut budget)?;
            package.put(&name, data);
        }
        if package.part(CONTENT_TYPES).is_none() {
            return Err(missing_content_types());
        }
        Ok(package)
    }

    /// Serializes the package. Untouched parts keep their exact bytes, apart from a byte
    /// order mark dropped when opened. Pictures in a compressed format are stored as they
    /// are; every other part is deflated, at [`FAST_DEFLATE`].
    pub(crate) fn save(&self) -> Result<Vec<u8>, Error> {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        let deflated = options
            .compression_method(zip::CompressionMethod::Deflated)
            .compression_level(Some(FAST_DEFLATE));
        let stored = options.compression_method(zip::CompressionMethod::Stored);
        for (name, data) in &self.parts {
            let options = if is_compressed_media(name) {
                stored
            } else {
                deflated
            };
            writer.start_file(name.as_str(), options).map_err(zip_err)?;
            writer.write_all(data)?;
        }
        Ok(writer.finish().map_err(zip_err)?.into_inner())
    }

    /// Returns the bytes of a part, or `None` when it does not exist.
    pub(crate) fn part(&self, name: &str) -> Option<&[u8]> {
        self.index.get(name).map(|&i| self.parts[i].1.as_slice())
    }

    /// Returns a part as UTF-8 text, or `None` when it is missing or not UTF-8.
    pub(crate) fn part_str(&self, name: &str) -> Option<&str> {
        self.part(name).and_then(|d| std::str::from_utf8(d).ok())
    }

    /// Names of all parts, in archive order.
    pub(crate) fn part_names(&self) -> impl Iterator<Item = &str> {
        self.parts.iter().map(|(n, _)| n.as_str())
    }

    /// Replaces the bytes of a part, or appends the part if it does not exist.
    ///
    /// This does not touch relationships or content types; use [`Package::add_part`] for that.
    pub(crate) fn set_part(&mut self, name: &str, data: Vec<u8>) {
        self.forget(name);
        self.put(name, data);
    }

    /// Stores a part without touching the cache.
    fn put(&mut self, name: &str, data: Vec<u8>) {
        match self.index.get(name) {
            Some(&i) => self.parts[i].1 = data,
            None => {
                self.index.insert(name.to_owned(), self.parts.len());
                self.parts.push((name.to_owned(), data));
            }
        }
    }

    /// Drops what the cache read from part `name`, which is about to change.
    fn forget(&mut self, name: &str) {
        if name.ends_with(".rels") {
            self.cache = Cache::default();
            return;
        }
        if self
            .cache
            .styles
            .get()
            .is_some_and(|(part, _)| part == name)
        {
            self.cache.styles.take();
        }
        if self
            .cache
            .numbering
            .as_ref()
            .is_some_and(|n| n.part == name)
        {
            self.cache.numbering = None;
        }
    }

    /// Adds a new part, registers its content type and links it from `source`.
    ///
    /// `source` is the part that owns the relationship, e.g. `word/document.xml`, or
    /// `""` for the package itself. Returns the new relationship id.
    pub(crate) fn add_part(
        &mut self,
        name: &str,
        content_type: &str,
        source: &str,
        rel_type: &str,
        data: Vec<u8>,
    ) -> Result<String, Error> {
        self.set_part(name, data);
        let entry = format!(
            r#"<Override PartName="/{}" ContentType="{}"/>"#,
            esc(name),
            esc(content_type)
        );
        self.insert_at_root_end(CONTENT_TYPES, &entry)?;
        self.add_relationship(source, rel_type, &relative_target(source, name))
    }

    /// Adds a copy of the part `from` as `name`, in the same folder, with its
    /// relationships, and links it from `source` as [`Package::add_part`] does. Returns the
    /// new relationship id.
    pub(crate) fn copy_part(
        &mut self,
        from: &str,
        name: &str,
        content_type: &str,
        source: &str,
        rel_type: &str,
    ) -> Result<String, Error> {
        let data = self
            .part(from)
            .ok_or_else(|| Error::Docx(format!("{from} is missing")))?
            .to_vec();
        if let Some(rels) = self.part(&rels_name(from)).map(<[u8]>::to_vec) {
            self.set_part(&rels_name(name), rels);
        }
        self.add_part(name, content_type, source, rel_type, data)
    }

    /// Inserts `snippet` as the last child of the root element of part `name`. Only the
    /// root's end tag moves, so the cost is that of the snippet, not of the part.
    fn insert_at_root_end(&mut self, name: &str, snippet: &str) -> Result<(), Error> {
        let missing = || Error::Docx(format!("{name} is missing"));
        let &i = self.index.get(name).ok_or_else(missing)?;
        let data = &mut self.parts[i].1;
        match rfind(data, b"</") {
            Some(at) => {
                data.splice(at..at, snippet.bytes());
            }
            None => {
                let xml = std::str::from_utf8(data).map_err(|_| missing())?;
                *data = insert_before_root_end(xml, snippet)?.into_bytes();
            }
        }
        Ok(())
    }

    fn edit_text_part(
        &mut self,
        name: &str,
        edit: impl FnOnce(&str) -> Result<String, Error>,
    ) -> Result<(), Error> {
        let xml = self
            .part_str(name)
            .ok_or_else(|| Error::Docx(format!("{name} is missing")))?;
        let edited = edit(xml)?;
        self.set_part(name, edited.into_bytes());
        Ok(())
    }

    /// Appends `snippet` as the last child of the root element of part `name`,
    /// e.g. a footnote or a font entry.
    pub(crate) fn append_to_part(&mut self, name: &str, snippet: &str) -> Result<(), Error> {
        self.forget(name);
        self.insert_at_root_end(name, snippet)
    }
}

/// The zip archive of a `.docx` or `.docm` file; a legacy `.doc` file fails with
/// [`Error::Unsupported`] (WRD-10).
fn archive(bytes: &[u8]) -> Result<zip::ZipArchive<Cursor<&[u8]>>, Error> {
    if bytes.starts_with(&OLE_MAGIC) {
        return Err(Error::Unsupported(message::unsupported_legacy()));
    }
    zip::ZipArchive::new(Cursor::new(bytes)).map_err(zip_err)
}

fn missing_content_types() -> Error {
    Error::Docx(format!("missing {CONTENT_TYPES}"))
}

/// How many bytes may be unpacked from one `.docx` file, so that a crafted one cannot
/// fill the memory.
struct Budget {
    /// Most bytes of one part.
    part: u64,
    /// Most bytes of all the parts together.
    total: u64,
    /// Bytes of the parts read so far.
    used: u64,
}

impl Budget {
    /// The caps of a real `.docx` file: [`MAX_DOCX_PART_BYTES`] and [`MAX_DOCX_BYTES`].
    fn docx() -> Self {
        Self::new(MAX_DOCX_PART_BYTES, MAX_DOCX_BYTES)
    }

    fn new(part: u64, total: u64) -> Self {
        Self {
            part,
            total,
            used: 0,
        }
    }
}

/// The bytes of the part `name`, read from its zip entry `file` of declared `size` within
/// `budget`, which it uses up; past a cap, an error names the part and the cap. A UTF-8
/// byte order mark at the start of an XML part is dropped: it is optional in XML, and the
/// XML reader's positions do not count it, so every edit would land three bytes early
/// (ENC-01).
fn read_part(
    file: impl Read,
    size: u64,
    name: &str,
    budget: &mut Budget,
) -> Result<Vec<u8>, Error> {
    let left = budget.total - budget.used;
    let Some(mut data) = read_limited(file, size, budget.part.min(left))? else {
        if left >= budget.part {
            return Err(docx_part_too_large(name, budget.part));
        }
        return Err(Error::Docx(format!(
            "{name} takes the parts of the file past {} MB unpacked",
            budget.total / MEGABYTE
        )));
    };
    budget.used += data.len() as u64;
    if is_xml(name) && data.starts_with(UTF8_BOM) {
        data.drain(..UTF8_BOM.len());
    }
    Ok(data)
}

/// Whether a part is a picture in a compressed format, which deflating cannot shrink.
fn is_compressed_media(name: &str) -> bool {
    name.starts_with("word/media/")
        && name.rsplit_once('.').is_some_and(|(_, ext)| {
            COMPRESSED_MEDIA
                .iter()
                .any(|known| ext.eq_ignore_ascii_case(known))
        })
}

/// The position of the last `needle` in `haystack`.
fn rfind(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).rposition(|w| w == needle)
}

/// Lowercase hex SHA-256 of `bytes`, the hash form of the embedded metadata.
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Largest integer that follows `prefix` (e.g. `w:numId="`) in `xml`, or 0.
pub(crate) fn max_attr_value(xml: &str, prefix: &str) -> u32 {
    attr_values(xml, prefix)
        .filter_map(|value| value.parse().ok())
        .max()
        .unwrap_or(0)
}

/// Each text that follows `prefix` (e.g. `w:numId="`) in `xml`, up to the closing quote.
fn attr_values<'a>(xml: &'a str, prefix: &'a str) -> impl Iterator<Item = &'a str> {
    xml.match_indices(prefix).filter_map(move |(i, _)| {
        let rest = &xml[i + prefix.len()..];
        Some(&rest[..rest.find('"')?])
    })
}

/// Whether `xml` reads as one element whose element and attribute prefixes are all
/// declared.
pub(crate) fn namespaces_hold(xml: &str) -> bool {
    use quick_xml::name::ResolveResult;
    let mut reader = quick_xml::NsReader::from_str(xml);
    let (mut depth, mut roots) = (0usize, 0usize);
    loop {
        let Ok((resolved, event)) = reader.read_resolved_event() else {
            return false;
        };
        let element = match &event {
            Event::Start(e) | Event::Empty(e) => e,
            Event::End(_) => {
                depth = depth.saturating_sub(1);
                continue;
            }
            Event::Eof => return roots == 1,
            _ => continue,
        };
        if matches!(resolved, ResolveResult::Unknown(_)) {
            return false;
        }
        for attribute in element.attributes() {
            let Ok(attribute) = attribute else {
                return false;
            };
            let (resolved, _) = reader.resolver().resolve_attribute(attribute.key);
            if matches!(resolved, ResolveResult::Unknown(_)) {
                return false;
            }
        }
        roots += usize::from(depth == 0);
        depth += usize::from(matches!(event, Event::Start(_)));
    }
}

fn zip_err(e: zip::result::ZipError) -> Error {
    Error::Docx(e.to_string())
}

fn xml_err(e: impl std::fmt::Display) -> Error {
    Error::Docx(format!("invalid XML: {e}"))
}

/// Unescaped value of the attribute with this local name.
pub(crate) fn attr_value(e: &BytesStart<'_>, key: &str) -> Result<Option<String>, Error> {
    for a in e.attributes() {
        let a = a.map_err(xml_err)?;
        if a.key.local_name().as_ref() == key {
            return Ok(Some(unescape(&a.value).map_err(xml_err)?.into_owned()));
        }
    }
    Ok(None)
}

/// Rewrites a self-closing root (`<w:styles/>`) as an open and close tag pair so
/// children can be inserted. Any other XML is returned unchanged.
fn expand_empty_root(xml: &str) -> String {
    let trimmed = xml.trim_end();
    // Without any closing tag, the last element is the root itself.
    if !xml.contains("</")
        && trimmed.ends_with("/>")
        && let Some(start) = trimmed.rfind('<')
    {
        let name_len = trimmed[start + 1..]
            .find(|c: char| c.is_whitespace() || c == '/')
            .unwrap_or(0);
        let name = &trimmed[start + 1..start + 1 + name_len];
        return format!("{}></{name}>", trimmed[..trimmed.len() - 2].trim_end());
    }
    xml.to_owned()
}

/// Byte offset of the root element's closing tag.
fn root_end(xml: &str) -> Result<usize, Error> {
    xml.rfind("</")
        .ok_or_else(|| Error::Docx("XML part has no closing root tag".into()))
}

/// Inserts `snippet` as the last child of the root element.
fn insert_before_root_end(xml: &str, snippet: &str) -> Result<String, Error> {
    let xml = expand_empty_root(xml);
    let at = root_end(&xml)?;
    Ok(format!("{}{snippet}{}", &xml[..at], &xml[at..]))
}
