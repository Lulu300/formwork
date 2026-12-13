//! Shared by the engine tests: a synthetic DOCX and the PDF checks.

#![allow(dead_code, reason = "each test binary uses different helpers")]

pub mod check;

use std::fmt::Write;
use std::path::{Path, PathBuf};

use formwork_core::diagram::NoRenderer;
use formwork_core::profile::ProfileStore;

/// The headings of [`toc_docx`], each one followed by about one page of text.
pub const HEADINGS: [&str; 4] = ["Alpha", "Bravo", "Charlie", "Delta"];

/// Writes a DOCX made with the built-in default profile into `dir`: a table of contents
/// over several pages, so that each entry has its own page number.
pub fn toc_docx(dir: &Path) -> PathBuf {
    let mut markdown = String::from("---\ntitle: PDF engine test\n---\n\n");
    let paragraph = "Synthetic text for the PDF engine test. ".repeat(40);
    for heading in HEADINGS {
        write!(markdown, "# {heading}\n\n").unwrap();
        for _ in 0..6 {
            write!(markdown, "{paragraph}\n\n").unwrap();
        }
    }
    let store = ProfileStore::new(dir.join("profiles"));
    let profile = store.load("default").unwrap().resolve(None).unwrap().value;
    // The document has no diagram: none is drawn, so no renderer is needed.
    let docx =
        formwork_docx::markdown_to_docx(&markdown, dir, &profile, &[], false, None, &NoRenderer)
            .unwrap();
    let path = dir.join("toc.docx");
    std::fs::write(&path, docx.value).unwrap();
    path
}

/// Writes into `dir` a long DOCX made with the built-in default profile, for the TOC page
/// numbers of the ONLYOFFICE engine (PDF-15): 14 chapters whose "Overview", "Details" and
/// "Notes" headings repeat, a TOC over several pages, a heading per chapter that ends near
/// the right margin so that its page number can wrap it, and `extra` more sections that
/// move the end of the TOC. The cover and the TOC form a section numbered in lower-case
/// Roman numerals; the body restarts at 1.
pub fn long_toc_docx(dir: &Path, extra: usize) -> (PathBuf, Vec<String>) {
    let mut markdown = String::from("---\ntitle: Long TOC test\n---\n\n");
    let mut prefixes = Vec::new();
    let sentence = "Synthetic text of the long table of contents test. ";
    for chapter in 1..=14 {
        write!(markdown, "# Chapter {chapter}\n\n## Overview\n\n").unwrap();
        prefixes.extend([format!("{chapter}."), format!("{chapter}.1.")]);
        for section in 1..=6 {
            let title = match section {
                3 => format!(
                    "A deliberately long section heading {chapter}.{section} that almost fills \
                     the width of a line{}",
                    "m".repeat(chapter)
                ),
                5 => "Details".to_owned(),
                _ => format!("Section {chapter}.{section}"),
            };
            write!(markdown, "## {title}\n\n").unwrap();
            prefixes.push(format!("{chapter}.{}.", section + 1));
            for _ in 0..(chapter * 7 + section * 3) % 5 + 1 {
                write!(markdown, "{}\n\n", sentence.repeat(8)).unwrap();
            }
            if section == 2 {
                write!(markdown, "### Notes\n\n{}\n\n", sentence.repeat(4)).unwrap();
                prefixes.push(format!("{chapter}.3.1."));
            }
        }
    }
    for section in 0..extra {
        write!(markdown, "## Extra section {section}\n\n{sentence}\n\n").unwrap();
        prefixes.push(format!("14.{}.", section + 8));
    }
    let store = ProfileStore::new(dir.join("profiles"));
    let profile = store.load("default").unwrap().resolve(None).unwrap().value;
    let docx =
        formwork_docx::markdown_to_docx(&markdown, dir, &profile, &[], false, None, &NoRenderer)
            .unwrap();
    let path = dir.join(format!("long-{extra}.docx"));
    std::fs::write(&path, restart_numbering(&docx.value)).unwrap();
    (path, prefixes)
}

