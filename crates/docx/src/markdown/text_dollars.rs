//! The `$` that stay text, as in amounts: which formulas comrak reads are text, and the
//! `$` to escape so that it does not read them (MTH-01).

use std::collections::HashSet;
use std::ops::Range;

use comrak::nodes::{AstNode, LineColumn, NodeValue};

/// The byte offsets in `text` of the opening `$` of the first inline formula of each block
/// or table cell of `root` that [`parse_tree`](super::parse_tree) reads as text, each with its block. Only
/// the first: escaping it can pair the other `$` of its block differently (`x$^2$ and
/// ($x$)`). A formula whose position comrak gives wrong is left as it is.
pub(super) fn text_formulas<'a>(root: &'a AstNode<'a>, text: &str) -> Vec<(usize, TextBlock)> {
    let line_starts: Vec<usize> = std::iter::once(0)
        .chain(text.match_indices('\n').map(|(at, _)| at + 1))
        .collect();
    let offset = |at: LineColumn| {
        let start = line_starts.get(at.line.checked_sub(1)?)?;
        (start + at.column).checked_sub(1)
    };
    let mut cells = CellReader::default();
    let mut blocks = HashSet::new();
    root.descendants()
        .filter_map(|node| {
            let data = node.data.borrow();
            let NodeValue::Math(math) = &data.value else {
                return None;
            };
            if !math.dollar_math || math.display_math {
                return None;
            }
            // comrak places the inlines of a table cell as if its `\|` were `|`.
            let cell = match node
                .ancestors()
                .find(|n| matches!(n.data.borrow().value, NodeValue::TableCell))
            {
                Some(cell) => Some(offset(cell.data.borrow().sourcepos.start)?),
                None => None,
            };
            let mut at = |position: LineColumn| {
                let at = offset(position)?;
                Some(cell.map_or(at, |cell| cells.source(text, cell, at)))
            };
            let (open, close) = (at(data.sourcepos.start)?, at(data.sourcepos.end)?);
            // Never escape anything but an unescaped `$`, so that each round has fewer.
            if !is_dollar(text, open)
                || !is_dollar(text, close)
                || !reads_as_text(text, open, close)
            {
                return None;
            }
            let block = node.ancestors().find(|n| n.data.borrow().value.block())?;
            let position = block.data.borrow().sourcepos;
            let range = offset(position.start)?..offset(position.end)? + 1;
            let block_of = TextBlock {
                range,
                cell: cell.is_some(),
            };
            Some((block, open, block_of))
        })
        .filter(|(block, _, _)| blocks.insert(std::ptr::from_ref(*block)))
        .map(|(_, open, block)| (open, block))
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

/// An open `[` or `![`, as comrak keeps it.
#[derive(Clone)]
struct Bracket {
    image: bool,
    /// Another bracket opened after it.
    bracket_after: bool,
}

/// Where the scan of [`block_text_openers`] is: the next special character, the open
/// brackets, and whether a link was just made.
#[derive(Clone, Default)]
struct Scan {
    next: usize,
    brackets: Vec<Bracket>,
    link_made: LinkMade,
}

