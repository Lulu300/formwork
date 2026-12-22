//! Typography rules at MD → DOCX (SPEC §7.1, V3 D15; TYP-01…TYP-04).
//!
//! The settings and the language defaults live in `formwork_core::typography`; this module
//! applies them to the body model before it is written, and to field values. The rules
//! work on the text of one paragraph at a time, across its formatting runs, so a quote
//! opened in bold closes in plain text. Code, text in code-like HTML tags, URLs, e-mail
//! addresses, comments and math are never changed, and the Markdown source is never
//! touched.

use std::cmp::Reverse;
use std::ops::Range;
use std::sync::LazyLock;

use aho_corasick::{AhoCorasick, MatchKind};
use formwork_core::front_matter::{format_date, parse_date};
use formwork_core::typography::{Dates, EmDash, Numbers, Quotes, SpaceBefore, TypographyRules};
use formwork_core::{Error, Output};
use regex::Regex;

use crate::emit::autolink_text;
use crate::model::{Block, Inline};
use crate::package::{Package, REL_BASE};
use crate::template::xml::{parse, splice};
use crate::write::{html_only_table, plain_text};

const NBSP: char = '\u{A0}';
const NNBSP: char = '\u{202F}';
/// Stands for an inline the rules never change (code, picture, footnote, autolink) in the
/// text of a paragraph: something that is neither a space nor a letter.
const OPAQUE: char = '\u{FFFC}';
/// Characters after which a quote opens or a number may start.
const OPENERS: &str = "([{«“‘„\"'—–/";
/// Characters that may follow punctuation, a date or a number.
const CLOSERS: &str = ")]}»”’“\"'.,…;:!?";
/// Currency and percent signs next to a number with a decimal point (TYP-03).
const UNITS: &str = "€$£¥%‰";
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

/// URLs and e-mail addresses written as plain text: never changed (TYP-01).
static PROTECTED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:[a-z][a-z0-9+.-]*://|www\.|mailto:)\S+|[\w.+'-]+@[\w-]+(?:\.[\w-]+)+")
        .expect("valid regex")
});
static ISO_DATE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\d{4}-\d{2}-\d{2}").expect("valid regex"));
/// `12 novembre 2026`; the month name is checked by `parse_date`.
static DAY_MONTH_YEAR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\d{1,2}[ \u{A0}]+\p{L}+[ \u{A0}]+\d{4}").expect("valid regex"));
/// `November 12, 2026`.
static MONTH_DAY_YEAR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\p{L}+[ \u{A0}]+\d{1,2},?[ \u{A0}]+\d{4}").expect("valid regex"));
static NUMBER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\d+(?:[.,\u{A0}\u{202F}]\d+)*").expect("valid regex"));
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

/// One character of a paragraph.
#[derive(Debug, Clone, Copy)]
struct Ch {
    c: char,
    /// The text slot it belongs to; `None` for an opaque inline.
    slot: Option<usize>,
    /// The rules may change it: not in a URL, an e-mail address, the text of a code-like
    /// HTML element or an opaque inline.
    free: bool,
}

/// The characters of a paragraph, which the rules edit in place.
struct Line {
    chars: Vec<Ch>,
}

/// A change: these characters become this text.
type Edit = (Range<usize>, String);

impl Line {
    /// The characters of `slots`, those of `PROTECTED` and of the `verbatim` texts kept.
    fn new(slots: &[Slot], verbatim: Option<&AhoCorasick>) -> Self {
        let mut chars = Vec::new();
        for (index, slot) in slots.iter().enumerate() {
            match slot {
                Slot::Text(text) => chars.extend(text.chars().map(|c| Ch {
                    c,
                    slot: Some(index),
                    free: true,
                })),
                Slot::Opaque(c) => chars.push(Ch {
                    c: *c,
                    slot: None,
                    free: false,
                }),
            }
        }
        let mut line = Self { chars };
        let text = line.text();
        let mut kept = line.char_ranges(&text, PROTECTED.find_iter(&text).map(|m| m.range()));
        if let Some(verbatim) = verbatim {
            kept.extend(line.char_ranges(&text, verbatim.find_iter(&text).map(|m| m.range())));
        }
        for range in kept {
            for ch in &mut line.chars[range] {
                ch.free = false;
            }
        }
        line
    }

