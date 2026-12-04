//! The MD → DOCX pipeline: front matter, body, template filling and metadata (SPEC §7).

use std::ops::Range;
use std::path::Path;
use std::time::SystemTime;

use formwork_core::diagram::DiagramRenderer;
use formwork_core::front_matter::{self, ResolvedField};
use formwork_core::metadata::{ProfileRef, TitleFrom};
use formwork_core::profile::{FirstH1, Options, Target};
use formwork_core::version::shown_version;
use formwork_core::{
    EmbeddedMetadata, Error, FrontMatter, Output, Profile, ProfilePackage, Warning, message,
};

use super::fill::{self, Context};
use super::learn::learn_styles;
use super::props::text_part;
use super::{
    BODY_BOOKMARK, body_range, headings, locate_body, read_back, start_heading_ids, toc, toc_break,
    version_table, xml,
};
use crate::markdown::{formulas, has_manual_number, parse_with_math, to_file_lines};
use crate::math;
use crate::model::{Block, Inline};
use crate::package::{Package, max_attr_value};
use crate::typography::{Typographer, set_hyphenation};
use crate::write::xml::take_replaced;
use crate::write::{
    BOOKMARK_ID, ensure_styles_part, max_bookmark_id, text_with_math, visit_blocks, write_body,
};
use toc_break::TocGap;

/// Version of the [`EmbeddedMetadata`] schema written by this pipeline.
const SCHEMA_VERSION: u32 = 1;

