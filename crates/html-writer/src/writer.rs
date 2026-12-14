//! The document model → the HTML of a page's body: semantic elements, ids from the heading
//! slugs, endnotes, and every text and attribute escaped (SPEC §12). It also records the
//! characters each font face shows, so that only those faces travel, reduced to them.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::sync::LazyLock;

use base64::Engine;
use formwork_core::diagram::DiagramRenderer;
use formwork_core::message::{self, Text};
use formwork_core::theme::TocShow;
use formwork_core::{Error, Output, ProfilePackage, Warning};
use formwork_docx::link_scheme;
use formwork_docx::model::{AlertKind, Alignment, Block, Inline, List, ListKind};
use formwork_docx::theme::look::{self, Front, Look, Role, ThemeTexts, Word};
use formwork_docx::theme::words::Words;
use formwork_docx::theme::{
    Diagram, TableGrid, ThemeInput, draw_diagrams, has_toc, html_lines, is_remote, load_picture,
    mathml_formula, table_grid,
};
use regex::Regex;

use crate::code;

/// The language of a Mermaid fence (MER-01).
const MERMAID: &str = "mermaid";

/// Where the table of contents goes in the body until it is known: a comment that no
/// text of the document can make, as their `<` is escaped and their comments cannot open
/// another one.
const TOC_MARK: &str = "<!--fw-toc-->";

/// Link schemes a page keeps; any other could run code (SMP-11).
const SAFE_SCHEMES: [&str; 6] = ["http", "https", "mailto", "tel", "ftp", "file"];

/// Characters the page shows beside the document's text: list numbers, the title block
/// separator and the footnote backlink.
const PAGE_CHARS: &str = " 0123456789.·↩";

/// An `id` attribute in an SVG.
static SVG_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\bid="([^"]+)""#).expect("valid regex"));

/// A `#` reference in an SVG, up to the end of the token it sits in: `url(#id)`,
/// `href="#id"`, `xlink:href="#id"`.
static SVG_REF: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"#[^"'()\s<>]+"#).expect("valid regex"));

/// The `width` and `height` attributes of an SVG root.
static SVG_WIDTH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\swidth="([0-9.]+)(px)?""#).expect("valid regex"));
static SVG_HEIGHT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\sheight="([0-9.]+)(px)?""#).expect("valid regex"));

/// A picture of the page as its `<img>` needs it, loaded once per source.
#[derive(Clone)]
struct PageImage {
    /// The `data:` URI of the file.
    uri: String,
    width: f64,
    height: f64,
}

/// One face of a family: its role, weight and style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Face {
    pub role: Role,
    pub weight: u16,
    pub italic: bool,
}

/// The weight of body text, of headings and table headers, and of strong text.
const REGULAR: u16 = 400;
const SEMIBOLD: u16 = 600;
const BOLD: u16 = 700;

/// One heading as the table of contents lists it, in the order it shows on the page.
struct TocEntry {
    /// The footnote it sits in, 0 in the body: footnotes show after the body.
    note: usize,
    level: u8,
    slug: String,
    text: String,
}

/// One heading of the document, met in the order the writer meets them.
struct Heading {
    slug: String,
    text: String,
}

/// Writes the body of one page.
pub(crate) struct Writer<'a> {
    base_dir: &'a Path,
    /// The document, whose headings `#slug` links name (LNK-01).
    input: &'a ThemeInput,
    /// The words the page writes itself, in the document's language.
    words: Words,
    /// The headings of the document, in the order the writer meets them (LNK-01).
    headings: Vec<Heading>,
    /// Headings written so far.
    headings_seen: usize,
    toc: Vec<TocEntry>,
    /// The diagram of each Mermaid source, drawn up front (MER-01); empty when diagrams
    /// are off, and the fences stay code.
    diagrams: HashMap<String, Diagram>,
    /// Diagrams written so far, to give each one its own ids.
    diagrams_seen: usize,
    /// The pictures loaded so far by source, `None` for one that could not be loaded, so
    /// that a repeated picture is read, encoded and warned about once.
    images: HashMap<String, Option<PageImage>>,
    /// The HTML of each footnote, numbered from 1, written at its reference.
    footnotes: Vec<String>,
    /// The footnote being written, 0 in the body.
    note: usize,
    /// The face of the text being written.
    face: Face,
    /// Whether a code block was highlighted, so that the page needs the code colours.
    pub highlighted: bool,
    /// What the conversion dropped or changed.
    pub warnings: Vec<Warning>,
    /// The characters written in each face.
    pub chars: BTreeMap<Face, BTreeSet<char>>,
    /// The text of the first heading, the page title when the document has none.
    pub first_heading: Option<String>,
    /// Whether the table of contents sits in a sidebar, not in the body.
    sidebar_toc: bool,
    /// Whether footnotes sit beside their reference rather than at the end.
    sidenotes: bool,
    /// The numbers of the footnotes written beside their reference.
    beside: BTreeSet<usize>,
    /// Whether a table is being written: its notes stay at the end, as a note beside a
    /// cell would cover the next one.
    in_table: bool,
    /// Whether the text being written shows in capitals, as the notice does: the
    /// capitals of its characters are recorded too.
    capitals: bool,
    /// The opening tag of the link being written: an `<a>` holds no other link (HTML5),
    /// so a link inside it closes it and opens it again after itself.
    link_open: Option<String>,
    /// The inline elements opened since that link, closed and opened again with it.
    link_tags: Vec<&'static str>,
    /// The footnote references met in the link being written, placed after it.
    after_link: String,
}

/// What a page shows around the document: its theme's look, the title block and history
/// ([`Front`]), and the theme part's texts: header, footer and text slots.
pub(crate) struct PageParts<'a> {
    pub look: &'a Look,
    pub front: Front,
    pub texts: ThemeTexts,
    /// The profile's logo as an `<img>` element, shown in the title block and the top bar.
    pub logo: Option<String>,
}

