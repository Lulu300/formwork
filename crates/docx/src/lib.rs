//! Markdown ⇄ DOCX conversion: template injection, DOCX reading and
//! canonical Markdown output. See SPEC §7, §8 (`docs/spec/`) and docs/pitfalls/.
//!
//! Public library API: `formwork-core`, `formwork-docx`, `formwork-ops` and `formwork-pdf`
//! are the crates a library calls. Changes to them are listed under "Library API" in
//! `CHANGELOG.md`.

use std::ops::Range;
use std::path::{Path, PathBuf};

use formwork_core::diagram::DiagramRenderer;
use formwork_core::layout::LayoutReport;
use formwork_core::metadata::TitleFrom;
use formwork_core::profile::{BodyStart, Options, Target};
use formwork_core::template_text::{TemplateText, TextEdit};
use formwork_core::typography::TypographyRules;
use formwork_core::{
    EmbeddedMetadata, Error, FrontMatter, Output, Profile, ProfilePackage, Warning, message,
};

pub use crate::emit::emit as emit_markdown;
pub use crate::markdown::{check, link_scheme, parse as parse_markdown};
pub use crate::read::Review;
pub use crate::template::bake::{
    BakeChange, BakeReport, Baked, KeptReason, KeptRule, LayoutKey, StyleLanguage, StyleProperty,
};
pub use crate::template::convert::PreparedMarkdown;
pub use crate::template::link::{LinkBlock, PropertyLink};
pub use crate::template::mark::{Marked, mark, remark, unmark};
pub use crate::template::places::{MatchedTarget, Place, PlaceKind, PlacePart};
pub use crate::template::texts::{EditedTemplate, RenamedPlace};
// Public for the default profile generator test, which compares the generated styles and
// numbering.
pub use crate::write::{default_heading_list, default_styles};

/// Releases heavy lazily-loaded conversion caches (`syntect` syntax tables and the system
/// font index) so long-lived hosts such as the desktop app return that memory when idle.
/// Any conversion still running holds its own `Arc` until finished.
pub fn release_caches() {
    write::code::release_syntaxes();
    write::image::release_fonts();
}

pub(crate) mod diagram;
pub(crate) mod emit;
pub(crate) mod html_table;
#[cfg(test)]
mod linear_time;
pub(crate) mod markdown;
pub(crate) mod math;
pub mod model;
pub(crate) mod package;
pub(crate) mod read;
pub(crate) mod reuse;
pub(crate) mod template;
pub mod theme;
pub(crate) mod typography;
pub(crate) mod write;

/// The files produced by a DOCX → MD conversion. The caller writes them.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkdownFiles {
    /// The Markdown document, front matter included.
    pub markdown: String,
    /// Images to write, excluding identical files and unchanged originals already on disk (SPEC §9).
    pub images: Vec<ImageFile>,
    /// The comments and tracked changes of the DOCX, for `<name>.review.md` (SPEC §6.4).
    /// `None` when it has neither.
    pub review: Option<Review>,
}

/// An image extracted from a DOCX.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageFile {
    /// Path relative to the Markdown file's folder, as referenced in the Markdown.
    pub path: PathBuf,
    /// Image bytes.
    pub data: Vec<u8>,
}

/// Converts Markdown to a DOCX built on the profile template (SPEC §7, `formwork convert`).
///
/// `base_dir` resolves relative image paths (SPEC §9). `values` are explicit field
/// values (`--set`, app form, MCP argument) that win over the front matter. `lang` is
/// the language asked for the conversion (`--lang`, MCP `lang`), the proofing language
/// when the front matter has no `lang` (TPL-14). `diagrams` draws the Mermaid diagrams,
/// in one call for the whole document; a diagram it refuses stays a code block, with a
/// warning (MER-01, MER-02). Returns the DOCX bytes.
pub fn markdown_to_docx(
    markdown: &str,
    base_dir: &Path,
    profile: &ProfilePackage,
    values: &[(String, String)],
    allow_missing: bool,
    lang: Option<&str>,
    diagrams: &dyn DiagramRenderer,
) -> Result<Output<Vec<u8>>, Error> {
    let prepared = prepare_markdown(markdown, profile)?;
    markdown_to_docx_prepared(
        &prepared,
        base_dir,
        profile,
        values,
        allow_missing,
        lang,
        diagrams,
    )
}

