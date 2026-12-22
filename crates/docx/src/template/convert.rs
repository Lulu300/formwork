//! The MD → DOCX pipeline: front matter, body, template filling and metadata (SPEC §7).

mod prepare;
#[cfg(test)]
mod tests;

pub use self::prepare::PreparedMarkdown;
pub(super) use self::prepare::typeset_fields;
pub(crate) use self::prepare::{
    Document, Prepared, document_title, prepare, read_document, read_prepared,
};

use std::ops::Range;
use std::path::Path;
use std::time::SystemTime;

use formwork_core::diagram::DiagramRenderer;
use formwork_core::metadata::{FieldRecord, HistoryTable, ProfileRef, TitleFrom};
use formwork_core::profile::BodyStart;
use formwork_core::{
    EmbeddedMetadata, Error, Output, Profile, ProfilePackage, Warning, front_matter,
};
use toc_break::TocGap;

use self::prepare::{embedded_front_matter, has_toc, place_toc, strip_heading_numbers};
use super::fill::Context;
use super::props::text_part;
use super::read_back::Occurrence;
use super::{
    BODY_BOOKMARK, body_range, bound_copies, field_results, fill, heading_break, read_back, toc,
    toc_break, version_table, xml,
};
use crate::math;
use crate::model::Block;
use crate::package::{Package, max_attr_value};
use crate::reuse::{Typeset, Written};
use crate::typography::set_hyphenation;
use crate::write::xml::take_replaced;
use crate::write::{BOOKMARK_ID, WrittenBody, max_bookmark_id, visit_blocks, write_body};

/// Version of the [`EmbeddedMetadata`] schema written by this pipeline.
const SCHEMA_VERSION: u32 = 1;

/// Converts the Markdown `prepared` holds to a DOCX built on the profile template, at time
/// `now` (TPL-12). `lang` is the language asked for the conversion (TPL-14). `diagrams`
/// draws the Mermaid diagrams (MER-01). Unless `save`, only the warnings are wanted: the
/// DOCX is neither recorded (block hashes, metadata) nor zipped, and its bytes are empty.
#[allow(
    clippy::too_many_arguments,
    reason = "the arguments of the public `markdown_to_docx`, the time and whether to save"
)]
pub(crate) fn markdown_to_docx(
    prepared: &PreparedMarkdown,
    base_dir: &Path,
    package: &ProfilePackage,
    values: &[(String, String)],
    allow_missing: bool,
    lang: Option<&str>,
    diagrams: &dyn DiagramRenderer,
    now: SystemTime,
    save: bool,
) -> Result<Output<Vec<u8>>, Error> {
    // What an earlier writing on this thread replaced is not this document's (TXT-12).
    take_replaced();
    let Output {
        value: mut document,
        mut warnings,
    } = read_prepared(prepared, package, values, allow_missing, |fm| Profile {
        options: package.profile.options.with_overrides(&fm.formwork),
        ..package.profile.clone()
    })?;
    // Options set in the front matter win over the profile, for every step.
    let profile = &document.profile;
    let fm = &document.front_matter;
    let options = &profile.options;

    let mut levels = Vec::new();
    visit_blocks(&document.blocks, &mut |block| {
        if let Block::Heading { level, .. } = block {
            levels.push(*level);
        }
    });
    let numbering = profile.layout.rules().heading_numbering;
    let template = prepare(package.word_template()?, profile, numbering, levels)?;
    warnings.extend(template.warnings);
    let mut template = template.value;
    warnings.extend(shape(
        &mut template,
        &mut document.blocks,
        profile,
        fm.toc == Some(true),
        &package.lang,
    )?);
    let Prepared {
        mut docx, main, h1, ..
    } = template;

    let written = write_body(
        &document.blocks,
        &mut docx,
        profile,
        base_dir,
        document.typographer.as_ref(),
        diagrams,
        &package.lang,
    )?;
    warnings.extend(written.warnings);
    let mut body = written.value;

    // The body goes in last, so filling never touches generated text.
    let bookmark = BodyBookmark::add(&mut docx, main, profile.body.start, h1, &body.xml)?;
    let separator = options.author_separator.as_deref().unwrap_or(", ");
    let authors = fm.author.join(separator);
    let cx = Context {
        profile,
        front_matter: fm,
        authors: &authors,
        fields: &document.fields,
        date_lang: front_matter::date_lang(fm.lang.as_deref(), &package.lang),
        lang: &package.lang,
        explicit_lang: lang,
        now,
    };
    let filled = fill::fill(&mut docx, &cx)?;
    warnings.extend(filled.warnings);
    let mut xml = text_part(&docx, &bookmark.main)?;
    if let Some(rebuilt) = toc::rebuild(&xml, &mut docx, profile, &body.headings, &mut warnings)? {
        xml = rebuilt;
    }
    let generated = std::mem::take(&mut body.xml);
    let inserted = bookmark.fill(&mut docx, xml, generated, &cx, separator, filled.value)?;
    warnings.extend(inserted.warnings);
    if !save {
        let range = bookmark.body(&docx);
        warnings.extend(field_results::write_results(&mut docx, range)?);
        warnings.extend(take_replaced());
        return Ok(Output {
            value: Vec::new(),
            warnings,
        });
    }

    let metadata = record(
        &docx,
        prepared,
        &document,
        package,
        base_dir,
        body,
        inserted.value,
    )?;
    docx.set_metadata(&metadata)?;
    // Every bound copy, named or not, shows the value Formwork stored (TPL-38). The record
    // just written tells this fill from an edit, so the store wins.
    let range = bookmark.body(&docx);
    warnings.extend(bound_copies::sync_outside(&mut docx, range)?.warnings);
    // Once every field is filled and every copy synced, so the results read the values
    // the document shows.
    let range = bookmark.body(&docx);
    warnings.extend(field_results::write_results(&mut docx, range)?);
    if let Some(typographer) = &document.typographer {
        set_hyphenation(&mut docx, typographer.hyphenation())?;
    }
    // The output is a document, also when the template is a `.dotx` (WRD-10).
    docx.declare_document()?;
    // Every part is written: the body, the fields, the properties and the TOC.
    warnings.extend(take_replaced());
    Ok(Output {
        value: docx.save()?,
        warnings,
    })
}