    /// The text of each of the first `count` slots after the rules.
    fn slot_texts(&self, count: usize) -> Vec<String> {
        let mut texts = vec![String::new(); count];
        for ch in &self.chars {
            if let Some(text) = ch.slot.and_then(|slot| texts.get_mut(slot)) {
                text.push(ch.c);
            }
        }
        texts
    }

    /// The paragraph text.
    fn text(&self) -> String {
        self.chars.iter().map(|ch| ch.c).collect()
    }

    /// Whether the text slots still hold the text of `slots`: no rule changed it.
    fn holds(&self, slots: &[Slot]) -> bool {
        let chars = (self.chars.iter()).filter_map(|ch| Some((ch.slot?, ch.c)));
        let texts = slots
            .iter()
            .enumerate()
            .flat_map(|(index, slot)| match slot {
                Slot::Text(text) => Some(text.chars().map(move |c| (index, c))),
                Slot::Opaque(_) => None,
            });
        texts.flatten().eq(chars)
    }

    fn get(&self, index: usize) -> Option<char> {
        self.chars.get(index).map(|ch| ch.c)
    }

    /// The character before `index`; `None` at the start.
    fn before(&self, index: usize) -> Option<char> {
        index.checked_sub(1).and_then(|i| self.get(i))
    }

    fn is_free(&self, index: usize) -> bool {
        self.chars.get(index).is_some_and(|ch| ch.free)
    }

    /// Whether the rules may change every character of `range`, all in one text slot.
    fn editable(&self, range: Range<usize>) -> bool {
        let slot = self.chars.get(range.start).and_then(|ch| ch.slot);
        self.chars[range]
            .iter()
            .all(|ch| ch.free && ch.slot == slot)
    }

    /// The start of the run of spaces that ends at `end`.
    fn spaces_before(&self, end: usize) -> usize {
        let mut start = end;
        while start > 0 && self.is_free(start - 1) && is_space(self.chars[start - 1].c) {
            start -= 1;
        }
        start
    }

    /// The end of the run of spaces that starts at `start`.
    fn spaces_after(&self, start: usize) -> usize {
        let mut end = start;
        while self.is_free(end) && is_space(self.chars[end].c) {
            end += 1;
        }
        end
    }

    /// The character ranges of the matches of `re` in the paragraph text.
    fn matches(&self, re: &Regex) -> Vec<Range<usize>> {
        let text = self.text();
        self.char_ranges(&text, re.find_iter(&text).map(|m| m.range()))
    }

    /// The character ranges of byte `ranges` of `text`, the paragraph text, which go up
    /// without overlap.
    fn char_ranges(
        &self,
        text: &str,
        ranges: impl Iterator<Item = Range<usize>>,
    ) -> Vec<Range<usize>> {
        // The byte and character offsets reached so far.
        let (mut byte, mut char) = (0, 0);
        let mut index = |to: usize| {
            char += text[byte..to].chars().count();
            byte = to;
            char
        };
        ranges
            .map(|range| index(range.start)..index(range.end))
            .collect()
    }