impl<'a> Writer<'a> {
    /// A writer for `input`, read with the variant `package`, whose diagrams `renderer`
    /// draws in one call (MER-01, MER-02); `words` are the page's own words.
    pub(crate) fn new(
        input: &'a ThemeInput,
        package: &ProfilePackage,
        base_dir: &'a Path,
        words: &Words,
        renderer: &dyn DiagramRenderer,
    ) -> Result<Self, Error> {
        let headings: Vec<Heading> = input
            .headings()
            .into_iter()
            .map(|heading| Heading {
                slug: heading.slug.to_owned(),
                text: heading.text,
            })
            .collect();
        let drawn = match input.mermaid {
            true => draw_diagrams(&input.blocks, renderer, package)?,
            false => Output {
                value: HashMap::new(),
                warnings: Vec::new(),
            },
        };
        let face = Face {
            role: Role::Text,
            weight: REGULAR,
            italic: false,
        };
        Ok(Self {
            base_dir,
            input,
            words: words.clone(),
            first_heading: headings.first().map(|heading| heading.text.clone()),
            sidebar_toc: false,
            sidenotes: false,
            beside: BTreeSet::new(),
            in_table: false,
            capitals: false,
            link_open: None,
            link_tags: Vec::new(),
            after_link: String::new(),
            headings,
            headings_seen: 0,
            toc: Vec::new(),
            diagrams: drawn.value,
            diagrams_seen: 0,
            images: HashMap::new(),
            footnotes: Vec::new(),
            note: 0,
            face,
            highlighted: false,
            warnings: drawn.warnings,
            chars: BTreeMap::from([(face, PAGE_CHARS.chars().collect())]),
        })
    }

    /// The page body in the theme's skeleton: the top bar and sidebar of a theme that
    /// has them, the title block (a band with a cover), the revision history, the table
    /// of contents, the document and its notes, and the theme part's header and footer
    /// texts. Reading the document put a TOC first for `toc: true` ([`ThemeInput`]); the
    /// theme's `toc: { show }` adds one or leaves them all out. The TOC lists each heading
    /// where it shows: a footnote's after the body.
    pub(crate) fn page_body(&mut self, input: &ThemeInput, page: &PageParts) -> String {
        let look = page.look;
        let manifest = look.manifest;
        let front = &page.front;
        let mut classes = format!("fw-doc fw-theme-{}", manifest.id);
        if look.cover {
            classes.push_str(" fw-cover");
        }
        let mut out = format!("<div class=\"{classes}\"");
        if front.draft {
            let word = self.words.text(Word::Draft);
            out.push_str(&format!(" data-watermark=\"{}\"", self.text(&word)));
        }
        out.push_str(">\n");
        let toc_shown = look.toc_show == TocShow::Always
            || look.toc_show == TocShow::Auto && has_toc(&input.blocks);
        if manifest.sidebar {
            self.top_bar(&mut out, front, page.logo.as_deref());
        }
        if look.cover {
            out.push_str("<div class=\"fw-band\">");
            self.title_block(&mut out, front, &page.texts, page.logo.as_deref());
            out.push_str("</div>\n");
        }
        out.push_str("<div class=\"fw-layout\">\n");
        if manifest.sidebar && toc_shown {
            out.push_str(&format!("<aside class=\"fw-sidebar\">{TOC_MARK}</aside>\n"));
        }
        out.push_str("<div class=\"fw-page\">\n");
        if let Some(header) = &page.texts.header {
            let header = self.text(header);
            out.push_str(&format!("<p class=\"fw-header\">{header}</p>\n"));
        }
        if !look.cover {
            self.title_block(&mut out, front, &page.texts, page.logo.as_deref());
        }
        self.history(&mut out, front);
        if !manifest.sidebar && look.toc_show == TocShow::Always && !has_toc(&input.blocks) {
            out.push_str(TOC_MARK);
        }
        let numbered = if look.numbering { " fw-numbered" } else { "" };
        out.push_str(&format!("<main class=\"fw-body{numbered}\">\n"));
        self.sidebar_toc = manifest.sidebar;
        self.sidenotes = manifest.sidenotes;
        self.blocks(&mut out, &input.blocks);
        self.slot(&mut out, "fw-closing", &page.texts.closing);
        self.endnotes(&mut out);
        out.push_str("</main>\n");
        if let Some(footer) = &page.texts.footer {
            let footer = self.text(footer);
            out.push_str(&format!("<footer class=\"fw-footer\">{footer}</footer>\n"));
        }
        out.push_str("</div>\n</div>\n</div>\n");
        let toc = match toc_shown {
            true => self.toc_html(look.toc_depth, manifest.sidebar),
            false => String::new(),
        };
        out.replace(TOC_MARK, &toc)
    }

    /// The top bar of a docs page: the logo, the organization, the title and the version.
    fn top_bar(&mut self, out: &mut String, front: &Front, logo: Option<&str>) {
        out.push_str("<header class=\"fw-topbar\">");
        out.push_str(logo.unwrap_or_default());
        for (class, text) in [
            ("fw-site", front.organization.as_deref()),
            ("fw-doc-title", front.title.as_deref()),
            ("fw-version", front.version.as_deref()),
        ] {
            let shown = self.in_face(Role::Text, SEMIBOLD, false, |w| {
                w.text(text.unwrap_or_default())
            });
            out.push_str(&format!("<span class=\"{class}\">{shown}</span>"));
        }
        out.push_str("</header>\n");
    }

