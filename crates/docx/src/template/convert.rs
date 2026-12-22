//! The MD → DOCX pipeline: front matter, body, template filling and metadata (SPEC §7).

use std::borrow::Cow;
use std::ops::Range;
use std::path::Path;
use std::time::SystemTime;

use formwork_core::diagram::DiagramRenderer;
use formwork_core::front_matter::{self, ResolvedField};
use formwork_core::layout::Toggle;
use formwork_core::metadata::{FieldRecord, HistoryTable, ProfileRef, TitleFrom};
use formwork_core::profile::{BodyStart, FirstH1, Options, Target};
use formwork_core::version::shown_version;
use formwork_core::{
    EmbeddedMetadata, Error, FrontMatter, Output, Profile, ProfilePackage, Warning, message,
};

use super::bound_copies;
use super::fill::{self, Context};
use super::learn::learn_styles;
use super::props::text_part;
use super::read_back::Occurrence;
use super::{
    BODY_BOOKMARK, body_range, field_results, heading_break, headings, locate_body, read_back,
    start_heading_ids, toc, toc_break, version_table, xml,
};
use crate::markdown::{
    Lint, formulas, has_manual_number, parse_linted, parse_with_math, refused_diagrams,
    to_file_lines,
};
use crate::math;
use crate::model::{Block, Inline};
use crate::package::{Package, max_attr_value};
use crate::reuse::{Typeset, Written};
use crate::typography::{Typographer, set_hyphenation};
use crate::write::xml::take_replaced;
use crate::write::{
    BOOKMARK_ID, WrittenBody, ensure_styles_part, max_bookmark_id, text_with_math, visit_blocks,
    write_body,
};
use toc_break::TocGap;

/// Version of the [`EmbeddedMetadata`] schema written by this pipeline.
const SCHEMA_VERSION: u32 = 1;

/// A Markdown document parsed once for several outputs (DOCX, theme PDF, web page): its
/// front matter and its body blocks, before any output applies its fields, `first_h1` and
/// typography. [`prepare_markdown`] makes it; [`markdown_to_docx_prepared`] and the theme
/// outputs read it as they would read the Markdown.
///
/// [`prepare_markdown`]: crate::prepare_markdown
/// [`markdown_to_docx_prepared`]: crate::markdown_to_docx_prepared
#[derive(Debug, Clone)]
pub struct PreparedMarkdown<'m> {
    /// The whole document, front matter included.
    markdown: &'m str,
    /// The front matter as written, before explicit values.
    front_matter: FrontMatter,
    /// The front matter warnings.
    head_warnings: Vec<Warning>,
    /// The body, after the front matter.
    source: &'m str,
    /// The body blocks.
    body: ParsedBody,
    /// The options the document reads with: the profile's, its front matter's winning.
    options: Options,
}

/// The blocks of a body, read with or without math (MTH-01), and their warnings, which
/// name their line in the whole document.
#[derive(Debug, Clone)]
struct ParsedBody {
    math: bool,
    blocks: Vec<Block>,
    warnings: Vec<Warning>,
    /// What `check` reads from the same tree, when the document is parsed for it, with
    /// lines in the whole document.
    lint: Option<Lint>,
}

impl ParsedBody {
    /// Parses `source`, the body of `markdown`; `linted` keeps what `check` needs.
    fn parse(markdown: &str, source: &str, math: bool, linted: bool) -> Self {
        let (
            Output {
                value: blocks,
                mut warnings,
            },
            lint,
        ) = if linted {
            let (parsed, lint) = parse_linted(source, math);
            (parsed, Some(lint))
        } else {
            (parse_with_math(source, math), None)
        };
        to_file_lines(&mut warnings, markdown, source);
        let lint = lint.map(|mut lint| {
            to_file_lines(&mut lint.warnings, markdown, source);
            lint
        });
        Self {
            math,
            blocks,
            warnings,
            lint,
        }
    }
}

impl<'m> PreparedMarkdown<'m> {
    /// Parses `markdown` for the variant `package` ([`PreparedMarkdown::with_options`]).
    pub(crate) fn new(markdown: &'m str, package: &ProfilePackage) -> Result<Self, Error> {
        Self::with_options(markdown, &package.profile.options, false)
    }

    /// Parses `markdown` as [`PreparedMarkdown::new`] does, with the profile `options`,
    /// and keeps what [`PreparedMarkdown::check`] reads from the tree.
    pub(crate) fn for_check(markdown: &'m str, options: &Options) -> Result<Self, Error> {
        Self::with_options(markdown, options, true)
    }