/// Applies the numbering, layout, TOC and page break rules of `profile` to the template and
/// to the `blocks` that go into it, before the body is written. `toc` is whether the
/// document asks for a TOC, and `lang` the variant's language.
fn shape(
    template: &mut Prepared,
    blocks: &mut Vec<Block>,
    profile: &Profile,
    toc: bool,
    lang: &str,
) -> Result<Vec<Warning>, Error> {
    let mut warnings = Vec::new();
    let kept = template.kept();
    let options = &profile.options;
    if (options.strip_heading_numbers).unwrap_or(template.numbered_headings) {
        warnings.extend(strip_heading_numbers(blocks));
    }
    let docx = &mut template.docx;
    warnings.extend(super::layout::apply(docx, profile, blocks)?);
    place_toc(blocks, has_toc(&kept)?, toc);
    warnings.extend(heading_break::add_breaks(blocks, docx, profile)?);
    if options.page_break_after_toc != Some(false) {
        let gap = toc_break::follows_toc(&template.template, &template.body)?;
        toc_break::add_breaks(blocks, gap == TocGap::Empty, docx, profile)?;
    }
    // Once the body's first page break is known, and before filling, so the fields of a
    // footer are found where the output has them.
    let body_break = toc_break::body_starts_page(blocks, docx, profile)?;
    warnings.extend(super::page_numbers::apply(
        docx,
        &template.main,
        &template.body,
        profile,
        lang,
        body_break,
    )?);
    Ok(warnings)
}

/// The bookmark that stands for the generated body in the main document until the body
/// goes in, and then marks it.
struct BodyBookmark {
    /// Name of the main document part.
    main: String,
    /// Where the profile says the body starts.
    start: BodyStart,
    /// Ids of the `Heading 1` styles `start` looks for.
    h1: Vec<String>,
    start_tag: String,
    end_tag: String,
}

/// The generated body in the main document, and the records made from it.
struct InsertedBody {
    /// Where its first block starts.
    at: usize,
    /// Its range, as DOCX → MD finds it.
    range: Range<usize>,
    /// The record of the version table (WRD-11).
    history_table: Option<HistoryTable>,
    /// The record of the filled fields (WRD-11).
    fields: Vec<FieldRecord>,
}