    /// The title block: the notice, the logo, the kind and organization above the title,
    /// the title and subtitle, the rows of the title block with their labels, the
    /// abstract and the cover note; nothing when the document has none of them.
    fn title_block(
        &mut self,
        out: &mut String,
        front: &Front,
        texts: &ThemeTexts,
        logo: Option<&str>,
    ) {
        let kicker = front.kind.is_some() || front.organization.is_some();
        if !kicker
            && logo.is_none()
            && front.title.is_none()
            && front.info.is_empty()
            && front.summary.is_empty()
            && texts.notice.is_empty()
            && texts.cover_note.is_empty()
        {
            return;
        }
        out.push_str("<header class=\"fw-title\">");
        if !texts.notice.is_empty() {
            // Its CSS shows it in capitals: their glyphs travel too.
            self.capitals = true;
            let notice = self.in_face(Role::Text, SEMIBOLD, false, |w| w.inlines(&texts.notice));
            self.capitals = false;
            out.push_str(&format!("<p class=\"fw-notice\">{notice}</p>"));
        }
        out.push_str(logo.unwrap_or_default());
        if kicker {
            out.push_str("<p class=\"fw-kicker\">");
            for (class, text) in [
                ("fw-org", front.organization.as_deref()),
                ("fw-kind", front.kind.as_deref()),
            ] {
                if let Some(text) = text {
                    let shown = self.in_face(Role::Headings, BOLD, false, |w| w.text(text));
                    out.push_str(&format!("<span class=\"{class}\">{shown}</span>"));
                }
            }
            out.push_str("</p>");
        }
        if let Some(title) = &front.title {
            let title = self.in_face(Role::Headings, BOLD, false, |w| w.text(title));
            out.push_str(&format!("<h1 class=\"title\">{title}</h1>"));
        }
        if let Some(subtitle) = &front.subtitle {
            let subtitle = self.text(subtitle);
            out.push_str(&format!("<p class=\"subtitle\">{subtitle}</p>"));
        }
        if !front.info.is_empty() {
            out.push_str("<dl class=\"fw-info\">");
            for row in &front.info {
                let label = self.in_face(Role::Text, SEMIBOLD, false, |w| w.text(&row.label));
                let value = self.text(&row.value);
                let class = row
                    .key
                    .as_deref()
                    .map(|key| format!(" class=\"fw-row-{}\"", escape(key)))
                    .unwrap_or_default();
                out.push_str(&format!(
                    "<div{class}><dt>{label}</dt><dd>{value}</dd></div>"
                ));
            }
            out.push_str("</dl>");
        }
        if !front.summary.is_empty() {
            let word = self.words.text(Word::Abstract);
            let title = self.in_face(Role::Text, BOLD, false, |w| w.text(&word));
            out.push_str(&format!(
                "<div class=\"fw-abstract\"><p class=\"fw-abstract-title\">{title}</p>"
            ));
            for paragraph in &front.summary {
                let paragraph = self.text(paragraph);
                out.push_str(&format!("<p>{paragraph}</p>"));
            }
            out.push_str("</div>");
        }
        self.slot(out, "fw-cover-note", &texts.cover_note);
        out.push_str("</header>\n");
    }

    /// A theme text slot as a `div` of class `class`, one `p` per paragraph; nothing
    /// for an empty one.
    fn slot(&mut self, out: &mut String, class: &str, paragraphs: &[Vec<Inline>]) {
        if paragraphs.is_empty() {
            return;
        }
        out.push_str(&format!("<div class=\"{class}\">"));
        for paragraph in paragraphs {
            let html = self.inlines(paragraph);
            out.push_str(&format!("<p>{html}</p>"));
        }
        out.push_str("</div>\n");
    }

    /// The revision history, as a table under its title; nothing without one.
    fn history(&mut self, out: &mut String, front: &Front) {
        if front.history.is_empty() {
            return;
        }
        let words = self.words.clone();
        let title = self.in_face(Role::Headings, BOLD, false, |w| {
            w.text(&words.text(Word::History))
        });
        out.push_str(&format!(
            "<section class=\"fw-history\"><p class=\"fw-section-title\">{title}</p><div class=\"table-wrap\"><table>\n<thead><tr>"
        ));
        for word in [Word::Version, Word::Date, Word::Author, Word::Changes] {
            let cell = self.in_face(Role::Text, SEMIBOLD, false, |w| w.text(&words.text(word)));
            out.push_str(&format!("<th>{cell}</th>"));
        }
        out.push_str("</tr></thead>\n<tbody>\n");
        for row in &front.history {
            out.push_str("<tr>");
            for cell in row {
                let cell = self.text(cell);
                out.push_str(&format!("<td>{cell}</td>"));
            }
            out.push_str("</tr>\n");
        }
        out.push_str("</tbody></table></div></section>\n");
    }

    /// The table of contents: a `nav` listing the headings down to `depth`, in the
    /// order they show; titled "On this page" in a `sidebar`.
    fn toc_html(&mut self, depth: u8, sidebar: bool) -> String {
        let word = if sidebar {
            Word::OnThisPage
        } else {
            Word::Contents
        };
        let title = self.words.text(word);
        let shown = self.in_face(Role::Text, SEMIBOLD, false, |w| w.text(&title));
        let mut html = format!(
            "<nav class=\"fw-toc\" aria-label=\"{}\"><p class=\"fw-toc-title\">{shown}</p>",
            escape(&title)
        );
        let mut entries: Vec<(usize, u8, String, String)> = self
            .toc
            .iter()
            .filter(|entry| entry.level <= depth)
            .map(|entry| {
                (
                    entry.note,
                    entry.level,
                    entry.slug.clone(),
                    entry.text.clone(),
                )
            })
            .collect();
        // Stable: the body's headings, then each footnote's, each in written order.
        entries.sort_by_key(|entry| entry.0);
        // The levels still open, innermost last.
        let mut open: Vec<u8> = Vec::new();
        for (_, level, slug, text) in entries {
            while open.last().is_some_and(|&top| top > level) {
                html.push_str("</li></ol>");
                open.pop();
            }
            if open.last() == Some(&level) {
                html.push_str("</li>");
            } else {
                html.push_str("<ol>");
                open.push(level);
            }
            let text = self.text(&text);
            html.push_str(&format!("<li><a href=\"#{}\">{text}</a>", escape(&slug)));
        }
        for _ in open {
            html.push_str("</li></ol>");
        }
        html.push_str("</nav>\n");
        html
    }

    fn blocks(&mut self, out: &mut String, blocks: &[Block]) {
        for block in blocks {
            self.block(out, block);
        }
    }

    fn block(&mut self, out: &mut String, block: &Block) {
        match block {
            Block::Heading { level, content } => self.heading(out, *level, content),
            Block::Paragraph(content) => self.paragraph(out, content),
            Block::CodeBlock { language, code } => match self.diagrams.get(code) {
                Some(Diagram::Drawn {
                    svg, alt, title, ..
                }) if language.as_deref() == Some(MERMAID) => {
                    let (svg, alt, title) = (svg.clone(), alt.clone(), title.clone());
                    self.diagram(out, &svg, &alt, title.as_deref());
                }
                // A refused diagram stays code; drawing it warned (MER-02).
                _ => self.code_block(out, language.as_deref(), code),
            },
            Block::List(list) => self.list(out, list),
            Block::Quote(content) => {
                out.push_str("<blockquote>\n");
                self.blocks(out, content);
                out.push_str("</blockquote>\n");
            }
            Block::Alert { kind, content } => self.alert(out, *kind, content),
            Block::Table(_) => {
                self.grid(out, block);
            }
            Block::ThematicBreak => out.push_str("<hr>\n"),
            Block::PageBreak => out.push_str("<div class=\"page-break\"></div>\n"),
            // A theme with a sidebar shows its contents there.
            Block::Toc if self.sidebar_toc => {}
            Block::Toc => out.push_str(TOC_MARK),
            Block::Comment(text) => {
                let comment = self.comment(text);
                out.push_str(&comment);
                out.push('\n');
            }
            Block::Html(html) => {
                if !self.grid(out, block) {
                    self.warn(message::htm_01_block());
                    for line in html_lines(html) {
                        out.push_str(&format!("<p>{}</p>\n", self.text(&line)));
                    }
                }
            }
            // A refused formula stays code; reading the document warned (MTH-02).
            Block::Math(latex) => match mathml_formula(latex, true) {
                Some(mathml) => {
                    self.record_math(&mathml);
                    out.push_str(&mathml);
                    out.push('\n');
                }
                None => self.code_block(out, Some("latex"), latex),
            },
        }
    }

