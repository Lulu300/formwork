//! Document model → canonical Markdown (SPEC §8), with minimal escaping and a
//! re-parse check of every emitted inline sequence that is not plain text (INL-04).

use std::ops::Range;

use formwork_core::{Output, Warning, message};

use crate::markdown::reads_as_text;
use crate::model::{AlertKind, Alignment, Block, Inline, List, ListKind, Table, push_inline};

/// Emits a canonical Markdown body, without front matter, from the document model.
///
/// Footnote definitions follow the body, numbered in order of appearance.
/// The result is empty or ends with a single `\n`.
pub fn emit(blocks: &[Block]) -> Output<String> {
    let mut emitter = Emitter::default();
    let mut sections = Vec::new();
    let body = emitter.blocks(blocks, false);
    if !body.is_empty() {
        sections.push(body);
    }
    // Footnote content can hold footnotes too, which extends the list.
    let mut index = 0;
    while index < emitter.footnotes.len() {
        let content = emitter.footnotes[index].clone();
        let text = emitter.blocks(&content, false);
        sections.push(indent_item(&format!("[^{}]: ", index + 1), "    ", &text));
        index += 1;
    }
    let mut markdown = sections.join("\n\n");
    if !markdown.is_empty() {
        markdown.push('\n');
    }
    Output {
        value: markdown,
        warnings: emitter.warnings,
    }
}

/// Where an inline sequence is written: it decides the escapes and the break syntax.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Context {
    /// A paragraph: lines may start block syntax, breaks are `\` + newline.
    Paragraph,
    /// An ATX heading: one line, a trailing `#` closes it (HDG-07).
    Heading,
    /// A table cell: one line, `|` separates cells (TBL-03).
    Cell,
}

/// How cautiously an inline sequence is written. Each tier is tried in turn
/// until the output parses back to the intended inlines (INL-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tier {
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

/// Collects warnings and footnotes while blocks are emitted.
#[derive(Default)]
struct Emitter {
    warnings: Vec<Warning>,
    /// Footnote contents; the label of entry `i` is `i + 1`.
    footnotes: Vec<Vec<Block>>,
}

impl Emitter {
    /// Emits blocks separated by a blank line. In a tight list item, a nested
    /// list directly follows the paragraph it belongs to (LST-05).
    fn blocks(&mut self, blocks: &[Block], tight: bool) -> String {
        let mut out = String::new();
        let mut previous: Option<&Block> = None;
        for block in blocks {
            let Some(text) = self.block(block) else {
                continue;
            };
            if let Some(previous) = previous {
                let joined = tight
                    && matches!(previous, Block::Paragraph(_))
                    && matches!(block, Block::List(list) if interrupts_paragraph(list));
                out.push_str(if joined { "\n" } else { "\n\n" });
                // Two adjacent lists of the same type would merge (LST-10).
                if let (Block::List(a), Block::List(b)) = (previous, block)
                    && same_list_type(a, b)
                {
                    out.push_str("<!-- -->\n\n");
                }
            }
            out.push_str(&text);
            previous = Some(block);
        }
        out
    }

    /// Emits one block, or `None` when it has no content (TXT-11).
    fn block(&mut self, block: &Block) -> Option<String> {
        let text = match block {
            Block::Heading { level, content } => {
                let hashes = "#".repeat(usize::from((*level).clamp(1, 6)));
                let text = self.inlines(content, Context::Heading);
                if text.is_empty() {
                    hashes
                } else {
                    format!("{hashes} {text}")
                }
            }
            Block::Paragraph(content) => self.inlines(content, Context::Paragraph),
            Block::CodeBlock { language, code } => code_block(language.as_deref(), code),
            Block::List(list) => self.list(list),
            Block::Quote(content) => quote(&plain_quote_body(content, self.blocks(content, false))),
            Block::Alert { kind, content } => {
                let marker = format!("[!{}]", alert_name(*kind));
                let body = self.blocks(content, false);
                if body.is_empty() {
                    quote(&marker)
                } else {
                    quote(&format!("{marker}\n{body}"))
                }
            }
            Block::Table(table) => self.table(table),
            Block::ThematicBreak => "---".to_string(),
            Block::PageBreak => "<!-- pagebreak -->".to_string(),
            Block::Toc => "<!-- toc -->".to_string(),
            Block::Comment(text) => {
                self.warn_comment_end(text);
                comment(text)
            }
            Block::Html(html) => html.trim_end_matches('\n').to_string(),
            Block::Math(latex) => display_math(latex),
        };
        (!text.is_empty()).then_some(text)
    }

    /// Emits a list, tight unless an item holds several blocks (LST-05).
    fn list(&mut self, list: &List) -> String {
        let tight = list.items.iter().all(|item| fits_tight(&item.content));
        let mut items = Vec::new();
        for (index, item) in list.items.iter().enumerate() {
            let marker = match list.kind {
                ListKind::Bullet => "-".to_string(),
                ListKind::Ordered { start } => format!("{}.", u64::from(start) + index as u64),
            };
            let task = match item.task {
                None => "",
                Some(false) => "[ ] ",
                Some(true) => "[x] ",
            };
            let indent = " ".repeat(marker.len() + 1);
            let body = self.blocks(&item.content, tight);
            // A task marker only stays one before paragraph text: other blocks start
            // after a blank line.
            let text = if !task.is_empty() && starts_with_block(&item.content) {
                format!(
                    "{marker} {}\n\n{}",
                    task.trim_end(),
                    indent_item(&indent, &indent, &body)
                )
            } else {
                indent_item(&format!("{marker} {task}"), &indent, &body)
            };
            items.push(text);
        }
        items.join(if tight { "\n" } else { "\n\n" })
    }

    /// Emits a pipe table. Short rows are padded so no cell is dropped.
    fn table(&mut self, table: &Table) -> String {
        let columns = table
            .rows
            .iter()
            .map(Vec::len)
            .chain([table.header.len(), table.alignments.len()])
            .max()
            .unwrap_or(0);
        if columns == 0 {
            return String::new();
        }
        let delimiters = (0..columns)
            .map(|column| {
                match table.alignments.get(column).unwrap_or(&Alignment::None) {
                    Alignment::None => "---",
                    Alignment::Left => ":---",
                    Alignment::Center => ":---:",
                    Alignment::Right => "---:",
                }
                .to_string()
            })
            .collect();
        let mut lines = vec![self.row(&table.header, columns), table_row(delimiters)];
        for row in &table.rows {
            lines.push(self.row(row, columns));
        }
        lines.join("\n")
    }

    /// Emits one table row with `columns` cells.
    fn row(&mut self, cells: &[Vec<Inline>], columns: usize) -> String {
        let texts = (0..columns)
            .map(|column| {
                cells
                    .get(column)
                    .map(|cell| self.inlines(cell, Context::Cell))
                    .unwrap_or_default()
            })
            .collect();
        table_row(texts)
    }

