//! The table of contents of a body: its field, with the entries Word shows before it updates
//! them (FLD-01, TPL-10).

use formwork_core::{Error, Profile};

use super::styles::StyleKey;
use super::walk::plain_text;
use super::xml::{ParaProps, RunProps, esc, text_run};
use super::{Writer, text_width};
use crate::math;
use crate::math::Display;
use crate::model::Inline;
use crate::package::Package;

/// Heading levels listed by a `<!-- toc -->` field when the layout sets no depth.
const TOC_DEPTH: u8 = 3;

/// One heading listed in a table of contents.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TocEntry {
    /// Heading level, 1 to 6.
    pub level: u8,
    /// Heading content, as displayed.
    pub content: Vec<TocPiece>,
    /// Bookmark on the heading, the target of the entry.
    pub bookmark: String,
}

/// A piece of a TOC entry.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TocPiece {
    /// Text.
    Text(String),
    /// The OMML of a formula, as in the heading (MTH-02).
    Equation(String),
}

/// The entry paragraphs of a TOC field listing `entries` down to `depth` (FLD-01).
///
/// Entries are pre-filled so the TOC reads right before Word refreshes page numbers.
/// Used for the template TOC (TPL-10).
pub(crate) fn toc_entries_xml(
    package: &Package,
    profile: &Profile,
    entries: &[TocEntry],
    depth: u8,
) -> Result<String, Error> {
    let styles = (1..=depth.min(9))
        .map(|level| package.find_style_id(&format!("TOC {level}")))
        .collect::<Result<Vec<_>, _>>()?;
    toc_xml(package, profile, entries, depth, &styles, None)
}

/// TOC entry paragraphs, each in the TOC style of its level in `styles`. With `field`,
/// the first paragraph opens a TOC field with that instruction and the last one closes it.
///
/// An entry of a numbered heading starts with its number and a tab, as Word shows it
/// (TPL-16). A left tab stop past the number keeps the dot leader between the title
/// and the page number, as Word writes it, unless the TOC style already places the
/// title with a hanging indent or a left tab stop of its own: Word adds none then.
fn toc_xml(
    package: &Package,
    profile: &Profile,
    entries: &[TocEntry],
    depth: u8,
    styles: &[Option<String>],
    field: Option<&str>,
) -> Result<String, Error> {
    let numbers = crate::template::toc::heading_numbers(package, profile, entries)?;
    let indents = crate::read::Styles::read(package, profile)?;
    let right_tab = text_width(package)?;
    let shown: Vec<(&TocEntry, Option<String>)> = entries
        .iter()
        .zip(numbers)
        .filter(|(e, _)| (1..=depth).contains(&e.level))
        .collect();
    let (begin, end) = match field {
        Some(instruction) => {
            let (begin, end) = field_runs(instruction, "");
            (mark_toc_dirty(profile, &begin), end)
        }
        None => Default::default(),
    };
    if shown.is_empty() {
        return Ok(if field.is_some() {
            format!("<w:p>{begin}{end}</w:p>")
        } else {
            String::new()
        });
    }
    let mut x = String::new();
    for (i, (entry, number)) in shown.iter().enumerate() {
        let style = styles.get(usize::from(entry.level - 1)).cloned().flatten();
        // A style with a hanging indent or a left tab stop places the title itself.
        let own_stop = style
            .as_deref()
            .is_some_and(|id| indents.places_tabbed_text(id));
        let number_tab = number.as_deref().filter(|_| !own_stop).map(|number| {
            let start = style
                .as_deref()
                .map_or(0, |id| indents.first_line_start(id));
            start + number_room(number)
        });
        let props = ParaProps {
            style,
            right_tab: Some(right_tab),
            number_tab,
            ..ParaProps::default()
        };
        let number = number.as_ref().map(|number| format!("{number}\t"));
        let text = toc_runs(number.unwrap_or_default(), &entry.content);
        let bookmark = esc(&entry.bookmark);
        let (page_begin, page_end) = field_runs(&format!("PAGEREF {} \\h", entry.bookmark), "");
        x += &format!(
            r#"<w:p>{}{}<w:hyperlink w:anchor="{bookmark}" w:history="1">{}<w:r><w:tab/></w:r>{page_begin}{page_end}</w:hyperlink>{}</w:p>"#,
            props.xml(),
            if i == 0 { begin.as_str() } else { "" },
            text,
            if i + 1 == shown.len() {
                end.as_str()
            } else {
                ""
            },
        );
    }
    Ok(x)
}