/// Parses `markdown` once for the outputs of the variant `profile` (DOCX, theme PDF, web
/// page): its front matter and its body. Each output then reads it as it would read the
/// Markdown, e.g. [`markdown_to_docx_prepared`].
pub fn prepare_markdown<'m>(
    markdown: &'m str,
    profile: &ProfilePackage,
) -> Result<PreparedMarkdown<'m>, Error> {
    PreparedMarkdown::new(markdown, profile)
}

/// [`prepare_markdown`], keeping also what [`PreparedMarkdown::check`] needs: the lint
/// then reads the tree of the conversion instead of parsing the Markdown again.
pub fn prepare_markdown_for_check<'m>(
    markdown: &'m str,
    profile: &ProfilePackage,
) -> Result<PreparedMarkdown<'m>, Error> {
    PreparedMarkdown::for_check(markdown, &profile.profile.options)
}

/// [`markdown_to_docx`] on a document [`prepare_markdown`] parsed, with the same variant
/// `profile`: the result is the same, without parsing the Markdown again.
pub fn markdown_to_docx_prepared(
    prepared: &PreparedMarkdown,
    base_dir: &Path,
    profile: &ProfilePackage,
    values: &[(String, String)],
    allow_missing: bool,
    lang: Option<&str>,
    diagrams: &dyn DiagramRenderer,
) -> Result<Output<Vec<u8>>, Error> {
    template::convert::markdown_to_docx(
        prepared,
        base_dir,
        profile,
        values,
        allow_missing,
        lang,
        diagrams,
        std::time::SystemTime::now(),
        true,
    )
}

/// The warnings [`markdown_to_docx_prepared`] gives, without making the DOCX file: for a
/// check, which throws the document away.
pub fn markdown_to_docx_warnings(
    prepared: &PreparedMarkdown,
    base_dir: &Path,
    profile: &ProfilePackage,
    values: &[(String, String)],
    allow_missing: bool,
    lang: Option<&str>,
    diagrams: &dyn DiagramRenderer,
) -> Result<Vec<Warning>, Error> {
    let converted = template::convert::markdown_to_docx(
        prepared,
        base_dir,
        profile,
        values,
        allow_missing,
        lang,
        diagrams,
        std::time::SystemTime::now(),
        false,
    )?;
    Ok(converted.warnings)
}

/// A DOCX unpacked once, for the steps that each need it, such as reading its metadata to
/// pick the profile, then converting it ([`docx_to_markdown_opened`]).
#[derive(Debug, Clone)]
pub struct OpenedDocx {
    /// The file, its bound copies in sync (TPL-38).
    package: package::Package,
    /// The TPL-38 warnings of the sync, which the conversion gives.
    synced: Vec<Warning>,
}

impl OpenedDocx {
    /// Unpacks a `.docx` or `.docm` file. A legacy `.doc` file fails with
    /// [`Error::Unsupported`] (WRD-10). Bound content controls whose copies and store
    /// disagree get the edited value, in memory only (TPL-38).
    pub fn open(docx: &[u8]) -> Result<Self, Error> {
        let mut package = package::Package::open(docx)?;
        // So that a SharePoint store reads; nothing is written, so it does not warn.
        package.repair_properties()?;
        let synced = template::bound_copies::sync(&mut package)?.warnings;
        Ok(Self { package, synced })
    }

    /// The embedded metadata, as [`read_metadata`] reads it.
    pub fn metadata(&self) -> Result<Option<EmbeddedMetadata>, Error> {
        self.package.metadata()
    }

