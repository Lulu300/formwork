//! DOCX package layer: zip parts, relationships, metadata part, styles and numbering (WP-05).
//!
//! [`Package`] keeps every part as raw bytes. Parts nobody touches are written back
//! unchanged, so foreign parts such as SharePoint custom XML survive (TPL-13).
//! Phase 2 edits XML as strings or events; there is no object model here.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::io::{Cursor, Read, Write};
use std::sync::OnceLock;

use formwork_core::archive::{
    MAX_DOCX_BYTES, MAX_DOCX_PART_BYTES, MEGABYTE, docx_part_too_large, read_limited,
};
use formwork_core::metadata::NAMESPACE;
use formwork_core::{EmbeddedMetadata, Error, Warning, message};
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
/// The deflate level of the parts a saved package compresses: about twice as fast as the
/// default level 6 on a large body, for a third more bytes, where level 1 gives two thirds
/// more.
const FAST_DEFLATE: i64 = 2;
/// Namespace of `ds:datastoreItem`, the properties of a custom XML part.
const DS_NAMESPACE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/customXml";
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

/// One relationship of a part, with its target resolved to a package part name.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Relationship {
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

    /// Lists the relationships of `source` (a part name, or `""` for the package).
    /// A part without a `.rels` part has none.
    pub(crate) fn relationships(&self, source: &str) -> Result<Vec<Relationship>, Error> {
        if self.is_main(source) {
            return Ok(self.main_rels()?.to_vec());
        }
        self.read_relationships(source)
    }

    /// The relationships of `source`, read from its `.rels` part.
    fn read_relationships(&self, source: &str) -> Result<Vec<Relationship>, Error> {
        match self.part_str(&rels_name(source)) {
            Some(xml) => parse_relationships(source, xml),
            None => Ok(Vec::new()),
        }
    }

    /// Relationships of `source` that have the given type.
    pub(crate) fn relationships_of_type(
        &self,
        source: &str,
        rel_type: &str,
    ) -> Result<Vec<Relationship>, Error> {
        let mut rels = self.relationships(source)?;
        rels.retain(|r| r.rel_type == rel_type);
        Ok(rels)
    }

    /// Part name of the main document, usually `word/document.xml`.
    pub(crate) fn main_document(&self) -> Result<String, Error> {
        self.main_name().map(str::to_owned)
    }

    /// [`Package::main_document`], read once.
    fn main_name(&self) -> Result<&str, Error> {
        if let Some(main) = self.cache.main.get() {
            return Ok(main);
        }
        let main = main_target(&self.read_relationships("")?)?;
        Ok(self.cache.main.get_or_init(|| main))
    }

    /// Whether `source` is the main document, as far as it is known already.
    fn is_main(&self, source: &str) -> bool {
        self.cache.main.get().is_some_and(|main| main == source)
    }

    /// The relationships of the main document, read once.
    fn main_rels(&self) -> Result<&[Relationship], Error> {
        if let Some(rels) = self.cache.main_rels.get() {
            return Ok(rels);
        }
        let rels = self.read_relationships(self.main_name()?)?;
        Ok(self.cache.main_rels.get_or_init(|| rels))
    }

    /// Declares the main part a document when it is declared a template, as in a `.dotx`,
    /// so that Word opens the output as a `.docx` (WRD-10). Only that `Override` of
    /// `[Content_Types].xml` changes; any other type, a macro-enabled one included, stays.
    pub(crate) fn declare_document(&mut self) -> Result<(), Error> {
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
    pub(crate) fn main_related(&self, rel_type: &str) -> Result<Option<String>, Error> {
        Ok(self
            .main_rels()?
            .iter()
            .find(|r| r.rel_type == rel_type)
            .map(|r| r.target.clone()))
    }

    /// Appends a relationship to `source`'s `.rels` part, creating the part if needed.
    fn add_relationship(
        &mut self,
        source: &str,
        rel_type: &str,
        target: &str,
    ) -> Result<String, Error> {
        self.insert_relationship(source, rel_type, target, false)
    }

    /// Appends a relationship, to a part of the package or, when `external`, to a URL.
    fn insert_relationship(
        &mut self,
        source: &str,
        rel_type: &str,
        target: &str,
        external: bool,
    ) -> Result<String, Error> {
        let name = rels_name(source);
        let next = match self.cache.next_rel.get(&name) {
            Some(&next) => next,
            None => {
                let highest = |rels: &[Relationship]| {
                    rels.iter()
                        .filter_map(|r| r.id.strip_prefix("rId")?.parse::<u32>().ok())
                        .max()
                        .unwrap_or(0)
                };
                let highest = if self.is_main(source) {
                    highest(self.main_rels()?)
                } else {
                    highest(&self.read_relationships(source)?)
                };
                highest + 1
            }
        };
        let id = format!("rId{next}");
        let mode = if external {
            r#" TargetMode="External""#
        } else {
            ""
        };
        let entry = format!(
            r#"<Relationship Id="{id}" Type="{}" Target="{}"{mode}/>"#,
            esc(rel_type),
            esc(target)
        );
        if self.part(&name).is_some() {
            self.insert_at_root_end(&name, &entry)?;
        } else {
            let xml = format!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{entry}</Relationships>"#
            );
            self.put(&name, xml.into_bytes());
        }
        self.cache.next_rel.insert(name, next + 1);
        if self.is_main(source) {
            if let Some(rels) = self.cache.main_rels.get_mut() {
                rels.push(Relationship {
                    id: id.clone(),
                    rel_type: rel_type.to_owned(),
                    target: if external {
                        target.to_owned()
                    } else {
                        resolve_target(source, target)
                    },
                    external,
                });
            }
            // The main document may have just got its styles or numbering part.
            if rel_type == REL_STYLES {
                self.cache.styles.take();
            }
            if rel_type == REL_NUMBERING {
                self.cache.numbering = None;
            }
        }
        Ok(id)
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

    // ---- Embedded metadata (SPEC §6.3) ----

    /// Reads the Formwork metadata part. `None` when absent (plain mode, WRD-09).
    pub(crate) fn metadata(&self) -> Result<Option<EmbeddedMetadata>, Error> {
        let Some(name) = self.metadata_part()? else {
            return Ok(None);
        };
        let xml = self
            .part_str(&name)
            .ok_or_else(|| Error::Docx(format!("{name} is not UTF-8")))?;
        decode_metadata(xml).map(Some)
    }

    /// Writes the Formwork metadata part, replacing an existing one.
    ///
    /// A new part is `customXml/itemN.xml` with the data item properties Word expects,
    /// linked from the main document and added next to any foreign custom XML parts (TPL-13).
    pub(crate) fn set_metadata(&mut self, metadata: &EmbeddedMetadata) -> Result<(), Error> {
        let json = serde_json::to_string(metadata).map_err(|e| Error::Docx(e.to_string()))?;
        let xml = metadata_xml(&json);
        if let Some(name) = self.metadata_part()? {
            self.set_part(&name, xml.into_bytes());
            return Ok(());
        }
        let n = self.free_custom_xml_number();
        self.add_custom_xml(
            n,
            xml,
            &format!("{{F0A1B2C3-0000-4000-8000-{n:012}}}"),
            NAMESPACE,
        )
    }

    /// The first `n` whose `customXml/item{n}.xml` is free.
    fn free_custom_xml_number(&self) -> usize {
        (1..)
            .find(|n| self.part(&format!("customXml/item{n}.xml")).is_none())
            .unwrap_or(1)
    }

    /// Adds `xml` as a new custom XML part of the main document, with the data item
    /// properties Word expects: its store id `item_id` and its `schema`. Returns the name
    /// of the new part.
    pub(crate) fn add_data_store(
        &mut self,
        xml: String,
        item_id: &str,
        schema: &str,
    ) -> Result<String, Error> {
        let n = self.free_custom_xml_number();
        self.add_custom_xml(n, xml, item_id, schema)?;
        Ok(format!("customXml/item{n}.xml"))
    }

    /// Adds `customXml/item{n}.xml` holding `xml`, linked from the main document, and its
    /// properties part naming `item_id` and `schema`.
    fn add_custom_xml(
        &mut self,
        n: usize,
        xml: String,
        item_id: &str,
        schema: &str,
    ) -> Result<(), Error> {
        let item = format!("customXml/item{n}.xml");
        let props_xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><ds:datastoreItem ds:itemID="{item_id}" xmlns:ds="{DS_NAMESPACE}"><ds:schemaRefs><ds:schemaRef ds:uri="{schema}"/></ds:schemaRefs></ds:datastoreItem>"#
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
        Ok(self
            .main_rels()?
            .iter()
            .filter(|r| r.rel_type == REL_CUSTOM_XML)
            .find(|r| self.part_str(&r.target).is_some_and(is_metadata_xml))
            .map(|r| r.target.clone()))
    }

    // ---- SharePoint properties (TPL-39) ----

    /// The custom XML parts of the main document that hold SharePoint's document
    /// properties stripped of their `p:properties` root, as an ONLYOFFICE save leaves them,
    /// in a form that no XML reader accepts (an unbound prefix such as `xsi:`, or several
    /// top-level elements), each with its repaired text: the elements wrapped back in
    /// `p:properties` with its namespaces.
    pub(crate) fn broken_properties(&self) -> Result<Vec<(String, String)>, Error> {
        Ok(self
            .main_rels()?
            .iter()
            .filter(|r| r.rel_type == REL_CUSTOM_XML)
            .filter_map(|r| {
                Some((
                    r.target.clone(),
                    rewrapped_properties(self.part_str(&r.target)?)?,
                ))
            })
            .collect())
    }

    /// Repairs the parts [`Package::broken_properties`] finds, with one TPL-39 warning
    /// naming them; `None` when there are none.
    pub(crate) fn repair_properties(&mut self) -> Result<Option<Warning>, Error> {
        let broken = self.broken_properties()?;
        if broken.is_empty() {
            return Ok(None);
        }
        let names: Vec<&str> = broken.iter().map(|(name, _)| name.as_str()).collect();
        let warning = Warning::new(message::tpl_39_repaired(names.join(", ")));
        for (name, xml) in broken {
            self.set_part(&name, xml.into_bytes());
        }
        Ok(Some(warning))
    }

    // ---- Styles (HDG-02) ----

    /// Finds a style id by its built-in name (`w:name`, case-insensitive), e.g.
    /// `heading 1` finds `Titre1` in a French template. Never match on the id (HDG-02).
    pub(crate) fn find_style_id(&self, name: &str) -> Result<Option<String>, Error> {
        let Some(part) = self.main_related(REL_STYLES)? else {
            return Ok(None);
        };
        let key = name.to_ascii_lowercase();
        let found = |styles: &StyleIds| match (styles.ids.get(&key), &styles.error) {
            (Some(id), _) => Ok(Some(id.clone())),
            (None, Some(error)) => Err(Error::Docx(error.clone())),
            (None, None) => Ok(None),
        };
        if let Some((cached, styles)) = self.cache.styles.get()
            && *cached == part
        {
            return found(styles);
        }
        let xml = self
            .part_str(&part)
            .ok_or_else(|| Error::Docx(format!("{part} is missing")))?;
        let styles = style_ids(xml);
        let result = found(&styles);
        // Kept unless the cache holds another styles part, which cannot happen.
        let _ = self.cache.styles.set((part, styles));
        result
    }

    /// Adds a style given as a complete `<w:style>...</w:style>` snippet.
    /// Check [`Package::find_style_id`] first to avoid duplicates.
    pub(crate) fn add_style(&mut self, style_xml: &str) -> Result<(), Error> {
        let part = self
            .main_related(REL_STYLES)?
            .ok_or_else(|| Error::Docx("package has no styles part".into()))?;
        self.insert_at_root_end(&part, style_xml)?;
        // The new style comes last: the names it adds go to the cache, after the others.
        let added = style_ids(style_xml);
        match self.cache.styles.get_mut() {
            Some((cached, styles)) if *cached == part && added.error.is_none() => {
                if styles.error.is_none() {
                    for (name, id) in added.ids {
                        styles.ids.entry(name).or_insert(id);
                    }
                }
            }
            _ => {
                self.cache.styles.take();
            }
        }
        Ok(())
    }

    // ---- Numbering (LST-01) ----

    /// Creates a numbering instance (`w:num`) on abstract numbering `abstract_id`
    /// whose level `ilvl` starts at `start`: the level of the list, nested or not
    /// (LST-03). One instance per Markdown list makes each list restart (LST-01).
    /// Returns the new `numId`.
    pub(crate) fn add_numbering_instance_at(
        &mut self,
        abstract_id: u32,
        ilvl: u8,
        start: u32,
    ) -> Result<u32, Error> {
        let part = self
            .main_related(REL_NUMBERING)?
            .ok_or_else(|| Error::Docx("package has no numbering part".into()))?;
        let numbering = match self.cache.numbering.take() {
            Some(numbering) if numbering.part == part => numbering,
            _ => {
                let xml = self
                    .part_str(&part)
                    .ok_or_else(|| Error::Docx(format!("{part} is missing")))?;
                Numbering {
                    next_num: max_attr_value(xml, r#"w:numId=""#) + 1,
                    abstracts: attr_values(xml, r#"w:abstractNumId=""#)
                        .map(str::to_owned)
                        .collect(),
                    part,
                }
            }
        };
        if !numbering.abstracts.contains(&abstract_id.to_string()) {
            let error = format!("abstract numbering {abstract_id} not found");
            self.cache.numbering = Some(numbering);
            return Err(Error::Docx(error));
        }
        let id = numbering.next_num;
        let num = format!(
            r#"<w:num w:numId="{id}"><w:abstractNumId w:val="{abstract_id}"/><w:lvlOverride w:ilvl="{ilvl}"><w:startOverride w:val="{start}"/></w:lvlOverride></w:num>"#
        );
        self.insert_numbering_instance(&numbering.part, &num)?;
        self.cache.numbering = Some(Numbering {
            next_num: id + 1,
            ..numbering
        });
        Ok(id)
    }

    /// Inserts `num` after the last numbering instance of part `name`, else after its
    /// last abstract numbering, else at the end. Schema order: abstractNum*, num*,
    /// numIdMacAtCleanup.
    fn insert_numbering_instance(&mut self, name: &str, num: &str) -> Result<(), Error> {
        let missing = || Error::Docx(format!("{name} is missing"));
        let &i = self.index.get(name).ok_or_else(missing)?;
        let data = &mut self.parts[i].1;
        let after = |tag: &[u8]| rfind(data, tag).map(|at| at + tag.len());
        let at = after(b"</w:num>")
            .or_else(|| after(b"</w:abstractNum>"))
            .or_else(|| rfind(data, b"</"));
        match at {
            Some(at) => {
                data.splice(at..at, num.bytes());
            }
            None => {
                let xml = std::str::from_utf8(data).map_err(|_| missing())?;
                *data = insert_before_root_end(xml, num)?.into_bytes();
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

    // ---- Body writing (WP-07) ----

    /// Adds a relationship from `source` to a URL outside the package, e.g. a
    /// hyperlink target. Returns the new relationship id.
    pub(crate) fn add_external_relationship(
        &mut self,
        source: &str,
        rel_type: &str,
        url: &str,
    ) -> Result<String, Error> {
        self.insert_relationship(source, rel_type, url, true)
    }

    /// Links `source` to the existing part `name`, e.g. an image already embedded
    /// for another part. Returns the new relationship id.
    pub(crate) fn link_part(
        &mut self,
        source: &str,
        rel_type: &str,
        name: &str,
    ) -> Result<String, Error> {
        self.add_relationship(source, rel_type, &relative_target(source, name))
    }

    /// Appends `snippet` as the last child of the root element of part `name`,
    /// e.g. a footnote or a font entry.
    pub(crate) fn append_to_part(&mut self, name: &str, snippet: &str) -> Result<(), Error> {
        self.forget(name);
        self.insert_at_root_end(name, snippet)
    }

    /// Adds an abstract numbering whose children (`w:multiLevelType`, `w:lvl`...)
    /// are `content`, and returns its `abstractNumId`. Used when the template has
    /// no list numbering to reuse (TPL-15).
    pub(crate) fn add_abstract_numbering(&mut self, content: &str) -> Result<u32, Error> {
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

/// Reads the Formwork metadata of a `.docx` or `.docm` file as [`Package::metadata`] does,
/// without unpacking the whole package: only the relationships and the custom XML parts
/// the main document links to are read, never its pictures or its body.
pub(crate) fn read_metadata(bytes: &[u8]) -> Result<Option<EmbeddedMetadata>, Error> {
    let mut zip = archive(bytes)?;
    let mut budget = Budget::docx();
    if zip.index_for_name(CONTENT_TYPES).is_none() {
        return Err(missing_content_types());
    }
    let mut text = |name: &str| -> Result<Option<String>, Error> {
        let Some(i) = zip.index_for_name(name) else {
            return Ok(None);
        };
        let file = zip.by_index(i).map_err(zip_err)?;
        if file.is_dir() {
            return Ok(None);
        }
        let size = file.size();
        Ok(String::from_utf8(read_part(file, size, name, &mut budget)?).ok())
    };
    let rels = |source: &str, xml: Option<String>| match xml {
        Some(xml) => parse_relationships(source, &xml),
        None => Ok(Vec::new()),
    };
    let main = main_target(&rels("", text(ROOT_RELS)?)?)?;
    for rel in rels(&main, text(&rels_name(&main))?)? {
        if rel.rel_type != REL_CUSTOM_XML {
            continue;
        }
        if let Some(xml) = text(&rel.target)?.filter(|xml| is_metadata_xml(xml)) {
            return decode_metadata(&xml).map(Some);
        }
    }
    Ok(None)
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

/// The relationships of a `.rels` part `xml`, with their targets resolved against the
/// folder of `source`.
fn parse_relationships(source: &str, xml: &str) -> Result<Vec<Relationship>, Error> {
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

/// The main document part among the package relationships `rels`.
fn main_target(rels: &[Relationship]) -> Result<String, Error> {
    rels.iter()
        .find(|r| r.rel_type == REL_OFFICE_DOCUMENT)
        .map(|r| r.target.clone())
        .ok_or_else(|| Error::Docx("no main document relationship".into()))
}

/// Whether a custom XML part is the Formwork metadata part: its root element is in the
/// Formwork namespace.
fn is_metadata_xml(xml: &str) -> bool {
    xml.contains(&format!(r#"xmlns="{NAMESPACE}""#))
}

/// The metadata the Formwork metadata part `xml` holds as JSON text.
fn decode_metadata(xml: &str) -> Result<EmbeddedMetadata, Error> {
    let mut reader = Reader::from_str(xml);
    let mut json = String::with_capacity(xml.len());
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
    serde_json::from_str(&json).map_err(|e| Error::Docx(format!("bad Formwork metadata: {e}")))
}

/// The Formwork metadata part holding the metadata as `json`, written in one pass. The
/// characters XML cannot hold (U+FFFE, U+FFFF; JSON escapes the controls itself) are
/// escaped the JSON way, so the source keeps them for source reuse instead of a U+FFFD
/// (TXT-12); then the text is escaped for XML.
fn metadata_xml(json: &str) -> String {
    let head = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><formwork xmlns="{NAMESPACE}">"#
    );
    let tail = "</formwork>";
    // Quotes are most of what grows: `"` becomes `&quot;`.
    let mut xml = String::with_capacity(head.len() + json.len() * 5 / 4 + tail.len());
    xml.push_str(&head);
    let mut plain = 0;
    for (at, c) in json.char_indices() {
        let escaped = match c {
            '<' => "&lt;",
            '>' => "&gt;",
            '&' => "&amp;",
            '\'' => "&apos;",
            '"' => "&quot;",
            c if is_xml_char(c) => continue,
            _ => "",
        };
        xml.push_str(&json[plain..at]);
        plain = at + c.len_utf8();
        if escaped.is_empty() {
            let _ = write!(xml, "\\u{:04X}", u32::from(c));
        } else {
            xml.push_str(escaped);
        }
    }
    xml.push_str(&json[plain..]);
    xml.push_str(tail);
    xml
}

/// What a styles part, or a snippet of styles, says of style names: each lower-case
/// built-in name (`w:name`) with the id of the first style that has it (HDG-02).
fn style_ids(xml: &str) -> StyleIds {
    let mut styles = StyleIds::default();
    let mut reader = Reader::from_str(xml);
    let mut current: Option<String> = None;
    let mut read = || -> Result<(), Error> {
        loop {
            match reader.read_event().map_err(xml_err)? {
                Event::Start(e) if e.local_name().as_ref() == "style" => {
                    current = attr_value(&e, "styleId")?;
                }
                Event::Empty(e) | Event::Start(e) if e.local_name().as_ref() == "name" => {
                    let name = attr_value(&e, "val")?;
                    if let (Some(id), Some(name)) = (&current, name) {
                        styles
                            .ids
                            .entry(name.to_ascii_lowercase())
                            .or_insert_with(|| id.clone());
                    }
                }
                Event::End(e) if e.local_name().as_ref() == "style" => current = None,
                Event::Eof => return Ok(()),
                _ => {}
            }
        }
    };
    if let Err(error) = read() {
        styles.error = Some(match error {
            Error::Docx(text) => text,
            other => other.to_string(),
        });
    }
    styles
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

/// The opening tag SharePoint writes for its document properties, with the namespaces
/// its columns use: `xsi:nil` on an empty column, `pc:` for managed metadata and people.
const SHAREPOINT_PROPERTIES: &str = r#"<p:properties xmlns:p="http://schemas.microsoft.com/office/2006/metadata/properties" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:pc="http://schemas.microsoft.com/office/infopath/2007/PartnerControls">"#;

/// `xml` wrapped back in SharePoint's `p:properties` root (TPL-39), when it is a
/// properties part that lost it and no longer reads: its first element is
/// `documentManagement`, the element SharePoint puts right under the root, and it uses an
/// unbound prefix or has several top-level elements. `None` for any other part, also for
/// one that lost its root but still reads, and when the wrapped text would not read either.
fn rewrapped_properties(xml: &str) -> Option<String> {
    if !xml.contains("documentManagement") {
        return None;
    }
    let body = match xml.trim_start().strip_prefix("<?xml") {
        Some(rest) => xml.len() - rest.len() + rest.find("?>")? + 2,
        None => 0,
    };
    let content = &xml[body..];
    let first = content.trim_start().strip_prefix("<documentManagement")?;
    if !first.starts_with(['>', '/', ' ', '\t', '\r', '\n']) || namespaces_hold(content) {
        return None;
    }
    let wrapped = format!(
        "{}{SHAREPOINT_PROPERTIES}{content}</p:properties>",
        &xml[..body]
    );
    namespaces_hold(&wrapped).then_some(wrapped)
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

    /// An archive that repeats a part name opens with one part of that name: the zip
    /// reader keeps the data of the last entry.
    #[test]
    fn a_repeated_part_name_gives_one_part() {
        let mut bytes = zip_of(&[
            (CONTENT_TYPES, "<Types/>"),
            ("word/a.xml", "first"),
            ("word/b.xml", "second"),
        ]);
        // Rename `word/b.xml` to `word/a.xml` in its local and central headers.
        let from = b"word/b.xml";
        while let Some(at) = bytes.windows(from.len()).position(|w| w == from) {
            bytes[at + 5] = b'a';
        }
        let package = Package::open(&bytes).unwrap();
        assert_eq!(package.part("word/a.xml"), Some(&b"second"[..]));
        assert_eq!(package.parts.len(), 2);
    }

    /// The message of opening `parts` with one megabyte a part and two in all.
    fn open_past_cap(parts: &[(&str, &str)]) -> String {
        let budget = Budget::new(MEGABYTE, 2 * MEGABYTE);
        Package::open_within(&zip_of(parts), budget)
            .unwrap_err()
            .to_string()
    }

    /// A part that declares more than the cap of one part fails, naming the part and the
    /// cap. (`formwork_core::archive` tests a part that unpacks past what it declares.)
    #[test]
    fn a_part_past_the_cap_fails_naming_it() {
        let big = "0".repeat(MEGABYTE as usize + 1);
        let message = open_past_cap(&[(CONTENT_TYPES, "<Types/>"), ("word/big.xml", &big)]);
        assert!(
            message.contains("word/big.xml is larger than 1 MB unpacked"),
            "{message}"
        );
    }

    /// Parts within the cap of one part each still fail past the cap of all the parts.
    #[test]
    fn parts_past_the_total_cap_fail_naming_the_last() {
        let one = "0".repeat(MEGABYTE as usize);
        let message = open_past_cap(&[
            (CONTENT_TYPES, "<Types/>"),
            ("word/a.xml", &one),
            ("word/b.xml", &one),
        ]);
        assert!(
            message.contains("word/b.xml takes the parts of the file past 2 MB unpacked"),
            "{message}"
        );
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