    /// Applies non-overlapping edits. New characters join the slot of the characters they
    /// replace; an insertion joins the slot of its neighbour, else it is dropped. From the
    /// last edit to the first, an edit that overlaps one kept after it is dropped.
    fn apply(&mut self, mut edits: Vec<Edit>) {
        edits.sort_by_key(|(range, _)| Reverse(range.start));
        // The slot of the character at `limit` once the kept edits are made: `None` past
        // the end, `Some(None)` for an opaque one.
        let slot_at = |at: usize, limit: usize, head: Option<Option<usize>>| match at < limit {
            true => self.chars.get(at).map(|ch| ch.slot),
            false => head,
        };
        let mut kept = Vec::new();
        let mut limit = usize::MAX;
        let mut head = None;
        for (range, text) in edits {
            if range.end > limit {
                continue;
            }
            let neighbour = if range.is_empty() {
                let before = range.start.checked_sub(1);
                slot_at(range.start, limit, head)
                    .flatten()
                    .or_else(|| before.and_then(|i| self.chars[i].slot))
            } else {
                self.chars[range.start].slot
            };
            let Some(slot) = neighbour else {
                continue;
            };
            head = match text.is_empty() {
                true => slot_at(range.end, limit, head),
                false => Some(Some(slot)),
            };
            limit = range.start;
            kept.push((range, text, slot));
        }
        if kept.is_empty() {
            return;
        }
        let mut chars = Vec::with_capacity(self.chars.len());
        let mut at = 0;
        for (range, text, slot) in kept.into_iter().rev() {
            chars.extend_from_slice(&self.chars[at..range.start]);
            chars.extend(text.chars().map(|c| Ch {
                c,
                slot: Some(slot),
                free: true,
            }));
            at = range.end;
        }
        chars.extend_from_slice(&self.chars[at..]);
        self.chars = chars;
    }

    /// Rewrites each match of `re` that stands alone (TYP-03) and that `rewrite` reads.
    fn rewrite_matches(
        &mut self,
        re: &Regex,
        rewrite: impl Fn(&str, &Line, Range<usize>) -> Option<String>,
    ) {
        let edits = self
            .matches(re)
            .into_iter()
            .filter(|range| self.editable(range.clone()) && self.stands_alone(range.clone()))
            .filter_map(|range| {
                let text: String = self.chars[range.clone()].iter().map(|ch| ch.c).collect();
                let new = rewrite(&text, self, range.clone())?;
                (new != text).then_some((range, new))
            })
            .collect();
        self.apply(edits);
    }

    /// Whether a date or number at `range` is not glued to a word, a code or another
    /// number: it follows a space or an opening sign, and is followed by a space or
    /// punctuation that ends it.
    fn stands_alone(&self, range: Range<usize>) -> bool {
        let before = self.before(range.start);
        let after = self.get(range.end);
        let next = self.get(range.end + 1);
        let before_ok = match before {
            None => true,
            Some(c) if is_space(c) => {
                // `1 234,56` with a plain space may be one number: left as is.
                !(c == ' '
                    && self
                        .before(range.start - 1)
                        .is_some_and(|c| c.is_ascii_digit()))
            }
            Some(c) => "([{«“‘„\"'".contains(c) || UNITS.contains(c),
        };
        let after_ok = match after {
            None => true,
            Some(c) if is_space(c) => true,
            Some('.' | ',' | ':' | ';') => next.is_none_or(|c| !c.is_alphanumeric()),
            Some(c) => CLOSERS.contains(c) || UNITS.contains(c),
        };
        before_ok && after_ok
    }

    /// An em dash between two words, with a space on each side, becomes the chosen
    /// punctuation; other dashes stay (TYP-02).
    fn em_dash(&mut self, choice: EmDash) {
        let dashes: Vec<(usize, usize, usize)> = (0..self.chars.len())
            .filter(|&i| self.chars[i].c == '—' && self.is_free(i))
            .filter_map(|i| {
                let (start, end) = (self.spaces_before(i), self.spaces_after(i + 1));
                let between_words = start < i
                    && end > i + 1
                    && start > 0
                    && self.get(end).is_some_and(|c| !c.is_whitespace())
                    && self.before(start).is_some_and(|c| !c.is_whitespace());
                between_words.then_some((start, i, end))
            })
            .collect();
        let mut edits: Vec<Edit> = Vec::new();
        match choice {
            EmDash::Keep => {}
            EmDash::Semicolon | EmDash::Comma | EmDash::Colon => {
                let mark = match choice {
                    EmDash::Semicolon => ";",
                    EmDash::Comma => ",",
                    _ => ":",
                };
                edits.extend(
                    dashes
                        .iter()
                        .map(|&(start, i, _)| (start..i + 1, mark.to_owned())),
                );
            }
            EmDash::EnDash => {
                edits.extend(dashes.iter().map(|&(_, i, _)| (i..i + 1, "–".to_owned())));
            }
            EmDash::Parentheses => {
                // Dashes pair up within their sentence only.
                let ends = self.sentence_ends();
                let sentence = |at: usize| ends.partition_point(|&end| end < at);
                for in_sentence in dashes.chunk_by(|a, b| sentence(a.1) == sentence(b.1)) {
                    for pair in in_sentence.chunks(2) {
                        let (_, open, open_end) = pair[0];
                        match pair.get(1) {
                            Some(&(close_start, close, _)) => {
                                edits.push((close_start..close + 1, ")".to_owned()));
                            }
                            // A lone dash: its remark ends with the sentence, else it stays.
                            None => match self.sentence_end(&ends, open_end) {
                                Some(at) => edits.push((at..at, ")".to_owned())),
                                None => continue,
                            },
                        }
                        edits.push((open..open_end, "(".to_owned()));
                    }
                }
            }
        }
        self.apply(edits);
    }