/// The `$` the rounds of [`parse_tree`](super::parse_tree) escape in `block` of `text`, in the order they
/// escape them. `None` when the block holds anything but text, emphasis, links, images
/// and `\$` (and `\|` in a cell), which could take a `$` out of the pairing (a code span,
/// a tag, an autolink, `$$`, a reference definition or a full reference, a footnote, a
/// quote's `>`), or when a reference definition could change which brackets make a link:
/// the rounds parse it.
///
/// Reads the block as comrak does, from left to right. An opener is not followed by a
/// space, and its closer is the next `$` that no backslash escapes, unless that one
/// follows a space or comes before a digit; a `$` that opens nothing stays text. A formula
/// takes in the brackets it spans, and an inline link its destination and title. Escaping
/// a `$` lets the `$` before it, if it opened nothing, look further for its closer: the
/// scan goes back to it, unless a space follows it.
pub(super) fn block_text_openers(text: &str, block: TextBlock) -> Option<Vec<usize>> {
    let TextBlock { range, cell } = block;
    if !holds_simple_text(text.get(range.clone())?, cell) {
        return None;
    }
    let bytes = text.as_bytes();
    let specials: Vec<usize> = range
        .clone()
        .filter(|&at| matches!(bytes[at], b'$' | b'[' | b']' | b'!'))
        .collect();
    let dollars: Vec<usize> = specials
        .iter()
        .copied()
        .filter(|&at| bytes[at] == b'$')
        .collect();
    let mut escaped: Vec<bool> = dollars
        .iter()
        .map(|&at| at > 0 && bytes[at - 1] == b'\\')
        .collect();
    let after = |at: usize| specials.partition_point(|&special| special < at);
    let mut scan = Scan::default();
    // The `$` tried as openers that opened nothing but still may, each with the scan as it
    // was there.
    let mut failed: Vec<Scan> = Vec::new();
    let mut openers = Vec::new();
    while let Some(&at) = specials.get(scan.next) {
        match bytes[at] {
            b'$' => {
                let index = dollars.partition_point(|&dollar| dollar < at);
                if escaped[index] {
                    scan.next += 1;
                    continue;
                }
                match closing_dollar(bytes, &dollars, &escaped, index) {
                    Some(close) if reads_as_text(text, at, close) => {
                        escaped[index] = true;
                        openers.push(at);
                        match failed.pop() {
                            Some(back) => scan = back,
                            None => scan.next += 1,
                        }
                    }
                    Some(close) => {
                        failed.clear();
                        scan.next = after(close + 1);
                    }
                    None => {
                        if is_space_at(bytes, at + 1) {
                            // It never opens a formula, whatever is escaped after it, so
                            // the `$` before it have nothing new to find either.
                            failed.clear();
                        } else {
                            failed.push(scan.clone());
                        }
                        scan.next += 1;
                    }
                }
            }
            b'[' => {
                scan.open_bracket(false);
                scan.next += 1;
            }
            b'!' => {
                scan.next += 1;
                if bytes.get(at + 1) == Some(&b'[') {
                    scan.open_bracket(true);
                    scan.next += 1;
                }
            }
            _ => {
                scan.next += 1;
                let Some(last) = scan.brackets.last().cloned() else {
                    continue;
                };
                if !last.image && scan.link_made != LinkMade::No {
                    if scan.link_made == LinkMade::Maybe {
                        return None;
                    }
                    scan.brackets.pop();
                    continue;
                }
                scan.brackets.pop();
                if let Some(end) = inline_link_end(bytes, at + 1, range.end) {
                    // comrak places what follows a destination or title on several lines
                    // wrong, which the rounds leave as it is.
                    if bytes[at + 1..end].iter().any(|&b| b == b'\n' || b == b'\r') {
                        return None;
                    }
                    if !last.image {
                        scan.link_made = LinkMade::Yes;
                    }
                    // A `$` in the destination or the title was the closer the `$` before
                    // it tried: no later escape changes what they opened.
                    let taken = dollars.partition_point(|&dollar| dollar < at)
                        ..dollars.partition_point(|&dollar| dollar < end);
                    if escaped[taken].contains(&false) {
                        failed.clear();
                    }
                    scan.next = after(end);
                } else if !last.image && !last.bracket_after {
                    // A shortcut reference, `[text]`, is a link if it is defined.
                    scan.link_made = LinkMade::Maybe;
                }
            }
        }
    }
    Some(openers)
}

/// Whether `content`, a block or a table `cell`, holds only what [`block_text_openers`]
/// reads by itself.
fn holds_simple_text(content: &str, cell: bool) -> bool {
    let escapes_only = content.match_indices('\\').all(|(at, _)| {
        let escaped = content[at + 1..].chars().next();
        escaped == Some('$') || (cell && escaped == Some('|'))
    });
    escapes_only
        && !content.contains(['`', '<', '>'])
        && !["www.", "://", "$$", "[^", "][", "]:"]
            .iter()
            .any(|syntax| content.contains(syntax))
}

