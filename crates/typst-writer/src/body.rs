//! The body: every block and inline of the model as Typst markup that calls the `fw-*`
//! functions of the look.

use std::collections::HashMap;
use std::path::Path;

use formwork_core::diagram::DiagramRenderer;
use formwork_core::message;
use formwork_core::{Error, Output, ProfilePackage, Warning};
use formwork_docx::model::{AlertKind, Alignment, Block, Inline, List, ListItem, ListKind};
use formwork_docx::theme::look;
use formwork_docx::theme::{
    Diagram, Picture, ThemeInput, draw_diagrams, html_lines, is_remote, load_picture, table_grid,
    typst_formula,
};

use crate::markup::{points, string, text};

/// Points per pixel at 96 DPI: the size the DOCX path gives a picture (IMG-02).
const POINTS_PER_PIXEL: f64 = 0.75;

/// The most rows of a table kept on one page.
const SHORT_TABLE_ROWS: usize = 15;

/// The language of a Mermaid fence (MER-01).
const MERMAID: &str = "mermaid";

/// The body as markup, with the files it reads.
pub(crate) struct Body {
    /// The markup.
    pub markup: String,
    /// The pictures and diagrams, by path.
    pub files: Vec<(String, Vec<u8>)>,
    /// Whether a figure has a caption, which some themes number ("Figure 1").
    pub captions: bool,
    /// The kind of each alert, nested ones included, in document order.
    pub alerts: Vec<AlertKind>,
}

/// The markup of the body of `input` for the variant `package`, its pictures read from
/// `base_dir` and its diagrams drawn by `diagrams`, unless diagrams are off.
pub(crate) fn write(
    input: &ThemeInput,
    base_dir: &Path,
    package: &ProfilePackage,
    diagrams: &dyn DiagramRenderer,
) -> Result<Output<Body>, Error> {
    let drawn = if input.mermaid {
        draw_diagrams(&input.blocks, diagrams, package)?
    } else {
        Output {
            value: HashMap::new(),
            warnings: Vec::new(),
        }
    };
    let mut writer = Writer::new(input, base_dir, drawn);
    let mut markup = String::new();
    writer.blocks(&mut markup, &input.blocks);
    Ok(Output {
        value: Body {
            markup,
            files: writer.files,
            captions: writer.captions,
            alerts: writer.alerts,
        },
        warnings: writer.warnings,
    })
}

/// The markup of the paragraphs of a theme text slot ([`look::ThemeTexts`]), a blank
/// line between two; `None` for none. Its links reach the body's headings as the body's
/// do (LNK-01).
pub(crate) fn slot(input: &ThemeInput, paragraphs: &[Vec<Inline>]) -> Output<Option<String>> {
    let no_diagrams = Output {
        value: HashMap::new(),
        warnings: Vec::new(),
    };
    let mut writer = Writer::new(input, Path::new(""), no_diagrams);
    let markup: Vec<String> = paragraphs
        .iter()
        .map(|paragraph| {
            let mut markup = String::new();
            writer.inlines(&mut markup, paragraph);
            markup
        })
        .collect();
    Output {
        value: (!markup.is_empty()).then(|| markup.join("\n\n")),
        warnings: writer.warnings,
    }
}

/// The state of one body being written.
struct Writer<'a> {
    input: &'a ThemeInput,
    base_dir: &'a Path,
    /// The drawn diagrams, by source.
    diagrams: HashMap<String, Diagram>,
    warnings: Vec<Warning>,
    files: Vec<(String, Vec<u8>)>,
    /// Each picture read, by its source in the Markdown: its file and size, or `None`
    /// when it could not be read. Each is read and warned about once.
    pictures: HashMap<String, Option<Placed>>,
    /// Each drawn diagram placed, by source.
    figures: HashMap<String, Placed>,
    /// The headings written so far, to label each one.
    headings: usize,
    /// The SMP-01 warning was given.
    comment_warned: bool,
    /// A figure with a caption was written.
    captions: bool,
    /// The kind of each alert written.
    alerts: Vec<AlertKind>,
    /// The opening of the link being written, to close and reopen it around a link
    /// inside it.
    link_open: Option<String>,
    /// The functions opened inside that link, innermost last.
    link_tags: Vec<&'static str>,
    /// Whether a footnote is being written: its pictures are no numbered figures.
    in_note: bool,
}