    /// The positions of the `.`, `!`, `?` and `…` that end a sentence: followed by a space
    /// or the end of the paragraph.
    fn sentence_ends(&self) -> Vec<usize> {
        (0..self.chars.len())
            .filter(|&i| {
                self.is_free(i)
                    && ".!?…".contains(self.chars[i].c)
                    && self.get(i + 1).is_none_or(char::is_whitespace)
            })
            .collect()
    }

    /// Where the sentence that goes on at `from` ends: before its final `.`, `!`, `?` or
    /// `…`, else at the end of the paragraph when it ends in text. `ends` are the
    /// [`Self::sentence_ends`].
    fn sentence_end(&self, ends: &[usize], from: usize) -> Option<usize> {
        let end = ends
            .get(ends.partition_point(|&i| i < from))
            .map(|&end| self.spaces_before(end));
        end.or_else(|| {
            let last = self.chars.len().checked_sub(1)?;
            self.is_free(last).then_some(self.chars.len())
        })
    }

    /// ISO dates and dates with a month name of `lang` take `format` (TYP-03).
    fn dates(&mut self, format: &str, lang: &str) {
        let write = |iso: Option<String>| Some(format_date(&iso?, format, Some(lang)).value);
        self.rewrite_matches(&ISO_DATE, |text, _, _| {
            write(parse_date(text, "yyyy-MM-dd", Some(lang)))
        });
        // `parse_date` reads month names of every language; only those of `lang` count.
        let in_lang = |text: &str, read: &str| {
            let iso = parse_date(text, read, Some(lang))?;
            let written = format_date(&iso, &read.replacen("dd", "d", 1), Some(lang)).value;
            let words = |text: &str| {
                text.split_whitespace()
                    .map(str::to_lowercase)
                    .collect::<Vec<_>>()
            };
            let day = |word: &String| word.trim_start_matches('0').to_owned();
            let same = words(text)
                .iter()
                .map(day)
                .eq(words(&written).iter().map(day));
            same.then_some(iso)
        };
        self.rewrite_matches(&DAY_MONTH_YEAR, |text, _, _| {
            write(in_lang(text, "dd MMMM yyyy"))
        });
        self.rewrite_matches(&MONTH_DAY_YEAR, |text, _, _| {
            write(in_lang(&text.replace(',', ""), "MMMM dd yyyy"))
        });
    }

    /// Numbers whose form leaves no doubt take the chosen separators (TYP-03).
    fn numbers(&mut self, style: Numbers) {
        self.rewrite_matches(&NUMBER, |text, line, range| {
            let unit = line.next_to_unit(range);
            let (integer, decimals) = read_number(text, unit, style == Numbers::French)?;
            Some(write_number(&integer, decimals.as_deref(), style))
        });
    }