/// Where the formula that `dollars[index]` opens in `bytes` closes, if it opens one:
/// `escaped` says which of the `dollars` a backslash escapes.
fn closing_dollar(
    bytes: &[u8],
    dollars: &[usize],
    escaped: &[bool],
    index: usize,
) -> Option<usize> {
    if is_space_at(bytes, dollars[index] + 1) {
        return None;
    }
    (index + 1..dollars.len())
        .find(|&next| !escaped[next])
        .map(|next| dollars[next])
        .filter(|&close| {
            !is_space_at(bytes, close - 1) && !bytes.get(close + 1).is_some_and(u8::is_ascii_digit)
        })
}

impl Scan {
    /// Opens a `[`, or a `![` when `image` is set.
    fn open_bracket(&mut self, image: bool) {
        if let Some(last) = self.brackets.last_mut() {
            last.bracket_after = true;
        }
        self.brackets.push(Bracket {
            image,
            bracket_after: false,
        });
        if !image {
            self.link_made = LinkMade::No;
        }
    }
}

/// Whether `bytes` hold comrak's white space at `at`.
fn is_space_at(bytes: &[u8], at: usize) -> bool {
    bytes.get(at).copied().is_some_and(is_comrak_space)
}

/// comrak's white space.
fn is_comrak_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

/// Where the inline link destination and title that `bytes` hold at `at`, after a `]`,
/// end, as comrak reads them in a block that ends at `end`: past the `)`. `None` when no
/// `(…)` follows. Angle brackets and backslashes before anything but `$` or `|` are left
/// to the rounds.
fn inline_link_end(bytes: &[u8], at: usize, end: usize) -> Option<usize> {
    if at >= end || bytes[at] != b'(' {
        return None;
    }
    let spaces = |from: usize| {
        from + bytes[from..end]
            .iter()
            .take_while(|&&b| is_comrak_space(b))
            .count()
    };
    let url = spaces(at + 1);
    if url >= end {
        return None;
    }
    // The destination: up to a space, a control character or an unbalanced `)`.
    let mut url_end = url;
    let mut depth = 0;
    while url_end < end {
        match bytes[url_end] {
            b'\\' if url_end + 1 < end && bytes[url_end + 1].is_ascii_punctuation() => {
                url_end += 2;
                continue;
            }
            b'(' => {
                depth += 1;
                if depth > 32 {
                    return None;
                }
            }
            b')' if depth == 0 => break,
            b')' => depth -= 1,
            b if is_comrak_space(b) || (b.is_ascii_control() && b != 0) => {
                if url_end == url {
                    return None;
                }
                break;
            }
            _ => {}
        }
        url_end += 1;
    }
    if depth != 0 {
        return None;
    }
    let title = spaces(url_end);
    let title_end = match (title > url_end, bytes.get(title)) {
        // The title runs to its closing mark: no backslash can escape one here.
        (true, Some(&open @ (b'"' | b'\'' | b'('))) => {
            let close = if open == b'(' { b')' } else { open };
            match bytes[title + 1..end]
                .iter()
                .position(|&b| b == close || (open == b'(' && b == b'('))
            {
                Some(length) if bytes[title + 1 + length] == close => title + length + 2,
                _ => title,
            }
        }
        _ => title,
    };
    let last = spaces(title_end);
    (last < end && bytes[last] == b')').then_some(last + 1)
}

/// Finds where the bytes of table cells are in the source text, where a `|` of a cell is
/// written `\|`. It goes on from the byte it found last, so that asking for the bytes of a
/// cell in order reads the cell once.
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
            let escaped_pipe = bytes.get(self.source..self.source + 2) == Some(b"\\|");
            self.source += if escaped_pipe { 2 } else { 1 };
            self.at += 1;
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