/// The DOCX `docx` with a section break in place of the page break before its body: the
/// section before it is numbered i, ii, iii…, and the body restarts at 1.
fn restart_numbering(docx: &[u8]) -> Vec<u8> {
    use std::io::{Read, Write as _};

    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(docx)).unwrap();
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().unwrap().into_owned();
        let mut content = Vec::new();
        entry.read_to_end(&mut content).unwrap();
        if name == "word/document.xml" {
            let xml = String::from_utf8(content).unwrap();
            let body = xml.rfind("<w:sectPr>").unwrap();
            let end = body + xml[body..].find("</w:sectPr>").unwrap();
            let number = |attributes: &str| {
                xml[body..end].replace(
                    "<w:titlePg/>",
                    &format!("<w:pgNumType {attributes}/><w:titlePg/>"),
                ) + "</w:sectPr>"
            };
            // The page break before the body becomes the section break.
            let page_break = r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#;
            let at = xml.find("_FormworkBody").unwrap();
            let at = at + xml[at..].find(page_break).unwrap();
            let front = format!(
                "<w:p><w:pPr>{}</w:pPr></w:p>",
                number(r#"w:fmt="lowerRoman" w:start="1""#)
            );
            let xml = format!(
                "{}{front}{}{}{}",
                &xml[..at],
                &xml[at + page_break.len()..body],
                number(r#"w:start="1""#),
                &xml[end + "</w:sectPr>".len()..]
            );
            content = xml.into_bytes();
        }
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&content).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// Writes a DOCX into `dir` whose document part is not XML: no engine can open it.
pub fn broken_docx(dir: &Path) -> PathBuf {
    use std::io::Write as _;

    let path = dir.join("broken.docx");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let options = zip::write::SimpleFileOptions::default();
    let parts = [
        (
            "[Content_Types].xml",
            r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#,
        ),
        ("word/document.xml", "<w:document <<< not XML"),
    ];
    for (name, content) in parts {
        zip.start_file(name, options).unwrap();
        zip.write_all(content.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    path
}

/// The `formwork-` entries of `folder` (lock files aside), to check that an export leaves
/// none. A missing folder has none.
pub fn formwork_entries(folder: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("formwork-") && !name.ends_with(".lock"))
        .collect()
}

/// Checks the TOC page numbers of a PDF whose TOC entries are links (ONLYOFFICE, PDF-15).
/// `prefixes` are the heading numbers that start the entries in the TOC text, in order.
/// The i-th entry must show the number of the page its i-th TOC link points to: counted
/// from the first page, or with `restart`, from 1 on the page of the first entry. Returns
/// a description of each wrong entry.
pub fn wrong_toc_numbers(
    pdf: &Path,
    prefixes: &[String],
    restart: bool,
) -> Result<Vec<String>, String> {
    use lopdf::Object;

    let document = lopdf::Document::load(pdf).map_err(|e| format!("not a valid PDF: {e}"))?;
    let pages = document.get_pages();
    let numbers: std::collections::HashMap<_, _> =
        pages.iter().map(|(&number, &id)| (id, number)).collect();
    let resolve = |object| document.dereference(object).map(|(_, found)| found);
    // The TOC links: page by page, top to bottom, each place once.
    let mut targets: Vec<(u32, u32, i64)> = Vec::new();
    for (&number, &id) in &pages {
        let page = document.get_dictionary(id).map_err(|e| e.to_string())?;
        let Ok(annotations) = page
            .get(b"Annots")
            .and_then(resolve)
            .and_then(Object::as_array)
        else {
            continue;
        };
        let mut links = Vec::new();
        for annotation in annotations {
            let Ok(annotation) = resolve(annotation).and_then(Object::as_dict) else {
                continue;
            };
            let destination = annotation.get(b"Dest").and_then(resolve);
            let Ok(destination) = destination.and_then(Object::as_array) else {
                continue;
            };
            let Some(&target) = destination
                .first()
                .and_then(|page| page.as_reference().ok())
                .and_then(|page| numbers.get(&page))
            else {
                continue;
            };
            let top = destination.get(3).and_then(|t| t.as_float().ok());
            let rect = annotation
                .get(b"Rect")
                .and_then(resolve)
                .and_then(Object::as_array);
            let upper = rect.ok().and_then(|r| r.get(3)?.as_float().ok());
            links.push((
                -upper.unwrap_or(0.0) as i64,
                target,
                top.unwrap_or(0.0) as i64,
            ));
        }
        links.sort();
        for (_, target, top) in links {
            if targets
                .last()
                .is_none_or(|last| (last.1, last.2) != (target, top))
            {
                targets.push((number, target, top));
            }
        }
    }
    if targets.len() != prefixes.len() {
        return Err(format!(
            "{} TOC links for {} entries",
            targets.len(),
            prefixes.len()
        ));
    }
    let mut toc_pages: Vec<u32> = targets.iter().map(|target| target.0).collect();
    toc_pages.dedup();
    // The text drops spaces and line breaks, and runs on into the next page's header.
    let text: String = toc_pages
        .iter()
        .map(|&page| document.extract_text(&[page]).unwrap_or_default())
        .collect::<String>()
        .split_whitespace()
        .collect();
    let first = targets[0].1;
    let mut wrong = Vec::new();
    let mut at = 0;
    for (index, (prefix, target)) in prefixes.iter().zip(&targets).enumerate() {
        let number = if restart {
            target.1 + 1 - first
        } else {
            target.1
        };
        let start = at + find_number(&text[at..], prefix).ok_or(format!("no entry {prefix}"))?;
        at = start + prefix.len();
        let end = prefixes
            .get(index + 1)
            .and_then(|next| find_number(&text[at..], next))
            .map_or(text.len(), |offset| at + offset);
        // The header and page number of the next page (letters) follow a page's last entry.
        let entry = text[at..end].trim_end_matches(|c: char| c.is_ascii_alphabetic());
        let shown = entry
            .strip_suffix(&number.to_string())
            .is_some_and(|title| !title.ends_with(|c: char| c.is_ascii_digit()));
        if !shown {
            wrong.push(format!(
                "entry {prefix} {entry:?}: not {number} (page {})",
                target.1
            ));
        }
    }
    Ok(wrong)
}

/// Where the heading number `prefix` starts in `text`, not as the end of a longer heading
/// number. The page number of the entry before may run into it.
fn find_number(text: &str, prefix: &str) -> Option<usize> {
    text.match_indices(prefix)
        .map(|(index, _)| index)
        .find(|&index| !text[..index].ends_with('.'))
}