    /// Whether a currency or percent sign sits next to `range`, a space apart at most.
    fn next_to_unit(&self, range: Range<usize>) -> bool {
        let is_unit = |i: Option<usize>| {
            i.and_then(|i| self.get(i))
                .is_some_and(|c| UNITS.contains(c))
        };
        let after = if self.get(range.end).is_some_and(is_space) {
            range.end + 1
        } else {
            range.end
        };
        let before = match range.start.checked_sub(1) {
            Some(i) if self.get(i).is_some_and(is_space) => i.checked_sub(1),
            other => other,
        };
        is_unit(Some(after)) || is_unit(before)
    }

    /// `...` becomes `…`; longer runs of dots stay.
    fn ellipsis(&mut self) {
        let edits = (0..self.chars.len().saturating_sub(2))
            .filter(|&i| {
                (i..i + 3).all(|k| self.get(k) == Some('.'))
                    && self.editable(i..i + 3)
                    && self.before(i) != Some('.')
                    && self.get(i + 3) != Some('.')
            })
            .map(|i| (i..i + 3, "…".to_owned()))
            .collect();
        self.apply(edits);
    }

    /// Straight quotes become the chosen marks: double quotes by nesting level, single
    /// quotes as second-level marks. Paired quotes only: when the double quotes of the
    /// paragraph do not pair up, they all stay. French guillemets get a thin no-break space
    /// inside.
    fn quotes(&mut self, style: Quotes) {
        let pairs = self.double_quote_pairs().into_iter().chain(
            self.single_quote_pairs()
                .into_iter()
                .map(|(open, close)| (open, close, 2)),
        );
        let mut edits = Vec::new();
        for (open_at, close_at, level) in pairs {
            let Some((open, close)) = quote_marks(style, level) else {
                return;
            };
            edits.push((open_at..self.spaces_after(open_at + 1), open.to_owned()));
            edits.push((self.spaces_before(close_at)..close_at + 1, close.to_owned()));
        }
        if style == Quotes::French {
            let (open, close) = FRENCH_QUOTES;
            for i in 0..self.chars.len() {
                match self.chars[i].c {
                    '«' if self.is_free(i) => {
                        edits.push((i..self.spaces_after(i + 1), open.to_owned()));
                    }
                    '»' if self.is_free(i) => {
                        edits.push((self.spaces_before(i)..i + 1, close.to_owned()));
                    }
                    _ => {}
                }
            }
        }
        edits.retain(|(range, text)| {
            let old: String = self.chars[range.clone()].iter().map(|ch| ch.c).collect();
            old != *text
        });
        self.apply(edits);
    }

    /// The straight double quotes that pair up, with their nesting level (1 for the outer
    /// pair). A quote after a space or an opening sign, before a word, opens; a quote after
    /// a word closes the last one open; a quote between spaces closes, else opens. Quotes
    /// that do not all pair up give no pair (TYP-03).
    fn double_quote_pairs(&self) -> Vec<(usize, usize, usize)> {
        let mut pairs = Vec::new();
        let mut open: Vec<usize> = Vec::new();
        for i in (0..self.chars.len()).filter(|&i| self.chars[i].c == '"' && self.is_free(i)) {
            let (before, after) = (self.before(i), self.get(i + 1));
            let word_before = before.is_some_and(|c| !c.is_whitespace() && !OPENERS.contains(c));
            let word_after = after.is_some_and(|c| !c.is_whitespace() && !CLOSERS.contains(c));
            match (word_before, word_after) {
                (false, true) => open.push(i),
                // A quote glued to words on both sides closes an open quote (before a
                // footnote mark), else it is an inch mark or a typo.
                (true, _) | (false, false) => match open.pop() {
                    Some(start) => pairs.push((start, i, open.len() + 1)),
                    None if !word_before => open.push(i),
                    None => return Vec::new(),
                },
            }
        }
        if open.is_empty() { pairs } else { Vec::new() }
    }

