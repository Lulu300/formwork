//! DOCX package layer: zip parts, relationships, metadata part, styles and numbering (WP-05).
//!
//! [`Package`] keeps every part as raw bytes. Parts nobody touches are written back
//! unchanged, so foreign parts such as SharePoint custom XML survive (TPL-13).
//! Phase 2 edits XML as strings or events; there is no object model here.

use std::io::{Cursor, Read, Write};

use formwork_core::metadata::NAMESPACE;
use formwork_core::{EmbeddedMetadata, Error, message};
use quick_xml::Reader;
use quick_xml::escape::unescape;
use quick_xml::events::{BytesStart, Event};
use sha2::{Digest, Sha256};

use crate::write::xml::{esc, is_xml_char};

const CONTENT_TYPES: &str = "[Content_Types].xml";
const ROOT_RELS: &str = "_rels/.rels";
/// Content type of the main part of a Word document (`.docx`).
const DOCUMENT_MAIN: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";
/// Content type of the main part of a Word template (`.dotx`).
const TEMPLATE_MAIN: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.template.main+xml";
/// Magic bytes of an OLE2 container, i.e. a legacy `.doc` file (WRD-10).
const OLE_MAGIC: [u8; 4] = [0xD0, 0xCF, 0x11, 0xE0];
/// Namespace of `ds:datastoreItem`, the properties of a custom XML part.
const DS_NAMESPACE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/customXml";
/// Namespace of relationship ids (`r:id`) and base of relationship types.
pub(crate) const REL_BASE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// Relationship type of a custom XML part.
pub const REL_CUSTOM_XML: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXml";
/// Relationship type of the styles part.
pub const REL_STYLES: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles";
/// Relationship type of the numbering part.
pub const REL_NUMBERING: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering";
/// Relationship type of the main document part.
pub const REL_OFFICE_DOCUMENT: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";

/// One relationship of a part, with its target resolved to a package part name.
#[derive(Debug, Clone, PartialEq)]
pub struct Relationship {
    /// Relationship id, e.g. `rId4`.
    pub id: String,
    /// Full relationship type URI, e.g. [`REL_STYLES`].
    pub rel_type: String,
    /// Part name of the target (no leading slash), or the raw URL when `external`.
    pub target: String,
    /// True for links outside the package, e.g. hyperlinks.
    pub external: bool,
}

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
#[derive(Debug, Clone, PartialEq)]
pub struct Package {
    /// Parts in archive order: name and uncompressed bytes.
    parts: Vec<(String, Vec<u8>)>,
}

impl Package {
    /// Opens a package from the bytes of a `.docx` or `.docm` file. A UTF-8 byte order
    /// mark at the start of an XML part is dropped (ENC-01).
    ///
    /// A legacy `.doc` file fails with [`Error::Unsupported`] (WRD-10); anything
    /// else that is not an Office package fails with [`Error::Docx`].
    pub fn open(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.starts_with(&OLE_MAGIC) {
            return Err(Error::Unsupported(message::unsupported_legacy()));
        }
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(zip_err)?;
        let mut parts = Vec::with_capacity(zip.len());
        for i in 0..zip.len() {
            let mut file = zip.by_index(i).map_err(zip_err)?;
            if file.is_dir() {
                continue;
            }
            let mut data = Vec::new();
            file.read_to_end(&mut data)?;
            let name = file.name().map_err(zip_err)?.into_owned();
            // A byte order mark is optional in XML, and the XML reader's positions do not
            // count it, so every edit would land three bytes early (ENC-01).
            if is_xml(&name) && data.starts_with(UTF8_BOM) {
                data.drain(..UTF8_BOM.len());
            }
            parts.push((name, data));
        }
        let package = Self { parts };
        if package.part(CONTENT_TYPES).is_none() {
            return Err(Error::Docx(format!("missing {CONTENT_TYPES}")));
        }
        Ok(package)
    }

