//! Document body model shared by both directions: a body is a `Vec<Block>`.
//! Markdown and DOCX are each converted to and from it (SPEC §7, §8). Front matter
//! is handled separately by `formwork_core::front_matter`. The model holds meaning
//! only, never Markdown syntax choices, so equal models mean equivalent bodies.

/// A block-level element.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    /// `#` to `######` ↔ `Heading 1` to `Heading 6` (HDG-01).
    Heading {
        /// Heading level, 1 to 6.
        level: u8,
        /// Heading text.
        content: Vec<Inline>,
    },
    /// A paragraph of inline content.
    Paragraph(Vec<Inline>),
    /// A fenced or indented code block (COD-08).
    /// A `mermaid` language marks a Mermaid diagram (V3).
    CodeBlock {
        /// Info string language, e.g. `rust` (COD-04).
        language: Option<String>,
        /// The code, lines joined with `\n`.
        code: String,
    },
    /// A bullet, ordered or task list.
    List(List),
    /// A block quote; nested quotes are nested `Quote` blocks (QUO-01).
    Quote(Vec<Block>),
    /// A GitHub alert `> [!NOTE]` and its content (V2, QUO-03).
    Alert {
        /// Alert type.
        kind: AlertKind,
        /// Alert content, without the `[!TYPE]` marker.
        content: Vec<Block>,
    },
    /// A GFM table.
    Table(Table),
    /// `---` ↔ bordered empty paragraph (BRK-01).
    ThematicBreak,
    /// `<!-- pagebreak -->` ↔ page break (BRK-02).
    PageBreak,
    /// `<!-- toc -->` ↔ TOC field.
    Toc,
    /// Any other HTML comment, without `<!--` and `-->` ↔ hidden text (HTM-02).
    Comment(String),
    /// Raw HTML emitted as is: only for content GFM cannot express. A table with merged
    /// cells, written in Markdown or read from Word, is held in its canonical HTML form
    /// (TBL-09); a Word table with nested tables or lists in cells too (TBL-01).
    Html(String),
    /// Display math `$$…$$`, LaTeX source (V3).
    Math(String),
}

/// A Markdown list.
#[derive(Debug, Clone, PartialEq)]
pub struct List {
    /// Bullet or ordered, with its start number.
    pub kind: ListKind,
    /// Items, in order.
    pub items: Vec<ListItem>,
}

/// Kind of list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListKind {
    /// `-` ↔ `List Bullet`.
    Bullet,
    /// `1.` ↔ `List Number` (LST-02).
    Ordered {
        /// Number of the first item.
        start: u32,
    },
}

/// One list item.
#[derive(Debug, Clone, PartialEq)]
pub struct ListItem {
    /// Task marker: `None` for a plain item, `Some(done)` for `- [ ]` / `- [x]` (LST-06).
    pub task: Option<bool>,
    /// Item content; nested lists are `Block::List` here (LST-03, LST-04).
    pub content: Vec<Block>,
}

/// Type of a GitHub alert (QUO-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertKind {
    /// `[!NOTE]`.
    Note,
    /// `[!TIP]`.
    Tip,
    /// `[!IMPORTANT]`.
    Important,
    /// `[!WARNING]`.
    Warning,
    /// `[!CAUTION]`.
    Caution,
}

/// A GFM table: one header row and body rows of inline cells.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    /// Alignment of each column (TBL-05).
    pub alignments: Vec<Alignment>,
    /// Header row cells (TBL-07).
    pub header: Vec<Cell>,
    /// Body rows.
    pub rows: Vec<Vec<Cell>>,
}

/// Content of one table cell. Line breaks are `Inline::LineBreak` (TBL-02).
pub type Cell = Vec<Inline>;

/// Column alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alignment {
    /// No alignment marker.
    None,
    /// `:---`.
    Left,
    /// `:---:`.
    Center,
    /// `---:`.
    Right,
}

/// An inline element. Adjacent `Text` nodes are merged, so each model has one form.
#[derive(Debug, Clone, PartialEq)]
pub enum Inline {
    /// Plain text, with non-breaking spaces and typography kept as is (TXT-06, TXT-07).
    Text(String),
    /// `*x*` ↔ italic.
    Emphasis(Vec<Inline>),
    /// `**x**` ↔ bold.
    Strong(Vec<Inline>),
    /// `~~x~~` ↔ strike (INL-12).
    Strikethrough(Vec<Inline>),
    /// `<u>x</u>` ↔ underline (INL-11).
    Underline(Vec<Inline>),
    /// `<sub>x</sub>` ↔ subscript (INL-11).
    Subscript(Vec<Inline>),
    /// `<sup>x</sup>` ↔ superscript (INL-11).
    Superscript(Vec<Inline>),
    /// `` `x` `` ↔ `Code Char` (INL-07, INL-08).
    Code(String),
    /// A hyperlink; a `#slug` URL is an internal link to a heading (LNK-01).
    Link {
        /// Target URL or `#slug`.
        url: String,
        /// Link title (`[x](url "title")`).
        title: Option<String>,
        /// Link text, formatting kept (INL-10).
        content: Vec<Inline>,
    },
    /// An inline picture (IMG-05).
    Image {
        /// Path or URL as written in Markdown.
        src: String,
        /// Alt text ↔ `docPr` `descr`.
        alt: String,
        /// Title ↔ `docPr` `title`.
        title: Option<String>,
    },
    /// A footnote, with its content at the reference point as in Word.
    Footnote(Vec<Block>),
    /// Hard line break: `\` + newline or `<br>` ↔ `w:br` (TXT-04).
    LineBreak,
    /// An inline HTML comment, without `<!--` and `-->` ↔ hidden text (HTM-02).
    Comment(String),
    /// Inline math `$…$`, LaTeX source (V3).
    Math(String),
}

impl Inline {
    /// The inlines inside a formatting element or a link; empty for any other. Not the
    /// blocks of a footnote.
    pub fn children(&self) -> &[Inline] {
        match self {
            Inline::Emphasis(content)
            | Inline::Strong(content)
            | Inline::Strikethrough(content)
            | Inline::Underline(content)
            | Inline::Subscript(content)
            | Inline::Superscript(content)
            | Inline::Link { content, .. } => content,
            _ => &[],
        }
    }

    /// [`Inline::children`], to change.
    pub(crate) fn children_mut(&mut self) -> &mut [Inline] {
        match self {
            Inline::Emphasis(content)
            | Inline::Strong(content)
            | Inline::Strikethrough(content)
            | Inline::Underline(content)
            | Inline::Subscript(content)
            | Inline::Superscript(content)
            | Inline::Link { content, .. } => content,
            _ => &mut [],
        }
    }
}

/// Pushes an inline onto a sequence, merging it into a `Text` just before it and
/// skipping empty text, so the sequence keeps one form per meaning.
pub fn push_inline(inlines: &mut Vec<Inline>, inline: Inline) {
    match (inlines.last_mut(), inline) {
        (Some(Inline::Text(last)), Inline::Text(text)) => last.push_str(&text),
        (_, Inline::Text(text)) if text.is_empty() => {}
        (_, inline) => inlines.push(inline),
    }
}