    /// A heading with its slug as `id`, listed in the table of contents (LNK-01). Its
    /// number is taken before its content, which may hold footnotes with headings, as
    /// [`ThemeInput::headings`] counts them.
    fn heading(&mut self, out: &mut String, level: u8, content: &[Inline]) {
        let level = level.clamp(1, 6);
        let heading = self.headings.get(self.headings_seen);
        self.headings_seen += 1;
        let id = match heading {
            Some(heading) => {
                self.toc.push(TocEntry {
                    note: self.note,
                    level,
                    slug: heading.slug.clone(),
                    text: heading.text.clone(),
                });
                format!(" id=\"{}\"", escape(&heading.slug))
            }
            None => String::new(),
        };
        let content = self.in_face(Role::Headings, SEMIBOLD, false, |w| w.inlines(content));
        out.push_str(&format!("<h{level}{id}>{content}</h{level}>\n"));
    }

    /// A paragraph, or a figure when it holds one picture alone, its alt text as its
    /// caption, which the theme shows or not.
    fn paragraph(&mut self, out: &mut String, content: &[Inline]) {
        let html = self.inlines(content);
        if let [Inline::Image { alt, .. }] = content
            && html.starts_with("<img")
        {
            let caption = match alt.trim().is_empty() {
                true => String::new(),
                false => {
                    let label = self.words.text(Word::Figure);
                    format!(
                        "<figcaption data-label=\"{}\">{}</figcaption>",
                        self.text(&label),
                        self.text(alt)
                    )
                }
            };
            out.push_str(&format!(
                "<figure class=\"picture\">{html}{caption}</figure>\n"
            ));
        } else {
            out.push_str(&format!("<p>{html}</p>\n"));
        }
    }

    /// A code block highlighted with classes; its language as `data-lang` (COD-04).
    fn code_block(&mut self, out: &mut String, language: Option<&str>, code: &str) {
        self.record(Role::Code, REGULAR, false, code);
        let html = code::highlight(code, language);
        self.highlighted |= html.contains("class=\"hl-");
        let lang = language
            .map(|language| format!(" data-lang=\"{}\"", escape(language)))
            .unwrap_or_default();
        out.push_str(&format!(
            "<pre class=\"code\"{lang}><code>{html}</code></pre>\n"
        ));
    }

    /// A drawn Mermaid diagram, its SVG inline (MER-01).
    fn diagram(&mut self, out: &mut String, svg: &[u8], alt: &str, title: Option<&str>) {
        self.diagrams_seen += 1;
        let title = title
            .map(|title| format!(" title=\"{}\"", escape(title)))
            .unwrap_or_default();
        out.push_str(&format!(
            "<figure class=\"diagram\" role=\"img\" aria-label=\"{}\"{title}>{}</figure>\n",
            escape(alt),
            inline_svg(&String::from_utf8_lossy(svg), self.diagrams_seen)
        ));
    }

    /// A list. Only a list of tasks alone loses its bullets: in a mixed list, the plain
    /// items keep theirs and each task shows its box in their place (LST-06).
    fn list(&mut self, out: &mut String, list: &List) {
        let tasks = list.items.iter().all(|item| item.task.is_some());
        let class = if tasks { " class=\"task-list\"" } else { "" };
        let (open, close) = match list.kind {
            ListKind::Bullet => (format!("<ul{class}>"), "</ul>"),
            ListKind::Ordered { start: 1 } => (format!("<ol{class}>"), "</ol>"),
            ListKind::Ordered { start } => (format!("<ol{class} start=\"{start}\">"), "</ol>"),
        };
        out.push_str(&open);
        out.push('\n');
        for item in &list.items {
            let (class, checkbox) = match item.task {
                Some(true) => (
                    " class=\"task\"",
                    "<input type=\"checkbox\" checked disabled> ",
                ),
                Some(false) => (" class=\"task\"", "<input type=\"checkbox\" disabled> "),
                None => ("", ""),
            };
            out.push_str(&format!("<li{class}>"));
            match item.content.as_slice() {
                // A picture alone in the first paragraph is a figure, as in any other.
                [Block::Paragraph(first), ..]
                    if item.task.is_none()
                        && matches!(first.as_slice(), [Inline::Image { .. }]) =>
                {
                    out.push('\n');
                    self.blocks(out, &item.content);
                }
                // An item of one paragraph is written without it, as a tight list.
                [Block::Paragraph(content)] => {
                    out.push_str(checkbox);
                    out.push_str(&self.inlines(content));
                }
                // The box stays on the line of the item's first paragraph.
                [Block::Paragraph(content), rest @ ..] => {
                    out.push_str(&format!("\n<p>{checkbox}{}</p>\n", self.inlines(content)));
                    self.blocks(out, rest);
                }
                content => {
                    out.push_str(checkbox);
                    out.push('\n');
                    self.blocks(out, content);
                }
            }
            out.push_str("</li>\n");
        }
        out.push_str(close);
        out.push('\n');
    }

    /// A GitHub alert: a `div` with its kind as a class and a title (QUO-03).
    fn alert(&mut self, out: &mut String, kind: AlertKind, content: &[Block]) {
        let title = self.words.text(Word::Alert(kind));
        let title = self.in_face(Role::Text, SEMIBOLD, false, |w| w.text(&title));
        out.push_str(&format!(
            "<div class=\"alert alert-{}\" role=\"note\"><p class=\"alert-title\">{title}</p>\n",
            look::alert_name(kind)
        ));
        self.blocks(out, content);
        out.push_str("</div>\n");
    }

