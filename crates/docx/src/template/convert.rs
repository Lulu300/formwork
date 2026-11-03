//! The MD → DOCX pipeline: front matter, body, template filling and metadata (SPEC §7).

use std::path::Path;
use std::time::SystemTime;

use formwork_core::front_matter;
use formwork_core::metadata::ProfileRef;
use formwork_core::profile::FirstH1;
use formwork_core::{EmbeddedMetadata, Error, FrontMatter, Output, ProfilePackage, Warning};
use sha2::{Digest, Sha256};

use super::fill::{self, Context};
use super::props::text_part;
use super::{BODY_BOOKMARK, body_range, toc, xml};
use crate::model::{Block, Inline};
use crate::package::Package;
use crate::write::write_body;

/// Version of the [`EmbeddedMetadata`] schema written by this pipeline.
const SCHEMA_VERSION: u32 = 1;

/// Converts Markdown to a DOCX built on the profile template, at time `now` (TPL-12).
pub(crate) fn markdown_to_docx(
    markdown: &str,
    base_dir: &Path,
    package: &ProfilePackage,
    values: &[(String, String)],
    allow_missing: bool,
    now: SystemTime,
) -> Result<Output<Vec<u8>>, Error> {
    let profile = &package.profile;
    let Output {
        value: (parsed, source),
        mut warnings,
    } = front_matter::parse(markdown)?;
    let options = profile.options.with_overrides(&parsed.formwork);
    let mut fm = with_explicit(&parsed, values);

    let Output {
        value: mut blocks,
        warnings: parse_warnings,
    } = crate::parse_markdown(source);
    warnings.extend(parse_warnings);
    first_h1(&mut blocks, &mut fm, options.first_h1, &mut warnings);
    if options.strip_heading_numbers == Some(true) {
        strip_heading_numbers(&mut blocks);
    }
    let resolved = front_matter::resolve_fields(profile, &fm, values, allow_missing)?;
    warnings.extend(resolved.warnings);

    let mut docx = Package::open(&package.template)?;
    let main = docx.main_document()?;
    let template = docx
        .part_str(&main)
        .ok_or_else(|| Error::Docx(format!("{main} is missing")))?;
    let range = body_range(template, profile.body.start)?;
    let kept = format!("{}{}", &template[..range.start], &template[range.end..]);
    place_toc(&mut blocks, has_toc(&kept)?, fm.toc == Some(true));

    let written = write_body(&blocks, &mut docx, profile, base_dir)?;
    warnings.extend(written.warnings);
    let body = written.value;

    // The body goes in last, so filling never touches generated text.
    let document = text_part(&docx, &main)?;
    let range = body_range(&document, profile.body.start)?;
    let id = next_bookmark_id(&document, &body.xml);
    let end_tag = format!(r#"<w:bookmarkEnd w:id="{id}"/>"#);
    let marks = format!(r#"<w:bookmarkStart w:id="{id}" w:name="{BODY_BOOKMARK}"/>{end_tag}"#);
    docx.set_part(
        &main,
        xml::splice(&document, vec![(range, marks)]).into_bytes(),
    );

    let separator = options.author_separator.as_deref().unwrap_or(", ");
    let authors = fm.author.join(separator);
    warnings.extend(fill::fill(
        &mut docx,
        &Context {
            profile,
            front_matter: &fm,
            authors: &authors,
            fields: &resolved.value,
            now,
        },
    )?);

    let mut document = text_part(&docx, &main)?;
    if let Some(rebuilt) = toc::rebuild(&document, &docx, &body.headings, &mut warnings)? {
        document = rebuilt;
    }
    let at = document
        .find(&end_tag)
        .ok_or_else(|| Error::Docx("the body bookmark was lost while filling".into()))?;
    docx.set_part(
        &main,
        xml::splice(&document, vec![(at..at, body.xml)]).into_bytes(),
    );

    let rendered = parsed.render();
    let front_matter = rendered
        .strip_prefix("---\n")
        .and_then(|r| r.strip_suffix("---\n"))
        .unwrap_or_default()
        .to_owned();
    docx.set_metadata(&EmbeddedMetadata {
        schema_version: SCHEMA_VERSION,
        tool_version: env!("CARGO_PKG_VERSION").into(),
        profile: Some(ProfileRef {
            id: profile.id.clone(),
            hash: hex_sha256(&package.to_bytes()?),
        }),
        front_matter,
        source: source.to_owned(),
        block_hashes: Vec::new(),
        images: body.images,
        code_languages: body.code_languages,
        bookmarks: body.bookmarks,
        ..EmbeddedMetadata::default()
    })?;
    Ok(Output {
        value: docx.save()?,
        warnings,
    })
}

/// The front matter with explicit values for reserved text keys, which win (SPEC §6.2).
fn with_explicit(fm: &FrontMatter, values: &[(String, String)]) -> FrontMatter {
    let mut fm = fm.clone();
    for (key, value) in values.iter().filter(|(_, v)| !v.trim().is_empty()) {
        let value = Some(value.clone());
        match key.as_str() {
            "title" => fm.title = value,
            "subtitle" => fm.subtitle = value,
            "date" => fm.date = value,
            "version" => fm.version = value,
            "status" => fm.status = value,
            "lang" => fm.lang = value,
            "author" => fm.author = value.into_iter().collect(),
            _ => {}
        }
    }
    fm
}

/// Applies `first_h1` to a leading `# Title` (HDG-05). With `title`, the heading leaves
/// the body and becomes the title when the front matter has none.
fn first_h1(
    blocks: &mut Vec<Block>,
    fm: &mut FrontMatter,
    option: Option<FirstH1>,
    warnings: &mut Vec<Warning>,
) {
    let (Some(FirstH1::Title), Some(Block::Heading { level: 1, content })) =
        (option, blocks.first())
    else {
        return;
    };
    let text = plain_text(content);
    match &fm.title {
        None => fm.title = Some(text),
        Some(title) if *title != text => warnings.push(Warning::new(
            "HDG-05",
            format!("first heading {text:?} removed: the title is {title:?} (first_h1: title)"),
        )),
        Some(_) => {}
    }
    blocks.remove(0);
}

/// Removes manual numbers such as `1.2` from heading starts, since the template numbers
/// headings itself (HDG-04).
fn strip_heading_numbers(blocks: &mut [Block]) {
    for block in blocks {
        if let Block::Heading { content, .. } = block
            && let Some(Inline::Text(text)) = content.first_mut()
        {
            let number = text
                .find(|c: char| !c.is_ascii_digit() && c != '.')
                .unwrap_or(text.len());
            let rest = &text[number..];
            let numbered = text.starts_with(|c: char| c.is_ascii_digit())
                && text[..number].contains('.')
                && rest.starts_with(char::is_whitespace)
                && !rest.trim().is_empty();
            if numbered {
                *text = rest.trim_start().to_owned();
            }
        }
    }
}

/// The text of inline content, formatting left out.
fn plain_text(inlines: &[Inline]) -> String {
    inlines
        .iter()
        .map(|inline| match inline {
            Inline::Text(text) | Inline::Code(text) => text.clone(),
            Inline::Emphasis(children)
            | Inline::Strong(children)
            | Inline::Strikethrough(children)
            | Inline::Underline(children)
            | Inline::Subscript(children)
            | Inline::Superscript(children)
            | Inline::Link {
                content: children, ..
            } => plain_text(children),
            Inline::LineBreak => " ".into(),
            _ => String::new(),
        })
        .collect()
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

/// A bookmark id used neither by the document nor by the generated body.
fn next_bookmark_id(document: &str, body: &str) -> u32 {
    let ids = |xml: &str| -> Vec<u32> {
        xml.match_indices(r#"w:id=""#)
            .filter_map(|(at, prefix)| {
                let rest = &xml[at + prefix.len()..];
                rest[..rest.find('"')?].parse().ok()
            })
            .collect()
    };
    ids(document)
        .into_iter()
        .chain(ids(body))
        .max()
        .unwrap_or(0)
        + 1
}

/// Lowercase hex SHA-256 of `bytes`.
fn hex_sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_markdown;

    #[test]
    fn hdg_05_first_h1_becomes_the_title() {
        let mut blocks = parse_markdown("# My *title*\n\nText\n").value;
        let mut fm = FrontMatter::default();
        let mut warnings = Vec::new();
        first_h1(&mut blocks, &mut fm, Some(FirstH1::Title), &mut warnings);
        assert_eq!(fm.title.as_deref(), Some("My title"));
        assert_eq!(blocks.len(), 1);
        assert!(warnings.is_empty());

        let mut blocks = parse_markdown("# Other\n").value;
        first_h1(&mut blocks, &mut fm, Some(FirstH1::Title), &mut warnings);
        assert!(blocks.is_empty());
        assert_eq!(warnings[0].id, "HDG-05");

        let mut blocks = parse_markdown("# Kept\n").value;
        first_h1(&mut blocks, &mut fm, Some(FirstH1::Keep), &mut warnings);
        assert_eq!(blocks.len(), 1);
    }

    #[test]
    fn hdg_04_manual_heading_numbers_are_stripped() {
        let mut blocks = parse_markdown("## 1.2 Scope\n\n# 2024 plan\n\n## 1.2.\n").value;
        strip_heading_numbers(&mut blocks);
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
