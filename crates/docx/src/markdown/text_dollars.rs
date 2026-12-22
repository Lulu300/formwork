//! The `$` that stay text, as in amounts: which formulas comrak reads are text, and the
//! `$` to escape so that it does not read them (MTH-01).

use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::Range;

use comrak::nodes::{AstNode, LineColumn, NodeValue};

/// The byte offsets in `text` of the opening `$` of the first inline formula of each block
/// or table cell of `root` that [`parse_tree`](super::parse_tree) reads as text, each with
/// its block. Only the first: escaping it can pair the other `$` of its block differently
/// (`x$^2$ and ($x$)`). A formula whose position comrak gives wrong is left as it is.
pub(super) fn text_formulas<'a>(root: &'a AstNode<'a>, text: &str) -> Vec<(usize, TextBlock)> {
    let line_starts: Vec<usize> = std::iter::once(0)
        .chain(text.match_indices('\n').map(|(at, _)| at + 1))
        .collect();
    let offset = |at: LineColumn| {
        let start = line_starts.get(at.line.checked_sub(1)?)?;
        (start + at.column).checked_sub(1)
    };
    let mut cells = CellReader::default();
    // The block of the nodes that come next, until its first text formula.
    let mut block: Option<&AstNode> = None;
    root.descendants()
        .filter_map(|node| {
            let data = node.data.borrow();
            if data.value.block() {
                block = Some(node);
                return None;
            }
            let NodeValue::Math(math) = &data.value else {
                return None;
            };
            if !math.dollar_math || math.display_math {
                return None;
            }
            let block_data = block?.data.borrow();
            let position = block_data.sourcepos;
            let range = offset(position.start)?..offset(position.end)? + 1;
            let cell = matches!(block_data.value, NodeValue::TableCell);
            // comrak places the inlines of a table cell as if its `\|` were `|`.
            let mut at = |position: LineColumn| {
                let at = offset(position)?;
                Some(if cell {
                    cells.source(text, range.start, at)
                } else {
                    at
                })
            };
            let (open, close) = (at(data.sourcepos.start)?, at(data.sourcepos.end)?);
            // Never escape anything but an unescaped `$`, so that each round has fewer.
            if !is_dollar(text, open)
                || !is_dollar(text, close)
                || !reads_as_text(text, open, close)
            {
                return None;
            }
            block = None;
            Some((open, TextBlock { range, cell }))
        })
        .collect()
}

/// Whether the inline formula from the `$` at `open` to the one at `close` of `text` is
/// text, by the rules of [`parse_tree`](super::parse_tree) (MTH-01).
pub(crate) fn reads_as_text(text: &str, open: usize, close: usize) -> bool {
    let before = text[..open].chars().next_back();
    let after = text[close + 1..].chars().next();
    let first = text[open + 1..].chars().next();
    let last = text[..close].chars().next_back();
    let is_word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let is_space = |c: Option<char>| c.is_some_and(char::is_whitespace);
    // No formula starts with closing punctuation or a slash, which follow an amount
    // (`7 $),`, `5 $/mois`). `]` may start one: `$]0,1[$`.
    let follows_amount = first.is_some_and(|c| ".,;:!?)»/".contains(c));
    let amount = is_word(before) || follows_amount || is_word(after);
    amount || is_space(first) || is_space(last)
}

/// A block or a table cell holding inline formulas: its byte range in the text parsed.
pub(super) struct TextBlock {
    range: Range<usize>,
    /// A table cell, where `\|` reads as `|`.
    cell: bool,
}

/// The `$` the rounds of [`parse_tree`](super::parse_tree) escape in `block` of `text`.
/// `None` when the block holds what [`Scanner`] does not read: the rounds parse it.
pub(super) fn block_text_openers(text: &str, block: TextBlock) -> Option<Vec<usize>> {
    let start = block.range.start;
    let raw = text.get(block.range.clone())?;
    let content = if block.cell {
        // As `CellReader` counts: `\\|` keeps both its backslashes.
        let parts: Vec<String> = raw
            .split(r"\\")
            .map(|part| part.replace(r"\|", "|"))
            .collect();
        Cow::Owned(parts.join(r"\\"))
    } else {
        Cow::Borrowed(raw)
    };
    let openers = Scanner::new(&content)?.text_openers()?;
    let mut cells = CellReader::default();
    let source = |at: usize| match block.cell {
        true => cells.source(text, start, start + at),
        false => start + at,
    };
    Some(openers.into_iter().map(source).collect())
}

