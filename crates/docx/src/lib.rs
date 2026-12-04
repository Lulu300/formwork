//! Markdown ⇄ DOCX conversion: template injection, DOCX reading and
//! canonical Markdown output. See SPEC.md §7, §8 and docs/PITFALLS.md.

use std::ops::Range;
use std::path::{Path, PathBuf};

use formwork_core::diagram::DiagramRenderer;
use formwork_core::layout::LayoutReport;
use formwork_core::profile::{BodyStart, Target};
use formwork_core::typography::TypographyRules;
use formwork_core::{EmbeddedMetadata, Error, Output, Profile, ProfilePackage, Warning};

pub use crate::emit::emit as emit_markdown;
pub use crate::markdown::{check, parse as parse_markdown};
pub use crate::read::Review;
pub use crate::template::places::{MatchedTarget, Place, PlaceKind, PlacePart};
// Public for the default profile generator test, which compares the generated styles.
pub use crate::write::default_styles;

pub(crate) mod diagram;
pub(crate) mod emit;
pub(crate) mod html_table;
pub(crate) mod markdown;
pub(crate) mod math;
pub mod model;
pub(crate) mod package;
pub(crate) mod read;
pub(crate) mod reuse;
pub(crate) mod template;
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
    template::convert::markdown_to_docx(
        markdown,
        base_dir,
        profile,
        values,
        allow_missing,
        lang,
        diagrams,
        std::time::SystemTime::now(),
    )
}

/// Converts a DOCX to Markdown and images (SPEC §8, `formwork convert`).
///
/// `markdown_path` is where the caller will write the Markdown: it gives the image
/// folder and `<name>_assets/`. Existing files there are read, never written. The
/// Markdown has the line endings of the embedded source, else LF (ENC-02).
pub fn docx_to_markdown(
    docx: &[u8],
    profile: &Profile,
    markdown_path: &Path,
) -> Result<Output<MarkdownFiles>, Error> {
    let package = package::Package::open(docx)?;
    let metadata = package.metadata()?;
    // Options in the embedded front matter win over the profile, as when writing.
    let front_matter = metadata
        .as_ref()
        .filter(|m| !m.front_matter.trim().is_empty())
        .map(|m| format!("---\n{}\n---\n", m.front_matter.trim_end()));
    let parsed = front_matter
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
    let (body, range) = read_body(&package, profile, metadata.as_ref(), &mut placer)?;
    let Output {
        value: emitted,
        mut warnings,
    } = reuse::emit_body(body, metadata.as_ref(), math::enabled(&profile.options));

    let mut markdown = String::new();
    if let Some(parsed) = parsed {
        warnings.extend(parsed.warnings);
        let mut front_matter = parsed.value.0;
        // Field values edited in Word win (WRD-11).
        if let Some(metadata) = &metadata {
            warnings.extend(template::read_back::read_back(
                &package,
                &metadata.fields,
                range,
                &mut front_matter,
                profile,
            )?);
        }
        markdown = front_matter.render();
    }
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
            review: read::read_review(&package)?,
        },
        warnings,
    })
}

/// Reads the body blocks of a DOCX, between the body bounds of the profile (SPEC §8).
/// Also gives the byte range of the body in the main document part.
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
    let body = read::read_body(package, &document[range.clone()], profile, metadata, placer)?;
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
/// Returns `None` for a DOCX without the part (plain mode, WRD-09).
pub fn read_metadata(docx: &[u8]) -> Result<Option<EmbeddedMetadata>, Error> {
    package::Package::open(docx)?.metadata()
}

/// Detects the fields, version table and body start of a template (SPEC §10, `formwork inspect`).
///
/// Returns the proposed mapping as a profile whose `id`, `name` and `template`
/// are empty, for the caller to fill.
pub fn inspect(template: &[u8]) -> Result<Output<Profile>, Error> {
    template::inspect::inspect(template)
}

/// What `template` already does for each layout rule of `profile`, as a conversion sees
/// it: after style learning (TPL-16) and heading extension (HDG-08), with where it says so
/// and the paragraphs outside the body that a heading rule reaches too (SPEC §10, LAY-02).
pub fn template_layout(template: &[u8], profile: &Profile) -> Result<LayoutReport, Error> {
    template::layout_report::template_layout(template, profile)
}

/// Every place of a template that a field can target: content controls, displayed
/// properties, checkbox groups, placeholders and short fixed texts of the cover, headers
/// and footers, with their label and whether `inspect` proposes them (SPEC §10, D10).
pub fn template_places(template: &[u8]) -> Result<Vec<Place>, Error> {
    template::places::template_places(template)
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