    /// The table `block` holds, rebuilt from the model, never from raw HTML: header rows in
    /// `thead`, spans and alignment kept (TBL-05, TBL-09). False when it holds none.
    fn grid(&mut self, out: &mut String, block: &Block) -> bool {
        let Some(grid) = table_grid(block) else {
            return false;
        };
        self.warnings.extend(grid.warnings);
        self.table(out, &grid.value);
        true
    }

    fn table(&mut self, out: &mut String, table: &TableGrid) {
        let outer = std::mem::replace(&mut self.in_table, true);
        self.table_rows(out, table);
        self.in_table = outer;
    }

    fn table_rows(&mut self, out: &mut String, table: &TableGrid) {
        out.push_str("<div class=\"table-wrap\"><table>\n");
        for (index, row) in table.rows.iter().enumerate() {
            let header = index < table.header_rows;
            if index == 0 && header {
                out.push_str("<thead>\n");
            }
            if index == table.header_rows {
                out.push_str("<tbody>\n");
            }
            let tag = if header { "th" } else { "td" };
            out.push_str("<tr>");
            for cell in row {
                let mut attributes = String::new();
                if cell.rows > 1 {
                    attributes.push_str(&format!(" rowspan=\"{}\"", cell.rows));
                }
                if cell.columns > 1 {
                    attributes.push_str(&format!(" colspan=\"{}\"", cell.columns));
                }
                let align = match cell.align {
                    Alignment::Left => Some("left"),
                    Alignment::Center => Some("center"),
                    Alignment::Right => Some("right"),
                    Alignment::None => None,
                };
                if let Some(align) = align {
                    attributes.push_str(&format!(" style=\"text-align:{align}\""));
                }
                let content = match header {
                    true => self.in_face(Role::Text, SEMIBOLD, false, |w| w.inlines(&cell.content)),
                    false => self.inlines(&cell.content),
                };
                out.push_str(&format!("<{tag}{attributes}>{content}</{tag}>"));
            }
            out.push_str("</tr>\n");
            if index + 1 == table.header_rows {
                out.push_str("</thead>\n");
            }
        }
        if table.rows.len() > table.header_rows {
            out.push_str("</tbody>\n");
        }
        out.push_str("</table></div>\n");
    }

    fn inlines(&mut self, inlines: &[Inline]) -> String {
        let mut out = String::new();
        for inline in inlines {
            self.inline(&mut out, inline);
        }
        out
    }

