//! Typography rules at MD → DOCX (SPEC §7.1, V3 D15; TYP-01…TYP-04).
//!
//! The settings and the language defaults live in `formwork_core::typography`; this module
//! applies them to the body model before it is written, and to field values. The rules
//! work on the text of one paragraph at a time, across its formatting runs, so a quote
//! opened in bold closes in plain text. Code, text in code-like HTML tags, URLs, e-mail
//! addresses, comments and math are never changed, and the Markdown source is never
//! touched.

mod line;
#[cfg(test)]
mod tests;

use std::sync::LazyLock;

use aho_corasick::{AhoCorasick, MatchKind};
use formwork_core::front_matter::format_date;
use formwork_core::typography::{Dates, EmDash, Numbers, Quotes, SpaceBefore, TypographyRules};
use formwork_core::{Error, Output};
use regex::Regex;

use self::line::Line;
use crate::emit::autolink_text;
use crate::model::{Block, Inline};
use crate::package::{Package, REL_BASE};
use crate::template::xml::{parse, splice};
use crate::write::{html_only_table, plain_text};

/// Stands for an inline the rules never change (code, picture, footnote, autolink) in the
/// text of a paragraph: something that is neither a space nor a letter.
const OPAQUE: char = '\u{FFFC}';

/// Elements of `w:settings` that come before `w:autoHyphenation` (ECMA-376 `CT_Settings`).
const BEFORE_HYPHENATION: [&str; 39] = [
    "w:writeProtection",
    "w:view",
    "w:zoom",
    "w:removePersonalInformation",
    "w:removeDateAndTime",
    "w:doNotDisplayPageBoundaries",
    "w:displayBackgroundShape",
    "w:printPostScriptOverText",
    "w:printFractionalCharacterWidth",
    "w:printFormsData",
    "w:embedTrueTypeFonts",
    "w:embedSystemFonts",
    "w:saveSubsetFonts",
    "w:saveFormsData",
    "w:mirrorMargins",
    "w:alignBordersAndEdges",
    "w:bordersDoNotSurroundHeader",
    "w:bordersDoNotSurroundFooter",
    "w:gutterAtTop",
    "w:hideSpellingErrors",
    "w:hideGrammaticalErrors",
    "w:activeWritingStyle",
    "w:proofState",
    "w:formsDesign",
    "w:attachedTemplate",
    "w:linkStyles",
    "w:stylePaneFormatFilter",
    "w:stylePaneSortMethod",
    "w:documentType",
    "w:mailMerge",
    "w:revisionView",
    "w:trackRevisions",
    "w:doNotTrackMoves",
    "w:doNotTrackFormatting",
    "w:documentProtection",
    "w:autoFormatOverride",
    "w:styleLockTheme",
    "w:styleLockQFSet",
    "w:defaultTabStop",
];

/// An HTML element whose text is code: never typeset (TYP-01). The end tag is checked
/// against the start tag by the caller.
static CODE_TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)<(code|kbd|samp|var|pre)\b[^>]*>(.*?)</(code|kbd|samp|var|pre)\s*>")
        .expect("valid regex")
});

static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]*>").expect("valid regex"));

/// The typography rules of one conversion, for the variant language `lang`.
#[derive(Debug, Clone)]
pub(crate) struct Typographer {
    rules: TypographyRules,
    lang: String,
    /// Finds the texts of the code-like HTML elements of the Markdown, left as written:
    /// at each place, the longest one that starts there.
    verbatim: Option<AhoCorasick>,
}

impl Typographer {
    /// Checks the date format once: a format that cannot be written in `lang` turns the
    /// dates rule off, with its FMT-07 warning.
    pub(crate) fn new(mut rules: TypographyRules, lang: &str) -> Output<Self> {
        let mut warnings = Vec::new();
        if let Dates::Format(format) = &rules.dates {
            warnings = format_date("2026-11-12", format, Some(lang)).warnings;
            if !warnings.is_empty() {
                rules.dates = Dates::Keep;
            }
        }
        Output {
            value: Self {
                rules,
                lang: lang.to_owned(),
                verbatim: None,
            },
            warnings,
        }
    }