    /// Parses `markdown` with the profile `options`: the options of its front matter win
    /// over them, as every output reads them, to say whether the body has math. `linted`
    /// keeps what the lint reads from the tree.
    fn with_options(markdown: &'m str, options: &Options, linted: bool) -> Result<Self, Error> {
        let Output {
            value: (front_matter, source),
            warnings: head_warnings,
        } = front_matter::parse(markdown)?;
        let options = options.with_overrides(&front_matter.formwork);
        Ok(Self {
            body: ParsedBody::parse(markdown, source, math::enabled(&options), linted),
            markdown,
            front_matter,
            head_warnings,
            source,
            options,
        })
    }

    /// Sets `math` and `mermaid` for this conversion, over the document's `formwork:`
    /// options and the profile's; `None` leaves the option as it is (MTH-01, MER-01).
    /// They go into the front matter every output reads, so the metadata of a DOCX records
    /// them and DOCX → MD reads the document as it was made. The body is parsed again when
    /// the math changes.
    pub fn override_options(&mut self, math: Option<bool>, mermaid: Option<bool>) {
        let formwork = &mut self.front_matter.formwork;
        formwork.math = math.or(formwork.math);
        formwork.mermaid = mermaid.or(formwork.mermaid);
        self.options.math = math.or(self.options.math);
        self.options.mermaid = mermaid.or(self.options.mermaid);
        let math = math::enabled(&self.options);
        if self.body.math != math {
            let linted = self.body.lint.is_some();
            self.body = ParsedBody::parse(self.markdown, self.source, math, linted);
        }
    }

    /// The title a conversion uses (HDG-05): the front matter `title`, else the leading
    /// `# Heading` as the `first_h1` option takes it. Explicit values are not applied.
    pub fn title(&self) -> Option<String> {
        let mut front_matter = self.front_matter.clone();
        let mut first: Vec<Block> = self.body.blocks.first().cloned().into_iter().collect();
        first_h1(&mut first, &mut front_matter, self.options.first_h1);
        front_matter.title
    }

    /// The warnings of `formwork check` (see [`check`](crate::check)): the front matter's,
    /// the parse's and the lint's, with lines in the whole file, then the diagrams
    /// `diagrams` refuses. A document not parsed for the check
    /// ([`prepare_markdown_for_check`](crate::prepare_markdown_for_check)) fails with
    /// [`Error::Usage`].
    pub fn check(&self, diagrams: &dyn DiagramRenderer) -> Result<Vec<Warning>, Error> {
        let lint = (self.body.lint.clone())
            .ok_or_else(|| Error::Usage(message::usage_not_prepared_for_check()))?;
        let mut warnings = self.head_warnings.clone();
        warnings.extend(self.body.warnings.iter().cloned());
        warnings.extend(lint.warnings);
        if crate::diagram::enabled(&self.options) {
            let mut refused = refused_diagrams(&self.body.blocks, lint.fences, diagrams);
            to_file_lines(&mut refused, self.markdown, self.source);
            warnings.extend(refused);
        }
        Ok(warnings)
    }

    /// The body as an output with `math` on or off reads it: the parsed one, or a new
    /// parse when the output's options say otherwise.
    fn body(&self, math: bool) -> Cow<'_, ParsedBody> {
        if self.body.math == math {
            Cow::Borrowed(&self.body)
        } else {
            Cow::Owned(ParsedBody::parse(self.markdown, self.source, math, false))
        }
    }
}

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

/// A Markdown document read for an output: what the DOCX and the theme outputs share, so
/// that both read a document the same way.
pub(crate) struct Document<'m> {
    /// The front matter, the explicit values applied and the title taken from a leading
    /// `# H1` (HDG-05).
    pub front_matter: FrontMatter,
    /// The body, after the front matter.
    pub source: &'m str,
    /// The profile the document was read with: the document's options win.
    pub profile: Profile,
    /// The body; the typography is not applied yet (TYP-01).
    pub blocks: Vec<Block>,
    /// The resolved fields, typeset (TYP-04).
    pub fields: Vec<ResolvedField>,
    /// The typography rules of the variant, for the body.
    pub typographer: Option<Typographer>,
    /// How the leading `# Heading` gave the title, if it did (HDG-05).
    pub title_from: Option<TitleFrom>,
    /// The version the document shows: the higher of `version` and the highest `history`
    /// version (FMT-10). The fields show it; `front_matter` keeps `version` as written.
    pub version: Option<String>,
}

