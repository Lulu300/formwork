//! The page numbers of the table of contents in an ONLYOFFICE PDF (PDF-15, PDF-17).
//!
//! `x2t` prints the stored result of each `PAGEREF` field, so the export runs in passes on
//! the work copy. The first one stores placeholders as wide as the final numbers, so the
//! TOC already has its final length. Each TOC entry is a link whose PDF annotation points
//! to the page of its heading: the next pass stores the number that page shows, and the
//! export stops when a PDF's links agree with the numbers it prints.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::ops::Range;
use std::path::Path;
use std::sync::LazyLock;

use formwork_core::{Error, Warning, message};
use regex::Regex;

use crate::workspace::Workspace;

/// The most exports of one document: the placeholders, the numbers they give, and one more
/// pass when those numbers moved pages (PDF-17).
const MAX_PASSES: usize = 3;

/// Characters of text a page holds, roughly, to guess the page count before the first
/// pass.
const CHARACTERS_PER_PAGE: usize = 3000;

/// The relationship type of the main document part.
const MAIN_PART_TYPE: &str = "/officeDocument";

/// Exports the work copy of `docx` with `convert`, which turns the workspace's input into
/// its output, as many times as the TOC page numbers need. Returns the warnings about page
/// numbers the PDF leaves as stored (PDF-15) or may get wrong (PDF-17). A document without
/// a table of contents is exported once, as it is.
pub(super) fn export(
    docx: &Path,
    workspace: &Workspace,
    mut convert: impl FnMut() -> Result<(), Error>,
) -> Result<Vec<Warning>, Error> {
    // The main part is named by the package relationships (not always
    // `word/document.xml`).
    let main = main_part(docx);
    let xml = main.as_deref().and_then(|main| read_part(docx, main));
    let main = main.unwrap_or_default();
    let mut run = |xml: Option<&str>| -> Result<(), Error> {
        match xml {
            Some(xml) => write_copy(docx, &main, &workspace.input(), xml)?,
            None => workspace.copy_in(docx)?,
        }
        // A pass that wrote no PDF must not leave the previous one to be read.
        let _ = fs::remove_file(workspace.output());
        convert()
    };
    // A file that cannot be read at all is `x2t`'s to report; one without a main part
    // Formwork can find is exported as it is, with the numbers it stores.
    let Some(xml) = xml else {
        run(None)?;
        let unread = zip_opens(docx).then(|| Warning::new(message::pdf_15_toc_not_updated()));
        return Ok(unread.into_iter().collect());
    };
    let found = Scan::new(&xml);
    let mut warnings = Vec::new();
    if found.other_page_refs {
        warnings.push(Warning::new(message::pdf_15_fields_not_updated()));
    }
    let toc = match found.toc {
        None => {
            run(None)?;
            return Ok(warnings);
        }
        Some(Some(toc)) => toc,
        Some(None) => {
            run(None)?;
            warnings.push(Warning::new(message::pdf_15_toc_not_updated()));
            return Ok(warnings);
        }
    };

    let placeholder = placeholder(estimated_pages(&xml));
    run(Some(&toc.fill(&xml, &vec![placeholder; toc.entries.len()])))?;
    let Some(mut numbers) = toc.numbers(&workspace.output()) else {
        run(None)?;
        warnings.push(Warning::new(message::pdf_15_toc_not_updated()));
        return Ok(warnings);
    };
    for _ in 1..MAX_PASSES {
        run(Some(&toc.fill(&xml, &numbers)))?;
        match toc.numbers(&workspace.output()) {
            Some(check) if check == numbers => return Ok(warnings),
            Some(check) => numbers = check,
            None => break,
        }
    }
    warnings.push(Warning::new(message::pdf_17_toc_pages_moved()));
    Ok(warnings)
}

/// The placeholder of every TOC page number in the first pass: as many `8` as the page
/// count has digits, so that each entry is about as wide as with its final number.
fn placeholder(pages: usize) -> String {
    "8".repeat(pages.max(1).to_string().len())
}