    /// Emits an inline sequence. Plain text is written as it is: it cannot read back
    /// otherwise. Anything else is checked with a re-parse (INL-04).
    fn inlines(&mut self, inlines: &[Inline], context: Context) -> String {
        self.warn_comment_ends(inlines);
        let expected = normalize(inlines, context);
        if let [Inline::Text(text)] = expected.as_slice()
            && reads_back_as_is(text)
        {
            return text.clone();
        }
        self.verified(&expected, context)
    }

    /// Emits normalized inlines, then re-parses them and falls back to a more cautious
    /// tier when the formatting does not survive (INL-04).
    fn verified(&mut self, expected: &[Inline], context: Context) -> String {
        if expected.is_empty() {
            return String::new();
        }
        let first_label = self.footnotes.len() + 1;
        let mut rendered = Rendered::default();
        for tier in [Tier::Minimal, Tier::Delimiters, Tier::Html, Tier::Escaped] {
            rendered = Renderer::render(expected, context, tier, first_label);
            if reparses_to(&rendered, context, first_label, expected) {
                self.footnotes.append(&mut rendered.footnotes);
                return rendered.markdown;
            }
        }
        self.warnings
            .push(Warning::new(message::inl_04_round_trip(&rendered.markdown)));
        self.footnotes.append(&mut rendered.footnotes);
        rendered.markdown
    }

    /// Warns about each inline comment whose text holds `-->`.
    fn warn_comment_ends(&mut self, inlines: &[Inline]) {
        for inline in inlines {
            match inline {
                Inline::Comment(text) => self.warn_comment_end(text),
                Inline::Link { content, .. } => self.warn_comment_ends(content),
                _ => {
                    if let Some((_, children)) = format_of(inline) {
                        self.warn_comment_ends(children);
                    }
                }
            }
        }
    }

    /// Warns when comment text holds `-->`, which `comment` breaks up (HTM-02).
    fn warn_comment_end(&mut self, text: &str) {
        if text.contains("-->") {
            self.warnings
                .push(Warning::new(message::htm_02_comment(text.trim())));
        }
    }
}

/// Whether a list placed right after a paragraph line starts a list instead of
/// continuing the paragraph (LST-09).
fn interrupts_paragraph(list: &List) -> bool {
    matches!(list.kind, ListKind::Bullet | ListKind::Ordered { start: 1 })
        && list
            .items
            .first()
            .is_some_and(|item| !item.content.is_empty())
}

/// Whether two lists would merge into one when written next to each other.
fn same_list_type(a: &List, b: &List) -> bool {
    matches!(
        (a.kind, b.kind),
        (ListKind::Bullet, ListKind::Bullet) | (ListKind::Ordered { .. }, ListKind::Ordered { .. })
    )
}

/// Whether an item's blocks can be written without blank lines between them.
fn fits_tight(content: &[Block]) -> bool {
    match content {
        [] | [_] => true,
        [Block::Paragraph(_), Block::List(list)] => interrupts_paragraph(list),
        _ => false,
    }
}

/// Prefixes the first line with `first` and indents the others with `rest`.
pub(crate) fn indent_item(first: &str, rest: &str, text: &str) -> String {
    if text.is_empty() {
        return first.trim_end().to_string();
    }
    let mut lines = text.lines();
    let mut out = format!("{first}{}", lines.next().unwrap_or_default());
    for line in lines {
        out.push('\n');
        if !line.is_empty() {
            out.push_str(rest);
            out.push_str(line);
        }
    }
    out
}

/// Whether the first block written of `content` is another block than a paragraph.
fn starts_with_block(content: &[Block]) -> bool {
    let first = content.iter().find(|block| {
        !matches!(block, Block::Paragraph(inlines) if normalize(inlines, Context::Paragraph).is_empty())
    });
    !matches!(first, None | Some(Block::Paragraph(_)))
}

/// The body of a plain quote holding `content`, with the `[` of a leading `[!TYPE]`
/// escaped: it would make the quote an alert (QUO-03). A link such as `[!x](url)` stays.
fn plain_quote_body(content: &[Block], body: String) -> String {
    let leading_text = match content.first() {
        Some(Block::Paragraph(inlines)) => inlines.first(),
        _ => None,
    };
    let marker = matches!(leading_text, Some(Inline::Text(text)) if text.starts_with("[!"));
    if marker && body.starts_with("[!") {
        format!("\\{body}")
    } else {
        body
    }
}