/// Reads `markdown` for the variant `package`: the front matter, the profile `profile_for`
/// makes from it, the explicit `values` (which win over the front matter), the body with
/// its formulas (MTH-01), `first_h1` (HDG-05), the version shown (FMT-10), the fields,
/// which must have a value unless `allow_missing`, with their formula warnings (MTH-04),
/// and the typography, applied to the fields. Warnings name their line in `markdown`.
pub(crate) fn read_document<'m>(
    markdown: &'m str,
    package: &ProfilePackage,
    values: &[(String, String)],
    allow_missing: bool,
    profile_for: impl FnOnce(&FrontMatter) -> Profile,
) -> Result<Output<Document<'m>>, Error> {
    let prepared = PreparedMarkdown::new(markdown, package)?;
    read(
        Cow::Owned(prepared),
        package,
        values,
        allow_missing,
        profile_for,
    )
}

/// Reads the document `prepared` holds as [`read_document`] reads its Markdown.
pub(crate) fn read_prepared<'m>(
    prepared: &PreparedMarkdown<'m>,
    package: &ProfilePackage,
    values: &[(String, String)],
    allow_missing: bool,
    profile_for: impl FnOnce(&FrontMatter) -> Profile,
) -> Result<Output<Document<'m>>, Error> {
    read(
        Cow::Borrowed(prepared),
        package,
        values,
        allow_missing,
        profile_for,
    )
}

/// [`read_document`] on a parsed document, taken or copied.
fn read<'m>(
    prepared: Cow<'_, PreparedMarkdown<'m>>,
    package: &ProfilePackage,
    values: &[(String, String)],
    allow_missing: bool,
    profile_for: impl FnOnce(&FrontMatter) -> Profile,
) -> Result<Output<Document<'m>>, Error> {
    let profile = profile_for(&prepared.front_matter);
    let math = math::enabled(&profile.options);
    let source = prepared.source;
    let (mut fm, mut warnings, body) = match prepared {
        Cow::Owned(prepared) if prepared.body.math == math => {
            (prepared.front_matter, prepared.head_warnings, prepared.body)
        }
        prepared => (
            prepared.front_matter.clone(),
            prepared.head_warnings.clone(),
            prepared.body(math).into_owned(),
        ),
    };
    fm.apply_values(&profile, values)?;
    let mut blocks = body.blocks;
    warnings.extend(body.warnings);
    let (title_from, title_formulas) = first_h1(&mut blocks, &mut fm, profile.options.first_h1);
    // The document shows the higher of `version` and the highest history version (FMT-10).
    let (version, differs) = shown_version(&fm);
    if let Some((written, highest)) = differs {
        let shown = format!("{:?}", version.as_deref().unwrap_or_default());
        warnings.push(Warning::new(message::fmt_10_version_differs(
            format!("{written:?}"),
            format!("{highest:?}"),
            shown,
        )));
    }
    let shown = FrontMatter {
        version: version.clone(),
        ..fm.clone()
    };
    let mut resolved =
        front_matter::resolve_fields(&profile, &shown, values, allow_missing, &package.lang)?;
    warnings.extend(resolved.warnings);
    if math {
        warnings.extend(formula_fields(&profile, &resolved.value, &title_formulas));
    }
    let typographer = profile.typography.rules(&package.lang).map(|rules| {
        let made = Typographer::new(rules, &package.lang);
        warnings.extend(made.warnings);
        made.value.keep_code_tags(source)
    });
    if let Some(typographer) = &typographer {
        typeset_fields(typographer, &profile, &fm, &mut resolved.value);
    }
    Ok(Output {
        value: Document {
            front_matter: fm,
            source,
            profile,
            blocks,
            fields: resolved.value,
            typographer,
            title_from,
            version,
        },
        warnings,
    })
}

/// The profile template as every step of a conversion sees it: with a styles part
/// (TPL-15), the styles learned from its samples (TPL-16) and the headings deeper than its
/// numbered chain (HDG-08). The conversion and the layout report share it, so the report
/// sees the styles the output gets.
pub(crate) struct Prepared {
    /// The template package, its styles prepared.
    pub docx: Package,
    /// Name of the main document part.
    pub main: String,
    /// The main document XML of the template.
    pub template: String,
    /// Ids of the `Heading 1` styles `body.start: first-heading` looks for.
    pub h1: Vec<String>,
    /// Byte range of the template body that the generated body replaces.
    pub body: Range<usize>,
    /// Whether `heading 1` starts a numbered heading chain, so the template numbers its
    /// headings (HDG-04, HDG-08).
    pub numbered_headings: bool,
}