    /// The bytes of a part, e.g. `docProps/core.xml`; `None` when it does not exist.
    pub fn part(&self, name: &str) -> Option<&[u8]> {
        self.package.part(name)
    }
}

/// The copy of `docx` to hand a PDF engine (SPEC §11), when it needs one: its SharePoint
/// properties part wrapped back in its root (TPL-39) and its bound content controls in
/// sync with their stores (TPL-38). `None` when the file needs neither and is exported
/// as it is. The file itself is never changed.
pub fn pdf_copy(docx: &[u8]) -> Result<Output<Option<Vec<u8>>>, Error> {
    let Output { value, warnings } = PdfCopy::open(docx)?;
    Ok(Output {
        value: value.into_copy()?,
        warnings,
    })
}

/// A DOCX opened once to make the copy a PDF engine gets (SPEC §11): the repairs of
/// [`pdf_copy`], then the changes of [`libreoffice_copy`] or [`onlyoffice_copy`] for that
/// engine, saved once ([`PdfCopy::into_copy`]). The file itself is never changed.
#[derive(Debug)]
pub struct PdfCopy {
    /// The file, as changed so far.
    package: package::Package,
    /// Whether a change was made, so that the copy differs from the file.
    changed: bool,
}

impl PdfCopy {
    /// Opens `docx` with its SharePoint properties part wrapped back in its root (TPL-39)
    /// and its bound content controls in sync with their stores (TPL-38), with the
    /// warnings of both.
    pub fn open(docx: &[u8]) -> Result<Output<Self>, Error> {
        let mut package = package::Package::open(docx)?;
        let mut warnings: Vec<Warning> = package.repair_properties()?.into_iter().collect();
        let repaired = !warnings.is_empty();
        let synced = template::bound_copies::sync(&mut package)?;
        warnings.extend(synced.warnings);
        Ok(Output {
            value: Self {
                package,
                changed: repaired || synced.value,
            },
            warnings,
        })
    }

    /// Makes the copy LibreOffice gets, as [`libreoffice_copy`] does, and returns its
    /// FLD-04 warnings.
    pub fn for_libreoffice(&mut self) -> Result<Vec<Warning>, Error> {
        self.change(template::field_results::flatten_for_libreoffice)
    }

    /// Makes the copy ONLYOFFICE gets, as [`onlyoffice_copy`] does, and returns its FLD-04
    /// warnings.
    pub fn for_onlyoffice(&mut self) -> Result<Vec<Warning>, Error> {
        self.change(template::field_results::store_results)
    }

    /// The bytes of the copy; `None` when nothing changed and the file is exported as it is.
    pub fn into_copy(self) -> Result<Option<Vec<u8>>, Error> {
        self.changed.then(|| self.package.save()).transpose()
    }

    /// Applies `change` and returns its warnings.
    fn change(
        &mut self,
        change: impl FnOnce(&mut package::Package) -> Result<Output<bool>, Error>,
    ) -> Result<Vec<Warning>, Error> {
        let changed = change(&mut self.package)?;
        self.changed |= changed.value;
        Ok(changed.warnings)
    }
}

/// The copy of `docx` to hand LibreOffice for a PDF (SPEC §11, FLD-04): each field
/// LibreOffice shows wrong, an `IF` whose condition holds another field or a
/// character-style `STYLEREF`, becomes the result Formwork works out for it, as plain text.
/// `None` when no field changes. The file itself is never changed. Warns FLD-04 for such
/// an `IF` Formwork cannot work out.
pub fn libreoffice_copy(docx: &[u8]) -> Result<Output<Option<Vec<u8>>>, Error> {
    changed_copy(docx, PdfCopy::for_libreoffice)
}

/// The copy of `docx` to hand ONLYOFFICE for a PDF (SPEC §11, FLD-04): its converter
/// computes no field, so the copy stores the result of each field Formwork can work out.
/// `None` when every stored result is already right, as in a DOCX Formwork made from
/// Markdown. The file itself is never changed. Warns FLD-04 for each field code Formwork
/// cannot work out.
pub fn onlyoffice_copy(docx: &[u8]) -> Result<Output<Option<Vec<u8>>>, Error> {
    changed_copy(docx, PdfCopy::for_onlyoffice)
}

