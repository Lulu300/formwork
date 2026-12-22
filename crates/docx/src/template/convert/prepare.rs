//! The Markdown of a conversion before the template: its front matter and body, read, typeset
//! and with its title and numbers settled.

use std::borrow::Cow;
use std::ops::Range;

use formwork_core::diagram::DiagramRenderer;
use formwork_core::front_matter::ResolvedField;
use formwork_core::layout::Toggle;
use formwork_core::metadata::TitleFrom;
use formwork_core::profile::{FirstH1, Options, Target};
use formwork_core::version::shown_version;
use formwork_core::{
    Error, FrontMatter, Output, Profile, ProfilePackage, Warning, front_matter, message,
};

use crate::markdown::{
    Lint, formulas, has_manual_number, parse_linted, parse_with_math, refused_diagrams,
    to_file_lines,
};
use crate::math;
use crate::model::{Block, Inline};
use crate::package::Package;
use crate::template::learn::learn_styles;
use crate::template::props::text_part;
use crate::template::{headings, locate_body, start_heading_ids, toc, xml};
use crate::typography::Typographer;
use crate::write::{ensure_styles_part, text_with_math, visit_blocks};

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
    pub(super) markdown: &'m str,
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
pub(super) struct ParsedBody {
    math: bool,
    pub(super) blocks: Vec<Block>,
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
    pub(super) fn body(&self, math: bool) -> Cow<'_, ParsedBody> {
        if self.body.math == math {
            Cow::Borrowed(&self.body)
        } else {
            Cow::Owned(ParsedBody::parse(self.markdown, self.source, math, false))
        }
    }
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
pub(in crate::template) fn typeset_fields(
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
pub(super) fn embedded_front_matter(markdown: &str, fm: &FrontMatter) -> Result<String, Error> {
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
pub(super) fn first_h1(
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
pub(super) fn strip_heading_numbers(blocks: &mut Vec<Block>) -> Vec<Warning> {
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
            other => each_footnote(other.children_mut(), f),
        }
    }
}

pub(super) fn has_toc(document: &str) -> Result<bool, Error> {
    let root = xml::parse(document)?;
    Ok(toc::find(&root, document).is_some())
}

/// The template TOC replaces any body TOC, nested ones included; `toc: true` adds one when
/// neither the template nor the body has one.
pub(super) fn place_toc(blocks: &mut Vec<Block>, template_toc: bool, wanted: bool) {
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