impl Prepared {
    /// The main document without the body it replaces: what the output keeps of it.
    pub(crate) fn kept(&self) -> String {
        format!(
            "{}{}",
            &self.template[..self.body.start],
            &self.template[self.body.end..]
        )
    }
}

/// Prepares `template` for a conversion with `profile`, as [`Prepared`] says, with the
/// heading `numbering` rule applied after style learning (LAY-18). `levels` are the heading
/// levels the document uses: those deeper than the numbered chain take its look (HDG-08).
/// The warnings are those of TPL-15, TPL-39, BRK-03, TPL-09 and HDG-08.
pub(crate) fn prepare(
    template: &[u8],
    profile: &Profile,
    numbering: Toggle,
    levels: impl IntoIterator<Item = u8>,
) -> Result<Output<Prepared>, Error> {
    let levels: Vec<u8> = levels.into_iter().collect();
    let mut docx = Package::open(template)?;
    let mut warnings: Vec<Warning> = ensure_styles_part(&mut docx, profile)?
        .into_iter()
        .collect();
    warnings.extend(docx.repair_properties()?);
    let main = docx.main_document()?;
    let template = text_part(&docx, &main)?;
    let h1 = start_heading_ids(&docx, profile)?;
    let located = locate_body(&template, profile.body.start, &h1)?;
    warnings.extend(located.warnings);
    let body = located.value;
    if profile.options.styles_from_samples != Some(false) {
        // Conversion stays silent: `inspect` reports what learning changes (TPL-16).
        learn_styles(&mut docx, &template, &body)?;
    }
    headings::number(&mut docx, profile, numbering, &levels, &mut warnings)?;
    // The template numbers its headings when they form a chain (HDG-04, HDG-08).
    let chain = headings::chain(&docx, profile)?;
    if let Some(chain) = &chain {
        warnings.extend(headings::extend(&mut docx, profile, chain, levels)?);
    }
    Ok(Output {
        value: Prepared {
            docx,
            main,
            template,
            h1,
            body,
            numbered_headings: chain.is_some(),
        },
        warnings,
    })
}

/// Applies the typography to the field values that show as text (TYP-04). A choice only
/// picks an option. A date shaped by its field format and a version keep their form: the
/// dates and numbers rules skip them.
fn typeset_fields(
    typographer: &Typographer,
    profile: &Profile,
    fm: &FrontMatter,
    fields: &mut [ResolvedField],
) {
    for field in fields {
        let Some(config) = profile.fields.get(&field.key) else {
            continue;
        };
        if matches!(field.target, Target::Choice(_)) {
            continue;
        }
        let source = config.source_or(&field.key);
        let shaped = config.format.is_some()
            || source == "version"
            || front_matter::field_date_format(profile, fm, config, source).is_some();
        field.text = typographer.text(&field.text, !shaped);
    }
}

/// The front matter of a conversion as the metadata embeds it (SPEC §6.3): the YAML of
/// `markdown`'s front matter with the resolved values of `fm` patched in, explicit values
/// and a title taken from the first heading included, in the user's layout (FMT-09), so
/// that DOCX → MD gives it back as written. Line endings are LF.
fn embedded_front_matter(markdown: &str, fm: &FrontMatter) -> Result<String, Error> {
    let updated = front_matter::update(markdown, fm)?.value;
    let body = front_matter::parse(&updated)?.value.1.len();
    let head = updated[..updated.len() - body].replace("\r\n", "\n");
    let lines: Vec<&str> = head.split_inclusive('\n').collect();
    let opening = lines
        .iter()
        .position(|line| line.trim_start_matches('\u{feff}').trim() == "---");
    Ok(match opening {
        Some(at) if lines.len() > at + 1 => lines[at + 1..lines.len() - 1].concat(),
        _ => String::new(),
    })
}

/// The title a conversion of `markdown` uses (HDG-05): the front matter `title`, else
/// the leading `# Heading` as `first_h1` takes it. `options` are the profile options; the
/// document's `formwork:` options win over them.
pub(crate) fn document_title(markdown: &str, options: &Options) -> Result<Option<String>, Error> {
    Ok(PreparedMarkdown::with_options(markdown, options, false)?.title())
}