    fn inline(&mut self, out: &mut String, inline: &Inline) {
        let mut wrap = |writer: &mut Self, tag: &'static str, content: &[Inline]| {
            let content = writer.in_tag(tag, |w| w.inlines(content));
            out.push_str(&format!("<{tag}>{content}</{tag}>"));
        };
        let face = self.face;
        match inline {
            Inline::Text(text) => {
                let text = self.text(text);
                out.push_str(&text);
            }
            Inline::Emphasis(content) => {
                let html = self.in_tag("em", |w| {
                    w.in_face(face.role, face.weight, true, |w| w.inlines(content))
                });
                out.push_str(&format!("<em>{html}</em>"));
            }
            Inline::Strong(content) => {
                let html = self.in_tag("strong", |w| {
                    w.in_face(face.role, BOLD, face.italic, |w| w.inlines(content))
                });
                out.push_str(&format!("<strong>{html}</strong>"));
            }
            Inline::Strikethrough(content) => wrap(self, "del", content),
            Inline::Underline(content) => wrap(self, "u", content),
            Inline::Subscript(content) => wrap(self, "sub", content),
            Inline::Superscript(content) => wrap(self, "sup", content),
            Inline::Code(code) => {
                self.record(Role::Code, REGULAR, false, code);
                out.push_str(&format!("<code>{}</code>", escape(code)));
            }
            Inline::Link {
                url,
                title,
                content,
            } => self.link(out, url, title.as_deref(), content),
            Inline::Image { src, alt, title } => self.image(out, src, alt, title.as_deref()),
            Inline::Footnote(content) => {
                let reference = self.footnote_reference(content);
                // In a link, the reference and its own link come right after it.
                match self.link_open {
                    Some(_) => self.after_link.push_str(&reference),
                    None => out.push_str(&reference),
                }
            }
            Inline::LineBreak => out.push_str("<br>"),
            Inline::Comment(text) => {
                let comment = self.comment(text);
                out.push_str(&comment);
            }
            Inline::Math(latex) => match mathml_formula(latex, false) {
                Some(mathml) => {
                    self.record_math(&mathml);
                    out.push_str(&mathml);
                }
                None => {
                    self.record(Role::Code, REGULAR, false, latex);
                    out.push_str(&format!("<code class=\"math\">{}</code>", escape(latex)));
                }
            },
        }
    }

    /// Runs `write` inside the inline element `tag`, which a link inside it closes and
    /// opens again around itself.
    fn in_tag(&mut self, tag: &'static str, write: impl FnOnce(&mut Self) -> String) -> String {
        self.link_tags.push(tag);
        let html = write(self);
        self.link_tags.pop();
        html
    }

    /// A link. One inside another closes the outer link, and the inline elements open
    /// in it, and opens them again after itself: an `<a>` holds no other link (HTML5),
    /// and both keep their address. The footnote references in a link follow it.
    fn link(&mut self, out: &mut String, url: &str, title: Option<&str>, content: &[Inline]) {
        let Some(href) = self.href(url) else {
            let content = self.inlines(content);
            out.push_str(&content);
            return;
        };
        let title = title
            .map(|title| format!(" title=\"{}\"", escape(title)))
            .unwrap_or_default();
        let open = format!("<a href=\"{href}\"{title}>");
        let outer = (
            self.link_open.replace(open.clone()),
            std::mem::take(&mut self.link_tags),
        );
        let content = self.inlines(content);
        (self.link_open, self.link_tags) = outer;
        let mut link = format!("{open}{content}</a>");
        if content.contains("</a>") {
            // Closing and opening it again around inner links can leave empty pieces.
            static EMPTY: LazyLock<Regex> = LazyLock::new(|| {
                Regex::new(
                    r"(<a\b[^>]*>)(?:<(?:em|strong|del|u|sub|sup)>)*(?:</(?:em|strong|del|u|sub|sup)>)*</a>",
                )
                .expect("valid regex")
            });
            let piece = |found: &regex::Captures| match &found[1] == open.as_str() {
                true => String::new(),
                false => found[0].to_owned(),
            };
            link = EMPTY.replace_all(&link, piece).into_owned();
        }
        match &self.link_open {
            Some(outer) => {
                let close: String = self
                    .link_tags
                    .iter()
                    .rev()
                    .map(|t| format!("</{t}>"))
                    .collect();
                let reopen: String = self.link_tags.iter().map(|t| format!("<{t}>")).collect();
                out.push_str(&format!("{close}</a>{reopen}{link}{close}{outer}{reopen}"));
            }
            None => {
                out.push_str(&link);
                out.push_str(&std::mem::take(&mut self.after_link));
            }
        }
    }

    /// The reference of a footnote: a sidenote beside it when the theme has them and the
    /// note fits, else a link to the endnote.
    fn footnote_reference(&mut self, content: &[Block]) -> String {
        let n = self.footnote(content);
        if !(self.sidenotes && !self.in_table && sidenote_fits(content)) {
            return format!(
                "<sup class=\"fn-ref\"><a href=\"#fn:{n}\" id=\"fnref:{n}\" role=\"doc-noteref\">{n}</a></sup>"
            );
        }
        let html = std::mem::take(&mut self.footnotes[n - 1]);
        self.beside.insert(n);
        let html = html.trim().replace("</p>\n<p>", "<br>").replace('\n', " ");
        let html = html.trim_start_matches("<p>").trim_end_matches("</p>");
        format!(
            "<sup class=\"sidenote-ref\" id=\"fnref:{n}\">{n}</sup><span class=\"sidenote\" role=\"note\"><sup>{n}</sup> {html}</span>"
        )
    }

    /// Writes a footnote's content at its reference, in the body text's face, out of the
    /// table, capitals and link around the reference, and gives its number. A footnote
    /// inside it gets the next number.
    fn footnote(&mut self, content: &[Block]) -> usize {
        self.footnotes.push(String::new());
        let n = self.footnotes.len();
        let face = Face {
            role: Role::Text,
            weight: REGULAR,
            italic: false,
        };
        let outer = (
            std::mem::replace(&mut self.note, n),
            std::mem::replace(&mut self.face, face),
            std::mem::take(&mut self.in_table),
            std::mem::take(&mut self.capitals),
            std::mem::take(&mut self.link_open),
            std::mem::take(&mut self.link_tags),
            std::mem::take(&mut self.after_link),
        );
        let mut note = String::new();
        self.blocks(&mut note, content);
        (
            self.note,
            self.face,
            self.in_table,
            self.capitals,
            self.link_open,
            self.link_tags,
            self.after_link,
        ) = outer;
        self.footnotes[n - 1] = note;
        n
    }

    /// A picture as a `data:` URI. A remote one is not fetched: its alt text links to it,
    /// or shows in the link it sits in (SMP-02). One that cannot be loaded leaves its alt
    /// text, with the loader's warning.
    fn image(&mut self, out: &mut String, src: &str, alt: &str, title: Option<&str>) {
        if is_remote(src) {
            self.warn(message::smp_02_remote_image(src));
            let text = self.text(if alt.is_empty() { src } else { alt });
            match self.href(src).filter(|_| self.link_open.is_none()) {
                Some(href) => out.push_str(&format!(
                    "<a class=\"remote-image\" href=\"{href}\">{text}</a>"
                )),
                None => out.push_str(&text),
            }
            return;
        }
        let Some(picture) = self.page_image(src) else {
            let text = self.text(alt);
            out.push_str(&text);
            return;
        };
        let title = title
            .map(|title| format!(" title=\"{}\"", escape(title)))
            .unwrap_or_default();
        out.push_str(&format!(
            "<img src=\"{}\" alt=\"{}\"{title} width=\"{}\" height=\"{}\">",
            picture.uri,
            escape(alt),
            picture.width.round(),
            picture.height.round()
        ));
    }

    /// The local picture `src`, loaded and encoded on its first use, with the loader's
    /// warnings.
    fn page_image(&mut self, src: &str) -> Option<PageImage> {
        if let Some(image) = self.images.get(src) {
            return image.clone();
        }
        let loaded = load_picture(src, self.base_dir);
        self.warnings.extend(loaded.warnings);
        let image = loaded.value.map(|picture| {
            let media_type = match picture.ext {
                "svg" => "image/svg+xml",
                "jpeg" => "image/jpeg",
                "gif" => "image/gif",
                _ => "image/png",
            };
            let data = base64::engine::general_purpose::STANDARD.encode(&picture.data);
            PageImage {
                uri: format!("data:{media_type};base64,{data}"),
                width: picture.width,
                height: picture.height,
            }
        });
        self.images.insert(src.to_owned(), image.clone());
        image
    }

    /// The escaped `href` of a link, `None` for a scheme that could run code (SMP-11). A
    /// `#slug` that names no heading is kept, with a warning (LNK-01).
    fn href(&mut self, url: &str) -> Option<String> {
        if let Some(slug) = url.strip_prefix('#')
            && self.input.heading_of(slug).is_none()
        {
            self.warn(message::lnk_01_no_heading(url));
        }
        match unsafe_scheme(url) {
            Some(scheme) => {
                self.warn(message::smp_11_unsafe_link(scheme));
                None
            }
            None => Some(escape(url)),
        }
    }

    /// An HTML comment that keeps its text (SMP-01). Text that would end the comment
    /// early is spaced out, with an HTM-02 warning.
    fn comment(&mut self, text: &str) -> String {
        let safe = comment_text(text);
        if safe != text {
            self.warn(message::htm_02_comment(text.trim()));
        }
        format!("<!--{safe}-->")
    }

    /// The endnotes: each footnote, written at its reference, with a link back to it.
    fn endnotes(&mut self, out: &mut String) {
        if self.footnotes.len() == self.beside.len() {
            return;
        }
        let label = escape(&self.words.text(Word::Footnotes));
        let back = escape(&self.words.text(Word::BackToText));
        out.push_str(&format!(
            "<section class=\"footnotes\" role=\"doc-endnotes\" aria-label=\"{label}\"><ol>\n"
        ));
        for (index, note) in self.footnotes.iter().enumerate() {
            let n = index + 1;
            if self.beside.contains(&n) {
                continue;
            }
            let backlink = format!(
                " <a href=\"#fnref:{n}\" role=\"doc-backlink\" aria-label=\"{back}\">↩</a>"
            );
            let note = match note.trim_end().strip_suffix("</p>") {
                Some(before) => format!("{before}{backlink}</p>\n"),
                None => format!("{note}{backlink}"),
            };
            out.push_str(&format!("<li id=\"fn:{n}\" value=\"{n}\">{note}</li>\n"));
        }
        out.push_str("</ol></section>\n");
    }

    /// Runs `write` with the text set in a face, then comes back to the current one.
    fn in_face<T>(
        &mut self,
        role: Role,
        weight: u16,
        italic: bool,
        write: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let outer = self.face;
        self.face = Face {
            role,
            weight,
            italic,
        };
        let written = write(self);
        self.face = outer;
        written
    }

    /// Escapes text shown in the current face, and records its characters.
    fn text(&mut self, text: &str) -> String {
        let face = self.face;
        self.record(face.role, face.weight, face.italic, text);
        escape(text)
    }

    /// Records the characters `text` shows in a face.
    fn record(&mut self, role: Role, weight: u16, italic: bool, text: &str) {
        let face = Face {
            role,
            weight,
            italic,
        };
        let chars = self.chars.entry(face).or_default();
        chars.extend(text.chars());
        if self.capitals {
            chars.extend(text.to_uppercase().chars());
        }
    }

    /// Records the characters a formula's MathML shows: its text, its references decoded,
    /// and the radical sign a root draws from the font.
    fn record_math(&mut self, mathml: &str) {
        let mut shown = String::new();
        if mathml.contains("<msqrt") || mathml.contains("<mroot") {
            shown.push('√');
        }
        let mut in_tag = false;
        let mut reference: Option<String> = None;
        for c in mathml.chars() {
            match (c, &mut reference) {
                ('<', None) => in_tag = true,
                ('>', None) => in_tag = false,
                (_, None) if in_tag => {}
                ('&', None) => reference = Some(String::new()),
                (';', Some(name)) => {
                    shown.extend(decode_reference(name));
                    reference = None;
                }
                (c, Some(name)) => name.push(c),
                (c, None) => shown.push(c),
            }
        }
        self.record(Role::Math, REGULAR, false, &shown);
    }

    fn warn(&mut self, text: Text) {
        self.warnings.push(Warning::new(text));
    }
}