/// The copy of `docx` that `change` makes, with its warnings; `None` when it changes
/// nothing.
fn changed_copy(
    docx: &[u8],
    change: impl FnOnce(&mut PdfCopy) -> Result<Vec<Warning>, Error>,
) -> Result<Output<Option<Vec<u8>>>, Error> {
    let mut copy = PdfCopy {
        package: package::Package::open(docx)?,
        changed: false,
    };
    let warnings = change(&mut copy)?;
    Ok(Output {
        value: copy.into_copy()?,
        warnings,
    })
}

/// The TPL-39 warning of `template` when its SharePoint properties part lost its root, as
/// an ONLYOFFICE save leaves it; `None` otherwise. Each document made from it gets the
/// part repaired.
pub fn broken_properties_warning(template: &[u8]) -> Result<Option<Warning>, Error> {
    let broken = package::Package::open(template)?.broken_properties()?;
    let names: Vec<&str> = broken.iter().map(|(name, _)| name.as_str()).collect();
    Ok((!names.is_empty()).then(|| Warning::new(message::tpl_39_broken(names.join(", ")))))
}

/// `template` with its broken SharePoint properties part wrapped back in its root, as each
/// document made from it gets it (TPL-39); every other part is as it was. `None` when no
/// part is broken.
pub fn repaired_properties(template: &[u8]) -> Result<Option<Vec<u8>>, Error> {
    let mut package = package::Package::open(template)?;
    package
        .repair_properties()?
        .map(|_| package.save())
        .transpose()
}

/// Converts a DOCX to Markdown and images (SPEC §8, `formwork convert`).
///
/// `markdown_path` is where the caller will write the Markdown: it gives the image
/// folder and `<name>_assets/`. Existing files there are read, never written. The
/// Markdown has the line endings of the embedded source, else LF (ENC-02). The front
/// matter keeps the layout it was embedded with, values edited in Word patched in
/// (FMT-09, WRD-11), and a title the leading heading gave goes back there (HDG-05).
pub fn docx_to_markdown(
    docx: &[u8],
    profile: &Profile,
    markdown_path: &Path,
) -> Result<Output<MarkdownFiles>, Error> {
    docx_to_markdown_opened(&OpenedDocx::open(docx)?, profile, markdown_path)
}