    /// Serializes the package. Untouched parts keep their exact bytes, apart from a byte
    /// order mark dropped when opened.
    pub fn save(&self) -> Result<Vec<u8>, Error> {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (name, data) in &self.parts {
            writer.start_file(name.as_str(), options).map_err(zip_err)?;
            writer.write_all(data)?;
        }
        Ok(writer.finish().map_err(zip_err)?.into_inner())
    }

    /// Returns the bytes of a part, or `None` when it does not exist.
    pub fn part(&self, name: &str) -> Option<&[u8]> {
        self.parts
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, d)| d.as_slice())
    }

    /// Returns a part as UTF-8 text, or `None` when it is missing or not UTF-8.
    pub fn part_str(&self, name: &str) -> Option<&str> {
        self.part(name).and_then(|d| std::str::from_utf8(d).ok())
    }

    /// Names of all parts, in archive order.
    pub fn part_names(&self) -> impl Iterator<Item = &str> {
        self.parts.iter().map(|(n, _)| n.as_str())
    }

    /// Replaces the bytes of a part, or appends the part if it does not exist.
    ///
    /// This does not touch relationships or content types; use [`Package::add_part`] for that.
    pub fn set_part(&mut self, name: &str, data: Vec<u8>) {
        match self.parts.iter_mut().find(|(n, _)| n == name) {
            Some(part) => part.1 = data,
            None => self.parts.push((name.to_owned(), data)),
        }
    }

    /// Adds a new part, registers its content type and links it from `source`.
    ///
    /// `source` is the part that owns the relationship, e.g. `word/document.xml`, or
    /// `""` for the package itself. Returns the new relationship id.
    pub fn add_part(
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
        self.edit_text_part(CONTENT_TYPES, |xml| insert_before_root_end(xml, &entry))?;
        self.add_relationship(source, rel_type, &relative_target(source, name))
    }

    /// Adds a copy of the part `from` as `name`, in the same folder, with its
    /// relationships, and links it from `source` as [`Package::add_part`] does. Returns the
    /// new relationship id.
    pub fn copy_part(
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

    /// Lists the relationships of `source` (a part name, or `""` for the package).
    /// A part without a `.rels` part has none.
    pub fn relationships(&self, source: &str) -> Result<Vec<Relationship>, Error> {
        let Some(xml) = self.part_str(&rels_name(source)) else {
            return Ok(Vec::new());
        };
        let mut reader = Reader::from_str(xml);
        let mut rels = Vec::new();
        loop {
            match reader.read_event().map_err(xml_err)? {
                Event::Empty(e) | Event::Start(e) if e.local_name().as_ref() == "Relationship" => {
                    let external = attr_value(&e, "TargetMode")?.as_deref() == Some("External");
                    let raw = attr_value(&e, "Target")?.unwrap_or_default();
                    rels.push(Relationship {
                        id: attr_value(&e, "Id")?.unwrap_or_default(),
                        rel_type: attr_value(&e, "Type")?.unwrap_or_default(),
                        target: if external {
                            raw
                        } else {
                            resolve_target(source, &raw)
                        },
                        external,
                    });
                }
                Event::Eof => return Ok(rels),
                _ => {}
            }
        }
    }

    /// Relationships of `source` that have the given type.
    pub fn relationships_of_type(
        &self,
        source: &str,
        rel_type: &str,
    ) -> Result<Vec<Relationship>, Error> {
        let mut rels = self.relationships(source)?;
        rels.retain(|r| r.rel_type == rel_type);
        Ok(rels)
    }

    /// Part name of the main document, usually `word/document.xml`.
    pub fn main_document(&self) -> Result<String, Error> {
        self.relationships_of_type("", REL_OFFICE_DOCUMENT)?
            .into_iter()
            .next()
            .map(|r| r.target)
            .ok_or_else(|| Error::Docx("no main document relationship".into()))
    }

    /// Declares the main part a document when it is declared a template, as in a `.dotx`,
    /// so that Word opens the output as a `.docx` (WRD-10). Only that `Override` of
    /// `[Content_Types].xml` changes; any other type, a macro-enabled one included, stays.
    pub fn declare_document(&mut self) -> Result<(), Error> {
        let part_name = format!("/{}", self.main_document()?);
        let xml = self
            .part_str(CONTENT_TYPES)
            .ok_or_else(|| Error::Docx(format!("{CONTENT_TYPES} is not UTF-8")))?;
        let mut reader = Reader::from_str(xml);
        loop {
            let start = usize::try_from(reader.buffer_position()).map_err(xml_err)?;
            match reader.read_event().map_err(xml_err)? {
                Event::Empty(e) | Event::Start(e)
                    if e.local_name().as_ref() == "Override"
                        && attr_value(&e, "PartName")?
                            .is_some_and(|name| name.eq_ignore_ascii_case(&part_name))
                        && attr_value(&e, "ContentType")?.as_deref() == Some(TEMPLATE_MAIN) =>
                {
                    let end = usize::try_from(reader.buffer_position()).map_err(xml_err)?;
                    let element = xml[start..end].replacen(TEMPLATE_MAIN, DOCUMENT_MAIN, 1);
                    let edited = format!("{}{element}{}", &xml[..start], &xml[end..]);
                    self.set_part(CONTENT_TYPES, edited.into_bytes());
                    return Ok(());
                }
                Event::Eof => return Ok(()),
                _ => {}
            }
        }
    }

    /// Target of the first relationship of the main document with this type.
    pub fn main_related(&self, rel_type: &str) -> Result<Option<String>, Error> {
        let main = self.main_document()?;
        Ok(self
            .relationships_of_type(&main, rel_type)?
            .into_iter()
            .next()
            .map(|r| r.target))
    }

    /// Appends a relationship to `source`'s `.rels` part, creating the part if needed.
    fn add_relationship(
        &mut self,
        source: &str,
        rel_type: &str,
        target: &str,
    ) -> Result<String, Error> {
        self.insert_relationship(source, rel_type, target, "")
    }

    /// Appends a relationship whose `Target` is followed by `extra` attributes.
    fn insert_relationship(
        &mut self,
        source: &str,
        rel_type: &str,
        target: &str,
        extra: &str,
    ) -> Result<String, Error> {
        let next = self
            .relationships(source)?
            .iter()
            .filter_map(|r| r.id.strip_prefix("rId")?.parse::<u32>().ok())
            .max()
            .unwrap_or(0)
            + 1;
        let id = format!("rId{next}");
        let entry = format!(
            r#"<Relationship Id="{id}" Type="{}" Target="{}"{extra}/>"#,
            esc(rel_type),
            esc(target)
        );
        let name = rels_name(source);
        let xml = match self.part_str(&name) {
            Some(xml) => insert_before_root_end(xml, &entry)?,
            None => format!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{entry}</Relationships>"#
            ),
        };
        self.set_part(&name, xml.into_bytes());
        Ok(id)
    }

    // ---- Embedded metadata (SPEC §6.3) ----

    /// Reads the Formwork metadata part. `None` when absent (plain mode, WRD-09).
    pub fn metadata(&self) -> Result<Option<EmbeddedMetadata>, Error> {
        let Some(name) = self.metadata_part()? else {
            return Ok(None);
        };
        let xml = self
            .part_str(&name)
            .ok_or_else(|| Error::Docx(format!("{name} is not UTF-8")))?;
        let mut reader = Reader::from_str(xml);
        let mut json = String::new();
        loop {
            match reader.read_event().map_err(xml_err)? {
                Event::Text(t) => json.push_str(&t),
                Event::GeneralRef(r) => {
                    let entity = format!("&{};", &*r);
                    json.push_str(&unescape(&entity).map_err(xml_err)?);
                }
                Event::Eof => break,
                _ => {}
            }
        }
        serde_json::from_str(&json)
            .map(Some)
            .map_err(|e| Error::Docx(format!("bad Formwork metadata: {e}")))
    }

    /// Writes the Formwork metadata part, replacing an existing one.
    ///
    /// A new part is `customXml/itemN.xml` with the data item properties Word expects,
    /// linked from the main document and added next to any foreign custom XML parts (TPL-13).
    pub fn set_metadata(&mut self, metadata: &EmbeddedMetadata) -> Result<(), Error> {
        let json = serde_json::to_string(metadata).map_err(|e| Error::Docx(e.to_string()))?;
        // JSON escapes what XML cannot hold (U+FFFE, U+FFFF; JSON escapes the controls
        // itself), so the source keeps it for source reuse instead of a U+FFFD (TXT-12).
        let json: String = json
            .chars()
            .map(|c| {
                if is_xml_char(c) {
                    c.to_string()
                } else {
                    format!("\\u{:04X}", u32::from(c))
                }
            })
            .collect();
        let xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><formwork xmlns="{NAMESPACE}">{}</formwork>"#,
            esc(&json)
        );
        if let Some(name) = self.metadata_part()? {
            self.set_part(&name, xml.into_bytes());
            return Ok(());
        }
        let n = (1..)
            .find(|n| self.part(&format!("customXml/item{n}.xml")).is_none())
            .unwrap_or(1);
        let item = format!("customXml/item{n}.xml");
        let props_xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><ds:datastoreItem ds:itemID="{{F0A1B2C3-0000-4000-8000-{n:012}}}" xmlns:ds="{DS_NAMESPACE}"><ds:schemaRefs><ds:schemaRef ds:uri="{NAMESPACE}"/></ds:schemaRefs></ds:datastoreItem>"#
        );
        let main = self.main_document()?;
        self.add_part(
            &item,
            "application/xml",
            &main,
            REL_CUSTOM_XML,
            xml.into_bytes(),
        )?;
        self.add_part(
            &format!("customXml/itemProps{n}.xml"),
            "application/vnd.openxmlformats-officedocument.customXmlProperties+xml",
            &item,
            &format!("{REL_BASE}/customXmlProps"),
            props_xml.into_bytes(),
        )?;
        Ok(())
    }

    /// Finds the custom XML part whose root element is in the Formwork namespace.
    fn metadata_part(&self) -> Result<Option<String>, Error> {
        let marker = format!(r#"xmlns="{NAMESPACE}""#);
        let main = self.main_document()?;
        Ok(self
            .relationships_of_type(&main, REL_CUSTOM_XML)?
            .into_iter()
            .map(|r| r.target)
            .find(|t| self.part_str(t).is_some_and(|x| x.contains(&marker))))
    }

    // ---- Styles (HDG-02) ----

    /// Finds a style id by its built-in name (`w:name`, case-insensitive), e.g.
    /// `heading 1` finds `Titre1` in a French template. Never match on the id (HDG-02).
    pub fn find_style_id(&self, name: &str) -> Result<Option<String>, Error> {
        let Some(part) = self.main_related(REL_STYLES)? else {
            return Ok(None);
        };
        let xml = self
            .part_str(&part)
            .ok_or_else(|| Error::Docx(format!("{part} is missing")))?;
        let mut reader = Reader::from_str(xml);
        let mut current: Option<String> = None;
        loop {
            match reader.read_event().map_err(xml_err)? {
                Event::Start(e) if e.local_name().as_ref() == "style" => {
                    current = attr_value(&e, "styleId")?;
                }
                Event::Empty(e) | Event::Start(e) if e.local_name().as_ref() == "name" => {
                    let found =
                        attr_value(&e, "val")?.is_some_and(|v| v.eq_ignore_ascii_case(name));
                    if found && current.is_some() {
                        return Ok(current);
                    }
                }
                Event::End(e) if e.local_name().as_ref() == "style" => current = None,
                Event::Eof => return Ok(None),
                _ => {}
            }
        }
    }

    /// Adds a style given as a complete `<w:style>...</w:style>` snippet.
    /// Check [`Package::find_style_id`] first to avoid duplicates.
    pub fn add_style(&mut self, style_xml: &str) -> Result<(), Error> {
        let part = self
            .main_related(REL_STYLES)?
            .ok_or_else(|| Error::Docx("package has no styles part".into()))?;
        self.edit_text_part(&part, |xml| insert_before_root_end(xml, style_xml))
    }

    // ---- Numbering (LST-01) ----

    /// Creates a numbering instance (`w:num`) on abstract numbering `abstract_id`
    /// whose level `ilvl` starts at `start`: the level of the list, nested or not
    /// (LST-03). One instance per Markdown list makes each list restart (LST-01).
    /// Returns the new `numId`.
    pub fn add_numbering_instance_at(
        &mut self,
        abstract_id: u32,
        ilvl: u8,
        start: u32,
    ) -> Result<u32, Error> {
        let part = self
            .main_related(REL_NUMBERING)?
            .ok_or_else(|| Error::Docx("package has no numbering part".into()))?;
        let xml = self
            .part_str(&part)
            .ok_or_else(|| Error::Docx(format!("{part} is missing")))?;
        if !xml.contains(&format!(r#"w:abstractNumId="{abstract_id}""#)) {
            return Err(Error::Docx(format!(
                "abstract numbering {abstract_id} not found"
            )));
        }
        let id = max_attr_value(xml, r#"w:numId=""#) + 1;
        let num = format!(
            r#"<w:num w:numId="{id}"><w:abstractNumId w:val="{abstract_id}"/><w:lvlOverride w:ilvl="{ilvl}"><w:startOverride w:val="{start}"/></w:lvlOverride></w:num>"#
        );
        // Schema order: abstractNum*, num*, numIdMacAtCleanup.
        self.edit_text_part(&part, |xml| {
            let xml = &expand_empty_root(xml);
            let after = |tag: &str| xml.rfind(tag).map(|i| i + tag.len());
            let at = match after("</w:num>").or_else(|| after("</w:abstractNum>")) {
                Some(at) => at,
                None => root_end(xml)?,
            };
            Ok(format!("{}{num}{}", &xml[..at], &xml[at..]))
        })?;
        Ok(id)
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

    // ---- Body writing (WP-07) ----

    /// Adds a relationship from `source` to a URL outside the package, e.g. a
    /// hyperlink target. Returns the new relationship id.
    pub fn add_external_relationship(
        &mut self,
        source: &str,
        rel_type: &str,
        url: &str,
    ) -> Result<String, Error> {
        self.insert_relationship(source, rel_type, url, r#" TargetMode="External""#)
    }

    /// Links `source` to the existing part `name`, e.g. an image already embedded
    /// for another part. Returns the new relationship id.
    pub fn link_part(&mut self, source: &str, rel_type: &str, name: &str) -> Result<String, Error> {
        self.add_relationship(source, rel_type, &relative_target(source, name))
    }

    /// Appends `snippet` as the last child of the root element of part `name`,
    /// e.g. a footnote or a font entry.
    pub fn append_to_part(&mut self, name: &str, snippet: &str) -> Result<(), Error> {
        self.edit_text_part(name, |xml| insert_before_root_end(xml, snippet))
    }

    /// Adds an abstract numbering whose children (`w:multiLevelType`, `w:lvl`...)
    /// are `content`, and returns its `abstractNumId`. Used when the template has
    /// no list numbering to reuse (TPL-15).
    pub fn add_abstract_numbering(&mut self, content: &str) -> Result<u32, Error> {
        let part = self
            .main_related(REL_NUMBERING)?
            .ok_or_else(|| Error::Docx("package has no numbering part".into()))?;
        let xml = self
            .part_str(&part)
            .ok_or_else(|| Error::Docx(format!("{part} is missing")))?;
        let id = max_attr_value(xml, r#"w:abstractNumId=""#) + 1;
        self.edit_text_part(&part, |xml| {
            let xml = expand_empty_root(xml);
            let abstract_num =
                format!(r#"<w:abstractNum w:abstractNumId="{id}">{content}</w:abstractNum>"#);
            // Schema order: numPicBullet*, abstractNum*, num*, numIdMacAtCleanup.
            let at = ["<w:num ", "<w:num>", "<w:numIdMacAtCleanup"]
                .iter()
                .filter_map(|tag| xml.find(tag))
                .min();
            let at = match at {
                Some(at) => at,
                None => root_end(&xml)?,
            };
            Ok(format!("{}{abstract_num}{}", &xml[..at], &xml[at..]))
        })?;
        Ok(id)
    }
}

/// Lowercase hex SHA-256 of `bytes`, the hash form of the embedded metadata.
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Largest integer that follows `prefix` (e.g. `w:numId="`) in `xml`, or 0.
pub(crate) fn max_attr_value(xml: &str, prefix: &str) -> u32 {
    xml.match_indices(prefix)
        .filter_map(|(i, _)| {
            let rest = &xml[i + prefix.len()..];
            rest[..rest.find('"')?].parse().ok()
        })
        .max()
        .unwrap_or(0)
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

/// Name of the `.rels` part of `source` (`""` is the package root).
fn rels_name(source: &str) -> String {
    match source.rsplit_once('/') {
        Some((dir, file)) => format!("{dir}/_rels/{file}.rels"),
        None if source.is_empty() => ROOT_RELS.to_owned(),
        None => format!("_rels/{source}.rels"),
    }
}

/// Folder segments of a part name.
fn dir_segments(part: &str) -> Vec<&str> {
    let dir = part.rsplit_once('/').map_or("", |(d, _)| d);
    dir.split('/').filter(|s| !s.is_empty()).collect()
}

/// Resolves a relationship target against the folder of its source part.
fn resolve_target(source: &str, target: &str) -> String {
    let mut segments = if target.starts_with('/') {
        Vec::new()
    } else {
        dir_segments(source)
    };
    for s in target.split('/') {
        match s {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            s => segments.push(s),
        }
    }
    segments.join("/")
}

/// Path from `source`'s folder to the part `name`, as written in a `.rels` file.
fn relative_target(source: &str, name: &str) -> String {
    let dir = dir_segments(source);
    let target: Vec<&str> = name.split('/').collect();
    let common = dir.iter().zip(&target).take_while(|(a, b)| a == b).count();
    let ups = std::iter::repeat_n("..", dir.len() - common);
    ups.chain(target[common..].iter().copied())
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main""#;

    fn zip_of(parts: &[(&str, &str)]) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let o = zip::write::SimpleFileOptions::default();
        for (name, data) in parts {
            w.start_file(*name, o).unwrap();
            w.write_all(data.as_bytes()).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    fn rel(id: &str, ty: &str, target: &str) -> String {
        format!(r#"<Relationship Id="{id}" Type="{REL_BASE}/{ty}" Target="{target}"/>"#)
    }

    /// A tiny package with a localized heading style, numbering and a SharePoint part.
    fn sample() -> Vec<u8> {
        let doc_rels = format!(
            r#"<Relationships xmlns="x">{}{}{}{}</Relationships>"#,
            rel("rId1", "styles", "styles.xml"),
            rel("rId2", "numbering", "numbering.xml"),
            rel("rId3", "customXml", "../customXml/item1.xml"),
            rel("rId4", "header", "header1.xml"),
        );
        let styles = format!(
            r#"<w:styles {W}><w:style w:type="paragraph" w:styleId="Titre1"><w:name w:val="heading 1"/></w:style><w:style w:type="paragraph" w:styleId="Normal"><w:name w:val="Normal"/></w:style></w:styles>"#
        );
        let numbering = format!(
            r#"<w:numbering {W}><w:abstractNum w:abstractNumId="3"/><w:num w:numId="1"><w:abstractNumId w:val="3"/></w:num></w:numbering>"#
        );
        let root_rels = format!(
            r#"<Relationships xmlns="x">{}</Relationships>"#,
            rel("rId1", "officeDocument", "word/document.xml")
        );
        zip_of(&[
            (
                CONTENT_TYPES,
                r#"<Types xmlns="x"><Default Extension="xml" ContentType="application/xml"/></Types>"#,
            ),
            (ROOT_RELS, &root_rels),
            ("word/document.xml", "<w:document/>"),
            ("word/_rels/document.xml.rels", &doc_rels),
            ("word/styles.xml", &styles),
            ("word/numbering.xml", &numbering),
            ("word/header1.xml", "<w:hdr/>"),
            (
                "customXml/item1.xml",
                r#"<sp:contentTypeSchema xmlns:sp="urn:sharepoint"/>"#,
            ),
        ])
    }

    #[test]
    fn unchanged_round_trip_keeps_every_part() {
        let original = Package::open(&sample()).unwrap();
        let again = Package::open(&original.save().unwrap()).unwrap();
        assert_eq!(original.parts, again.parts);
    }

    #[test]
    fn metadata_round_trip_keeps_foreign_custom_xml() {
        let mut pkg = Package::open(&sample()).unwrap();
        assert_eq!(pkg.metadata().unwrap(), None);
        let meta = EmbeddedMetadata {
            schema_version: 1,
            front_matter: "title: \"A & B\" <x>".into(),
            source: "```\ncode ]]> & <tag>\n```\n".into(),
            ..Default::default()
        };
        pkg.set_metadata(&meta).unwrap();
        let saved = Package::open(&pkg.save().unwrap()).unwrap();
        assert_eq!(saved.metadata().unwrap(), Some(meta.clone()));
        assert_eq!(
            saved.part_str("customXml/item1.xml"),
            Some(r#"<sp:contentTypeSchema xmlns:sp="urn:sharepoint"/>"#)
        );
        let content_types = saved.part_str(CONTENT_TYPES).unwrap();
        assert!(content_types.contains(
            r#"<Override PartName="/customXml/item2.xml" ContentType="application/xml"/>"#
        ));
        assert!(content_types.contains(r#"<Override PartName="/customXml/itemProps2.xml" ContentType="application/vnd.openxmlformats-officedocument.customXmlProperties+xml"/>"#));
        let doc_rels = saved.part_str("word/_rels/document.xml.rels").unwrap();
        assert!(doc_rels.contains(&format!(
            r#"Type="{REL_CUSTOM_XML}" Target="../customXml/item2.xml""#
        )));
        let item_rels = saved.part_str("customXml/_rels/item2.xml.rels").unwrap();
        assert!(item_rels.contains(&format!(
            r#"Type="{REL_BASE}/customXmlProps" Target="itemProps2.xml""#
        )));
        let props = saved.part_str("customXml/itemProps2.xml").unwrap();
        assert!(props.contains(&format!(r#"xmlns:ds="{DS_NAMESPACE}""#)));
        assert!(props.contains(&format!(r#"ds:uri="{NAMESPACE}""#)));

        // A second write with another value replaces the part instead of adding one.
        let mut again = saved;
        let changed = EmbeddedMetadata {
            source: "other".into(),
            ..meta
        };
        again.set_metadata(&changed).unwrap();
        assert_eq!(again.metadata().unwrap(), Some(changed));
        let formwork_parts = again
            .part_names()
            .filter(|n| n.starts_with("customXml/item") && n.ends_with(".xml"))
            .filter(|n| again.part_str(n).is_some_and(|x| x.contains("<formwork ")))
            .count();
        assert_eq!(formwork_parts, 1);
    }

    #[test]
    fn self_closing_roots_accept_children() {
        let rels = expand_empty_root(r#"<?xml version="1.0"?><Relationships xmlns="x" />"#);
        assert_eq!(
            rels,
            r#"<?xml version="1.0"?><Relationships xmlns="x"></Relationships>"#
        );
        let styles = insert_before_root_end("<w:styles/>", "<w:style/>").unwrap();
        assert_eq!(styles, "<w:styles><w:style/></w:styles>");
        let kept = insert_before_root_end("<a><b/></a>", "<c/>").unwrap();
        assert_eq!(kept, "<a><b/><c/></a>");
    }

    #[test]
    fn resolves_relationships_of_the_main_document() {
        let pkg = Package::open(&sample()).unwrap();
        assert_eq!(pkg.main_document().unwrap(), "word/document.xml");
        let headers = pkg
            .relationships_of_type("word/document.xml", &format!("{REL_BASE}/header"))
            .unwrap();
        assert_eq!(headers[0].target, "word/header1.xml");
        assert_eq!(
            relative_target("word/document.xml", "customXml/item2.xml"),
            "../customXml/item2.xml"
        );
    }

    #[test]
    fn finds_style_by_builtin_name_not_id() {
        let mut pkg = Package::open(&sample()).unwrap();
        assert_eq!(
            pkg.find_style_id("Heading 1").unwrap().as_deref(),
            Some("Titre1")
        );
        assert_eq!(pkg.find_style_id("heading 2").unwrap(), None);
        pkg.add_style(
            r#"<w:style w:type="paragraph" w:styleId="Titre2"><w:name w:val="heading 2"/></w:style>"#,
        )
        .unwrap();
        assert_eq!(
            pkg.find_style_id("heading 2").unwrap().as_deref(),
            Some("Titre2")
        );
    }

    #[test]
    fn numbering_instance_restarts_a_list() {
        let mut pkg = Package::open(&sample()).unwrap();
        assert_eq!(pkg.add_numbering_instance_at(3, 0, 5).unwrap(), 2);
        assert_eq!(pkg.add_numbering_instance_at(3, 2, 1).unwrap(), 3);
        let xml = pkg.part_str("word/numbering.xml").unwrap();
        assert!(xml.contains(
            r#"<w:num w:numId="2"><w:abstractNumId w:val="3"/><w:lvlOverride w:ilvl="0"><w:startOverride w:val="5"/>"#
        ));
        assert!(xml.contains(r#"<w:lvlOverride w:ilvl="2"><w:startOverride w:val="1"/>"#));
        assert!(pkg.add_numbering_instance_at(9, 0, 1).is_err());
    }

    #[test]
    fn template_main_part_is_declared_a_document() {
        let types = |main: &str| {
            format!(
                r#"<Types xmlns="x"><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/styles.xml" ContentType="s"/>
<Override PartName="/word/document.xml" ContentType="{main}"/></Types>"#
            )
        };
        let mut pkg = Package::open(&sample()).unwrap();
        pkg.set_part(CONTENT_TYPES, types(TEMPLATE_MAIN).into_bytes());
        pkg.declare_document().unwrap();
        assert_eq!(pkg.part_str(CONTENT_TYPES).unwrap(), types(DOCUMENT_MAIN));
        // A document, or a type out of scope such as a macro-enabled template, stays.
        let macro_template = "application/vnd.ms-word.template.macroEnabledTemplate.main+xml";
        for main in [DOCUMENT_MAIN, macro_template] {
            pkg.set_part(CONTENT_TYPES, types(main).into_bytes());
            pkg.declare_document().unwrap();
            assert_eq!(pkg.part_str(CONTENT_TYPES).unwrap(), types(main));
        }
    }

    #[test]
    fn rejects_legacy_doc_and_garbage() {
        let doc = [&OLE_MAGIC[..], &[0; 16]].concat();
        assert!(
            matches!(Package::open(&doc), Err(e @ Error::Unsupported(_)) if e.to_string().contains("encrypted"))
        );
        assert!(matches!(Package::open(b"not a zip"), Err(Error::Docx(_))));
    }
}