    /// Leaves as written the text of the `code`, `kbd`, `samp`, `var` and `pre` elements of
    /// `markdown`, wherever the body shows it: Formwork writes the text of HTML as text, and
    /// the model no longer knows which tag held it (TYP-01).
    pub(crate) fn keep_code_tags(mut self, markdown: &str) -> Self {
        let texts: Vec<String> = CODE_TAG
            .captures_iter(markdown)
            .filter(|tags| tags[1].eq_ignore_ascii_case(&tags[3]))
            .flat_map(|tags| {
                TAG.replace_all(&tags[2], "")
                    .lines()
                    .map(|line| line.trim().to_owned())
                    .filter(|line| !line.is_empty())
                    .collect::<Vec<_>>()
            })
            .collect();
        // The longest text wins, so that a text that holds a shorter one is kept whole.
        self.verbatim = (!texts.is_empty())
            .then(|| {
                AhoCorasick::builder()
                    .match_kind(MatchKind::LeftmostLongest)
                    .build(&texts)
                    .ok()
            })
            .flatten();
        self
    }

    /// Whether Word's automatic hyphenation is on.
    pub(crate) fn hyphenation(&self) -> bool {
        self.rules.hyphenation
    }

    /// A field value with the rules applied. `dates_and_numbers` is off for a value that a
    /// field format already shaped, or a version (TYP-04).
    pub(crate) fn text(&self, text: &str, dates_and_numbers: bool) -> String {
        self.texts([text], dates_and_numbers).concat()
    }

    /// The pieces of one field value with the rules applied to the whole, as
    /// [`text`](Self::text) does: what each piece becomes.
    pub(crate) fn texts<'t>(
        &self,
        pieces: impl IntoIterator<Item = &'t str>,
        dates_and_numbers: bool,
    ) -> Vec<String> {
        let mut inlines: Vec<Inline> = pieces
            .into_iter()
            .map(|piece| Inline::Text(piece.to_owned()))
            .collect();
        self.paragraph(&mut inlines, dates_and_numbers);
        inlines
            .iter()
            .map(|inline| plain_text(std::slice::from_ref(inline)))
            .collect()
    }

    /// Applies the rules to the text of `blocks`, in place (TYP-01).
    pub(crate) fn apply(&self, blocks: &mut [Block]) {
        for block in blocks {
            match block {
                Block::Heading { content, .. } | Block::Paragraph(content) => {
                    self.paragraph(content, true);
                }
                Block::List(list) => {
                    for item in &mut list.items {
                        self.apply(&mut item.content);
                    }
                }
                Block::Quote(content) | Block::Alert { content, .. } => self.apply(content),
                Block::Table(table) => {
                    for cell in table
                        .header
                        .iter_mut()
                        .chain(table.rows.iter_mut().flatten())
                    {
                        self.paragraph(cell, true);
                    }
                }
                // A merged-cell table: its cells are text like any table's (TYP-01).
                Block::Html(html) => {
                    if let Some(mut parsed) = html_only_table(html) {
                        for cell in parsed.table.rows.iter_mut().flatten() {
                            self.paragraph(&mut cell.content, true);
                        }
                        *html = parsed.table.into_html();
                    }
                }
                // Code, comments, math and markers hold no text to change.
                _ => {}
            }
        }
    }

    /// Applies the rules to the text of one paragraph, then to its footnotes.
    fn paragraph(&self, inlines: &mut [Inline], dates_and_numbers: bool) {
        let mut slots = Vec::new();
        let mut notes = Vec::new();
        collect(inlines, &mut slots, &mut notes);
        if self.changes_text() {
            self.typeset(slots, dates_and_numbers);
        }
        for note in notes {
            self.apply(note);
        }
    }

    /// Whether a rule may change text: not when the language has none and none is set.
    fn changes_text(&self) -> bool {
        let rules = &self.rules;
        rules.em_dash != EmDash::Keep
            || rules.dates != Dates::Keep
            || rules.numbers != Numbers::Keep
            || rules.ellipsis
            || rules.quotes != Quotes::Keep
            || rules.apostrophe
            || rules.space_before != SpaceBefore::Keep
    }

    /// Applies the rules to the text `slots` of a paragraph, the dates and numbers when
    /// `dates_and_numbers`.
    fn typeset(&self, slots: Vec<Slot>, dates_and_numbers: bool) {
        let mut line = Line::new(&slots, self.verbatim.as_ref());
        let rules = &self.rules;
        if rules.em_dash != EmDash::Keep {
            line.em_dash(rules.em_dash);
        }
        // Dates and numbers start with a digit: a paragraph without any has none.
        if dates_and_numbers && line.chars.iter().any(|ch| ch.c.is_numeric()) {
            if let Dates::Format(format) = &rules.dates {
                line.dates(format, &self.lang);
            }
            if rules.numbers != Numbers::Keep {
                line.numbers(rules.numbers);
            }
        }
        if rules.ellipsis {
            line.ellipsis();
        }
        if rules.quotes != Quotes::Keep {
            line.quotes(rules.quotes);
        }
        if rules.apostrophe {
            line.apostrophe();
        }
        if rules.space_before != SpaceBefore::Keep {
            line.space_before(rules.space_before);
        }
        if line.holds(&slots) {
            return;
        }
        let mut texts = line.slot_texts(slots.len());
        for (slot, new) in slots.into_iter().zip(&mut texts) {
            if let Slot::Text(text) = slot {
                *text = std::mem::take(new);
            }
        }
    }
}