/// The page count the text length of the main document part `xml` suggests.
fn estimated_pages(xml: &str) -> usize {
    static TEXT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"<w:t(?:\s[^>]*)?>([^<]*)</w:t>").expect("valid regex"));
    let characters: usize = TEXT
        .captures_iter(xml)
        .map(|text| text[1].chars().count())
        .sum();
    characters / CHARACTERS_PER_PAGE + 1
}

/// What the main document part says about its fields.
struct Scan {
    /// The table of contents: `None` without one, `Some(None)` for one whose page numbers
    /// cannot be worked out (its entries are not links, a section start or a number format
    /// is unknown), so they stay as stored (PDF-15).
    toc: Option<Option<Toc>>,
    /// Whether `PAGEREF` fields outside the table of contents, or a table of figures, are
    /// there: `x2t` prints their stored results too (PDF-15).
    other_page_refs: bool,
}

/// A table of contents whose page numbers Formwork can fill in.
#[derive(Debug)]
struct Toc {
    /// Its entries, in document order.
    entries: Vec<Entry>,
    /// The links to a place in the document that come before it, whose PDF annotations
    /// come before those of its entries.
    links_before: usize,
}

/// One TOC entry: where the result of its `PAGEREF` field sits, and how its number follows
/// from the page of its heading.
#[derive(Debug)]
struct Entry {
    /// The bytes of the main document part between the field's `separate` and `end` runs.
    result: Range<usize>,
    /// The run properties of the field, for the result.
    run_properties: String,
    /// How the number of its page is shown.
    numbering: Numbering,
}

/// How the number a page shows follows from its place in the PDF: the section of an
/// entry's heading counts from `start` on the page of entry `from` (the first page when
/// `None`), in `format`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Numbering {
    from: Option<usize>,
    start: i64,
    format: Format,
}

/// A page number format of `w:pgNumType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Decimal,
    LowerRoman,
    UpperRoman,
    LowerLetter,
    UpperLetter,
}

/// The `w:pgNumType` of one section, and where the section ends in the part.
struct Section {
    /// The byte after the section's last paragraph.
    end: usize,
    /// The number of its first page when it restarts the numbering.
    start: Option<i64>,
    /// Its number format; `None` for a format Formwork does not write.
    format: Option<Format>,
}

/// A field being read: its instruction, and where its result starts.
struct Field {
    instruction: String,
    /// The end of the run holding `separate`, and that run's properties.
    separate: Option<(usize, String)>,
    /// The links to a place in the document before the field.
    links_before: usize,
    /// Whether it is the table of contents whose entries get page numbers.
    main_toc: bool,
}

/// A TOC `PAGEREF` field as read, before its numbering is known.
struct RawEntry {
    result: Range<usize>,
    run_properties: String,
    bookmark: String,
}

