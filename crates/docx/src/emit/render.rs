//! Inline Markdown and its escapes: the pieces of a paragraph, and the characters that need a
//! backslash where they stand.

use std::ops::Range;

use super::{Context, comment, longest_run};
use crate::markdown::reads_as_text;
use crate::model::{Block, Inline};

/// How cautiously an inline sequence is written. Each tier is tried in turn
/// until the output parses back to the intended inlines (INL-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tier {
    /// `*`, `**` and `~~` delimiters, bare URLs. `*`, `_` and `~` in the text stay
    /// as they are: most of them cannot pair (TXT-01).
    Minimal,
    /// As `Minimal`, plus a backslash before each `*`, `_` or `~` run of the text
    /// that could open or close emphasis, and before each `$`, and a character reference
    /// for a letter or a digit against a formula (MTH-01).
    Delimiters,
    /// `<em>`, `<strong>` and `<del>` tags, `<url>` autolinks.
    Html,
    /// As `Html`, plus a backslash before every ASCII punctuation character of the text.
    Escaped,
}

impl Tier {
    /// Whether emphasis is written with Markdown delimiters rather than HTML tags.
    fn uses_delimiters(self) -> bool {
        matches!(self, Tier::Minimal | Tier::Delimiters)
    }
}

/// Inline math as `$…$`, or as `` $`…`$ `` when `$…$` would not read back as this formula:
/// LaTeX that starts or ends with a space, starts with closing punctuation, holds a `$` or
/// ends with a backslash (MTH-01).
fn inline_math(latex: &str) -> String {
    let dollars = format!("${latex}$");
    let reads_as_math = !latex.is_empty()
        && !latex.contains('$')
        && !latex.ends_with('\\')
        && !reads_as_text(&dollars, 0, dollars.len() - 1);
    if reads_as_math {
        return dollars;
    }
    // The parser strips one space from each side when both sides have one.
    let pad = latex.starts_with(' ') && latex.ends_with(' ') && !latex.trim().is_empty();
    let space = if pad { " " } else { "" };
    format!("$`{space}{latex}{space}`$")
}

/// A code span whose fence is longer than any backtick run inside (INL-07).
fn code_span(code: &str) -> String {
    let fence = "`".repeat(longest_run(code, '`') + 1);
    // The parser strips one space from each side when both sides have one.
    let pad = code.starts_with('`')
        || code.ends_with('`')
        || (code.starts_with(' ') && code.ends_with(' ') && !code.trim().is_empty());
    let space = if pad { " " } else { "" };
    format!("{fence}{space}{code}{space}{fence}")
}

/// A link destination, in `<…>` form when it holds spaces or parentheses (LNK-05).
fn destination(url: &str) -> String {
    let angle = url
        .chars()
        .any(|c| matches!(c, ' ' | '(' | ')' | '<' | '>') || c.is_control());
    let mut out = String::new();
    let chars: Vec<char> = url.chars().collect();
    for (index, &c) in chars.iter().enumerate() {
        let escape = match c {
            '\\' => true,
            '<' | '>' => angle,
            '&' => entity_follows(|i| chars.get(i).copied(), index),
            _ => false,
        };
        if escape {
            out.push('\\');
        }
        out.push(c);
    }
    if angle { format!("<{out}>") } else { out }
}

