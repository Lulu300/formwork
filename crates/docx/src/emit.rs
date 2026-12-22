//! Document model → canonical Markdown (SPEC §8), with minimal escaping and a
//! re-parse check of every emitted inline sequence that is not plain text (INL-04).

mod formatting;
mod read_back;
mod render;
#[cfg(test)]
mod tests;

pub(crate) use self::read_back::autolink_text;

use formwork_core::{Output, Warning, message};

use self::formatting::normalize;
use self::read_back::{reads_back_as_is, reparses_to};
use self::render::{Rendered, Renderer, Tier};
use crate::model::{AlertKind, Alignment, Block, Inline, List, ListKind, Table};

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
                other => self.warn_comment_ends(other.children()),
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