/// [`docx_to_markdown`] on a DOCX [`OpenedDocx::open`] unpacked.
pub fn docx_to_markdown_opened(
    docx: &OpenedDocx,
    profile: &Profile,
    markdown_path: &Path,
) -> Result<Output<MarkdownFiles>, Error> {
    let package = &docx.package;
    let metadata = package.metadata()?;
    // Options in the embedded front matter win over the profile, as when writing.
    let head = metadata
        .as_ref()
        .filter(|m| !m.front_matter.trim().is_empty())
        .map(|m| embedded_head(&m.front_matter));
    let parsed = head
        .as_deref()
        .map(formwork_core::front_matter::parse)
        .transpose()?;
    let profile = &Profile {
        options: match &parsed {
            Some(parsed) => profile.options.with_overrides(&parsed.value.0.formwork),
            None => profile.options.clone(),
        },
        ..profile.clone()
    };
    let manifest = metadata
        .as_ref()
        .map_or_else(Vec::new, |m| m.images.clone());
    let mut placer = read::ImagePlacer::new(markdown_path, manifest);
    let (mut body, range) = read_body(package, profile, metadata.as_ref(), &mut placer)?;

    let mut warnings = docx.synced.clone();
    let mut markdown = String::new();
    if let (Some(parsed), Some(head), Some(metadata)) = (parsed, &head, &metadata) {
        warnings.extend(parsed.warnings);
        let mut front_matter = parsed.value.0;
        let embedded_title = front_matter.title.clone();
        // Field values and version table rows edited in Word win (WRD-11).
        warnings.extend(template::read_back::read_back(
            package,
            metadata,
            range.clone(),
            &mut front_matter,
            profile,
        )?);
        match metadata.title_from {
            Some(TitleFrom::Heading) => {
                body.value.splice(
                    0..0,
                    front_matter
                        .title
                        .take()
                        .as_deref()
                        .map(reuse::title_heading),
                );
            }
            // The heading still holds the title, unless it was changed on the cover.
            Some(TitleFrom::KeptHeading) if front_matter.title == embedded_title => {
                front_matter.title = None;
            }
            _ => {}
        }
        if front_matter != FrontMatter::default() {
            let updated = formwork_core::front_matter::update(head, &front_matter)?;
            warnings.extend(updated.warnings);
            markdown = updated.value;
        }
    } else if metadata.is_none()
        && let Some(title) = template::read_back::plain_title(package, profile, range)?
    {
        // Plain mode: the title goes to the top of the body, unless a heading there
        // already shows it (WRD-09, HDG-05).
        let shown = match body.value.first() {
            Some(model::Block::Heading { level: 1, content }) => {
                write::plain_text(content).trim() == title
            }
            _ => false,
        };
        if !shown {
            body.value.insert(0, reuse::title_heading(&title));
        }
    }
    let Output {
        value: emitted,
        warnings: body_warnings,
    } = reuse::emit_body(body, metadata.as_ref(), math::enabled(&profile.options));
    warnings.splice(0..0, body_warnings);

    if !markdown.is_empty() && !emitted.is_empty() {
        markdown.push('\n');
    }
    markdown.push_str(&emitted);
    // The Markdown comes back with the line endings of its source (ENC-02).
    let eol = metadata.as_ref().map_or("\n", |m| {
        formwork_core::front_matter::line_ending(&m.source)
    });
    if eol != "\n" {
        markdown = markdown.replace("\r\n", "\n").replace('\n', eol);
    }
    Ok(Output {
        value: MarkdownFiles {
            markdown,
            images: placer.into_files(),
            review: read::read_review(package)?,
        },
        warnings,
    })
}

/// The embedded front matter YAML between its `---` delimiters, as a document head.
fn embedded_head(yaml: &str) -> String {
    let newline = if yaml.ends_with('\n') { "" } else { "\n" };
    format!("---\n{yaml}{newline}---\n")
}

/// The title a conversion of `markdown` with the profile `options` uses (HDG-05): the
/// front matter `title`, else the leading `# Heading` as the `first_h1` option takes it.
/// The app's form shows it, so that the title field holds what the document will show.
pub fn document_title(markdown: &str, options: &Options) -> Result<Option<String>, Error> {
    template::convert::document_title(markdown, options)
}

/// Reads the body blocks of a DOCX, between the body bounds of the profile (SPEC §8).
/// Also gives the byte range of the body in the main document part. The body is read at
/// the range found here, so the main document is not searched for it a second time.
pub(crate) fn read_body(
    package: &package::Package,
    profile: &Profile,
    metadata: Option<&EmbeddedMetadata>,
    placer: &mut read::ImagePlacer,
) -> Result<(Output<Vec<model::Block>>, Range<usize>), Error> {
    let part = package.main_document()?;
    let document = package
        .part_str(&part)
        .ok_or_else(|| Error::Docx(format!("{part} is missing")))?;
    let h1 = template::start_heading_ids(package, profile)?;
    let Output {
        value: range,
        mut warnings,
    } = template::read_range(document, profile.body.start, &h1)?;
    let body = read::read_body_at(package, document, range.clone(), profile, metadata, placer)?;
    warnings.extend(body.warnings);
    let blocks = Output {
        value: body.value,
        warnings,
    };
    Ok((blocks, range))
}