/// A link or image title: ` "title"`, or nothing.
fn title_suffix(title: Option<&str>) -> String {
    let Some(title) = title else {
        return String::new();
    };
    let chars: Vec<char> = title.chars().collect();
    let mut out = String::from(" \"");
    for (index, &c) in chars.iter().enumerate() {
        if matches!(c, '"' | '\\') || (c == '&' && entity_follows(|i| chars.get(i).copied(), index))
        {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

/// Whether the `&` at `index` starts something that parses as an entity (TXT-03).
/// `at(i)` gives the character at index `i`.
fn entity_follows(at: impl Fn(usize) -> Option<char>, index: usize) -> bool {
    let mut next = index + 1;
    if at(next) == Some('#') {
        next += 1;
    }
    let name = (next..)
        .take_while(|&i| at(i).is_some_and(|c| c.is_ascii_alphanumeric()))
        .count();
    name > 0 && at(next + name) == Some(';')
}

// ---------------------------------------------------------------------------
// Rendering: inlines → Markdown text.
// ---------------------------------------------------------------------------

/// A piece of emitted inline Markdown.
pub(super) enum Piece {
    /// Literal text, escaped when rendered. `in_link` marks link and image text.
    Text { text: String, in_link: bool },
    /// Markdown syntax, written as is.
    Syntax(String),
}

/// One character of the output, with where it comes from.
struct Char {
    c: char,
    /// Comes from text (escapable), not from syntax.
    text: bool,
    in_link: bool,
}

/// An inline sequence rendered as Markdown.
#[derive(Default)]
pub(super) struct Rendered {
    pub(super) markdown: String,
    /// Contents of the footnotes it references, in label order.
    pub(super) footnotes: Vec<Vec<Block>>,
}

/// Turns inlines into pieces, then pieces into escaped Markdown.
pub(super) struct Renderer {
    context: Context,
    tier: Tier,
    first_label: usize,
    pieces: Vec<Piece>,
    footnotes: Vec<Vec<Block>>,
}

impl Renderer {
    /// Renders inlines in `context` with the delimiters and escapes of `tier`.
    pub(super) fn render(
        inlines: &[Inline],
        context: Context,
        tier: Tier,
        first_label: usize,
    ) -> Rendered {
        let mut renderer = Renderer {
            context,
            tier,
            first_label,
            pieces: Vec::new(),
            footnotes: Vec::new(),
        };
        renderer.push(inlines, false);
        Rendered {
            markdown: escape(&renderer.pieces, context, tier),
            footnotes: renderer.footnotes,
        }
    }

    fn syntax(&mut self, syntax: impl Into<String>) {
        self.pieces.push(Piece::Syntax(syntax.into()));
    }

    fn text(&mut self, text: &str, in_link: bool) {
        self.pieces.push(Piece::Text {
            text: text.to_string(),
            in_link,
        });
    }

    fn push(&mut self, inlines: &[Inline], in_link: bool) {
        for inline in inlines {
            match inline {
                Inline::Text(text) => self.text(text, in_link),
                Inline::Emphasis(c) => self.delimited(c, in_link, "*", "em"),
                Inline::Strong(c) => self.delimited(c, in_link, "**", "strong"),
                Inline::Strikethrough(c) => self.delimited(c, in_link, "~~", "del"),
                Inline::Underline(c) => self.tag(c, in_link, "u"),
                Inline::Subscript(c) => self.tag(c, in_link, "sub"),
                Inline::Superscript(c) => self.tag(c, in_link, "sup"),
                Inline::Code(code) => self.syntax(code_span(code)),
                Inline::Link {
                    url,
                    title,
                    content,
                } => self.link(url, title.as_deref(), content),
                Inline::Image { src, alt, title } => {
                    self.syntax("![");
                    self.text(alt, true);
                    self.syntax(format!(
                        "]({}{})",
                        destination(src),
                        title_suffix(title.as_deref())
                    ));
                }
                Inline::Footnote(content) => {
                    self.footnotes.push(content.clone());
                    let label = self.first_label + self.footnotes.len() - 1;
                    self.syntax(format!("[^{label}]"));
                }
                Inline::LineBreak => self.syntax(match self.context {
                    Context::Paragraph => "\\\n",
                    Context::Heading | Context::Cell => "<br>",
                }),
                Inline::Comment(text) => self.syntax(comment(text)),
                Inline::Math(latex) => self.syntax(inline_math(latex)),
            }
        }
    }

    /// Emphasis, strong or strike: Markdown delimiters, or HTML tags as a fallback (INL-04).
    fn delimited(&mut self, children: &[Inline], in_link: bool, delimiter: &str, tag: &str) {
        if self.tier.uses_delimiters() {
            self.syntax(delimiter);
            self.push(children, in_link);
            self.syntax(delimiter);
        } else {
            self.tag(children, in_link, tag);
        }
    }

    /// Formatting without Markdown syntax, as an HTML tag (INL-11).
    fn tag(&mut self, children: &[Inline], in_link: bool, tag: &str) {
        self.syntax(format!("<{tag}>"));
        self.push(children, in_link);
        self.syntax(format!("</{tag}>"));
    }

    /// An inline link, or a bare URL when the text is the URL (LNK-04).
    fn link(&mut self, url: &str, title: Option<&str>, content: &[Inline]) {
        let bare = title.is_none()
            && matches!(content, [Inline::Text(text)] if text == url)
            && (url.starts_with("https://") || url.starts_with("http://"));
        if bare && self.tier.uses_delimiters() {
            self.syntax(url);
            return;
        }
        if bare
            && !url
                .chars()
                .any(|c| matches!(c, ' ' | '<' | '>' | '&' | '\\'))
        {
            self.syntax(format!("<{url}>"));
            return;
        }
        self.syntax("[");
        self.push(content, true);
        self.syntax(format!("]({}{})", destination(url), title_suffix(title)));
    }
}

/// Joins pieces, adding a backslash before each text character that would
/// otherwise parse as syntax (TXT-01, TXT-02, TXT-03).
pub(super) fn escape(pieces: &[Piece], context: Context, tier: Tier) -> String {
    let chars: Vec<Char> = pieces
        .iter()
        .flat_map(|piece| {
            let (s, text, in_link) = match piece {
                Piece::Text { text, in_link } => (text.as_str(), true, *in_link),
                Piece::Syntax(syntax) => (syntax.as_str(), false, false),
            };
            s.chars().map(move |c| Char { c, text, in_link })
        })
        .collect();
    let mut marked = vec![false; chars.len()];
    if context == Context::Paragraph {
        for start in line_starts(&chars) {
            if let Some(index) = line_start_trigger(&chars, start) {
                marked[index] = chars[index].text;
            }
        }
    }
    if context == Context::Heading
        && let Some(index) = closing_hashes(&chars)
    {
        marked[index] = true;
    }
    let syntax = Syntax::of(&chars);
    let mut out = String::new();
    for (index, x) in chars.iter().enumerate() {
        if tier != Tier::Minimal && x.text && touches_formula(&chars, index) {
            out.push_str(&format!("&#{};", u32::from(x.c)));
            continue;
        }
        let escape = x.text
            && (marked[index]
                || (tier == Tier::Escaped && x.c.is_ascii_punctuation())
                || needs_escape(&chars, index, &syntax, tier));
        // Inside a table, `|` splits cells even in code spans and URLs (TBL-03).
        if escape || (context == Context::Cell && x.c == '|') {
            out.push('\\');
        }
        out.push(x.c);
    }
    out
}

/// What the characters of a line say about the syntax around each one, found in one pass.
struct Syntax {
    backticks: usize,
    /// The last `]` that a `(`, a `[` or a `:` follows: a `[` before it may open a link,
    /// a reference or a definition.
    last_link_end: Option<usize>,
    /// For each `*`, `_` or `~`, whether its run can open or close emphasis.
    active_delimiters: Vec<bool>,
}

impl Syntax {
    fn of(chars: &[Char]) -> Self {
        let at = |i: usize| chars.get(i).map(|x| x.c);
        let last_link_end = (0..chars.len())
            .rev()
            .find(|&i| chars[i].c == ']' && matches!(at(i + 1), Some('(' | '[' | ':')));
        let mut active_delimiters = vec![false; chars.len()];
        let mut start = 0;
        while start < chars.len() {
            let c = chars[start].c;
            let end = start + chars[start..].iter().take_while(|x| x.c == c).count();
            if matches!(c, '*' | '_' | '~') {
                active_delimiters[start..end].fill(delimiter_run_is_active(chars, start..end));
            }
            start = end;
        }
        Self {
            backticks: chars.iter().filter(|x| x.c == '`').count(),
            last_link_end,
            active_delimiters,
        }
    }
}

/// Whether the text character at `index` parses as inline syntax anywhere on a line.
fn needs_escape(chars: &[Char], index: usize, syntax: &Syntax, tier: Tier) -> bool {
    let at = |i: usize| chars.get(i).map(|x| x.c);
    let next = at(index + 1);
    match chars[index].c {
        '\\' => next.is_some_and(|c| c.is_ascii_punctuation()),
        '*' | '_' | '~' => tier != Tier::Minimal && syntax.active_delimiters[index],
        '`' => syntax.backticks > 1,
        '<' => next.is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?')),
        '&' => entity_follows(at, index),
        // A link, a footnote reference or a reference definition.
        '[' => next == Some('^') || syntax.last_link_end.is_some_and(|end| end > index),
        ']' => chars[index].in_link,
        '!' => next == Some('['),
        // Text such as `$x$` would read back as math (MTH-01); prices stay as they are
        // unless they do too.
        '$' => tier != Tier::Minimal,
        // Web and e-mail addresses stay readable, even if they read back as autolinks (LNK-09).
        _ => false,
    }
}

/// Whether the text character at `index` is a letter or a digit right against the `$` of
/// a formula, which would make the formula text (MTH-01). A backslash cannot escape it, so
/// it is written as a character reference. The emitter writes no other syntax that starts
/// or ends with `$`.
fn touches_formula(chars: &[Char], index: usize) -> bool {
    let formula_edge = |i: Option<usize>| {
        i.and_then(|i| chars.get(i))
            .is_some_and(|x| !x.text && x.c == '$')
    };
    chars[index].c.is_alphanumeric()
        && (formula_edge(index.checked_sub(1)) || formula_edge(Some(index + 1)))
}

/// Whether the run of `*`, `_` or `~` at `run` can open or close emphasis.
fn delimiter_run_is_active(chars: &[Char], run: Range<usize>) -> bool {
    let (start, end) = (run.start, run.end);
    let c = chars[start].c;
    // Next to a delimiter the emitter writes, the run changes that delimiter.
    if chars[start..end].iter().any(|x| !x.text) {
        return true;
    }
    let before = start.checked_sub(1).map(|i| chars[i].c);
    let after = chars.get(end).map(|x| x.c);
    let space = |x: Option<char>| x.is_none_or(char::is_whitespace);
    let punct = |x: Option<char>| x.is_some_and(is_punctuation);
    let left = !space(after) && (!punct(after) || space(before) || punct(before));
    let right = !space(before) && (!punct(before) || space(after) || punct(after));
    if c == '_' {
        (left && (!right || punct(before))) || (right && (!left || punct(after)))
    } else {
        left || right
    }
}

/// CommonMark punctuation: ASCII punctuation and Unicode punctuation or symbols.
fn is_punctuation(c: char) -> bool {
    c.is_ascii_punctuation() || (!c.is_ascii() && !c.is_alphanumeric() && !c.is_whitespace())
}

/// Indexes where a line starts.
fn line_starts(chars: &[Char]) -> impl Iterator<Item = usize> + '_ {
    (0..chars.len()).filter(|&i| i == 0 || chars[i - 1].c == '\n')
}

/// The character to escape so that the line at `start` stays paragraph text (TXT-02).
fn line_start_trigger(chars: &[Char], start: usize) -> Option<usize> {
    let end = chars[start..]
        .iter()
        .position(|x| x.c == '\n')
        .map_or(chars.len(), |p| start + p);
    let line = &chars[start..end];
    let at = |i: usize| line.get(i).map(|x| x.c);
    let ends_marker = |i: usize| at(i).is_none_or(|c| c == ' ' || c == '\t');
    let run = |c: char| line.iter().take_while(|x| x.c == c).count();
    let first = at(0)?;
    // Thematic break, setext underline or table delimiter row.
    if line
        .iter()
        .all(|x| matches!(x.c, '-' | '_' | '*' | '=' | '|' | ':' | '+' | ' ' | '\t'))
        && line.iter().any(|x| matches!(x.c, '-' | '_' | '*' | '='))
    {
        return Some(start);
    }
    match first {
        '#' if run('#') <= 6 && ends_marker(run('#')) => Some(start),
        '>' => Some(start),
        '-' | '+' | '*' if ends_marker(1) => Some(start),
        '`' | '~' if run(first) >= 3 => Some(start),
        // A task marker at the start of a list item.
        '[' if matches!(at(1), Some(' ' | 'x' | 'X')) && at(2) == Some(']') && ends_marker(3) => {
            Some(start)
        }
        '0'..='9' => {
            let digits = line.iter().take_while(|x| x.c.is_ascii_digit()).count();
            (digits <= 9 && matches!(at(digits), Some('.' | ')')) && ends_marker(digits + 1))
                .then_some(start + digits)
        }
        _ => None,
    }
}

/// The first `#` of a text run that would close an ATX heading (HDG-07).
fn closing_hashes(chars: &[Char]) -> Option<usize> {
    let run = chars
        .iter()
        .rev()
        .take_while(|x| x.c == '#' && x.text)
        .count();
    let start = chars.len() - run;
    let closes = run > 0 && (start == 0 || matches!(chars[start - 1].c, ' ' | '\t'));
    closes.then_some(start)
}