impl Scan {
    /// Reads the fields, links, bookmarks and sections of the main document part `xml`.
    fn new(xml: &str) -> Self {
        static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(concat!(
                r#"<w:fldChar\b[^>]*?w:fldCharType="(begin|separate|end)"[^>]*>"#,
                r"|<w:instrText\b[^>]*>([^<]*)</w:instrText>",
                r#"|<w:fldSimple\b[^>]*?w:instr="([^"]*)""#,
                r"|<w:hyperlink\b([^>]*)>",
                r"|(</w:hyperlink>)",
                r#"|<w:bookmarkStart\b[^>]*?w:name="([^"]*)""#,
                r"|<w:sectPr\b[^>]*>((?s:.*?))</w:sectPr>",
            ))
            .expect("valid regex")
        });
        let mut fields: Vec<Field> = Vec::new();
        let mut links = 0;
        let mut in_link = false;
        let mut bookmarks = HashMap::new();
        let mut sections = Vec::new();
        let mut raw = Vec::new();
        let mut toc: Option<(usize, bool)> = None;
        let mut usable = true;
        let mut other_page_refs = false;
        for token in TOKEN.captures_iter(xml) {
            let whole = token.get(0).expect("a match");
            if let Some(kind) = token.get(1) {
                match kind.as_str() {
                    "begin" => fields.push(Field {
                        instruction: String::new(),
                        separate: None,
                        links_before: links,
                        main_toc: false,
                    }),
                    "separate" => {
                        let Some(field) = fields.last_mut() else {
                            continue;
                        };
                        let run = run_around(xml, whole.range());
                        field.separate = Some((run.end, run_properties(&xml[run])));
                        if toc.is_none() && is_main_toc(&field.instruction) {
                            field.main_toc = true;
                            toc = Some((field.links_before, has_switch(&field.instruction, 'h')));
                        }
                    }
                    _ => {
                        let Some(field) = fields.pop() else {
                            continue;
                        };
                        let Some(bookmark) = page_ref(&field.instruction) else {
                            other_page_refs |= is_toc(&field.instruction) && !field.main_toc;
                            continue;
                        };
                        if !fields.iter().any(|outer| outer.main_toc) {
                            other_page_refs = true;
                        } else if let (true, Some((start, run_properties))) =
                            (in_link, field.separate)
                        {
                            let end = run_around(xml, whole.range()).start;
                            raw.push(RawEntry {
                                result: start..end.max(start),
                                run_properties,
                                bookmark,
                            });
                        } else {
                            // An entry that is not a link has no annotation to read.
                            usable = false;
                        }
                    }
                }
            } else if let Some(text) = token.get(2) {
                if let Some(field) = fields.last_mut().filter(|f| f.separate.is_none()) {
                    field.instruction += &unescape(text.as_str());
                }
            } else if let Some(instruction) = token.get(3) {
                let instruction = unescape(instruction.as_str());
                let main = is_main_toc(&instruction) && toc.is_none();
                if page_ref(&instruction).is_some() || is_toc(&instruction) && !main {
                    other_page_refs = true;
                } else if main {
                    // A simple TOC field holds no entries Formwork can number.
                    toc = Some((links, false));
                }
            } else if let Some(attributes) = token.get(4) {
                let attributes = attributes.as_str();
                if !attributes.ends_with('/') {
                    in_link = attributes.contains("w:anchor=");
                    links += usize::from(in_link);
                }
            } else if token.get(5).is_some() {
                in_link = false;
            } else if let Some(name) = token.get(6) {
                bookmarks
                    .entry(unescape(name.as_str()))
                    .or_insert(whole.start());
            } else if let Some(properties) = token.get(7) {
                sections.push(Section::new(xml, whole.end(), properties.as_str()));
            }
        }
        let toc = toc.map(|(links_before, links)| {
            (usable && links && !raw.is_empty())
                .then(|| Toc::new(xml, raw, links_before, &bookmarks, &sections))
                .flatten()
        });
        Scan {
            toc,
            other_page_refs,
        }
    }
}

impl Section {
    /// The section whose `w:sectPr` ends at byte `after` with the content `properties`.
    fn new(xml: &str, after: usize, properties: &str) -> Self {
        static NUMBER_TYPE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"<w:pgNumType\b([^>]*)>").expect("valid regex"));
        let attributes = NUMBER_TYPE
            .captures(properties)
            .map_or("", |found| found.get(1).map_or("", |a| a.as_str()));
        let start = attribute(attributes, "w:start").and_then(|start| start.parse().ok());
        let format = match attribute(attributes, "w:fmt").unwrap_or("decimal") {
            "decimal" => Some(Format::Decimal),
            "lowerRoman" => Some(Format::LowerRoman),
            "upperRoman" => Some(Format::UpperRoman),
            "lowerLetter" => Some(Format::LowerLetter),
            "upperLetter" => Some(Format::UpperLetter),
            _ => None,
        };
        // A paragraph's section ends with that paragraph; the body's last one where it is.
        let end = xml[after..]
            .find("</w:p>")
            .map_or(after, |offset| after + offset + "</w:p>".len());
        Section { end, start, format }
    }
}