/// Reads the text of a block as comrak does, from left to right, for its `$` only: text,
/// emphasis, links, images, code spans, backslash escapes and plain HTML tags.
///
/// An opener is not followed by a space, and its closer is the next `$` that no backslash
/// comes before, unless that one follows a space or comes before a digit; a `$` that opens
/// nothing stays text. A formula takes in the brackets and backticks it spans, a code span
/// its `$`, and an inline link its destination and title. Escaping a `$` lets the `$`
/// before it, if it opened nothing, look further for its closer: the scan goes back to it,
/// unless a space follows it.
struct Scanner<'t> {
    content: &'t str,
    /// Where each `$` is.
    dollars: Vec<usize>,
    /// For each `$`, its own index while it may close a formula, else that of a later one:
    /// [`Self::next_closer`] follows them.
    closers: Vec<usize>,
    /// Where each `` `$ ``, which closes a `` $`…`$ `` formula, has its `$`.
    code_closers: Vec<usize>,
    /// Where the runs of backticks of each length are.
    backticks: HashMap<usize, Vec<usize>>,
    /// For each `$`, whether it was found to open a text formula, so that the rounds
    /// escape it.
    escaped: Vec<bool>,
    /// Every bracket opened so far, each with the open one before it: the open brackets of
    /// each [`Scan`] are a path in it, so that keeping a scan copies no list.
    brackets: Vec<Bracket>,
    /// The `$` tried as openers that opened nothing but still may, each with the scan as it
    /// was there.
    failed: Vec<Scan>,
    scan: Scan,
}

/// Where a [`Scanner`] is: the next byte, and what the text before it left open.
#[derive(Clone, Copy, Default)]
struct Scan {
    next: usize,
    /// The last open bracket, by its index in [`Scanner::brackets`].
    bracket: Option<usize>,
    /// Whether another bracket opened after it.
    bracket_after: bool,
    link_made: LinkMade,
    /// Whether a run of backticks opened no code span.
    lone_backticks: bool,
}

/// A `[` or `![`, as comrak keeps it.
struct Bracket {
    image: bool,
    /// The last bracket still open when it opened.
    before: Option<usize>,
}

/// What a link that ends makes of the links around it: comrak reads no link inside a
/// link, so a `]` after it closes none of the `[` before it, until a new `[`.
#[derive(Clone, Copy, Default, PartialEq)]
enum LinkMade {
    #[default]
    No,
    Yes,
    /// A `[…]` that a reference definition may make a link.
    Maybe,
}

/// The longest run of backticks comrak reads as the start of a code span.
const MAX_BACKTICKS: usize = 80;