/// Gives a template without a styles part one made of the Formwork defaults, for the
/// profile styles `profile` names, with a TPL-15 warning. A template with styles is returned
/// as it is.
pub fn add_missing_styles(template: &[u8], profile: &Profile) -> Result<Output<Vec<u8>>, Error> {
    let mut package = package::Package::open(template)?;
    let warning = write::ensure_styles_part(&mut package, profile)?;
    Ok(Output {
        value: match warning {
            Some(_) => package.save()?,
            None => template.to_vec(),
        },
        warnings: warning.into_iter().collect(),
    })
}

/// The TPL-21 warning of a `template` that lacks where the `body.start` of `profile` puts
/// the body (a table of contents, a marker, a `Heading 1` paragraph), so that a conversion
/// with it would fail; `None` when it has it. `lang` names the variant in the warning.
pub fn missing_body_start(
    template: &[u8],
    profile: &Profile,
    lang: &str,
) -> Result<Option<Warning>, Error> {
    template::missing_start_warning(template, profile, lang)
}

/// `error` naming the language `lang` of the variant when it is the error of a template
/// that lacks where `start` puts the body (TPL-21); any other error is returned as is.
pub fn with_body_start_lang(error: Error, start: BodyStart, lang: &str) -> Error {
    match error {
        Error::Usage(text) if text.key().starts_with("usage.body-start-") => {
            template::missing_start(start, Some(lang))
        }
        other => other,
    }
}

/// Reads the embedded metadata part, e.g. to pick the profile by id (SPEC §6.3).
///
/// Returns `None` for a DOCX without the part (plain mode, WRD-09). Only the parts that
/// lead to the metadata are unpacked, never the pictures or the body.
pub fn read_metadata(docx: &[u8]) -> Result<Option<EmbeddedMetadata>, Error> {
    package::read_metadata(docx)
}

/// Detects the fields, version table and body start of a template (SPEC §10, `formwork inspect`).
///
/// Returns the proposed mapping as a profile whose `id`, `name` and `template`
/// are empty, for the caller to fill.
pub fn inspect(template: &[u8]) -> Result<Output<Profile>, Error> {
    template::inspect::inspect(template)
}

/// Gives a new profile with the Word template `template` one optional field per standard
/// document property that no field targets yet, and gives each `prop:` field without a
/// default the value the template sets for its property (SPEC §6.1, "Property fields").
pub fn add_property_fields(profile: &mut Profile, template: &[u8]) -> Result<(), Error> {
    template::inspect::add_property_fields(profile, template)
}

/// Whether each document property of `names` can be linked to the places that show it
/// with `profile` in `template`, the template of its variant, and whether the profile
/// links it, with the TPL-40 reason when it cannot be (SPEC §6.1, "Linked properties").
pub fn property_links(
    template: &[u8],
    profile: &Profile,
    names: &[String],
) -> Result<Vec<PropertyLink>, Error> {
    template::link::link_states(template, profile, names)
}

/// What `template` already does for each layout rule of `profile`, as a conversion sees
/// it: after style learning (TPL-16) and heading extension (HDG-08), with where it says so
/// and the paragraphs outside the body that a heading rule reaches too (SPEC §10, LAY-02).
pub fn template_layout(template: &[u8], profile: &Profile) -> Result<LayoutReport, Error> {
    template::layout_report::template_layout(template, profile)
}

/// The TPL-14 warning naming the styles of `template` that a conversion of `profile`, the
/// variant `lang`, leaves in another proofing language (an English heading style in a
/// French template), with the option that aligns them (`align_proofing`); `None` when
/// every style agrees, or the profile sets the option. Code styles and styles that are
/// not proofed never count.
pub fn proofing_warning(
    template: &[u8],
    profile: &Profile,
    lang: &str,
) -> Result<Option<Warning>, Error> {
    template::props::proofing_warning(template, profile, lang)
}

/// The TPL-30 warning naming the content controls of `template` whose data binding uses
/// a prefix it does not declare, which LibreOffice before 24.2 cannot open, with those
/// prefixes; `None` when there are none. The bindings are never changed.
pub fn binding_warning(template: &[u8]) -> Result<Option<Warning>, Error> {
    template::binding::undeclared_prefixes(template)
}