/// Applies `first_h1` to a leading `# Heading` (HDG-05); unset means `title`.
///
/// - `title`: without a front matter title, the heading becomes the title and leaves the
///   body; a heading equal to the title is a duplicate and leaves the body; a different
///   heading stays.
/// - `heading`: the heading stays, and becomes the title when there is none.
/// - `keep`: nothing changes.
///
/// A formula in the heading stays LaTeX in the title, between `$` signs (MTH-04). Returns
/// how the heading gave the title, if it did, and the formulas of that title.
fn first_h1(
    blocks: &mut Vec<Block>,
    fm: &mut FrontMatter,
    option: Option<FirstH1>,
) -> (Option<TitleFrom>, Vec<String>) {
    let Some(Block::Heading { level: 1, content }) = blocks.first() else {
        return (None, Vec::new());
    };
    let mut found = Vec::new();
    let text = text_with_math(content, &mut |latex| {
        found.push(latex.to_owned());
        format!("${latex}$")
    });
    let taken = match option.unwrap_or(FirstH1::Title) {
        FirstH1::Keep => None,
        FirstH1::Heading => fm.title.is_none().then_some(TitleFrom::KeptHeading),
        FirstH1::Title => {
            let redundant = fm
                .title
                .as_deref()
                .is_none_or(|title| title.trim() == text.trim());
            if redundant {
                blocks.remove(0);
            }
            (redundant && fm.title.is_none()).then_some(TitleFrom::Heading)
        }
    };
    if taken.is_none() {
        return (None, Vec::new());
    }
    fm.title = Some(text);
    (taken, found)
}

/// A warning for a title taken from the first heading with `title_formulas` in it, and
/// for each other field whose value shows a formula as LaTeX text, since a field cannot
/// hold a Word equation (MTH-04).
fn formula_fields(
    profile: &Profile,
    fields: &[ResolvedField],
    title_formulas: &[String],
) -> Vec<Warning> {
    let mut warnings: Vec<Warning> = title_formulas
        .first()
        .map(|latex| Warning::new(message::mth_04_title(math::shown(latex))))
        .into_iter()
        .collect();
    for field in fields {
        if matches!(field.target, Target::Choice(_)) {
            continue;
        }
        let source = profile.source_of(&field.key);
        if source == "title" && !title_formulas.is_empty() {
            continue;
        }
        if let Some(latex) = formulas(&field.text).first() {
            warnings.push(Warning::new(message::mth_04_field(
                &field.key,
                math::shown(latex),
            )));
        }
    }
    warnings
}

/// Removes manual numbers such as `1.2` from heading starts, since the template numbers
/// headings itself, with a warning for each (HDG-04). Headings in quotes, alerts, list
/// items and footnotes count too, as the template numbers them all.
fn strip_heading_numbers(blocks: &mut Vec<Block>) -> Vec<Warning> {
    let mut warnings = Vec::new();
    each_block_list(blocks, &mut |list| {
        for block in list {
            if let Block::Heading { content, .. } = block
                && let Some(Inline::Text(text)) = content.first_mut()
                && has_manual_number(text)
            {
                let heading = text
                    .trim_start_matches(|c: char| c.is_ascii_digit() || c == '.')
                    .trim_start()
                    .to_owned();
                let number = text[..text.len() - heading.len()].trim_end();
                warnings.push(Warning::new(message::hdg_04_stripped(number, &heading)));
                *text = heading;
            }
        }
    });
    warnings
}

/// Calls `f` on the top-level blocks, then on each list of blocks nested in them, as
/// [`visit_blocks`] reaches them: list items, quotes, alerts and footnotes.
fn each_block_list(blocks: &mut Vec<Block>, f: &mut impl FnMut(&mut Vec<Block>)) {
    f(blocks);
    for block in blocks {
        match block {
            Block::Heading { content, .. } | Block::Paragraph(content) => each_footnote(content, f),
            Block::List(list) => {
                for item in &mut list.items {
                    each_block_list(&mut item.content, f);
                }
            }
            Block::Quote(content) | Block::Alert { content, .. } => each_block_list(content, f),
            Block::Table(table) => {
                for cell in table
                    .header
                    .iter_mut()
                    .chain(table.rows.iter_mut().flatten())
                {
                    each_footnote(cell, f);
                }
            }
            _ => {}
        }
    }
}

/// [`each_block_list`] on the footnotes of some inlines.
fn each_footnote(inlines: &mut [Inline], f: &mut impl FnMut(&mut Vec<Block>)) {
    for inline in inlines {
        match inline {
            Inline::Footnote(content) => each_block_list(content, f),
            Inline::Emphasis(content)
            | Inline::Strong(content)
            | Inline::Strikethrough(content)
            | Inline::Underline(content)
            | Inline::Subscript(content)
            | Inline::Superscript(content)
            | Inline::Link { content, .. } => each_footnote(content, f),
            _ => {}
        }
    }
}