impl<'t> Scanner<'t> {
    /// `None` when `content` may hold what this scanner does not read: an autolink, `$$`, a
    /// reference definition or a full reference, a footnote, the `>` of a quote, a `$` that
    /// opens a formula but closes none, or a `` $` `` whose closer an escape could change.
    fn new(content: &'t str) -> Option<Self> {
        let unread = ["www.", "://", "$$", "[^", "][", "]:", r"\\$", "$`$", "$``$"];
        let quoted = |line: &str| line.trim_start().starts_with('>');
        if unread.iter().any(|syntax| content.contains(syntax))
            || content.split(['\n', '\r']).any(quoted)
        {
            return None;
        }
        let after = |byte: &'static str| {
            content
                .match_indices(byte)
                .map(|(at, _)| at + byte.len() - 1)
        };
        let dollars: Vec<usize> = after("$").collect();
        let closers = dollars
            .iter()
            .enumerate()
            .map(|(index, &at)| index + usize::from(content[..at].ends_with('\\')))
            .collect();
        let mut backticks: HashMap<usize, Vec<usize>> = HashMap::new();
        let mut at = 0;
        for run in content.split_inclusive(|c| c != '`') {
            let length = run.bytes().take_while(|&b| b == b'`').count();
            if length > 0 {
                backticks.entry(length).or_default().push(at);
            }
            at += run.len();
        }
        Some(Self {
            content,
            closers,
            code_closers: after("`$").collect(),
            escaped: vec![false; dollars.len()],
            dollars,
            backticks,
            brackets: Vec::new(),
            failed: Vec::new(),
            scan: Scan::default(),
        })
    }

    /// The `$` the rounds escape, in order. `None` when the content holds what this scanner
    /// does not read.
    fn text_openers(mut self) -> Option<Vec<usize>> {
        self.read()?;
        let mut escaped = self.escaped.into_iter();
        self.dollars.retain(|_| escaped.next() == Some(true));
        Some(self.dollars)
    }

    /// Reads the whole content. `None` when it holds what this scanner does not read.
    fn read(&mut self) -> Option<()> {
        let bytes = self.content.as_bytes();
        while let Some(&byte) = bytes.get(self.scan.next) {
            let at = self.scan.next;
            let next = bytes.get(at + 1);
            self.scan.next += 1;
            match byte {
                b'$' => self.dollar(at),
                b'`' => self.backtick(at)?,
                b'\\' if next.is_some_and(u8::is_ascii_punctuation) => self.scan.next += 1,
                b'<' => self.scan.next = at + plain_tag(&self.content[at..])?,
                b'[' => self.open_bracket(false),
                b'!' if next == Some(&b'[') => {
                    self.scan.next += 1;
                    self.open_bracket(true);
                }
                b']' => self.close_bracket(at)?,
                _ => {}
            }
        }
        Some(())
    }

    /// Reads the `$` at `at`: a formula, an opener that is text, or neither.
    fn dollar(&mut self, at: usize) {
        let bytes = self.content.as_bytes();
        let index = self.dollar_from(at);
        if self.escaped[index] {
            return;
        }
        match bytes.get(at + 1) {
            // `` $` `` opens a formula of its own kind, or nothing.
            Some(b'`') => {
                self.failed.clear();
                let closer = self.code_closers.partition_point(|&closer| closer < at + 2);
                if let Some(closer) = self.code_closers.get(closer) {
                    self.scan.next = closer + 1;
                }
                return;
            }
            // It never opens a formula, whatever is escaped after it, so the `$` before it
            // have nothing new to find either.
            Some(&b) if is_dollar_space(b) => return self.failed.clear(),
            _ => {}
        }
        let closer = self.next_closer(index + 1);
        let close = self.dollars.get(closer).copied().filter(|&close| {
            !is_dollar_space(bytes[close - 1])
                && !bytes.get(close + 1).is_some_and(u8::is_ascii_digit)
        });
        match close {
            Some(close) if reads_as_text(self.content, at, close) => {
                self.escaped[index] = true;
                self.closers[index] = closer;
                if let Some(back) = self.failed.pop() {
                    self.scan = back;
                }
            }
            Some(close) => {
                self.failed.clear();
                self.scan.next = close + 1;
            }
            None => self.failed.push(Scan {
                next: at,
                ..self.scan
            }),
        }
    }

    /// Reads the run of backticks at `at`: a code span up to the next run as long, or text.
    /// `None` for a code span after a run that opened none, where comrak forgets some of
    /// the runs that follow.
    fn backtick(&mut self, at: usize) -> Option<()> {
        let ticks = self.content[at..].bytes().take_while(|&b| b == b'`');
        let length = ticks.count();
        self.scan.next = at + length;
        if length > MAX_BACKTICKS {
            return Some(());
        }
        let runs = self.backticks.get(&length).map_or(&[][..], Vec::as_slice);
        let close = runs.partition_point(|&run| run < at + length);
        match runs.get(close) {
            Some(_) if self.scan.lone_backticks => return None,
            Some(&close) => self.skip_to(close + length),
            None => self.scan.lone_backticks = true,
        }
        Some(())
    }

    /// Opens a `[`, or a `![` when `image` is set.
    fn open_bracket(&mut self, image: bool) {
        self.brackets.push(Bracket {
            image,
            before: self.scan.bracket,
        });
        self.scan.bracket = Some(self.brackets.len() - 1);
        self.scan.bracket_after = false;
        if !image {
            self.scan.link_made = LinkMade::No;
        }
    }

    /// Reads the `]` at `at`. `None` when a reference definition could change which
    /// brackets make a link, or for a link this scanner does not read.
    fn close_bracket(&mut self, at: usize) -> Option<()> {
        let Some(last) = self.scan.bracket else {
            return Some(());
        };
        let Bracket { image, before } = self.brackets[last];
        let bracket_after = self.scan.bracket_after;
        self.scan.bracket = before;
        self.scan.bracket_after = true;
        if !image && self.scan.link_made != LinkMade::No {
            return (self.scan.link_made == LinkMade::Yes).then_some(());
        }
        if let Some(length) = inline_link(&self.content[at + 1..])? {
            if !image {
                self.scan.link_made = LinkMade::Yes;
            }
            self.skip_to(at + 1 + length);
        } else if !image && !bracket_after {
            // A shortcut reference, `[text]`, is a link if it is defined.
            self.scan.link_made = LinkMade::Maybe;
        }
        Some(())
    }

    /// Goes on at `end`, past text that is no Markdown. A `$` in it that may close a
    /// formula was the closer the `$` before it tried: no later escape changes what they
    /// opened.
    fn skip_to(&mut self, end: usize) {
        let next = self.dollar_from(self.scan.next);
        let closer = self.next_closer(next);
        if self.dollars.get(closer).is_some_and(|&at| at < end) {
            self.failed.clear();
        }
        self.scan.next = end;
    }

    /// The index of the first `$` at `at` or after it.
    fn dollar_from(&self, at: usize) -> usize {
        self.dollars.partition_point(|&dollar| dollar < at)
    }

    /// The index of the first `$` from the one at `index` on that may close a formula, or
    /// their number. Shortens the way there for the next call.
    fn next_closer(&mut self, mut index: usize) -> usize {
        while let Some(&next) = self.closers.get(index)
            && next != index
        {
            let after = self.closers.get(next).copied().unwrap_or(next);
            self.closers[index] = after;
            index = after;
        }
        index
    }
}