/// Prefixes every line with `> `, and empty lines with `>`.
fn quote(text: &str) -> String {
    if text.is_empty() {
        return ">".to_string();
    }
    text.lines()
        .map(|line| {
            if line.is_empty() {
                ">".to_string()
            } else {
                format!("> {line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// An HTML comment around its text (HTM-02).
pub(crate) fn comment(text: &str) -> String {
    format!("<!-- {} -->", comment_text(text))
}

/// Comment text as written and read back: trimmed, with `-->` broken up so that
/// it cannot end the comment early (HTM-02).
fn comment_text(text: &str) -> String {
    text.trim().replace("-->", "-- >")
}

/// The `[!TYPE]` name of an alert (QUO-03).
fn alert_name(kind: AlertKind) -> &'static str {
    match kind {
        AlertKind::Note => "NOTE",
        AlertKind::Tip => "TIP",
        AlertKind::Important => "IMPORTANT",
        AlertKind::Warning => "WARNING",
        AlertKind::Caution => "CAUTION",
    }
}

/// A fenced code block whose fence is longer than any run of its character inside
/// (COD-03). A language holding a backtick needs a `~~~` fence.
fn code_block(language: Option<&str>, code: &str) -> String {
    let language = language.unwrap_or_default();
    let mark = if language.contains('`') { '~' } else { '`' };
    let fence = mark
        .to_string()
        .repeat((longest_run(code, mark) + 1).max(3));
    format!("{fence}{language}\n{code}\n{fence}")
}

/// Display math between `$$` lines, or in a `math` fence when a `$$` or a blank line in
/// the LaTeX would end it early (MTH-02).
fn display_math(latex: &str) -> String {
    if latex.contains("$$") || latex.lines().any(|line| line.trim().is_empty()) {
        code_block(Some("math"), latex)
    } else {
        format!("$$\n{latex}\n$$")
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

/// Length of the longest run of `c` in `text`.
fn longest_run(text: &str, c: char) -> usize {
    let mut longest = 0;
    let mut current = 0;
    for x in text.chars() {
        current = if x == c { current + 1 } else { 0 };
        longest = longest.max(current);
    }
    longest
}

/// A table row: `| a | b |`.
fn table_row(cells: Vec<String>) -> String {
    let cells: Vec<String> = cells
        .into_iter()
        .map(|cell| {
            if cell.is_empty() {
                " ".to_string()
            } else {
                format!(" {cell} ")
            }
        })
        .collect();
    format!("|{}|", cells.join("|"))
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
// Normalization: the model as it will read back.
// ---------------------------------------------------------------------------

/// A formatting container of the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Emphasis,
    Strong,
    Strikethrough,
    Underline,
    Subscript,
    Superscript,
}

/// The format and children of a formatting container.
fn format_of(inline: &Inline) -> Option<(Format, &[Inline])> {
    match inline {
        Inline::Emphasis(c) => Some((Format::Emphasis, c)),
        Inline::Strong(c) => Some((Format::Strong, c)),
        Inline::Strikethrough(c) => Some((Format::Strikethrough, c)),
        Inline::Underline(c) => Some((Format::Underline, c)),
        Inline::Subscript(c) => Some((Format::Subscript, c)),
        Inline::Superscript(c) => Some((Format::Superscript, c)),
        _ => None,
    }
}

/// The format and children of a formatting container, or the inline itself.
fn into_format(inline: Inline) -> Result<(Format, Vec<Inline>), Inline> {
    match inline {
        Inline::Emphasis(c) => Ok((Format::Emphasis, c)),
        Inline::Strong(c) => Ok((Format::Strong, c)),
        Inline::Strikethrough(c) => Ok((Format::Strikethrough, c)),
        Inline::Underline(c) => Ok((Format::Underline, c)),
        Inline::Subscript(c) => Ok((Format::Subscript, c)),
        Inline::Superscript(c) => Ok((Format::Superscript, c)),
        other => Err(other),
    }
}

/// The children of a formatting container, to change.
fn children_mut(inline: &mut Inline) -> Option<&mut Vec<Inline>> {
    match inline {
        Inline::Emphasis(c)
        | Inline::Strong(c)
        | Inline::Strikethrough(c)
        | Inline::Underline(c)
        | Inline::Subscript(c)
        | Inline::Superscript(c) => Some(c),
        _ => None,
    }
}

/// Builds a formatting container.
fn build(format: Format, children: Vec<Inline>) -> Inline {
    match format {
        Format::Emphasis => Inline::Emphasis(children),
        Format::Strong => Inline::Strong(children),
        Format::Strikethrough => Inline::Strikethrough(children),
        Format::Underline => Inline::Underline(children),
        Format::Subscript => Inline::Subscript(children),
        Format::Superscript => Inline::Superscript(children),
    }
}

/// Rewrites inlines into the equivalent form that canonical Markdown reads back:
/// edge spaces outside delimiters (INL-02), `***x***` as emphasis around strong
/// (INL-05), adjacent identical formatting merged (INL-06), no empty containers,
/// tabs as spaces (TXT-08), soft hyphens dropped (TXT-09), and no spaces at line edges.
fn normalize(inlines: &[Inline], context: Context) -> Vec<Inline> {
    let mut out = normalize_nested(inlines);
    trim_line_edges(&mut out, context);
    out
}

/// The context-free part of `normalize`.
fn normalize_nested(inlines: &[Inline]) -> Vec<Inline> {
    let mut out = Vec::new();
    for inline in inlines {
        match inline {
            Inline::Text(text) => push_inline(&mut out, Inline::Text(normalize_text(text))),
            Inline::Code(code) if !code.is_empty() => {
                out.push(Inline::Code(code.replace('\n', " ")));
            }
            Inline::Code(_) => {}
            Inline::Comment(text) => out.push(Inline::Comment(comment_text(text))),
            Inline::Link {
                url,
                title,
                content,
            } => out.push(Inline::Link {
                url: url.clone(),
                title: title.clone(),
                content: normalize_nested(content),
            }),
            _ => match format_of(inline) {
                Some((format, children)) => push_formatted(&mut out, format, children),
                None => out.push(inline.clone()),
            },
        }
    }
    out
}

/// Text as it reads back: newlines and tabs become spaces (TXT-08), soft hyphens
/// are dropped and non-breaking hyphens become `-` (TXT-09).
fn normalize_text(text: &str) -> String {
    text.chars()
        .filter(|&c| c != '\u{ad}')
        .map(|c| match c {
            '\n' | '\t' => ' ',
            '\u{2011}' => '-',
            _ => c,
        })
        .collect()
}

/// Normalizes a formatting container and pushes it, with its edge spaces outside.
fn push_formatted(out: &mut Vec<Inline>, format: Format, children: &[Inline]) {
    let mut kids = Vec::new();
    for child in normalize_nested(children) {
        // Italic inside italic is still italic.
        match format_of(&child) {
            Some((inner, grandchildren)) if inner == format => {
                for grandchild in grandchildren {
                    merge_inline(&mut kids, grandchild.clone());
                }
            }
            _ => merge_inline(&mut kids, child),
        }
    }
    let delimited = matches!(
        format,
        Format::Emphasis | Format::Strong | Format::Strikethrough
    );
    let (leading, trailing) = if delimited {
        split_edge_spaces(&mut kids)
    } else {
        (String::new(), String::new())
    };
    push_inline(out, Inline::Text(leading));
    if !kids.is_empty() {
        let inline = match (format, kids.as_slice()) {
            (Format::Strong, [Inline::Emphasis(inner)]) => {
                Inline::Emphasis(vec![Inline::Strong(inner.clone())])
            }
            _ => build(format, kids),
        };
        merge_inline(out, inline);
    }
    push_inline(out, Inline::Text(trailing));
}

/// Removes the whitespace at both edges of `kids` and returns it (INL-02).
fn split_edge_spaces(kids: &mut Vec<Inline>) -> (String, String) {
    let mut leading = String::new();
    if let Some(Inline::Text(text)) = kids.first_mut() {
        let rest = text.trim_start().to_string();
        leading = text[..text.len() - rest.len()].to_string();
        *text = rest;
    }
    kids.retain(|kid| !matches!(kid, Inline::Text(t) if t.is_empty()));
    let mut trailing = String::new();
    if let Some(Inline::Text(text)) = kids.last_mut() {
        let rest = text.trim_end().to_string();
        trailing = text[rest.len()..].to_string();
        *text = rest;
    }
    kids.retain(|kid| !matches!(kid, Inline::Text(t) if t.is_empty()));
    (leading, trailing)
}

/// Pushes an inline, merging it into an identical formatting container before it (INL-06).
/// The containers of `out` are merged already: the children of `inline` join the last one.
fn merge_inline(out: &mut Vec<Inline>, inline: Inline) {
    let previous = out.last().and_then(format_of).map(|(format, _)| format);
    match into_format(inline) {
        Ok((format, children)) if previous == Some(format) => {
            if let Some(merged) = out.last_mut().and_then(children_mut) {
                for child in children {
                    merge_inline(merged, child);
                }
            }
        }
        Ok((format, children)) => out.push(build(format, children)),
        Err(inline) => push_inline(out, inline),
    }
}

/// Removes the spaces and tabs the parser strips at line edges, and the line
/// breaks that end a paragraph.
fn trim_line_edges(inlines: &mut Vec<Inline>, context: Context) {
    let len = inlines.len();
    for index in 0..len {
        let breaks = context == Context::Paragraph;
        let starts_line = index == 0 || (breaks && inlines[index - 1] == Inline::LineBreak);
        let ends_line = index + 1 == len || (breaks && inlines[index + 1] == Inline::LineBreak);
        if let Inline::Text(text) = &mut inlines[index] {
            let blank = [' ', '\t'];
            if starts_line {
                *text = text.trim_start_matches(blank).to_string();
            }
            if ends_line {
                *text = text.trim_end_matches(blank).to_string();
            }
        }
    }
    inlines.retain(|inline| !matches!(inline, Inline::Text(t) if t.is_empty()));
    if context == Context::Paragraph {
        while inlines.last() == Some(&Inline::LineBreak) {
            inlines.pop();
        }
    }
}

// ---------------------------------------------------------------------------
// Rendering: inlines → Markdown text.
// ---------------------------------------------------------------------------

/// A piece of emitted inline Markdown.
enum Piece {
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
struct Rendered {
    markdown: String,
    /// Contents of the footnotes it references, in label order.
    footnotes: Vec<Vec<Block>>,
}

/// Turns inlines into pieces, then pieces into escaped Markdown.
struct Renderer {
    context: Context,
    tier: Tier,
    first_label: usize,
    pieces: Vec<Piece>,
    footnotes: Vec<Vec<Block>>,
}

impl Renderer {
    /// Renders inlines in `context` with the delimiters and escapes of `tier`.
    fn render(inlines: &[Inline], context: Context, tier: Tier, first_label: usize) -> Rendered {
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
fn escape(pieces: &[Piece], context: Context, tier: Tier) -> String {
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

// ---------------------------------------------------------------------------
// Re-parse check (INL-04).
// ---------------------------------------------------------------------------

/// The characters that may be Markdown syntax anywhere in a line: inline syntax, math
/// (`$`, MTH-01), the closing `#` of a heading (HDG-07) and the `|` of a cell (TBL-03).
const INLINE_TRIGGERS: &[char] = &[
    '*', '_', '~', '`', '[', ']', '<', '>', '\\', '$', '&', '!', '#', '|',
];

/// Whether `text`, normalized text written as it is, reads back as this one text in a
/// paragraph, a heading or a table cell, so that no re-parse is needed (INL-04). It holds
/// no inline trigger, no control character and no web or e-mail address (LNK-09). It
/// neither starts nor ends with white space, and starts no block (TXT-02): its first
/// character is no ASCII punctuation but `(`, `"` or `'`, no byte order mark, and no
/// number followed by `.` or `)`. It is one line, as normalized text has no newline.
/// Anything else, `$` included, takes the re-parse.
fn reads_back_as_is(text: &str) -> bool {
    let (Some(first), Some(last)) = (text.chars().next(), text.chars().next_back()) else {
        return false;
    };
    let edge_space = first.is_whitespace() || last.is_whitespace();
    let digits = text.chars().take_while(char::is_ascii_digit).count();
    let starts_block = (first.is_ascii_punctuation() && !matches!(first, '(' | '"' | '\''))
        || first == '\u{feff}'
        || (digits > 0 && matches!(text[digits..].chars().next(), Some('.' | ')')));
    let lowercase = text.to_ascii_lowercase();
    let address = text.contains('@') || lowercase.contains("://") || lowercase.contains("www.");
    !edge_space
        && !starts_block
        && !address
        && !text
            .chars()
            .any(|c| c.is_control() || INLINE_TRIGGERS.contains(&c))
}

/// Whether rendered inlines parse back to `expected` in their context.
fn reparses_to(
    rendered: &Rendered,
    context: Context,
    first_label: usize,
    expected: &[Inline],
) -> bool {
    let markdown = &rendered.markdown;
    let mut document = match context {
        Context::Paragraph => markdown.clone(),
        Context::Heading => format!("# {markdown}"),
        Context::Cell => format!("| h |\n| --- |\n| {markdown} |"),
    };
    for label in first_label..first_label + rendered.footnotes.len() {
        document.push_str(&format!("\n\n[^{label}]: x"));
    }
    let blocks = crate::parse_markdown(&document).value;
    let parsed = match (context, blocks.as_slice()) {
        (Context::Paragraph, [Block::Paragraph(content)])
        | (Context::Heading, [Block::Heading { content, .. }]) => content,
        (Context::Cell, [Block::Table(table)]) => {
            match table.rows.first().and_then(|row| row.first()) {
                Some(cell) => cell,
                None => return false,
            }
        }
        _ => return false,
    };
    reads_as(&comparable(parsed), &comparable(expected))
}

/// Whether `parsed` equals `expected`, except that a web or e-mail address in the
/// expected text may read back as an autolink (LNK-09). Both sides come from `comparable`.
fn reads_as(parsed: &[Inline], expected: &[Inline]) -> bool {
    let mut parsed = parsed.iter();
    for inline in expected {
        if let Inline::Text(text) = inline {
            // The text may read back split around autolinks.
            let mut rest = text.as_str();
            while !rest.is_empty() {
                let piece = match parsed.next() {
                    Some(Inline::Text(piece)) => Some(piece.as_str()),
                    Some(other) => autolink_text(other),
                    None => None,
                };
                match piece.and_then(|piece| rest.strip_prefix(piece)) {
                    Some(remainder) => rest = remainder,
                    None => return false,
                }
            }
            continue;
        }
        let Some(actual) = parsed.next() else {
            return false;
        };
        let same = match (actual, inline) {
            (
                Inline::Link {
                    url,
                    title,
                    content,
                },
                Inline::Link {
                    url: expected_url,
                    title: expected_title,
                    content: expected_content,
                },
            ) => {
                url == expected_url
                    && title == expected_title
                    && reads_as(content, expected_content)
            }
            _ => match (format_of(actual), format_of(inline)) {
                (Some((format, children)), Some((expected_format, expected_children))) => {
                    format == expected_format && reads_as(children, expected_children)
                }
                _ => actual == inline,
            },
        };
        if !same {
            return false;
        }
    }
    parsed.next().is_none()
}

/// The text of a link that GFM makes from a bare address: `https://…` links to
/// itself, `www.…` to `http://www.…` and `a@b.fr` to `mailto:a@b.fr`.
pub(crate) fn autolink_text(inline: &Inline) -> Option<&str> {
    let Inline::Link {
        url,
        title: None,
        content,
    } = inline
    else {
        return None;
    };
    let [Inline::Text(text)] = content.as_slice() else {
        return None;
    };
    let www = text.starts_with("www.") && url.strip_prefix("http://") == Some(text.as_str());
    let email = url.strip_prefix("mailto:") == Some(text.as_str());
    (url == text || www || email).then_some(text.as_str())
}

/// Inlines reduced to what a re-parse can compare: footnotes without their content.
fn comparable(inlines: &[Inline]) -> Vec<Inline> {
    let mut out = Vec::new();
    for inline in inlines {
        let inline = match inline {
            Inline::Footnote(_) => Inline::Footnote(Vec::new()),
            Inline::Link {
                url,
                title,
                content,
            } => Inline::Link {
                url: url.clone(),
                title: title.clone(),
                content: comparable(content),
            },
            _ => match format_of(inline) {
                Some((format, children)) => build(format, comparable(children)),
                None => inline.clone(),
            },
        };
        push_inline(&mut out, inline);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ListItem;

    fn t(text: &str) -> Inline {
        Inline::Text(text.to_string())
    }

    fn p(inlines: Vec<Inline>) -> Block {
        Block::Paragraph(inlines)
    }

    fn item(content: Vec<Block>) -> ListItem {
        ListItem {
            task: None,
            content,
        }
    }

    fn bullets(items: Vec<ListItem>) -> Block {
        Block::List(List {
            kind: ListKind::Bullet,
            items,
        })
    }

    fn ordered(start: u32, items: Vec<ListItem>) -> Block {
        Block::List(List {
            kind: ListKind::Ordered { start },
            items,
        })
    }

    fn link(url: &str, title: Option<&str>, content: Vec<Inline>) -> Inline {
        Inline::Link {
            url: url.to_string(),
            title: title.map(str::to_string),
            content,
        }
    }

    /// Emits blocks and asserts that no warning was raised.
    fn md(blocks: Vec<Block>) -> String {
        let output = emit(&blocks);
        assert!(output.warnings.is_empty(), "{:?}", output.warnings);
        output.value
    }

    /// Emits one paragraph.
    fn para(inlines: Vec<Inline>) -> String {
        md(vec![p(inlines)])
    }

    /// A one-column table whose only body cell is `cell`.
    fn cell_table(cell: Vec<Inline>) -> Block {
        Block::Table(Table {
            alignments: vec![Alignment::None],
            header: vec![vec![t("h")]],
            rows: vec![vec![cell]],
        })
    }

    #[test]
    fn inl_01_nested_formatting() {
        let bold = Inline::Strong(vec![t("a "), Inline::Emphasis(vec![t("b")]), t(" c")]);
        assert_eq!(para(vec![bold]), "**a *b* c**\n");
    }

    #[test]
    fn inl_02_edge_spaces_outside_delimiters() {
        let inlines = vec![t("a"), Inline::Strong(vec![t(" bold ")]), t("b")];
        assert_eq!(para(inlines), "a **bold** b\n");
    }

    #[test]
    fn inl_03_asterisks_never_underscores() {
        let inlines = vec![
            t("foo"),
            Inline::Emphasis(vec![t("bar")]),
            t("baz snake_case_name"),
        ];
        assert_eq!(para(inlines), "foo*bar*baz snake_case_name\n");
    }

    #[test]
    fn inl_04_flanking_fallback() {
        let inlines = vec![t("a"), Inline::Strong(vec![t("\"b\"")]), t("c")];
        assert_eq!(para(inlines), "a<strong>\"b\"</strong>c\n");
        let inlines = vec![t("x"), Inline::Emphasis(vec![t("(y)")]), t("z")];
        assert_eq!(para(inlines), "x<em>(y)</em>z\n");
    }

    #[test]
    fn inl_05_bold_italic() {
        let strong_em = Inline::Strong(vec![Inline::Emphasis(vec![t("x")])]);
        let em_strong = Inline::Emphasis(vec![Inline::Strong(vec![t("x")])]);
        assert_eq!(para(vec![strong_em]), "***x***\n");
        assert_eq!(para(vec![em_strong]), "***x***\n");
    }

    #[test]
    fn inl_06_identical_runs_merged() {
        let inlines = vec![
            Inline::Strong(vec![t("con")]),
            Inline::Strong(vec![t("tract")]),
            t(" "),
            Inline::Emphasis(vec![Inline::Emphasis(vec![t("s")])]),
        ];
        assert_eq!(para(inlines), "**contract** *s*\n");
    }

    #[test]
    fn inl_07_code_with_backticks() {
        assert_eq!(para(vec![Inline::Code("a`b".into())]), "``a`b``\n");
        assert_eq!(para(vec![Inline::Code("`x".into())]), "`` `x ``\n");
        assert_eq!(para(vec![Inline::Code(" a ".into())]), "`  a  `\n");
    }

    #[test]
    fn inl_08_code_span() {
        let inlines = vec![t("run "), Inline::Code("cargo test".into())];
        assert_eq!(para(inlines), "run `cargo test`\n");
    }

    #[test]
    fn inl_09_code_content_is_literal() {
        let inlines = vec![Inline::Code("**not bold** <b>".into())];
        assert_eq!(para(inlines), "`**not bold** <b>`\n");
    }

    #[test]
    fn inl_10_formatting_in_link_text() {
        let inlines = vec![link(
            "https://e.com",
            None,
            vec![Inline::Strong(vec![t("x")])],
        )];
        assert_eq!(para(inlines), "[**x**](https://e.com)\n");
    }

    #[test]
    fn inl_11_html_tags() {
        let inlines = vec![
            Inline::Underline(vec![t("u")]),
            t(" H"),
            Inline::Subscript(vec![t("2")]),
            t("O x"),
            Inline::Superscript(vec![t("3")]),
        ];
        assert_eq!(para(inlines), "<u>u</u> H<sub>2</sub>O x<sup>3</sup>\n");
    }

    #[test]
    fn inl_12_strikethrough() {
        let inlines = vec![Inline::Strikethrough(vec![t("old")]), t(" new")];
        assert_eq!(para(inlines), "~~old~~ new\n");
    }

    #[test]
    fn txt_01_escape_only_where_parsing() {
        let plain = "2 * 3, snake_case, [x], C:\\Users, a < b, ~ 5 min";
        assert_eq!(para(vec![t(plain)]), format!("{plain}\n"));
        let syntax = "*no* `code` [a](b) ~~no~~ \\*";
        assert_eq!(
            para(vec![t(syntax)]),
            "\\*no\\* \\`code\\` \\[a](b) \\~\\~no\\~\\~ \\\\\\*\n"
        );
    }

    #[test]
    fn mth_01_dollars_are_escaped_only_where_they_would_be_math() {
        assert_eq!(
            para(vec![t("It costs $5 and $10.")]),
            "It costs $5 and $10.\n"
        );
        assert_eq!(para(vec![t("text $x$ here")]), "text \\$x\\$ here\n");
        assert_eq!(para(vec![t("a "), Inline::Math("x^2".into())]), "a $x^2$\n");
        assert_eq!(md(vec![Block::Math("x".into())]), "$$\nx\n$$\n");
        let amounts = "Montants en M$. Le total : 12 217 M$, soit 5$/mois.";
        assert_eq!(para(vec![t(amounts)]), format!("{amounts}\n"));
        // A letter or a digit against a formula would make it text.
        let n = || Inline::Math("n".into());
        assert_eq!(
            para(vec![t("the "), n(), t("th row")]),
            "the $n$&#116;h row\n"
        );
        assert_eq!(
            para(vec![t("2"), n(), t(" and "), n(), t("-th")]),
            "&#50;$n$ and $n$-th\n"
        );
    }

    #[test]
    fn lnk_09_plain_emails_stay_readable() {
        let text = "write to jean@example.fr.";
        assert_eq!(para(vec![t(text)]), format!("{text}\n"));
    }

    #[test]
    fn lnk_09_plain_urls_stay_readable() {
        let text = "see https://example.fr and www.example.fr.";
        assert_eq!(para(vec![t(text)]), format!("{text}\n"));
        let heading = Block::Heading {
            level: 1,
            content: vec![t(text)],
        };
        assert_eq!(md(vec![heading]), format!("# {text}\n"));
        let table = cell_table(vec![t(text)]);
        assert_eq!(md(vec![table]), format!("| h |\n| --- |\n| {text} |\n"));
    }

    #[test]
    fn lnk_09_lost_link_still_falls_back() {
        // Glued to a letter, a bare URL would read back as text.
        let inlines = vec![
            t("x"),
            link("https://e.com", None, vec![t("https://e.com")]),
        ];
        assert_eq!(para(inlines), "x<https://e.com>\n");
    }

    #[test]
    fn txt_02_line_start_triggers() {
        let cases = [
            ("# no heading", "\\# no heading"),
            ("#hashtag", "#hashtag"),
            ("> no quote", "\\> no quote"),
            ("- no item", "\\- no item"),
            ("+ no item", "\\+ no item"),
            ("* no item", "\\* no item"),
            ("1. no list", "1\\. no list"),
            ("2) no list", "2\\) no list"),
            ("1984 was", "1984 was"),
            ("---", "\\---"),
            ("```", "\\`\\`\\`"),
            ("    indented", "indented"),
        ];
        for (text, expected) in cases {
            assert_eq!(para(vec![t(text)]), format!("{expected}\n"), "{text}");
        }
        let after_break = vec![t("a"), Inline::LineBreak, t("==")];
        assert_eq!(para(after_break), "a\\\n\\==\n");
    }

    #[test]
    fn txt_03_html_and_entities() {
        let text = "<div> &amp; &#169; AT&T a <3";
        assert_eq!(para(vec![t(text)]), "\\<div> \\&amp; \\&#169; AT&T a <3\n");
    }

    #[test]
    fn txt_04_hard_break() {
        let inlines = vec![t("a  "), Inline::LineBreak, t(" b"), Inline::LineBreak];
        assert_eq!(para(inlines), "a\\\nb\n");
    }

    #[test]
    fn txt_05_one_line_per_paragraph() {
        let long = "word ".repeat(60);
        assert_eq!(para(vec![t(&long)]), format!("{}\n", long.trim_end()));
    }

    #[test]
    fn txt_06_non_breaking_spaces_kept() {
        let text = "«\u{a0}Bonjour\u{a0}» :\u{202f}oui\u{202f}?";
        assert_eq!(para(vec![t(text)]), format!("{text}\n"));
    }

    #[test]
    fn txt_07_typography_kept() {
        let text = "“quoted” — it’s…";
        assert_eq!(para(vec![t(text)]), format!("{text}\n"));
    }

    #[test]
    fn txt_08_tabs() {
        assert_eq!(para(vec![t("a\tb")]), "a b\n");
        let code = Block::CodeBlock {
            language: None,
            code: "\tx".into(),
        };
        assert_eq!(md(vec![code]), "```\n\tx\n```\n");
    }

    #[test]
    fn txt_09_special_word_characters() {
        let text = "co\u{ad}operate non\u{2011}breaking";
        assert_eq!(para(vec![t(text)]), "cooperate non-breaking\n");
    }

    #[test]
    fn txt_10_emoji_and_shortcodes() {
        assert_eq!(para(vec![t("🎉 :tada:")]), "🎉 :tada:\n");
    }

    #[test]
    fn txt_11_empty_paragraphs_dropped() {
        let blocks = vec![
            p(vec![t("a")]),
            p(vec![]),
            p(vec![t(" \t")]),
            p(vec![t("b")]),
        ];
        assert_eq!(md(blocks), "a\n\nb\n");
    }

    #[test]
    fn hdg_06_atx_and_blank_line_before_rule() {
        let blocks = vec![
            Block::Heading {
                level: 2,
                content: vec![t("Title")],
            },
            p(vec![t("text")]),
            Block::ThematicBreak,
        ];
        assert_eq!(md(blocks), "## Title\n\ntext\n\n---\n");
    }

    #[test]
    fn hdg_07_trailing_hash() {
        let heading = |text: &str| Block::Heading {
            level: 1,
            content: vec![t(text)],
        };
        assert_eq!(md(vec![heading("Issue #")]), "# Issue \\#\n");
        assert_eq!(md(vec![heading("C#")]), "# C#\n");
        assert_eq!(md(vec![heading("#")]), "# \\#\n");
    }

    #[test]
    fn lst_05_tight_unless_several_blocks() {
        let tight = bullets(vec![
            item(vec![p(vec![t("a")])]),
            item(vec![p(vec![t("b")])]),
        ]);
        assert_eq!(md(vec![tight]), "- a\n- b\n");
        let nested = bullets(vec![item(vec![
            p(vec![t("a")]),
            ordered(1, vec![item(vec![p(vec![t("b")])])]),
        ])]);
        assert_eq!(md(vec![nested]), "- a\n  1. b\n");
        let loose = bullets(vec![
            item(vec![p(vec![t("a")]), p(vec![t("more")])]),
            item(vec![p(vec![t("b")])]),
        ]);
        assert_eq!(md(vec![loose]), "- a\n\n  more\n\n- b\n");
    }

    #[test]
    fn lst_09_blank_line_before_list() {
        let blocks = vec![
            p(vec![t("intro")]),
            ordered(3, vec![item(vec![p(vec![t("x")])])]),
        ];
        assert_eq!(md(blocks), "intro\n\n3. x\n");
        let nested = bullets(vec![item(vec![
            p(vec![t("a")]),
            ordered(3, vec![item(vec![p(vec![t("b")])])]),
        ])]);
        assert_eq!(md(vec![nested]), "- a\n\n  3. b\n");
    }

    #[test]
    fn lst_10_adjacent_lists_separated() {
        let list = |text: &str| bullets(vec![item(vec![p(vec![t(text)])])]);
        assert_eq!(md(vec![list("a"), list("b")]), "- a\n\n<!-- -->\n\n- b\n");
        let mixed = vec![list("a"), ordered(1, vec![item(vec![p(vec![t("b")])])])];
        assert_eq!(md(mixed), "- a\n\n1. b\n");
    }

    #[test]
    fn task_list_quote_and_alert() {
        let tasks = Block::List(List {
            kind: ListKind::Bullet,
            items: vec![
                ListItem {
                    task: Some(false),
                    content: vec![p(vec![t("todo")])],
                },
                ListItem {
                    task: Some(true),
                    content: vec![p(vec![t("[x] done")])],
                },
            ],
        });
        let quote = Block::Quote(vec![p(vec![t("a")]), p(vec![t("b")])]);
        let alert = Block::Alert {
            kind: AlertKind::Warning,
            content: vec![p(vec![t("careful")])],
        };
        assert_eq!(
            md(vec![tasks, quote, alert]),
            "- [ ] todo\n- [x] \\[x] done\n\n> a\n>\n> b\n\n> [!WARNING]\n> careful\n"
        );
    }

    #[test]
    fn footnotes_follow_the_body() {
        let note = |text: &str| Inline::Footnote(vec![p(vec![t(text)])]);
        let blocks = vec![p(vec![t("a"), note("first"), t(" b"), note("second")])];
        assert_eq!(md(blocks), "a[^1] b[^2]\n\n[^1]: first\n\n[^2]: second\n");
    }

    #[test]
    fn blocks_inside_list_items_are_indented() {
        let code = Block::CodeBlock {
            language: Some("sh".into()),
            code: "a\n\nb".into(),
        };
        let list = ordered(9, vec![item(vec![]), item(vec![p(vec![t("x")]), code])]);
        assert_eq!(
            md(vec![list]),
            "9.\n\n10. x\n\n    ```sh\n    a\n\n    b\n    ```\n"
        );
    }

    #[test]
    fn txt_01_lone_delimiters_stay_unescaped() {
        for text in ["2*3 equals 6", "Price*", "_lead", "under_score_"] {
            assert_eq!(para(vec![t(text)]), format!("{text}\n"), "{text}");
        }
    }

    #[test]
    fn htm_02_comment_end_in_text_is_broken_up() {
        let blocks = [
            Block::Comment("a --> b".into()),
            p(vec![t("x "), Inline::Comment("c-->d".into())]),
        ];
        let output = emit(&blocks);
        assert_eq!(output.value, "<!-- a -- > b -->\n\nx <!-- c-- >d -->\n");
        let ids: Vec<_> = output.warnings.iter().map(|w| w.id).collect();
        assert_eq!(ids, ["HTM-02", "HTM-02"]);
    }

    #[test]
    fn cod_03_backtick_in_language_uses_tildes() {
        let code = Block::CodeBlock {
            language: Some("a`b".into()),
            code: "~~~\nx".into(),
        };
        assert_eq!(md(vec![code]), "~~~~a`b\n~~~\nx\n~~~~\n");
    }

    #[test]
    fn empty_body() {
        assert_eq!(md(vec![]), "");
    }

    #[test]
    fn cod_03_longer_fence() {
        let code = Block::CodeBlock {
            language: Some("md".into()),
            code: "```\nx\n```".into(),
        };
        assert_eq!(md(vec![code]), "````md\n```\nx\n```\n````\n");
    }

    #[test]
    fn tbl_01_html_as_is() {
        let html = "<table><tr><td>a</td></tr></table>";
        assert_eq!(md(vec![Block::Html(html.into())]), format!("{html}\n"));
    }

    #[test]
    fn tbl_02_line_break_in_cell() {
        let table = cell_table(vec![t("a"), Inline::LineBreak, t("b")]);
        assert_eq!(md(vec![table]), "| h |\n| --- |\n| a<br>b |\n");
    }

    #[test]
    fn tbl_03_pipe_escaped() {
        let table = cell_table(vec![t("a|b "), Inline::Code("x|y".into())]);
        assert_eq!(md(vec![table]), "| h |\n| --- |\n| a\\|b `x\\|y` |\n");
    }

    #[test]
    fn tbl_05_alignment() {
        let table = Block::Table(Table {
            alignments: vec![
                Alignment::None,
                Alignment::Left,
                Alignment::Center,
                Alignment::Right,
            ],
            header: vec![vec![t("a")], vec![t("b")], vec![t("c")], vec![t("d")]],
            rows: vec![vec![vec![t("1")], vec![], vec![t("3")]]],
        });
        assert_eq!(
            md(vec![table]),
            "| a | b | c | d |\n| --- | :--- | :---: | ---: |\n| 1 | | 3 | |\n"
        );
    }

    #[test]
    fn lnk_04_inline_and_bare_links() {
        let inlines = vec![
            link("https://e.com", None, vec![t("https://e.com")]),
            t(" and "),
            link("https://e.com/a", Some("T"), vec![t("site")]),
        ];
        assert_eq!(
            para(inlines),
            "https://e.com and [site](https://e.com/a \"T\")\n"
        );
    }

    #[test]
    fn lnk_05_angle_destination() {
        let inlines = vec![
            link("my file (1).pdf", None, vec![t("doc")]),
            t(" "),
            Inline::Image {
                src: "img/a b.png".into(),
                alt: "A".into(),
                title: None,
            },
        ];
        assert_eq!(
            para(inlines),
            "[doc](<my file (1).pdf>) ![A](<img/a b.png>)\n"
        );
    }

    #[test]
    fn htm_02_comments() {
        let blocks = vec![
            Block::Comment(" note ".into()),
            p(vec![t("a "), Inline::Comment("hidden".into()), t(" b")]),
        ];
        assert_eq!(md(blocks), "<!-- note -->\n\na <!-- hidden --> b\n");
    }

    #[test]
    fn brk_01_thematic_break() {
        assert_eq!(
            md(vec![p(vec![t("a")]), Block::ThematicBreak]),
            "a\n\n---\n"
        );
    }

    #[test]
    fn brk_02_page_break_and_toc() {
        assert_eq!(
            md(vec![Block::Toc, Block::PageBreak]),
            "<!-- toc -->\n\n<!-- pagebreak -->\n"
        );
    }

    #[test]
    fn unparsable_formatting_warns() {
        // An inline comment at a paragraph start opens an HTML block.
        let output = emit(&[p(vec![Inline::Comment("x".into()), t(" a")])]);
        assert_eq!(output.value, "<!-- x --> a\n");
        assert_eq!(output.warnings.len(), 1);
        assert_eq!(output.warnings[0].id, "INL-04");
    }

    /// Model inlines as comrak renders them to HTML.
    fn html(inlines: &[Inline]) -> String {
        let escape = |text: &str| {
            text.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('"', "&quot;")
        };
        inlines
            .iter()
            .map(|inline| match inline {
                Inline::Text(text) => escape(text),
                Inline::Code(code) => format!("<code>{}</code>", escape(code)),
                Inline::Emphasis(c) => format!("<em>{}</em>", html(c)),
                Inline::Strong(c) => format!("<strong>{}</strong>", html(c)),
                Inline::Strikethrough(c) => format!("<del>{}</del>", html(c)),
                other => panic!("not generated: {other:?}"),
            })
            .collect()
    }

    /// HTML with each link replaced by its text: a web address of the text may
    /// read back as an autolink (LNK-09). `html` never writes a link.
    fn unlink(html: &str) -> String {
        let mut parts = html.split("<a href=\"");
        let mut out = parts.next().unwrap_or_default().to_string();
        for part in parts {
            let text = part.split_once("\">").map_or(part, |(_, text)| text);
            out.push_str(&text.replacen("</a>", "", 1));
        }
        out
    }

    /// Builds an inline model from three text samples.
    type Shape = fn(&str, &str, &str) -> Vec<Inline>;

    /// Tricky inline models keep their emphasis and code structure once
    /// emitted and parsed again by comrak (INL-04).
    #[test]
    fn tricky_inlines_survive_a_reparse() {
        let samples = [
            "a",
            "*",
            "**",
            "_",
            "__",
            "`",
            "``",
            "|",
            "<b>",
            "&amp;",
            "&",
            "#",
            "# ",
            "1. ",
            "1) ",
            "- ",
            "+ ",
            "> ",
            "\"",
            "'",
            "foo_bar",
            "x*y",
            "!",
            "[",
            "]",
            "[x](y)",
            "~",
            "~~",
            "\\",
            "\\*",
            " ",
            ".",
            "(",
            ")",
            "=",
            "---",
            "www.x.com",
            "http://x.com",
            "a@b.co",
            "<!--",
            "&#35;",
            "« ",
            ":",
        ];
        let shapes: [Shape; 6] = [
            |a, b, c| vec![t(a), Inline::Emphasis(vec![t(b)]), t(c)],
            |a, b, c| vec![t(a), Inline::Strong(vec![t(b)]), t(c)],
            |a, b, c| {
                vec![Inline::Strong(vec![
                    t(a),
                    Inline::Emphasis(vec![t(b)]),
                    t(c),
                ])]
            },
            |a, b, c| vec![t(a), Inline::Code(b.to_string()), t(c)],
            |a, b, c| {
                vec![
                    Inline::Emphasis(vec![t(a)]),
                    t(b),
                    Inline::Strikethrough(vec![t(c)]),
                ]
            },
            |a, b, c| {
                vec![
                    t(a),
                    Inline::Strong(vec![Inline::Emphasis(vec![t(b)])]),
                    t(c),
                ]
            },
        ];
        // The GFM extensions of the Markdown reader, rendering raw HTML as is.
        let mut options = comrak::Options::default();
        options.extension.strikethrough = true;
        options.extension.table = true;
        options.extension.autolink = true;
        options.extension.tasklist = true;
        options.extension.footnotes = true;
        options.render.r#unsafe = true;
        for (i, a) in samples.iter().enumerate() {
            for (j, b) in samples.iter().enumerate() {
                let c = samples[(i * 7 + j * 3) % samples.len()];
                for shape in shapes {
                    let model = shape(a, b, c);
                    let output = emit(&[Block::Paragraph(model.clone())]);
                    let markdown = output.value;
                    assert!(output.warnings.is_empty(), "{model:?} → {markdown:?}");
                    let expected = normalize(&model, Context::Paragraph);
                    let expected = if expected.is_empty() {
                        String::new()
                    } else {
                        format!("<p>{}</p>\n", html(&expected))
                    };
                    let actual = unlink(&comrak::markdown_to_html(&markdown, &options));
                    assert_eq!(actual, expected, "{model:?} → {markdown:?}");
                }
            }
        }
    }

    /// An inline sequence emitted in `context`, with the warnings: through the plain-text
    /// shortcut when it applies, or always through the re-parse when `reparse` is set.
    fn emitted(inlines: &[Inline], context: Context, reparse: bool) -> (String, Vec<Warning>) {
        let mut emitter = Emitter::default();
        let markdown = if reparse {
            emitter.warn_comment_ends(inlines);
            emitter.verified(&normalize(inlines, context), context)
        } else {
            emitter.inlines(inlines, context)
        };
        (markdown, emitter.warnings)
    }

    const CONTEXTS: [Context; 3] = [Context::Paragraph, Context::Heading, Context::Cell];

    /// INL-04: plain text skips the re-parse and is written as the re-parse would write
    /// it. One trigger of each class takes the re-parse.
    #[test]
    fn inl_04_plain_text_skips_the_reparse_up_to_each_trigger() {
        let plain = [
            "Team 1",
            "Item 1.1",
            "Step 1: run the check",
            "(see) \"a\" l'été",
            "1,5 kg",
            "x\u{a0}y",
            "well-known = 2 + 2",
            "w.x/y z",
        ];
        for text in plain {
            assert!(reads_back_as_is(text), "{text:?}");
            for context in CONTEXTS {
                let inlines = [t(text)];
                let fast = emitted(&inlines, context, false);
                assert_eq!(fast, (text.to_string(), Vec::new()), "{context:?}");
                assert_eq!(fast, emitted(&inlines, context, true), "{context:?}");
            }
        }
        let triggers: [(&str, &[&str]); 7] = [
            (
                "inline syntax",
                &[
                    "a*b", "a_b", "a~b", "a`b", "a[b", "a]b", "a<b", "a>b", "a\\b", "a&b", "a!b",
                ],
            ),
            ("heading end, cell end", &["a #", "a|b"]),
            ("math (MTH-01)", &["5 $", "a $x$"]),
            (
                "block start (TXT-02)",
                &[
                    "- a",
                    "+ a",
                    "* a",
                    "# a",
                    "> a",
                    "= a",
                    "1. a",
                    "12) a",
                    ".a",
                    "\u{feff}a",
                ],
            ),
            (
                "web address (LNK-09)",
                &["see https://x.org", "go to WWW.x.org", "ftp://x"],
            ),
            ("e-mail address (LNK-09)", &["a@b.co"]),
            (
                "edge space, control",
                &["\u{a0}a", "a\u{a0}", "a\rb", "a\u{0}b", "a\u{b}b"],
            ),
        ];
        for (class, texts) in triggers {
            for text in texts {
                assert!(!reads_back_as_is(text), "{class}: {text:?}");
            }
        }
    }

    /// INL-04: over generated inline sequences, the plain-text shortcut writes what the
    /// re-parse writes, with the same warnings, in every context.
    #[test]
    fn inl_04_plain_text_shortcut_matches_the_reparse() {
        const PLAIN: &[&str] = &[
            "a", "Z", "é", "1", "42", " ", "  ", "-", "+", "=", ":", ".", ",", ")", "(", "/", "\"",
            "'", "%", "^", "{", "}", "«", "»", "€", "w", "ww", "http", "x.org", "\u{2028}",
        ];
        const RISKY: &[&str] = &[
            "*", "_", "~", "`", "[", "]", "<", ">", "\\", "$", "&", "#", "|", "!", "@", "www.",
            "s://", "\u{a0}", "\t", "\r", "\n", "\u{0}", "\u{feff}", "\u{ad}", "\u{2011}",
        ];
        // A fixed xorshift sequence: the cases are the same on every run.
        let mut state: u64 = 0x2545_f491_4f6c_dd1d;
        let mut next = |bound: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            usize::try_from(state % bound as u64).expect("below bound")
        };
        let (mut cases, mut shortcuts) = (0, 0);
        for _ in 0..5000 {
            let text: String = (0..=next(6))
                .map(|_| match next(8) {
                    0 => RISKY[next(RISKY.len())],
                    _ => PLAIN[next(PLAIN.len())],
                })
                .collect();
            let inlines = match next(5) {
                0 => vec![t("a "), Inline::Strong(vec![t(&text)])],
                _ => vec![t(&text)],
            };
            for context in CONTEXTS {
                cases += 1;
                let expected = normalize(&inlines, context);
                if matches!(expected.as_slice(), [Inline::Text(text)] if reads_back_as_is(text)) {
                    shortcuts += 1;
                }
                assert_eq!(
                    emitted(&inlines, context, false),
                    emitted(&inlines, context, true),
                    "{inlines:?} in {context:?}"
                );
            }
        }
        assert!(
            shortcuts * 4 > cases,
            "{shortcuts} shortcuts in {cases} cases"
        );
    }
}