    /// The straight single quotes that pair up as quotes (TYP-03). When in doubt, a single
    /// quote is an apostrophe: one between two letters always is, one next to a digit never
    /// marks a quote (`'90s`, a foot mark `5'`). The others pair only when they all form
    /// clean pairs: an opener at a word start, then a closer at a word end in the same
    /// sentence, with at least two letters between; else none pairs.
    fn single_quote_pairs(&self) -> Vec<(usize, usize)> {
        let candidates: Vec<usize> = (0..self.chars.len())
            .filter(|&i| self.chars[i].c == '\'' && self.is_free(i))
            .filter(|&i| {
                let (before, after) = (self.before(i), self.get(i + 1));
                let between_letters = before.is_some_and(char::is_alphabetic)
                    && after.is_some_and(char::is_alphabetic);
                let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
                !between_letters && !digit(before) && !digit(after)
            })
            .collect();
        let opens = |i: usize| {
            self.before(i)
                .is_none_or(|c| c.is_whitespace() || OPENERS.contains(c))
                && self.get(i + 1).is_some_and(char::is_alphabetic)
        };
        let closes = |i: usize| {
            self.before(i)
                .is_some_and(|c| !c.is_whitespace() && !OPENERS.contains(c))
                && self.get(i + 1).is_none_or(|c| !c.is_alphanumeric())
        };
        let ends = self.sentence_ends();
        let clean = |open: usize, close: usize| {
            let letters = self.chars[open + 1..close]
                .iter()
                .filter(|ch| ch.c.is_alphabetic())
                .count();
            opens(open)
                && closes(close)
                && letters >= 2
                && ends
                    .get(ends.partition_point(|&end| end <= open))
                    .is_none_or(|&end| end >= close)
        };
        let pairs: Vec<(usize, usize)> = candidates
            .chunks(2)
            .filter_map(|pair| match *pair {
                [open, close] if clean(open, close) => Some((open, close)),
                _ => None,
            })
            .collect();
        if pairs.len() * 2 == candidates.len() {
            pairs
        } else {
            Vec::new()
        }
    }

    /// A straight single quote that marks no quote becomes `’`: after a letter (`l'été`,
    /// `students'`) or at a word start (`'tis`, `'90s`). One after a digit, a foot mark,
    /// stays.
    fn apostrophe(&mut self) {
        let quotes: Vec<usize> = self
            .single_quote_pairs()
            .into_iter()
            .flat_map(|(open, close)| [open, close])
            .collect();
        let edits = (0..self.chars.len())
            .filter(|&i| {
                let (before, after) = (self.before(i), self.get(i + 1));
                self.chars[i].c == '\''
                    && self.is_free(i)
                    && quotes.binary_search(&i).is_err()
                    && (before.is_some_and(char::is_alphabetic)
                        || (before.is_none_or(|c| !c.is_ascii_digit())
                            && after.is_some_and(char::is_alphanumeric)))
            })
            .map(|i| (i..i + 1, "’".to_owned()))
            .collect();
        self.apply(edits);
    }

    /// The space before `; : ! ?` used as punctuation: after a word, and followed by a
    /// space, the end or closing punctuation. Times, ratios and `a:b` forms stay (TYP-01).
    fn space_before(&mut self, choice: SpaceBefore) {
        const MARKS: &str = ";:!?";
        let mut edits = Vec::new();
        let mut i = 0;
        while i < self.chars.len() {
            if !(self.is_free(i) && MARKS.contains(self.chars[i].c)) {
                i += 1;
                continue;
            }
            let mark = self.chars[i].c;
            let mut end = i + 1;
            while self.is_free(end) && MARKS.contains(self.chars[end].c) {
                end += 1;
            }
            let start = self.spaces_before(i);
            let before = self.before(start);
            let after = self.get(end);
            let next_word = self.get(self.spaces_after(end));
            let punctuation = before.is_some_and(|c| !c.is_whitespace() && !OPENERS.contains(c))
                && after.is_none_or(|c| c.is_whitespace() || CLOSERS.contains(c));
            let ratio = mark == ':'
                && before.is_some_and(|c| c.is_ascii_digit())
                && next_word.is_some_and(|c| c.is_ascii_digit());
            if punctuation && !ratio {
                let space = match (choice, mark) {
                    (SpaceBefore::Thin, ':') | (SpaceBefore::Nbsp, _) => NBSP.to_string(),
                    (SpaceBefore::Thin, _) => NNBSP.to_string(),
                    _ => String::new(),
                };
                let old: String = self.chars[start..i].iter().map(|ch| ch.c).collect();
                if old != space {
                    edits.push((start..i, space));
                }
            }
            i = end;
        }
        self.apply(edits);
    }
}