impl BodyBookmark {
    /// Replaces the template body in the part `main` with an empty bookmark. Its id is free
    /// in `docx` and in `body`, the XML that will fill it.
    fn add(
        docx: &mut Package,
        main: String,
        start: BodyStart,
        h1: Vec<String>,
        body: &str,
    ) -> Result<Self, Error> {
        let document = text_part(docx, &main)?;
        let range = body_range(&document, start, &h1)?;
        let id = next_bookmark_id(docx, body);
        let start_tag = format!(r#"<w:bookmarkStart w:id="{id}" w:name="{BODY_BOOKMARK}"/>"#);
        let end_tag = format!(r#"<w:bookmarkEnd w:id="{id}"/>"#);
        docx.set_part(
            &main,
            xml::splice(&document, vec![(range, format!("{start_tag}{end_tag}"))]).into_bytes(),
        );
        Ok(Self {
            main,
            start,
            h1,
            start_tag,
            end_tag,
        })
    }

    /// Where the body lies in `docx`, whatever changed around it: between the tags.
    fn body(&self, docx: &Package) -> Option<Range<usize>> {
        let document = docx.part_str(&self.main)?;
        let start = document.find(&self.start_tag)? + self.start_tag.len();
        Some(start..start + document[start..].find(&self.end_tag)?)
    }

    /// Puts `body` between the tags of `document`, the filled main document, which goes
    /// into `docx`, and records what the document shows for the version table and for the
    /// fields of `cx`. `occurrences` are the filled `text:` places, and `separator` joined
    /// the list values (FMT-06). The warnings are those of the field record.
    fn fill(
        &self,
        docx: &mut Package,
        document: String,
        body: String,
        cx: &Context,
        separator: &str,
        occurrences: Vec<Occurrence>,
    ) -> Result<Output<InsertedBody>, Error> {
        let profile = cx.profile;
        let at = document
            .find(&self.end_tag)
            .ok_or_else(|| Error::Docx("the body bookmark was lost while filling".into()))?;
        // The records are made from the finished document, as DOCX → MD will read it. What
        // they read lies outside the body, so they read the document without it when the
        // bookmark gives the body and the body holds nothing they look for.
        let marks = body_range(&document, self.start, &self.h1)?;
        let marked = document[marks.clone()] == format!("{}{}", self.start_tag, self.end_tag)
            && marks.start + self.start_tag.len() == at;
        let body_len = body.len();
        let without_body = marked && holds_no_field_place(&body);
        let finished = xml::splice(&document, vec![(at..at, body)]);
        let range = if marked {
            marks.start..marks.end + body_len
        } else {
            body_range(&finished, self.start, &self.h1)?
        };
        let (record_document, record_range) = match marked {
            true => (&document, &marks),
            false => (&finished, &range),
        };
        let history_table = match &profile.version_table {
            Some(table) => version_table::record(
                record_document,
                record_range,
                profile,
                table,
                cx.front_matter,
                cx.date_lang,
                version_table::RecordedRows::Shown,
            )?,
            None => None,
        };
        let record_fields = |docx: &Package, range: Range<usize>| {
            read_back::record(
                docx,
                profile,
                cx.front_matter,
                cx.fields,
                occurrences,
                separator,
                range,
            )
        };
        let fields = if without_body {
            docx.set_part(&self.main, document.into_bytes());
            let fields = record_fields(docx, marks)?;
            docx.set_part(&self.main, finished.into_bytes());
            fields
        } else {
            docx.set_part(&self.main, finished.into_bytes());
            record_fields(docx, range.clone())?
        };
        Ok(Output {
            value: InsertedBody {
                at,
                range,
                history_table,
                fields: fields.value,
            },
            warnings: fields.warnings,
        })
    }
}

/// The metadata of `docx`, which holds the `body` written from `document` where `inserted`
/// says: what DOCX → MD needs to give the Markdown back, block hashes included. `prepared`
/// is the document as written, for source reuse: the conversion changed the blocks of
/// `document`.
fn record(
    docx: &Package,
    prepared: &PreparedMarkdown,
    document: &Document,
    package: &ProfilePackage,
    base_dir: &Path,
    body: WrittenBody,
    inserted: InsertedBody,
) -> Result<EmbeddedMetadata, Error> {
    let Document {
        front_matter: fm,
        profile,
        title_from,
        ..
    } = document;
    let mut metadata = EmbeddedMetadata {
        schema_version: SCHEMA_VERSION,
        tool_version: env!("CARGO_PKG_VERSION").into(),
        profile: Some(ProfileRef {
            id: profile.id.clone(),
            hash: package.hash.clone(),
            lang: Some(package.lang.clone()),
        }),
        front_matter: embedded_front_matter(prepared.markdown, fm)?,
        source: document.source.to_owned(),
        images: body.images,
        code_languages: body.code_languages,
        bookmarks: body.bookmarks,
        fields: inserted.fields,
        equations: body.equations,
        mermaid: body.mermaid,
        title_from: *title_from,
        history_table: inserted.history_table,
        ..EmbeddedMetadata::default()
    };
    // A heading moved to the title reads back at the top of the body (HDG-05).
    let moved_title = fm
        .title
        .as_deref()
        .filter(|_| *title_from == Some(TitleFrom::Heading));
    let written = Written {
        blocks: &document.blocks,
        // Source reuse takes the blocks as written and typeset, rather than typesetting again.
        typography: document.typographer.as_ref().zip(body.typeset).map(
            |(typographer, typeset)| Typeset {
                typographer,
                typeset,
            },
        ),
        ranges: (body.block_ranges.iter())
            .map(|block| inserted.at + block.start..inserted.at + block.end)
            .collect(),
    };
    metadata.block_hashes = crate::reuse::block_hashes(
        docx,
        &metadata,
        &prepared.body(math::enabled(&profile.options)).blocks,
        written,
        inserted.range,
        profile,
        base_dir,
        moved_title,
    )?;
    Ok(metadata)
}

/// Whether a generated body holds nothing the field record reads: no named content
/// control, no checkbox and no `[ ]` box text a checkbox group could start with.
fn holds_no_field_place(body: &str) -> bool {
    !["<w:tag ", "<w:alias ", "w14:checkbox", "["]
        .iter()
        .any(|place| body.contains(place))
}

/// A bookmark id used by no part of the package, footnotes included, nor by the
/// generated body: Word wants bookmark ids unique across the document.
fn next_bookmark_id(docx: &Package, body: &str) -> u32 {
    max_bookmark_id(docx).max(max_attr_value(body, BOOKMARK_ID)) + 1
}
