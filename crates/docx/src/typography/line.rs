//! The text of a paragraph as one line of characters, and the typography rules that edit it.

use std::cmp::Reverse;
use std::ops::Range;
use std::sync::LazyLock;

use aho_corasick::AhoCorasick;
use formwork_core::front_matter::{format_date, parse_date};
use formwork_core::typography::{EmDash, Numbers, Quotes, SpaceBefore};
use regex::Regex;

use super::Slot;

const NBSP: char = '\u{A0}';

const NNBSP: char = '\u{202F}';

/// Characters after which a quote opens or a number may start.
const OPENERS: &str = "([{«“‘„\"'—–/";

/// Characters that may follow punctuation, a date or a number.
const CLOSERS: &str = ")]}»”’“\"'.,…;:!?";

/// Currency and percent signs next to a number with a decimal point (TYP-03).
const UNITS: &str = "€$£¥%‰";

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

/// One character of a paragraph.
#[derive(Debug, Clone, Copy)]
pub(super) struct Ch {
    pub(super) c: char,
    /// The text slot it belongs to; `None` for an opaque inline.
    pub(super) slot: Option<usize>,
    /// The rules may change it: not in a URL, an e-mail address, the text of a code-like
    /// HTML element or an opaque inline.
    pub(super) free: bool,
}

/// The characters of a paragraph, which the rules edit in place.
pub(super) struct Line {
    pub(super) chars: Vec<Ch>,
}

/// A change: these characters become this text.
pub(super) type Edit = (Range<usize>, String);

impl Line {
    /// The characters of `slots`, those of `PROTECTED` and of the `verbatim` texts kept.
    pub(super) fn new(slots: &[Slot], verbatim: Option<&AhoCorasick>) -> Self {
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
    pub(super) fn slot_texts(&self, count: usize) -> Vec<String> {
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
    pub(super) fn holds(&self, slots: &[Slot]) -> bool {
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
    pub(super) fn apply(&mut self, mut edits: Vec<Edit>) {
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
    pub(super) fn em_dash(&mut self, choice: EmDash) {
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
    pub(super) fn dates(&mut self, format: &str, lang: &str) {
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
    pub(super) fn numbers(&mut self, style: Numbers) {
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
    pub(super) fn ellipsis(&mut self) {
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
    pub(super) fn quotes(&mut self, style: Quotes) {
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
    pub(super) fn apostrophe(&mut self) {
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
    pub(super) fn space_before(&mut self, choice: SpaceBefore) {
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