/// A file of the job and the size it is shown at.
#[derive(Clone)]
struct Placed {
    path: String,
    width: f64,
    height: f64,
}

impl Placed {
    /// The arguments of `fw-image` and `fw-diagram` for this file and `alt`.
    fn arguments(&self, alt: &str) -> String {
        format!(
            "{}, width: {}, height: {}, alt: {}",
            string(&self.path),
            points(self.width),
            points(self.height),
            string(alt)
        )
    }
}

impl<'a> Writer<'a> {
    /// A writer of `input` that reads its pictures from `base_dir`, with the `drawn`
    /// diagrams and the warnings of drawing them.
    fn new(
        input: &'a ThemeInput,
        base_dir: &'a Path,
        drawn: Output<HashMap<String, Diagram>>,
    ) -> Self {
        Self {
            input,
            base_dir,
            diagrams: drawn.value,
            warnings: drawn.warnings,
            files: Vec::new(),
            pictures: HashMap::new(),
            figures: HashMap::new(),
            headings: 0,
            comment_warned: false,
            captions: false,
            alerts: Vec::new(),
            link_open: None,
            link_tags: Vec::new(),
            in_note: false,
        }
    }

    fn warn(&mut self, text: message::Text) {
        self.warnings.push(Warning::new(text));
    }

    /// Writes `blocks`, a blank line after each.
    fn blocks(&mut self, out: &mut String, blocks: &[Block]) {
        for block in blocks {
            self.block(out, block);
        }
    }

    fn block(&mut self, out: &mut String, block: &Block) {
        let start = out.len();
        match block {
            Block::Heading { level, content } => {
                // Its number comes before the headings of the footnotes it holds.
                self.headings += 1;
                let n = self.headings;
                *out += &format!("#heading(level: {})[", level.clamp(&1, &6));
                self.inlines(out, content);
                *out += &format!("]<fw-h{n}>");
            }
            Block::Paragraph(content) => match content.as_slice() {
                // A picture alone in its paragraph is a figure, its alt text a caption; in
                // a footnote it stays a picture.
                [Inline::Image { src, alt, .. }] if !is_remote(src) && !self.in_note => {
                    self.figure(out, src, alt);
                }
                _ => self.inlines(out, content),
            },
            Block::CodeBlock { language, code } => self.code_block(out, language.as_deref(), code),
            Block::List(list) => self.list(out, list),
            Block::Quote(content) => {
                *out += "#fw-quote[\n";
                self.blocks(out, content);
                *out += "]";
            }
            Block::Alert { kind, content } => {
                self.alerts.push(*kind);
                *out += &format!("#fw-alert({})[\n", string(look::alert_name(*kind)));
                self.blocks(out, content);
                *out += "]";
            }
            Block::Table(_) => self.table(out, block),
            Block::Html(html) => {
                if table_grid(block).is_some() {
                    self.table(out, block);
                } else {
                    // Raw HTML that is no table shows its text, as in the DOCX (HTM-01).
                    self.warn(message::htm_01_block());
                    let lines: Vec<String> = html_lines(html).iter().map(|l| text(l)).collect();
                    *out += &lines.join("\n\n");
                }
            }
            Block::ThematicBreak => *out += "#fw-rule()",
            Block::PageBreak => *out += "#pagebreak(weak: true)",
            Block::Toc => *out += "#fw-toc()",
            Block::Comment(_) => self.comment(),
            Block::Math(latex) => match typst_formula(latex, true) {
                Some(math) => *out += &math,
                None => *out += &format!("#fw-code(\"latex\", {})", string(latex)),
            },
        }
        if out.len() > start {
            *out += "\n\n";
        }
    }