impl Toc {
    /// The table of contents with the entries `raw`, after `links_before` links, given the
    /// place of each bookmark and the sections of the part `xml`. `None` when the
    /// numbering of an entry cannot be told.
    ///
    /// A section that restarts the numbering starts on the page of its first TOC heading,
    /// when nothing shows before that heading in the section: the PDF tells the page of
    /// the TOC headings only.
    fn new(
        xml: &str,
        raw: Vec<RawEntry>,
        links_before: usize,
        bookmarks: &HashMap<String, usize>,
        sections: &[Section],
    ) -> Option<Self> {
        let section_of = |place: usize| sections.iter().filter(|s| s.end <= place).count();
        let places = raw
            .iter()
            .map(|entry| bookmarks.get(&entry.bookmark).copied())
            .collect::<Option<Vec<usize>>>()?;
        let entry_sections: Vec<usize> = places.iter().map(|&place| section_of(place)).collect();
        let mut entries = Vec::new();
        for (entry, &section) in raw.into_iter().zip(&entry_sections) {
            let format = sections
                .get(section)
                .map_or(Some(Format::Decimal), |s| s.format)?;
            let restart = sections
                .iter()
                .take(section + 1)
                .rposition(|s| s.start.is_some());
            let numbering = match restart {
                None => Numbering {
                    from: None,
                    start: 1,
                    format,
                },
                Some(0) => Numbering {
                    from: None,
                    start: sections[0].start?,
                    format,
                },
                Some(restart) => {
                    let first = entry_sections.iter().position(|&s| s == restart)?;
                    let boundary = sections[restart - 1].end;
                    let paragraph =
                        tag_before(xml, places[first], "w:p").map_or(boundary, |p| p.max(boundary));
                    if shows_something(&xml[boundary..paragraph]) {
                        return None;
                    }
                    Numbering {
                        from: Some(first),
                        start: sections[restart].start?,
                        format,
                    }
                }
            };
            entries.push(Entry {
                result: entry.result,
                run_properties: entry.run_properties,
                numbering,
            });
        }
        Some(Toc {
            entries,
            links_before,
        })
    }

    /// The main document part `xml` with `numbers` as the results of the entries.
    fn fill(&self, xml: &str, numbers: &[String]) -> String {
        let mut filled = String::with_capacity(xml.len() + numbers.len() * 40);
        let mut at = 0;
        for (entry, number) in self.entries.iter().zip(numbers) {
            filled += &xml[at..entry.result.start];
            filled += &format!("<w:r>{}<w:t>{}</w:t></w:r>", entry.run_properties, number);
            at = entry.result.end;
        }
        filled + &xml[at..]
    }

    /// The number each entry's link points to in `pdf`; `None` when the links cannot be
    /// matched with the entries.
    fn numbers(&self, pdf: &Path) -> Option<Vec<String>> {
        let pages = entry_pages(&links(pdf)?, self.links_before, self.entries.len())?;
        self.entries
            .iter()
            .zip(&pages)
            .map(|(entry, &page)| {
                let numbering = entry.numbering;
                let from = numbering
                    .from
                    .map_or(Some(1), |first| pages.get(first).copied());
                let number = numbering.start + i64::from(page) - i64::from(from?);
                Some(label(number, numbering.format))
            })
            .collect()
    }
}

/// Whether `xml` shows text, a picture, a table or a page break.
fn shows_something(xml: &str) -> bool {
    static SHOWN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"<w:t(?:\s[^>]*)?>[^<]*\S|<w:(?:drawing|pict|object|tbl)\b|<w:br\b[^>]*w:type="page""#,
        )
        .expect("valid regex")
    });
    SHOWN.is_match(xml)
}

/// The page of each of `count` TOC entries, from the destinations of the document's links
/// in reading order: the entries' links come after the `before` links that precede the
/// TOC. `None` when there are too few links, or the pages go back: headings come in page
/// order.
fn entry_pages(links: &[(u32, f32)], before: usize, count: usize) -> Option<Vec<u32>> {
    let pages: Vec<u32> = links
        .get(before..before + count)?
        .iter()
        .map(|link| link.0)
        .collect();
    pages.is_sorted().then_some(pages)
}