/// Bakes the layout rules of `profile`, a variant in the language `lang`, that a template
/// can carry into `template` (L5, SPEC §10): heading page breaks, keep with next and widow
/// control into its styles, the TOC depth into its TOC, the page numbers into its footers,
/// the table width, split rows, cell padding and borders into its table style (LAY-09).
/// The rules the baked template already follows leave the variant (`BakeReport::layout`
/// and `page_numbers`); those it cannot make redundant stay, with their reason.
/// The styles whose proofing language is not `lang`'s are listed; those named in `align`
/// take it (V4-D4, LAY-10).
pub fn bake_template(
    template: &[u8],
    profile: &Profile,
    lang: &str,
    align: &[String],
) -> Result<Output<Baked>, Error> {
    template::bake::bake(template, profile, lang, align)
}

/// Every place of a template that a field can target: content controls, displayed
/// properties, checkbox groups, placeholders and short fixed texts of the cover, headers
/// and footers, with their label and whether `inspect` proposes them (SPEC §10, D10).
pub fn template_places(template: &[u8]) -> Result<Vec<Place>, Error> {
    template::places::template_places(template)
}

/// The fixed texts of `template`, the Word template of the variant `profile`: the lines of
/// its cover, TOC title, version table header, headers and footers that no field fills,
/// with every field place, Word field, control, checkbox, picture and note as a `{…}`
/// token (SPEC §10, TPL-31 to TPL-34). Each has its text in `original`, the file as the
/// user gave it (§6.1), or in `template` when there is none.
pub fn template_texts(
    template: &[u8],
    original: Option<&[u8]>,
    profile: &Profile,
) -> Result<Vec<TemplateText>, Error> {
    template::texts::list(template, original, profile)
}

/// `template`, the Word template of the variant `profile`, with the fixed texts `edits`
/// gives by id (SPEC §10): between two tokens, the new text replaces the runs of the old
/// one in the look of the first (TPL-31); fields, controls, marks, bookmarks and pictures
/// stay, and so does the copy of a text box that older readers show when it holds the
/// same text (TPL-33). An edited paragraph's tracked changes are accepted (TPL-34). An
/// unknown id, a text that does not keep the tokens of its line in order (TPL-32), or one
/// that holds the text of a `text:` target, fails with [`Error::Usage`] and writes
/// nothing. The result names the places of the profile the new texts rename (TPL-35).
pub fn edit_template_texts(
    template: &[u8],
    profile: &Profile,
    edits: &[TextEdit],
) -> Result<Output<EditedTemplate>, Error> {
    template::texts::edit(template, profile, edits)
}

/// A paragraph of body text as the typography `rules` of a variant in the language `lang`
/// write it (SPEC §7.1), e.g. the sample sentence the app shows. A date format that cannot
/// be written in `lang` leaves dates as they are, with its FMT-07 warning.
pub fn typeset(rules: TypographyRules, lang: &str, text: &str) -> Output<String> {
    let made = typography::Typographer::new(rules, lang);
    Output {
        value: made.value.text(text, true),
        warnings: made.warnings,
    }
}

/// Where each target of the `old` template is in the `new` one, `None` when the new
/// template lacks it; a `text:…#n` whose occurrence moved is found by its surrounding text
/// (SPEC §10, TPL-20). A `text:` or `choice:` target the new template lacks is found at
/// the same position when the new template is the same document with other texts, such as
/// a translation (TPL-22). `filled` are the targets a conversion fills, those of the
/// enabled fields: a text found only inside a longer one of their texts is lost, as in
/// filling.
pub fn match_targets(
    old: &[u8],
    new: &[u8],
    targets: &[Target],
    filled: &[Target],
) -> Result<Vec<Option<MatchedTarget>>, Error> {
    template::places::match_targets(old, new, targets, filled)
}