    /// A code block, or the picture of a Mermaid diagram (MER-01, MER-02).
    fn code_block(&mut self, out: &mut String, language: Option<&str>, code: &str) {
        let drawn = match (language, self.diagrams.get(code)) {
            (
                Some(MERMAID),
                Some(Diagram::Drawn {
                    svg,
                    width,
                    height,
                    alt,
                    ..
                }),
            ) => Some((svg.clone(), *width, *height, alt.clone())),
            _ => None,
        };
        if let Some((svg, width, height, alt)) = drawn {
            let placed = match self.figures.get(code) {
                Some(placed) => placed.clone(),
                None => {
                    let placed = Placed {
                        path: format!("diagrams/{}.svg", self.figures.len() + 1),
                        width: width * POINTS_PER_PIXEL,
                        height: height * POINTS_PER_PIXEL,
                    };
                    self.files.push((placed.path.clone(), svg));
                    self.figures.insert(code.to_owned(), placed.clone());
                    placed
                }
            };
            *out += &format!("#fw-diagram({})", placed.arguments(&alt));
            return;
        }
        let language = language.map_or_else(|| "none".to_owned(), string);
        *out += &format!("#fw-code({language}, {})", string(code));
    }

    /// A bullet or ordered list, tight unless an item holds several blocks other than
    /// its text and a sublist (LST-05). Tasks show their boxes instead of bullets: a bullet
    /// list that mixes tasks and plain items is written as one list per run of each, so
    /// that no item shows both (LST-06).
    fn list(&mut self, out: &mut String, list: &List) {
        let tight = list.items.iter().all(|item| {
            matches!(
                item.content.as_slice(),
                [] | [_] | [Block::Paragraph(_), Block::List(_)]
            )
        });
        let runs: Vec<&[ListItem]> = match list.kind {
            ListKind::Bullet => list
                .items
                .chunk_by(|a, b| a.task.is_some() == b.task.is_some())
                .collect(),
            ListKind::Ordered { .. } => vec![&list.items],
        };
        for (index, items) in runs.into_iter().enumerate() {
            if index > 0 {
                *out += "\n\n";
            }
            *out += &match list.kind {
                ListKind::Ordered { start } => format!("#enum(start: {start}, tight: {tight},\n"),
                ListKind::Bullet if items[0].task.is_some() => {
                    format!("#fw-tasks(tight: {tight},\n")
                }
                ListKind::Bullet => format!("#list(tight: {tight},\n"),
            };
            for item in items {
                self.item(out, item, tight);
            }
            *out += ")";
        }
    }

    /// One list item; in a tight list its blocks follow one another without a blank
    /// line, as a sublist does in Markdown.
    fn item(&mut self, out: &mut String, item: &ListItem, tight: bool) {
        *out += "  [";
        if let Some(done) = item.task {
            *out += &format!("#fw-task({done}) ");
        }
        let blocks: Vec<String> = item
            .content
            .iter()
            .map(|block| {
                let mut markup = String::new();
                self.block(&mut markup, block);
                markup.trim_end().to_owned()
            })
            .filter(|markup| !markup.is_empty())
            .collect();
        *out += &blocks.join(if tight { "\n" } else { "\n\n" });
        *out += "],\n";
    }