/// The destination (page, top) of each link to a place in `pdf`, in reading order: page by
/// page, top to bottom, then left to right. The lines of one entry that wraps are links to
/// the same place: they count once. `None` for a PDF that cannot be read.
fn links(pdf: &Path) -> Option<Vec<(u32, f32)>> {
    use lopdf::Object;

    let document = lopdf::Document::load(pdf).ok()?;
    let pages = document.get_pages();
    let numbers: HashMap<_, _> = pages.iter().map(|(&number, &id)| (id, number)).collect();
    let resolve = |object| -> Option<&Object> { Some(document.dereference(object).ok()?.1) };
    let mut links: Vec<(u32, f32)> = Vec::new();
    for &id in pages.values() {
        let annotations = document
            .get_dictionary(id)
            .ok()
            .and_then(|page| page.get(b"Annots").ok())
            .and_then(resolve)
            .and_then(|annotations| annotations.as_array().ok());
        let mut on_page = Vec::new();
        for annotation in annotations.into_iter().flatten() {
            let Some(annotation) = resolve(annotation).and_then(|a| a.as_dict().ok()) else {
                continue;
            };
            if annotation.get(b"Subtype").and_then(Object::as_name).ok() != Some(b"Link") {
                continue;
            }
            let destination = annotation.get(b"Dest").ok().or_else(|| {
                let action = resolve(annotation.get(b"A").ok()?)?.as_dict().ok()?;
                let goto = action.get(b"S").and_then(Object::as_name).ok() == Some(b"GoTo");
                goto.then(|| action.get(b"D").ok()).flatten()
            });
            let Some(destination) = destination
                .and_then(resolve)
                .and_then(|d| d.as_array().ok())
            else {
                continue;
            };
            let Some(&page) = destination
                .first()
                .and_then(|page| page.as_reference().ok())
                .and_then(|page| numbers.get(&page))
            else {
                continue;
            };
            let top = destination.get(3).and_then(|top| top.as_float().ok());
            let rect: Vec<f32> = annotation
                .get(b"Rect")
                .ok()
                .and_then(resolve)
                .and_then(|rect| rect.as_array().ok())
                .map(|rect| rect.iter().filter_map(|v| v.as_float().ok()).collect())
                .unwrap_or_default();
            let (left, upper) = match rect[..] {
                [x1, y1, x2, y2] => (x1.min(x2), y1.max(y2)),
                _ => (0.0, 0.0),
            };
            on_page.push((upper, left, (page, top.unwrap_or(0.0))));
        }
        on_page.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.total_cmp(&b.1)));
        for (_, _, destination) in on_page {
            if links.last() != Some(&destination) {
                links.push(destination);
            }
        }
    }
    Some(links)
}

/// `number` as a page shows it in `format`. Roman numerals and letters start at 1: a
/// smaller number shows in digits.
fn label(number: i64, format: Format) -> String {
    let Ok(positive) = usize::try_from(number) else {
        return number.to_string();
    };
    if positive == 0 {
        return number.to_string();
    }
    match format {
        Format::Decimal => number.to_string(),
        Format::LowerRoman => roman(positive).to_lowercase(),
        Format::UpperRoman => roman(positive),
        // Word's letters: a to z, then aa to zz, and so on.
        Format::LowerLetter | Format::UpperLetter => {
            let base = if format == Format::LowerLetter {
                b'a'
            } else {
                b'A'
            };
            let letter = char::from(base + u8::try_from((positive - 1) % 26).unwrap_or(0));
            letter.to_string().repeat((positive - 1) / 26 + 1)
        }
    }
}

/// `number` in upper-case Roman numerals.
fn roman(mut number: usize) -> String {
    const DIGITS: [(usize, &str); 13] = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut text = String::new();
    for (value, digits) in DIGITS {
        while number >= value {
            text += digits;
            number -= value;
        }
    }
    text
}

/// The bytes of the run around the match at `range`: from its `<w:r>` to after its
/// `</w:r>`, or the match itself outside a run.
fn run_around(xml: &str, range: Range<usize>) -> Range<usize> {
    let start = tag_before(xml, range.start, "w:r").unwrap_or(range.start);
    let end = xml[range.end..]
        .find("</w:r>")
        .map_or(range.end, |offset| range.end + offset + "</w:r>".len());
    start..end
}

/// Where the last start tag of the element `name` before byte `at` of `xml` begins.
fn tag_before(xml: &str, at: usize, name: &str) -> Option<usize> {
    let before = &xml[..at];
    [format!("<{name}>"), format!("<{name} ")]
        .iter()
        .filter_map(|tag| before.rfind(tag.as_str()))
        .max()
}