fn has_toc(document: &str) -> Result<bool, Error> {
    let root = xml::parse(document)?;
    Ok(toc::find(&root, document).is_some())
}

/// The template TOC replaces any body TOC, nested ones included; `toc: true` adds one when
/// neither the template nor the body has one.
fn place_toc(blocks: &mut Vec<Block>, template_toc: bool, wanted: bool) {
    if template_toc {
        each_block_list(blocks, &mut |list| list.retain(|b| *b != Block::Toc));
        return;
    }
    let mut found = false;
    visit_blocks(blocks, &mut |block| found |= *block == Block::Toc);
    if wanted && !found {
        blocks.insert(0, Block::Toc);
    }
}

/// A bookmark id used by no part of the package, footnotes included, nor by the
/// generated body: Word wants bookmark ids unique across the document.
fn next_bookmark_id(docx: &Package, body: &str) -> u32 {
    max_bookmark_id(docx).max(max_attr_value(body, BOOKMARK_ID)) + 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_markdown;
    use crate::write::plain_text;

    /// The title and the number of body blocks after `first_h1`.
    fn after_first_h1(
        markdown: &str,
        title: Option<&str>,
        option: Option<FirstH1>,
    ) -> (Option<String>, usize) {
        let mut blocks = parse_markdown(markdown).value;
        let mut fm = FrontMatter {
            title: title.map(Into::into),
            ..FrontMatter::default()
        };
        first_h1(&mut blocks, &mut fm, option);
        (fm.title, blocks.len())
    }

    #[test]
    fn hdg_05_title_takes_the_heading_out_only_when_redundant() {
        let doc = "# My *title*\n\nText\n";
        for option in [None, Some(FirstH1::Title)] {
            // No title: the heading becomes the title.
            assert_eq!(
                after_first_h1(doc, None, option),
                (Some("My title".into()), 1)
            );
            // The same text: a duplicate, removed.
            assert_eq!(
                after_first_h1(doc, Some("My title"), option),
                (Some("My title".into()), 1)
            );
            // A different heading stays in the body.
            assert_eq!(
                after_first_h1(doc, Some("Other"), option),
                (Some("Other".into()), 2)
            );
        }
        // Only a leading level-1 heading counts.
        assert_eq!(after_first_h1("Text\n\n# H\n", None, None), (None, 2));
        assert_eq!(after_first_h1("## H\n", None, None), (None, 1));
    }

    #[test]
    fn hdg_05_heading_keeps_the_heading_and_keep_changes_nothing() {
        let doc = "# Heading\n\nText\n";
        let heading = Some(FirstH1::Heading);
        assert_eq!(
            after_first_h1(doc, None, heading),
            (Some("Heading".into()), 2)
        );
        assert_eq!(
            after_first_h1(doc, Some("Heading"), heading),
            (Some("Heading".into()), 2)
        );
        assert_eq!(after_first_h1(doc, None, Some(FirstH1::Keep)), (None, 2));
        assert_eq!(
            after_first_h1(doc, Some("Heading"), Some(FirstH1::Keep)),
            (Some("Heading".into()), 2)
        );
    }

    #[test]
    fn hdg_04_manual_heading_numbers_are_stripped() {
        let mut blocks = parse_markdown("## 1.2 Scope\n\n# 2024 plan\n\n## 1.2.\n").value;
        let warnings = strip_heading_numbers(&mut blocks);
        assert_eq!(warnings.len(), 1);
        assert_eq!(
            warnings[0].message,
            "The manual number `1.2` is removed from the heading `Scope`; the template numbers headings itself"
        );
        let texts: Vec<String> = blocks
            .iter()
            .map(|b| match b {
                Block::Heading { content, .. } => plain_text(content),
                _ => String::new(),
            })
            .collect();
        assert_eq!(texts, ["Scope", "2024 plan", "1.2."]);
    }

    #[test]
    fn body_toc_yields_to_the_template_toc() {
        let mut blocks = vec![Block::Toc, Block::PageBreak];
        place_toc(&mut blocks, true, true);
        assert_eq!(blocks, [Block::PageBreak]);
        place_toc(&mut blocks, false, true);
        assert_eq!(blocks, [Block::Toc, Block::PageBreak]);
    }
}