/// The runs of a TOC entry: its heading number `prefix` (with its tab), then its content,
/// the number in the run of the text that follows it.
fn toc_runs(mut prefix: String, content: &[TocPiece]) -> String {
    let mut runs = String::new();
    for piece in content {
        match piece {
            TocPiece::Text(text) => {
                runs += &text_run(&RunProps::default(), &(std::mem::take(&mut prefix) + text));
            }
            TocPiece::Equation(omml) => {
                runs += &text_run(&RunProps::default(), &std::mem::take(&mut prefix));
                runs += omml;
            }
        }
    }
    runs + &text_run(&RunProps::default(), &prefix)
}

/// The pieces of a TOC entry for heading content: its displayed text, as [`plain_text`]
/// gives it, and each formula as its equation, or as its LaTeX when it is refused.
pub(super) fn toc_content(inlines: &[Inline]) -> Vec<TocPiece> {
    fn push(inlines: &[Inline], pieces: &mut Vec<TocPiece>) {
        for inline in inlines {
            let text = match inline {
                Inline::Math(latex) => match math::to_omml(latex, Display::Inline) {
                    Ok(omml) => {
                        pieces.push(TocPiece::Equation(omml));
                        continue;
                    }
                    Err(_) => latex.clone(),
                },
                Inline::Emphasis(content)
                | Inline::Strong(content)
                | Inline::Strikethrough(content)
                | Inline::Underline(content)
                | Inline::Subscript(content)
                | Inline::Superscript(content)
                | Inline::Link { content, .. } => {
                    push(content, pieces);
                    continue;
                }
                other => plain_text(std::slice::from_ref(other)),
            };
            match pieces.last_mut() {
                Some(TocPiece::Text(last)) => last.push_str(&text),
                _ if text.is_empty() => {}
                _ => pieces.push(TocPiece::Text(text)),
            }
        }
    }
    let mut pieces = Vec::new();
    push(inlines, &mut pieces);
    pieces
}

/// Twips from the start of a TOC entry to the tab stop after its heading number: Word's
/// 440 for `1.`, more for a longer number such as `1.2.3.` (TPL-16).
fn number_room(number: &str) -> u32 {
    /// Width allowed for one character of the number, about an 11 pt digit.
    const PER_CHAR: u32 = 110;
    /// Room after the number, before the title.
    const GAP: u32 = 220;
    let chars = u32::try_from(number.chars().count()).unwrap_or(u32::MAX / PER_CHAR);
    (chars * PER_CHAR + GAP).max(440)
}

/// Runs that open a field with `instruction` up to its result, and the run that closes it,
/// each with the raw run properties `rpr` (empty for none).
pub(crate) fn field_runs(instruction: &str, rpr: &str) -> (String, String) {
    (
        format!(
            r#"<w:r>{rpr}<w:fldChar w:fldCharType="begin"/></w:r><w:r>{rpr}<w:instrText xml:space="preserve"> {} </w:instrText></w:r><w:r>{rpr}<w:fldChar w:fldCharType="separate"/></w:r>"#,
            esc(instruction)
        ),
        format!(r#"<w:r>{rpr}<w:fldChar w:fldCharType="end"/></w:r>"#),
    )
}

/// `begin_runs`, which start with the `begin` mark of a TOC field, flagged so that Word
/// fills the page numbers when it opens the file, if the profile asks for it (FLD-01).
pub(crate) fn mark_toc_dirty(profile: &Profile, begin_runs: &str) -> String {
    let flag = r#"w:dirty="true""#;
    if profile.options.toc_update_on_open != Some(true) || begin_runs.contains(flag) {
        return begin_runs.to_owned();
    }
    begin_runs.replacen("<w:fldChar ", &format!("<w:fldChar {flag} "), 1)
}

impl<'a> Writer<'a> {
    /// A TOC field listing the document headings down to the layout's depth, else
    /// [`TOC_DEPTH`], entries pre-filled (FLD-01).
    pub(super) fn toc(&mut self, out: &mut String) -> Result<(), Error> {
        let depth = self.layout.toc_levels.unwrap_or(TOC_DEPTH);
        let styles = (1..=depth)
            .map(|level| self.style(StyleKey::Toc(level)).map(Some))
            .collect::<Result<Vec<_>, _>>()?;
        let instruction = format!(r#"TOC \o "1-{depth}" \h \z \u"#);
        *out += &toc_xml(
            self.package,
            self.profile,
            &self.headings,
            depth,
            &styles,
            Some(&instruction),
        )?;
        Ok(())
    }
}