/// Converts Markdown to a DOCX built on the profile template, at time `now` (TPL-12).
/// `lang` is the language asked for the conversion (TPL-14). `diagrams` draws the Mermaid
/// diagrams (MER-01).
#[allow(
    clippy::too_many_arguments,
    reason = "the arguments of the public `markdown_to_docx`, and the time"
)]
pub(crate) fn markdown_to_docx(
    markdown: &str,
    base_dir: &Path,
    package: &ProfilePackage,
    values: &[(String, String)],
    allow_missing: bool,
    lang: Option<&str>,
    diagrams: &dyn DiagramRenderer,
    now: SystemTime,
) -> Result<Output<Vec<u8>>, Error> {
    // What an earlier writing on this thread replaced is not this document's (TXT-12).
    take_replaced();
    let Output {
        value: document,
        mut warnings,
    } = read_document(markdown, package, values, allow_missing, |fm| Profile {
        options: package.profile.options.with_overrides(&fm.formwork),
        ..package.profile.clone()
    })?;
    let Document {
        front_matter: fm,
        source,
        profile,
        mut blocks,
        fields: resolved,
        typographer,
        title_from,
        ..
    } = document;
    // Options set in the front matter win over the profile, for every step.
    let profile = &profile;
    let options = &profile.options;

    let mut levels = Vec::new();
    visit_blocks(&blocks, &mut |block| {
        if let Block::Heading { level, .. } = block {
            levels.push(*level);
        }
    });
    let prepared = prepare(package.word_template()?, profile, levels)?;
    warnings.extend(prepared.warnings);
    let kept = prepared.value.kept();
    let Prepared {
        mut docx,
        main,
        template,
        h1,
        body: range,
        numbered_headings,
    } = prepared.value;
    if options.strip_heading_numbers.unwrap_or(numbered_headings) {
        warnings.extend(strip_heading_numbers(&mut blocks));
    }
    warnings.extend(super::layout::apply(&mut docx, profile, &blocks)?);
    place_toc(&mut blocks, has_toc(&kept)?, fm.toc == Some(true));
    if options.page_break_after_toc != Some(false) {
        let template_toc = toc_break::follows_toc(&template, &range)? == TocGap::Empty;
        toc_break::add_breaks(&mut blocks, template_toc, &docx, profile)?;
    }
    // Once the body's first page break is known, and before filling, so the fields of a
    // footer are found where the output has them.
    let body_break = toc_break::body_starts_page(&blocks, &docx, profile)?;
    warnings.extend(super::page_numbers::apply(
        &mut docx,
        &main,
        &range,
        profile,
        &package.lang,
        body_break,
    )?);

    let written = write_body(
        &blocks,
        &mut docx,
        profile,
        base_dir,
        typographer.as_ref(),
        diagrams,
        &package.lang,
    )?;
    warnings.extend(written.warnings);
    let body = written.value;

    // The body goes in last, so filling never touches generated text.
    let document = text_part(&docx, &main)?;
    let range = body_range(&document, profile.body.start, &h1)?;
    let id = next_bookmark_id(&docx, &body.xml);
    let end_tag = format!(r#"<w:bookmarkEnd w:id="{id}"/>"#);
    let marks = format!(r#"<w:bookmarkStart w:id="{id}" w:name="{BODY_BOOKMARK}"/>{end_tag}"#);
    docx.set_part(
        &main,
        xml::splice(&document, vec![(range, marks)]).into_bytes(),
    );

    let separator = options.author_separator.as_deref().unwrap_or(", ");
    let authors = fm.author.join(separator);
    let filled = fill::fill(
        &mut docx,
        &Context {
            profile,
            front_matter: &fm,
            authors: &authors,
            fields: &resolved,
            date_lang: front_matter::date_lang(fm.lang.as_deref(), &package.lang),
            lang: &package.lang,
            explicit_lang: lang,
            now,
        },
    )?;
    warnings.extend(filled.warnings);

    let mut document = text_part(&docx, &main)?;
    if let Some(rebuilt) =
        toc::rebuild(&document, &mut docx, profile, &body.headings, &mut warnings)?
    {
        document = rebuilt;
    }
    let at = document
        .find(&end_tag)
        .ok_or_else(|| Error::Docx("the body bookmark was lost while filling".into()))?;
    let document = xml::splice(&document, vec![(at..at, body.xml)]);
    let range = body_range(&document, profile.body.start, &h1)?;
    // Recorded from the finished document, as DOCX → MD will read it.
    let date_lang = front_matter::date_lang(fm.lang.as_deref(), &package.lang);
    let history_table = match &profile.version_table {
        Some(table) => version_table::record(&document, &range, profile, table, &fm, date_lang)?,
        None => None,
    };
    docx.set_part(&main, document.into_bytes());
    let fields = read_back::record(
        &docx,
        profile,
        &fm,
        &resolved,
        filled.value,
        separator,
        range,
    )?;
    warnings.extend(fields.warnings);

    docx.set_metadata(&EmbeddedMetadata {
        schema_version: SCHEMA_VERSION,
        tool_version: env!("CARGO_PKG_VERSION").into(),
        profile: Some(ProfileRef {
            id: profile.id.clone(),
            hash: package.hash.clone(),
            lang: Some(package.lang.clone()),
        }),
        front_matter: embedded_front_matter(markdown, &fm)?,
        source: source.to_owned(),
        images: body.images,
        code_languages: body.code_languages,
        bookmarks: body.bookmarks,
        fields: fields.value,
        equations: body.equations,
        mermaid: body.mermaid,
        title_from,
        history_table,
        ..EmbeddedMetadata::default()
    })?;
    if let Some(typographer) = &typographer {
        set_hyphenation(&mut docx, typographer.hyphenation())?;
    }
    // A heading moved to the title reads back at the top of the body (HDG-05).
    let moved_title = fm
        .title
        .as_deref()
        .filter(|_| title_from == Some(TitleFrom::Heading));
    crate::reuse::add_block_hashes(
        &mut docx,
        profile,
        base_dir,
        typographer.as_ref(),
        moved_title,
    )?;
    // The output is a document, also when the template is a `.dotx` (WRD-10).
    docx.declare_document()?;
    // Every part is written: the body, the fields, the properties and the TOC.
    warnings.extend(take_replaced());
    Ok(Output {
        value: docx.save()?,
        warnings,
    })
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
    let Output {
        value: (mut fm, source),
        mut warnings,
    } = front_matter::parse(markdown)?;
    let profile = profile_for(&fm);
    fm.apply_values(&profile, values)?;
    let math = math::enabled(&profile.options);
    let Output {
        value: mut blocks,
        warnings: mut parse_warnings,
    } = parse_with_math(source, math);
    to_file_lines(&mut parse_warnings, markdown, source);
    warnings.extend(parse_warnings);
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
    pub fn kept(&self) -> String {
        format!(
            "{}{}",
            &self.template[..self.body.start],
            &self.template[self.body.end..]
        )
    }
}

/// Prepares `template` for a conversion with `profile`, as [`Prepared`] says. `levels`
/// are the heading levels the document uses: those deeper than the numbered chain take
/// its look (HDG-08). The warnings are those of TPL-15, BRK-03, TPL-09 and HDG-08.
pub(crate) fn prepare(
    template: &[u8],
    profile: &Profile,
    levels: impl IntoIterator<Item = u8>,
) -> Result<Output<Prepared>, Error> {
    let mut docx = Package::open(template)?;
    let mut warnings: Vec<Warning> = ensure_styles_part(&mut docx, profile)?
        .into_iter()
        .collect();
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
    let (mut fm, source) = front_matter::parse(markdown)?.value;
    let options = options.with_overrides(&fm.formwork);
    let mut blocks = parse_with_math(source, math::enabled(&options)).value;
    first_h1(&mut blocks, &mut fm, options.first_h1);
    Ok(fm.title)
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
/// headings itself, with a warning for each (HDG-04).
fn strip_heading_numbers(blocks: &mut [Block]) -> Vec<Warning> {
    let mut warnings = Vec::new();
    for block in blocks {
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
    warnings
}

fn has_toc(document: &str) -> Result<bool, Error> {
    let root = xml::parse(document)?;
    Ok(toc::find(&root, document).is_some())
}

/// The template TOC replaces any body TOC; `toc: true` adds one when the template has none.
fn place_toc(blocks: &mut Vec<Block>, template_toc: bool, wanted: bool) {
    if template_toc {
        blocks.retain(|b| *b != Block::Toc);
    } else if wanted && !blocks.contains(&Block::Toc) {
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
