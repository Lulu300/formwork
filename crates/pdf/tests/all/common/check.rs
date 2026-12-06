//! Checks of an exported PDF, shared by the engine tests and `examples/pdf_check.rs`.

use std::path::Path;

use regex::Regex;

/// The heading of the table of contents in the built-in default template.
const TOC_HEADING: &str = "Table of Contents";

/// What a PDF that passed [`check`] holds.
#[derive(Debug)]
pub struct Checked {
    /// Number of pages.
    pub pages: usize,
    /// Number of table of contents entries, each with a right page number.
    pub toc_entries: usize,
}

/// Checks that `pdf` is a valid PDF with text, and that each entry of its table of
/// contents ends with the number of a page that shows the entry's heading (FLD-01,
/// PDF-03). With `toc`, the PDF must have a table of contents with entries.
pub fn check(pdf: &Path, toc: bool) -> Result<Checked, String> {
    let document = lopdf::Document::load(pdf).map_err(|e| format!("not a valid PDF: {e}"))?;
    let pages = document
        .get_pages()
        .keys()
        .map(|&number| document.extract_text(&[number]))
        .collect::<Result<Vec<String>, _>>()
        .map_err(|e| format!("text cannot be read: {e}"))?;
    Ok(Checked {
        pages: pages.len(),
        toc_entries: check_pages(&pages, toc)?,
    })
}

/// The checks of [`check`] on the text of each page. Returns the number of TOC entries.
///
/// The TOC page also shows every title, so an entry must point to another page.
pub fn check_pages(pages: &[String], toc: bool) -> Result<usize, String> {
    if pages.iter().all(|text| text.trim().is_empty()) {
        return Err("no text".into());
    }
    let Some((toc_index, toc_text)) = pages
        .iter()
        .enumerate()
        .find_map(|(index, text)| Some((index, &text[text.find(TOC_HEADING)?..])))
    else {
        return if toc {
            Err("no table of contents".into())
        } else {
            Ok(0)
        };
    };
    let entries = toc_entries(toc_text)?;
    if toc && entries.is_empty() {
        return Err("no table of contents entries".into());
    }
    for (title, page) in &entries {
        let shown = page
            .checked_sub(1)
            .filter(|&index| index != toc_index)
            .and_then(|index| pages.get(index))
            .is_some_and(|text| words(text).contains(&words(title)));
        if !shown {
            return Err(format!(
                "TOC entry {title:?} points to page {page}, which does not show it"
            ));
        }
    }
    Ok(entries.len())
}

/// The words of `text` joined by single spaces: a PDF's text may break a heading between
/// its number and its title, depending on the fonts.
fn words(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The `(title, page)` entries of a table of contents: a title, a dot leader, then the
/// page number. Word's PDFs break a long leader over several lines of text. An entry
/// without a number is an error.
fn toc_entries(text: &str) -> Result<Vec<(String, usize)>, String> {
    let entry = Regex::new(r"([^\s.][^\n]*?)\s*\.{3,}[.\s]*(\d+)?").expect("valid regex");
    entry
        .captures_iter(text)
        .map(|caps| {
            let title = caps[1].trim().to_string();
            match caps.get(2) {
                Some(page) => Ok((title, page.as_str().parse().expect("digits"))),
                None => Err(format!("TOC entry {title:?} has no page number")),
            }
        })
        .collect()
}