/// French guillemets, with a thin no-break space inside.
const FRENCH_QUOTES: (&str, &str) = ("«\u{202F}", "\u{202F}»");

/// The opening and closing marks of a quote at nesting `level` (1 for the outer pair):
/// the language's first-level marks, then its second-level marks, in turn. `None` for
/// `keep`.
fn quote_marks(style: Quotes, level: usize) -> Option<(&'static str, &'static str)> {
    let outer = level % 2 == 1;
    Some(match (style, outer) {
        (Quotes::French, true) => FRENCH_QUOTES,
        (Quotes::French, false) | (Quotes::English, true) => ("“", "”"),
        (Quotes::English, false) => ("‘", "’"),
        (Quotes::German, true) => ("„", "“"),
        (Quotes::German, false) => ("‚", "‘"),
        (Quotes::Keep, _) => return None,
    })
}

/// Spaces the rules may add or remove: plain, no-break and thin no-break.
fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | NBSP | NNBSP)
}

/// The digits of a number written with separators whose role leaves no doubt, and of its
/// decimals (TYP-03). `None` for an integer without separators (a year, a code), a
/// version or section number, an IP address, and `1,234` or `1.234`. A single decimal
/// point counts only next to a currency or percent sign (`unit`); so does a single comma,
/// unless the style reads it as the decimal mark (`comma_decimal`, French): `(3,4)` may be
/// a pair of numbers.
fn read_number(text: &str, unit: bool, comma_decimal: bool) -> Option<(String, Option<String>)> {
    let groups: Vec<&str> = text.split(['.', ',', NBSP, NNBSP]).collect();
    let marks: Vec<char> = text.chars().filter(|c| !c.is_ascii_digit()).collect();
    let (&last, others) = marks.split_last()?;
    let decimal = matches!(last, '.' | ',') && !others.contains(&last);
    if decimal && others.is_empty() {
        // One `.` or `,`: a decimal mark, unless it may group thousands or mark a version.
        let needs_unit = last == '.' || !comma_decimal;
        if groups[1].len() == 3 || (needs_unit && !unit) {
            return None;
        }
    }
    let (thousands, integer) = if decimal {
        (others, &groups[..groups.len() - 1])
    } else {
        (marks.as_slice(), groups.as_slice())
    };
    let kind = |c: char| if is_space(c) { ' ' } else { c };
    let same_kind = thousands.iter().all(|&c| kind(c) == kind(thousands[0]));
    // Dots alone (`1.234.567`) may be a version or an address; with a decimal comma they group.
    let dots_alone = thousands.first() == Some(&'.') && !decimal;
    let grouped = thousands.is_empty()
        || (same_kind
            && !dots_alone
            && integer[0].len() <= 3
            && integer[1..].iter().all(|group| group.len() == 3));
    if !grouped {
        return None;
    }
    Some((
        integer.concat(),
        decimal.then(|| groups[groups.len() - 1].to_owned()),
    ))
}

/// A number in the chosen style: thousands grouped by three, then the decimals.
fn write_number(integer: &str, decimals: Option<&str>, style: Numbers) -> String {
    let (group, point) = match style {
        Numbers::French => (Some(NNBSP), ','),
        Numbers::German => (Some('.'), ','),
        Numbers::English => (Some(','), '.'),
        Numbers::Plain | Numbers::Keep => (None, ','),
    };
    let mut out = String::new();
    for (i, digit) in integer.chars().enumerate() {
        if i > 0 && (integer.len() - i).is_multiple_of(3) {
            out.extend(group);
        }
        out.push(digit);
    }
    if let Some(decimals) = decimals {
        out.push(point);
        out.push_str(decimals);
    }
    out
}

#[cfg(test)]
mod tests;