    /// A table, with its merged cells (TBL-09) and its header rows.
    fn table(&mut self, out: &mut String, block: &Block) {
        let Some(grid) = table_grid(block) else {
            return;
        };
        self.warnings.extend(grid.warnings);
        let grid = grid.value;
        let mut header = String::new();
        let mut body = String::new();
        for (index, row) in grid.rows.iter().enumerate() {
            let target = if index < grid.header_rows {
                &mut header
            } else {
                &mut body
            };
            for cell in row {
                let mut content = String::new();
                self.inlines(&mut content, &cell.content);
                let mut arguments = Vec::new();
                if cell.rows > 1 {
                    arguments.push(format!("rowspan: {}", cell.rows));
                }
                if cell.columns > 1 {
                    arguments.push(format!("colspan: {}", cell.columns));
                }
                if let Some(align) = alignment(cell.align) {
                    arguments.push(format!("align: {align}"));
                }
                if arguments.is_empty() {
                    *target += &format!("  [{content}],\n");
                } else {
                    *target += &format!("  table.cell({})[{content}],\n", arguments.join(", "));
                }
            }
        }
        let table = format!(
            "#fw-table({}, {}, (\n{header}),\n{body})",
            grid.columns, grid.header_rows
        );
        // A short table stays on one page, so that no row is left alone on the next.
        *out += &match grid.rows.len() <= SHORT_TABLE_ROWS {
            true => format!("#block(breakable: false)[{table}]"),
            false => table,
        };
    }

    /// One SMP-01 warning per document: the PDF has no place for comments.
    fn comment(&mut self) {
        if !self.comment_warned {
            self.comment_warned = true;
            self.warn(message::smp_01_comment());
        }
    }

    fn inlines(&mut self, out: &mut String, inlines: &[Inline]) {
        for inline in inlines {
            self.inline(out, inline);
        }
    }