/// Whether a footnote can sit beside its reference: it holds paragraphs only, which a
/// sidenote shows as lines, none of them a picture alone (a figure) and no footnote in
/// them. Any other note stays at the end.
fn sidenote_fits(content: &[Block]) -> bool {
    content.iter().all(|block| match block {
        Block::Paragraph(inlines) => {
            !matches!(inlines.as_slice(), [Inline::Image { .. }]) && !has_footnote(inlines)
        }
        _ => false,
    })
}

/// Whether `inlines` hold a footnote, also inside their formatting and links.
fn has_footnote(inlines: &[Inline]) -> bool {
    inlines.iter().any(|inline| match inline {
        Inline::Footnote(_) => true,
        Inline::Emphasis(content)
        | Inline::Strong(content)
        | Inline::Strikethrough(content)
        | Inline::Underline(content)
        | Inline::Subscript(content)
        | Inline::Superscript(content)
        | Inline::Link { content, .. } => has_footnote(content),
        _ => false,
    })
}

/// Text or an attribute value with `&`, `<`, `>`, `"` and `'` as references.
pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// The scheme of `url` when a page must not link to it (SMP-11): any scheme but the safe
/// ones, read as a browser reads it.
fn unsafe_scheme(url: &str) -> Option<String> {
    link_scheme(url).filter(|scheme| !SAFE_SCHEMES.contains(&scheme.as_str()))
}

/// The character of an XML character reference such as `#x2212` or `lt`, without `&`
/// and `;`.
fn decode_reference(name: &str) -> Option<char> {
    let number = match name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => name
            .strip_prefix('#')
            .and_then(|decimal| decimal.parse().ok()),
    };
    if let Some(number) = number {
        return char::from_u32(number);
    }
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => None,
    }
}

/// Comment text that cannot end its comment early or open another: `-->`, `--!>` and
/// `<!--` are spaced out, and a leading `>` or `->` or a trailing `<!-` gets a space.
fn comment_text(text: &str) -> String {
    let mut safe = text
        .replace("-->", "-- >")
        .replace("--!>", "--! >")
        .replace("<!--", "<! --");
    if safe.starts_with('>') || safe.starts_with("->") {
        safe.insert(0, ' ');
    }
    if safe.ends_with("<!-") || safe.ends_with('-') {
        safe.push(' ');
    }
    safe
}

/// A diagram's SVG ready to sit in the page: without its XML declaration, and with its ids
/// and their references prefixed by the diagram's number, so that two diagrams never share
/// an id, nor a diagram and a heading.
fn inline_svg(svg: &str, number: usize) -> String {
    let start = svg.find("<svg").unwrap_or(0);
    let svg = with_view_box(svg[start..].trim_end());
    let ids: HashSet<&str> = SVG_ID
        .captures_iter(&svg)
        .map(|captures| captures.get(1).expect("one group").as_str())
        .collect();
    if ids.is_empty() {
        return svg;
    }
    let scoped = SVG_ID.replace_all(&svg, |captures: &regex::Captures| {
        format!("id=\"fw-d{number}-{}\"", &captures[1])
    });
    SVG_REF
        .replace_all(&scoped, |captures: &regex::Captures| {
            let token = &captures[0][1..];
            match names_id(token, &ids) {
                true => format!("#fw-d{number}-{token}"),
                false => captures[0].to_owned(),
            }
        })
        .into_owned()
}

/// Whether the reference `token` (after its `#`) starts with one of `ids`, which must end
/// where the id's characters end.
fn names_id(token: &str, ids: &HashSet<&str>) -> bool {
    token
        .char_indices()
        .map(|(i, c)| i + c.len_utf8())
        .any(|end| {
            ids.contains(&token[..end])
                && !token[end..]
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '-')
        })
}