/// Whether comrak takes `byte` for a space beside a `$`: no vertical tab nor form feed.
fn is_dollar_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r')
}

/// Whether comrak takes `byte` for a space between the parts of an inline link.
fn is_link_space(byte: u8) -> bool {
    is_dollar_space(byte) || matches!(byte, 0x0b | 0x0c)
}

/// The length of the HTML tag without attributes that `text` starts with, such as `<br>`,
/// `<br />` or `</u>`. `None` for anything else.
fn plain_tag(text: &str) -> Option<usize> {
    let (tag, _) = text.strip_prefix('<')?.split_once('>')?;
    let name = match tag.strip_prefix('/') {
        Some(name) => name,
        None => tag.strip_suffix('/').unwrap_or(tag),
    };
    let name = name.trim_end_matches(' ');
    let plain = name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    plain.then_some(tag.len() + 2)
}

/// The length of the destination and title of an inline link, `(…)`, that `text` starts
/// with after a `]`, as comrak reads them, or `Some(None)` when it starts with none.
/// `None` for one that the rounds are left to read: with angle brackets, a backslash in its
/// title, or on several lines, after which comrak places what follows wrong.
fn inline_link(text: &str) -> Option<Option<usize>> {
    let bytes = text.as_bytes();
    if bytes.first() != Some(&b'(') {
        return Some(None);
    }
    let spaces = |from: usize| {
        let spaces = bytes[from..].iter().take_while(|&&b| is_link_space(b));
        from + spaces.count()
    };
    let url = spaces(1);
    if bytes.get(url) == Some(&b'<') {
        return None;
    }
    let Some(length) = destination(&bytes[url..]) else {
        return Some(None);
    };
    let url_end = url + length;
    let title = spaces(url_end);
    let title_end = match (title > url_end, bytes.get(title)) {
        (true, Some(&open @ (b'"' | b'\'' | b'('))) => {
            let close = if open == b'(' { b')' } else { open };
            let rest = &text[title + 1..];
            let length = rest.bytes().position(|b| b == close || b == open);
            let inside = &rest[..length.unwrap_or(rest.len())];
            if inside.contains('\\') {
                return None;
            }
            match length {
                Some(length) if rest.as_bytes()[length] == close => title + length + 2,
                _ => title,
            }
        }
        _ => title,
    };
    let last = spaces(title_end);
    if bytes.get(last) != Some(&b')') {
        return Some(None);
    }
    let one_line = !text[..last].contains(['\n', '\r']);
    one_line.then_some(Some(last + 1))
}