    fn inline(&mut self, out: &mut String, inline: &Inline) {
        let wrap = |writer: &mut Self, out: &mut String, function: &'static str, content| {
            *out += &format!("#{function}[");
            writer.link_tags.push(function);
            writer.inlines(out, content);
            writer.link_tags.pop();
            *out += "]";
        };
        match inline {
            Inline::Text(value) => *out += &text(value),
            Inline::Emphasis(content) => wrap(self, out, "emph", content),
            Inline::Strong(content) => wrap(self, out, "strong", content),
            Inline::Strikethrough(content) => wrap(self, out, "strike", content),
            Inline::Underline(content) => wrap(self, out, "underline", content),
            Inline::Subscript(content) => wrap(self, out, "sub", content),
            Inline::Superscript(content) => wrap(self, out, "super", content),
            Inline::Code(code) => *out += &format!("#raw({})", string(code)),
            Inline::Link { url, content, .. } => self.link(out, url, content),
            Inline::Image { src, alt, .. } => self.image(out, src, alt),
            Inline::Footnote(content) => {
                // The note is no part of a link its reference sits in.
                let outer = (
                    self.link_open.take(),
                    std::mem::take(&mut self.link_tags),
                    std::mem::replace(&mut self.in_note, true),
                );
                let mut note = String::new();
                self.blocks(&mut note, content);
                (self.link_open, self.link_tags, self.in_note) = outer;
                *out += &format!("#fw-note[{}]", note.trim_end());
            }
            Inline::LineBreak => *out += "#linebreak()",
            Inline::Comment(_) => self.comment(),
            Inline::Math(latex) => match typst_formula(latex, false) {
                Some(math) => *out += &math,
                None => *out += &format!("#raw({})", string(latex)),
            },
        }
    }

    /// A link: `#slug` to its heading (LNK-01), anything else to its address. A link
    /// without an address gives its text, as in the DOCX (LNK-04). A link inside another
    /// closes the outer link, and the functions open in it, and opens them again after
    /// itself (INL-10), so both keep their address.
    fn link(&mut self, out: &mut String, url: &str, content: &[Inline]) {
        if url.is_empty() {
            self.inlines(out, content);
            return;
        }
        let target = match url.strip_prefix('#') {
            Some(slug) => match self.input.heading_of(slug) {
                Some(index) => format!("<fw-h{}>", index + 1),
                None => {
                    // The text stays, without a link to nowhere.
                    self.warn(message::lnk_01_no_heading(url));
                    self.inlines(out, content);
                    return;
                }
            },
            None => string(url),
        };
        let open = format!("#link({target})[");
        let outer = (
            self.link_open.replace(open.clone()),
            std::mem::take(&mut self.link_tags),
        );
        let mut link = open.clone();
        self.inlines(&mut link, content);
        link += "]";
        (self.link_open, self.link_tags) = outer;
        let Some(outer) = &self.link_open else {
            *out += &without_empty_pieces(&link, &open);
            return;
        };
        let close = "]".repeat(self.link_tags.len());
        let reopen: String = self.link_tags.iter().map(|f| format!("#{f}[")).collect();
        *out += &format!("{close}]{reopen}{link}{close}{outer}{reopen}");
    }

    /// A picture at its native size at 96 DPI, scaled down to fit (IMG-02). A remote
    /// picture is not fetched: its alt text links to it, or shows in the link it sits in
    /// (SMP-02). A picture that cannot be read leaves its alt text, as in the DOCX.
    fn image(&mut self, out: &mut String, src: &str, alt: &str) {
        if is_remote(src) {
            self.warn(message::smp_02_remote_image(src));
            let shown = text(if alt.trim().is_empty() { src } else { alt });
            *out += &match self.link_open {
                Some(_) => shown,
                None => format!("#link({})[{shown}]", string(src)),
            };
            return;
        }
        match self.placed(src) {
            Some(placed) => *out += &format!("#fw-image({})", placed.arguments(alt)),
            None => *out += &text(alt),
        }
    }

    /// A picture alone in its paragraph, as `fw-figure`; one that cannot be read leaves
    /// its alt text.
    fn figure(&mut self, out: &mut String, src: &str, alt: &str) {
        match self.placed(src) {
            Some(placed) => {
                self.captions |= !alt.is_empty();
                *out += &format!("#fw-figure({})", placed.arguments(alt));
            }
            None => *out += &text(alt),
        }
    }

    /// The picture `src` among the files of the job, read and warned about once.
    fn placed(&mut self, src: &str) -> Option<Placed> {
        if let Some(placed) = self.pictures.get(src) {
            return placed.clone();
        }
        let loaded = load_picture(src, self.base_dir);
        self.warnings.extend(loaded.warnings);
        let placed = loaded.value.map(|picture| self.add_picture(picture));
        self.pictures.insert(src.to_owned(), placed.clone());
        placed
    }

    /// Adds a picture to the files of the job.
    fn add_picture(&mut self, picture: Picture) -> Placed {
        let placed = Placed {
            path: format!("images/{}.{}", self.pictures.len() + 1, picture.ext),
            width: picture.width * POINTS_PER_PIXEL,
            height: picture.height * POINTS_PER_PIXEL,
        };
        self.files.push((placed.path.clone(), picture.data));
        placed
    }
}

/// The Typst alignment of a table cell, `None` for the default.
fn alignment(align: Alignment) -> Option<&'static str> {
    match align {
        Alignment::None => None,
        Alignment::Left => Some("left"),
        Alignment::Center => Some("center"),
        Alignment::Right => Some("right"),
    }
}

/// `link` without the pieces of it left empty by closing and opening it again around
/// inner links: `open`, the functions opened right after it, and their closing brackets.
fn without_empty_pieces(link: &str, open: &str) -> String {
    const FUNCTIONS: [&str; 6] = ["emph", "strong", "strike", "underline", "sub", "super"];
    let mut kept = String::new();
    let mut rest = link;
    while let Some(start) = rest.find(open) {
        kept += &rest[..start];
        let mut after = &rest[start + open.len()..];
        let mut opened = 1;
        while let Some(inner) = FUNCTIONS
            .iter()
            .find_map(|f| after.strip_prefix(&format!("#{f}[")))
        {
            after = inner;
            opened += 1;
        }
        let closed = after.len() - after.trim_start_matches(']').len();
        if closed >= opened {
            // Brackets past the empty piece close what holds it.
            rest = &after[opened..];
        } else {
            kept += open;
            rest = &rest[start + open.len()..];
        }
    }
    kept + rest
}