/// Sets Word's automatic hyphenation in `settings.xml`: on adds `w:autoHyphenation`, off
/// removes it (TYP-05). A template without a settings part gets one only to turn it on.
pub(crate) fn set_hyphenation(package: &mut Package, on: bool) -> Result<(), Error> {
    let rel_type = format!("{REL_BASE}/settings");
    let Some(part) = package.main_related(&rel_type)? else {
        if on {
            let main = package.main_document()?;
            let xml = concat!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
                r#"<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
                r#"<w:autoHyphenation/></w:settings>"#,
            );
            package.add_part(
                "word/settings.xml",
                "application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml",
                &main,
                &rel_type,
                xml.as_bytes().to_vec(),
            )?;
        }
        return Ok(());
    };
    let Some(xml) = package.part_str(&part).map(str::to_owned) else {
        return Ok(());
    };
    let root = parse(&xml)?;
    let Some(settings) = root.child("w:settings") else {
        return Ok(());
    };
    let current = settings.child("w:autoHyphenation");
    let edit = match (current, on) {
        (Some(element), true) => (element.span.clone(), "<w:autoHyphenation/>"),
        (Some(element), false) => (element.span.clone(), ""),
        (None, true) => {
            let at = settings
                .children
                .iter()
                .filter(|child| BEFORE_HYPHENATION.contains(&child.name.as_str()))
                .map(|child| child.span.end)
                .next_back()
                .unwrap_or(settings.inner.start);
            (at..at, "<w:autoHyphenation/>")
        }
        (None, false) => return Ok(()),
    };
    let edited = splice(&xml, vec![(edit.0, edit.1.to_owned())]);
    package.set_part(&part, edited.into_bytes());
    Ok(())
}

/// One inline of a paragraph, as the rules see it.
enum Slot<'a> {
    /// Text the rules may change.
    Text(&'a mut String),
    /// An inline the rules never change, standing for this character in the paragraph text.
    Opaque(char),
}

/// The text inlines of a paragraph in order, through formatting and link text, and the
/// content of its footnotes.
fn collect<'a>(
    inlines: &'a mut [Inline],
    slots: &mut Vec<Slot<'a>>,
    notes: &mut Vec<&'a mut Vec<Block>>,
) {
    for inline in inlines {
        if autolink_text(inline).is_some() {
            slots.push(Slot::Opaque(OPAQUE));
            continue;
        }
        match inline {
            Inline::Text(text) => slots.push(Slot::Text(text)),
            Inline::Emphasis(content)
            | Inline::Strong(content)
            | Inline::Strikethrough(content)
            | Inline::Underline(content)
            | Inline::Subscript(content)
            | Inline::Superscript(content)
            | Inline::Link { content, .. } => collect(content, slots, notes),
            Inline::Footnote(content) => {
                slots.push(Slot::Opaque(OPAQUE));
                notes.push(content);
            }
            Inline::LineBreak => slots.push(Slot::Opaque('\n')),
            Inline::Code(_) | Inline::Image { .. } | Inline::Math(_) => {
                slots.push(Slot::Opaque(OPAQUE));
            }
            // Hidden text, invisible to the rules.
            Inline::Comment(_) => {}
        }
    }
}