/// The length of the link destination `bytes` start with: up to a space, a control
/// character or an unbalanced `)`.
fn destination(bytes: &[u8]) -> Option<usize> {
    let mut at = 0;
    let mut depth = 0;
    while let Some(&byte) = bytes.get(at) {
        match byte {
            b'\\' if bytes.get(at + 1).is_some_and(u8::is_ascii_punctuation) => at += 1,
            b'(' if depth == 32 => return None,
            b'(' => depth += 1,
            b')' if depth == 0 => break,
            b')' => depth -= 1,
            b if is_link_space(b) || (b.is_ascii_control() && b != 0) => {
                if at == 0 {
                    return None;
                }
                break;
            }
            _ => {}
        }
        at += 1;
    }
    (depth == 0 && !bytes.is_empty()).then_some(at)
}

/// Finds where the bytes of table cells are in the source text, where a `|` of a cell is
/// written `\|`. Backslashes pair from the left, as outside a table: `\\|` is an escaped
/// backslash, then a `|`, and the cell holds all of it. The reader goes on from the byte it
/// found last, so that asking for the bytes of a cell in order reads the cell once.
#[derive(Default)]
struct CellReader {
    /// Where the cell starts.
    cell: usize,
    /// The byte found last, counted as if each `\|` of the cell were `|`.
    at: usize,
    /// Where that byte is in the source text.
    source: usize,
}

impl CellReader {
    /// The offset in `text` of the byte that comes `at - cell` bytes after the start of a
    /// table cell at `cell` once each `\|` of the cell is read as `|`.
    fn source(&mut self, text: &str, cell: usize, at: usize) -> usize {
        if cell != self.cell || at < self.at {
            *self = Self {
                cell,
                at: cell,
                source: cell,
            };
        }
        let bytes = text.as_bytes();
        while self.at < at {
            let (source, read) = match bytes.get(self.source..self.source + 2) {
                Some(br"\|") => (2, 1),
                // Between the two, stay before them: the second one escapes nothing.
                Some(br"\\") if self.at + 1 == at => return self.source + 1,
                Some(br"\\") => (2, 2),
                _ => (1, 1),
            };
            self.source += source;
            self.at += read;
        }
        self.source
    }
}

/// Whether the byte at `at` of `text` is a `$` that no backslash escapes.
fn is_dollar(text: &str, at: usize) -> bool {
    let bytes = text.as_bytes();
    bytes.get(at) == Some(&b'$')
        && bytes[..at]
            .iter()
            .rev()
            .take_while(|&&b| b == b'\\')
            .count()
            % 2
            == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mth_01_a_dollar_that_opens_nothing_copies_no_list() {
        /// The bytes `scans` take: `Copy` says that they own no more elsewhere.
        fn bytes_of<T: Copy>(scans: &[T]) -> usize {
            size_of_val(scans)
        }
        let count = 2000;
        for (content, failed) in [
            // Each `$a` waits with all the brackets open.
            (
                format!("5$x$ {}{}", "[ ".repeat(count), "$a ".repeat(count)),
                count,
            ),
            // Each `$5` waits, then the last amount sends the scan back to all of them.
            (format!("{}a$b", "[US$5 ".repeat(count)), 0),
        ] {
            let mut scanner = Scanner::new(&content).unwrap();
            scanner.read().unwrap();
            assert!(scanner.failed.len() >= failed, "{}", scanner.failed.len());
            assert!(bytes_of(&scanner.failed) <= 40 * (count + 1));
            assert!(scanner.brackets.len() <= 2 * count);
        }
    }
}