/// The `w:rPr` element of the run `run`, or nothing.
fn run_properties(run: &str) -> String {
    match (run.find("<w:rPr>"), run.find("</w:rPr>")) {
        (Some(start), Some(end)) if start < end => run[start..end + "</w:rPr>".len()].to_owned(),
        _ => String::new(),
    }
}

/// The value of the attribute `name` in the attributes `attributes`.
fn attribute<'a>(attributes: &'a str, name: &str) -> Option<&'a str> {
    let value = &attributes[attributes.find(&format!("{name}=\""))? + name.len() + 2..];
    Some(&value[..value.find('"')?])
}

/// The bookmark a `PAGEREF` instruction points to.
fn page_ref(instruction: &str) -> Option<String> {
    let mut words = instruction.split_whitespace();
    (words.next()? == "PAGEREF").then(|| words.next().map(str::to_owned))?
}

/// Whether `instruction` is a `TOC` field.
fn is_toc(instruction: &str) -> bool {
    instruction.split_whitespace().next() == Some("TOC")
}

/// Whether `instruction` is a table of contents rather than a table of figures (`\c`,
/// `\a`).
fn is_main_toc(instruction: &str) -> bool {
    is_toc(instruction) && !has_switch(instruction, 'c') && !has_switch(instruction, 'a')
}

/// Whether `instruction` has the switch `\<name>`.
fn has_switch(instruction: &str, name: char) -> bool {
    instruction.split_whitespace().any(|word| {
        word.strip_prefix('\\')
            .is_some_and(|switch| switch.eq_ignore_ascii_case(&name.to_string()))
    })
}

/// `text` with the five XML entities replaced.
fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// The text of the part `name` of `docx`.
fn read_part(docx: &Path, name: &str) -> Option<String> {
    let mut archive = zip::ZipArchive::new(File::open(docx).ok()?).ok()?;
    let mut text = String::new();
    archive.by_name(name).ok()?.read_to_string(&mut text).ok()?;
    Some(text)
}

/// The name of the main document part of `docx`, from its package relationships: it is
/// `word/document.xml` in most files but not in all. `None` when they do not name one.
fn main_part(docx: &Path) -> Option<String> {
    static ELEMENT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"<Relationship\b[^>]*>").expect("valid regex"));
    let rels = read_part(docx, "_rels/.rels")?;
    let target = ELEMENT.find_iter(&rels).find_map(|found| {
        let attributes = found.as_str();
        attribute(attributes, "Type")?
            .ends_with(MAIN_PART_TYPE)
            .then(|| attribute(attributes, "Target"))?
    })?;
    Some(target.trim_start_matches('/').to_owned())
}

/// Whether `docx` is a ZIP archive that can be opened.
fn zip_opens(docx: &Path) -> bool {
    File::open(docx).is_ok_and(|file| zip::ZipArchive::new(file).is_ok())
}

/// Writes to `copy` the DOCX `docx` with `xml` as its part `main`, the main document.
fn write_copy(docx: &Path, main: &str, copy: &Path, xml: &str) -> Result<(), Error> {
    let zip_error = |error: zip::result::ZipError| Error::Io(std::io::Error::other(error));
    let mut archive = zip::ZipArchive::new(File::open(docx)?).map_err(zip_error)?;
    let mut writer = zip::ZipWriter::new(File::create(copy)?);
    for index in 0..archive.len() {
        let entry = archive.by_index_raw(index).map_err(zip_error)?;
        if entry.name().ok().as_deref() == Some(main) {
            drop(entry);
            // A copy for one PDF export: the fast deflate level of a saved DOCX package.
            let options = zip::write::SimpleFileOptions::default().compression_level(Some(2));
            writer.start_file(main, options).map_err(zip_error)?;
            writer.write_all(xml.as_bytes())?;
        } else {
            writer.raw_copy_file(entry).map_err(zip_error)?;
        }
    }
    writer.finish().map_err(zip_error)?;
    Ok(())
}

#[cfg(test)]
mod tests;