/// An SVG whose root gives a size but no `viewBox`, given one, so that the page can scale
/// it to the column instead of cropping it.
fn with_view_box(svg: &str) -> String {
    let root_end = svg.find('>').unwrap_or(svg.len());
    let root = &svg[..root_end];
    if root.contains("viewBox") {
        return svg.to_owned();
    }
    let size = |pattern: &Regex| {
        pattern
            .captures(root)
            .map(|captures| captures[1].to_owned())
    };
    match (size(&SVG_WIDTH), size(&SVG_HEIGHT)) {
        (Some(width), Some(height)) => format!(
            "<svg viewBox=\"0 0 {width} {height}\"{}",
            &svg["<svg".len().min(svg.len())..]
        ),
        _ => svg.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_covers_text_and_attributes() {
        assert_eq!(
            escape(r#"<a href="x">&'"#),
            "&lt;a href=&quot;x&quot;&gt;&amp;&#39;"
        );
    }

    #[test]
    fn inline_svg_scopes_every_id_and_its_references() {
        let svg = r##"<?xml version="1.0"?><svg width="10" height="5"><defs><g id="a"/><g id="a1"/><g id="a.b"/></defs><use href="#a"/><use xlink:href="#a1"/><rect fill="url(#a)" stroke="url(#a1)" style="fill:url(#a.b)"/><use href="#a-x"/><use href="#other"/></svg>"##;
        let scoped = inline_svg(svg, 2);
        assert!(
            scoped.starts_with(r#"<svg viewBox="0 0 10 5" "#),
            "{scoped}"
        );
        for expected in [
            r#"id="fw-d2-a""#,
            r#"id="fw-d2-a1""#,
            r#"id="fw-d2-a.b""#,
            r##"href="#fw-d2-a""##,
            r##"xlink:href="#fw-d2-a1""##,
            "url(#fw-d2-a)",
            "url(#fw-d2-a1)",
            "url(#fw-d2-a.b)",
            // A longer name that merely starts with an id is no reference to it.
            r##"href="#a-x""##,
            r##"href="#other""##,
        ] {
            assert!(scoped.contains(expected), "missing {expected}\n{scoped}");
        }
        assert_eq!(inline_svg("<svg/>", 1), "<svg/>");
    }

    #[test]
    fn smp_11_only_safe_schemes_are_links() {
        for url in [
            "https://acme.example",
            "mailto:a@acme.example",
            "#intro",
            "docs/a.md",
        ] {
            assert_eq!(unsafe_scheme(url), None, "{url}");
        }
        for (url, scheme) in [
            ("javascript:alert(1)", "javascript"),
            ("  JavaScript:alert(1)", "javascript"),
            ("java\tscript:alert(1)", "javascript"),
            ("data:text/html,<script>", "data"),
            ("vbscript:x", "vbscript"),
        ] {
            assert_eq!(unsafe_scheme(url).as_deref(), Some(scheme), "{url}");
        }
    }

    #[test]
    fn smp_01_comments_cannot_end_early() {
        assert_eq!(comment_text(" a --> <script> "), " a -- > <script> ");
        assert_eq!(comment_text("x--!>y<!--z"), "x--! >y<! --z");
        assert_eq!(comment_text(">a-"), " >a- ");
        assert_eq!(comment_text(" plain "), " plain ");
    }

    #[test]
    fn mer_01_diagram_ids_are_prefixed_with_their_references() {
        let svg = r##"<?xml version="1.0"?><svg id="m"><marker id="arrow"/><path marker-end="url(#arrow)"/><style>#m .a{}</style><use href="#arrow-head"/><g id="arrow-head"/></svg>"##;
        let inlined = inline_svg(svg, 2);
        assert!(inlined.starts_with("<svg id=\"fw-d2-m\">"), "{inlined}");
        assert!(inlined.contains("url(#fw-d2-arrow)"), "{inlined}");
        assert!(inlined.contains("#fw-d2-m .a"), "{inlined}");
        assert!(inlined.contains("href=\"#fw-d2-arrow-head\""), "{inlined}");
        assert!(inlined.contains("id=\"fw-d2-arrow-head\""), "{inlined}");
        assert!(
            inlined.starts_with("<svg id="),
            "a size-less root is left as is"
        );
        assert_eq!(
            with_view_box("<svg width=\"766\" height=\"98.5\"><g/></svg>"),
            "<svg viewBox=\"0 0 766 98.5\" width=\"766\" height=\"98.5\"><g/></svg>"
        );
        let boxed = "<svg viewBox=\"0 0 1 1\" width=\"5\" height=\"5\"/>";
        assert_eq!(with_view_box(boxed), boxed);
    }

    /// INL-10: a link inside a link, also under formatting, closes the outer link and
    /// the elements open in it, and opens them again after itself.
    #[test]
    fn inl_10_a_link_in_a_link_closes_and_reopens_the_outer_one() {
        let package =
            formwork_core::family::FamilyPackage::of_built_in_theme("paper".parse().unwrap(), "en")
                .resolve(None)
                .unwrap()
                .value;
        let input = formwork_docx::theme::theme_input("# X\n", &package, &[], true)
            .unwrap()
            .value;
        let theme = package.theme.clone().unwrap_or_default();
        let words = Words::of(&theme, &package, "en");
        let mut writer = Writer::new(
            &input,
            &package,
            Path::new("."),
            &words,
            &formwork_core::diagram::NoRenderer,
        )
        .unwrap();
        let text = |text: &str| Inline::Text(text.into());
        let link = |url: &str, content| Inline::Link {
            url: url.into(),
            title: None,
            content,
        };
        let nested = link(
            "https://a.example",
            vec![Inline::Strong(vec![
                text("a "),
                link("https://b.example", vec![text("b")]),
                text(" c"),
            ])],
        );
        assert_eq!(
            writer.inlines(&[nested]),
            concat!(
                "<a href=\"https://a.example\"><strong>a </strong></a>",
                "<strong><a href=\"https://b.example\">b</a></strong>",
                "<a href=\"https://a.example\"><strong> c</strong></a>"
            )
        );
        // An inner link at either end leaves no empty piece of the outer one.
        let ends = link(
            "https://a.example",
            vec![link("https://b.example", vec![text("b")]), text(" c")],
        );
        assert_eq!(
            writer.inlines(&[ends]),
            "<a href=\"https://b.example\">b</a><a href=\"https://a.example\"> c</a>"
        );
    }
}
