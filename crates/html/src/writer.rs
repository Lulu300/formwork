//! The document model → the HTML of a page's body: semantic elements, ids from the heading
//! slugs, endnotes, and every text and attribute escaped (SPEC §12).

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::LazyLock;

use base64::Engine;
use formwork_core::diagram::DiagramRenderer;
use formwork_core::message::{self, Language, Text};
use formwork_core::theme::TocShow;
use formwork_core::{Error, Output, ProfilePackage, Warning};
use formwork_docx::model::{AlertKind, Alignment, Block, Inline, List, ListKind};
use formwork_docx::theme::{
    Diagram, TableGrid, ThemeField, ThemeInput, draw_diagrams, html_lines, is_remote, load_picture,
    mathml_formula, table_grid,
};
use regex::Regex;

use crate::look::Look;
use crate::{code, labels};

/// The language of a Mermaid fence (MER-01).
const MERMAID: &str = "mermaid";

/// Link schemes a page keeps; any other could run code (SMP-11).
const SAFE_SCHEMES: [&str; 6] = ["http", "https", "mailto", "tel", "ftp", "file"];

/// Characters the page shows beside the document's text: list numbers, the title block
/// separator and the footnote backlink.
const PAGE_CHARS: &str = " 0123456789.·↩";

/// An `id` attribute in an SVG.
static SVG_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\bid="([^"]+)""#).expect("valid regex"));

/// The characters a page shows in each font role, to subset the fonts it embeds.
#[derive(Debug, Default)]
pub(crate) struct Chars {
    /// The text and headings.
    pub text: BTreeSet<char>,
    /// Code spans and blocks.
    pub code: BTreeSet<char>,
    /// Formulas.
    pub math: BTreeSet<char>,
}

/// One heading of the table of contents.
struct TocEntry {
    level: u8,
    slug: String,
    text: String,
}

/// Writes the body of one page.
pub(crate) struct Writer<'a> {
    base_dir: &'a Path,
    /// The language of the words the page writes itself.
    language: Language,
    /// The slug of each heading block, by address (LNK-01).
    slugs: HashMap<*const Block, String>,
    toc: Vec<TocEntry>,
    /// The diagram of each Mermaid source, drawn up front (MER-01); empty when diagrams
    /// are off, and the fences stay code.
    diagrams: HashMap<String, Diagram>,
    /// Diagrams written so far, to give each one its own ids.
    diagrams_seen: usize,
    /// The content of each footnote met so far, numbered from 1.
    footnotes: Vec<Vec<Block>>,
    /// What the conversion dropped or changed.
    pub warnings: Vec<Warning>,
    /// The characters written, by font role.
    pub chars: Chars,
    /// The text of the first heading, the page title when the document has none.
    pub first_heading: Option<String>,
}

impl<'a> Writer<'a> {
    /// A writer for `input`, read with the variant `package`, whose diagrams `renderer`
    /// draws in one call (MER-01, MER-02); `lang` is the document's language.
    pub(crate) fn new(
        input: &ThemeInput,
        package: &ProfilePackage,
        base_dir: &'a Path,
        lang: &str,
        renderer: &dyn DiagramRenderer,
    ) -> Result<Self, Error> {
        let mut slugs = HashMap::new();
        let mut toc = Vec::new();
        for heading in input.headings() {
            slugs.insert(std::ptr::from_ref(heading.block), heading.slug.to_owned());
            toc.push(TocEntry {
                level: heading.level.clamp(1, 6),
                slug: heading.slug.to_owned(),
                text: heading.text,
            });
        }
        let drawn = match input.mermaid {
            true => draw_diagrams(&input.blocks, renderer, package)?,
            false => Output {
                value: HashMap::new(),
                warnings: Vec::new(),
            },
        };
        let mut chars = Chars::default();
        chars.text.extend(PAGE_CHARS.chars());
        Ok(Self {
            base_dir,
            language: labels::language(lang),
            first_heading: toc.first().map(|entry| entry.text.clone()),
            slugs,
            toc,
            diagrams: drawn.value,
            diagrams_seen: 0,
            footnotes: Vec::new(),
            warnings: drawn.warnings,
            chars,
        })
    }

    /// The page body: the title block, the table of contents, the document and its
    /// endnotes. Reading the document put a TOC first for `toc: true` ([`ThemeInput`]);
    /// the theme's `toc: { show }` adds one or leaves them all out.
    pub(crate) fn page_body(&mut self, input: &ThemeInput, look: &Look) -> String {
        let mut out = String::from("<div class=\"fw-page\">\n");
        self.title_block(&mut out, input);
        let toc = (look.toc_show != TocShow::Never).then(|| self.toc_html(look.toc_depth));
        if look.toc_show == TocShow::Always && !input.blocks.contains(&Block::Toc) {
            out.push_str(toc.as_deref().unwrap_or_default());
        }
        let numbered = if look.numbering { " fw-numbered" } else { "" };
        out.push_str(&format!("<main class=\"fw-body{numbered}\">\n"));
        let mut body = String::new();
        self.blocks(&mut body, &input.blocks, toc.as_deref());
        out.push_str(&body);
        self.endnotes(&mut out);
        out.push_str("</main>\n</div>\n");
        out
    }

    /// The title block: the title and subtitle, then the other fields' values, each
    /// with its label for assistive technology; nothing without fields.
    fn title_block(&mut self, out: &mut String, input: &ThemeInput) {
        if input.fields.is_empty() {
            return;
        }
        out.push_str("<header class=\"fw-title\">");
        if let Some(title) = input.field("title") {
            out.push_str(&format!("<h1 class=\"title\">{}</h1>", self.text(title)));
        }
        if let Some(subtitle) = input.field("subtitle") {
            out.push_str(&format!(
                "<p class=\"subtitle\">{}</p>",
                self.text(subtitle)
            ));
        }
        let meta: Vec<&ThemeField> = input
            .fields
            .iter()
            .filter(|field| field.key != "title" && field.key != "subtitle")
            .collect();
        if !meta.is_empty() {
            let lang = labels::code(self.language);
            out.push_str("<p class=\"fw-meta\">");
            for field in meta {
                let label = escape(&field.shown_label(lang));
                let text = self.text(&field.text);
                out.push_str(&format!(
                    "<span class=\"fw-field-{}\" title=\"{label}\">{text}</span>",
                    escape(&field.key)
                ));
            }
            out.push_str("</p>");
        }
        out.push_str("</header>\n");
    }

    /// The table of contents: a `nav` listing the headings down to `depth`.
    fn toc_html(&mut self, depth: u8) -> String {
        let title = labels::contents(self.language);
        let mut html = format!(
            "<nav class=\"fw-toc\" aria-label=\"{title}\"><p class=\"fw-toc-title\">{}</p>",
            self.text(title)
        );
        let entries: Vec<(u8, String, String)> = self
            .toc
            .iter()
            .filter(|entry| entry.level <= depth)
            .map(|entry| (entry.level, entry.slug.clone(), entry.text.clone()))
            .collect();
        // The levels still open, innermost last.
        let mut open: Vec<u8> = Vec::new();
        for (level, slug, text) in entries {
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

    fn blocks(&mut self, out: &mut String, blocks: &[Block], toc: Option<&str>) {
        for block in blocks {
            self.block(out, block, toc);
        }
    }

    fn block(&mut self, out: &mut String, block: &Block, toc: Option<&str>) {
        match block {
            Block::Heading { level, content } => {
                let level = (*level).clamp(1, 6);
                let id = self
                    .slugs
                    .get(&std::ptr::from_ref(block))
                    .map(|slug| format!(" id=\"{}\"", escape(slug)))
                    .unwrap_or_default();
                let content = self.inlines(content);
                out.push_str(&format!("<h{level}{id}>{content}</h{level}>\n"));
            }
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
                self.blocks(out, content, toc);
                out.push_str("</blockquote>\n");
            }
            Block::Alert { kind, content } => self.alert(out, *kind, content, toc),
            Block::Table(_) => {
                self.grid(out, block);
            }
            Block::ThematicBreak => out.push_str("<hr>\n"),
            Block::PageBreak => out.push_str("<div class=\"page-break\"></div>\n"),
            Block::Toc => out.push_str(toc.unwrap_or_default()),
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

    /// A paragraph, or a figure when it holds one picture alone.
    fn paragraph(&mut self, out: &mut String, content: &[Inline]) {
        let html = self.inlines(content);
        if matches!(content, [Inline::Image { .. }]) && html.starts_with("<img") {
            out.push_str(&format!("<figure class=\"picture\">{html}</figure>\n"));
        } else {
            out.push_str(&format!("<p>{html}</p>\n"));
        }
    }

    /// A code block highlighted with classes; its language as `data-lang` (COD-04).
    fn code_block(&mut self, out: &mut String, language: Option<&str>, code: &str) {
        self.chars.code.extend(code.chars());
        let lang = language
            .map(|language| format!(" data-lang=\"{}\"", escape(language)))
            .unwrap_or_default();
        out.push_str(&format!(
            "<pre class=\"code\"{lang}><code>{}</code></pre>\n",
            code::highlight(code, language)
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

    fn list(&mut self, out: &mut String, list: &List) {
        let tasks = list.items.iter().any(|item| item.task.is_some());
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
            out.push_str(&format!("<li{class}>{checkbox}"));
            // An item of one paragraph is written without it, as a tight list.
            match item.content.as_slice() {
                [Block::Paragraph(content)] => out.push_str(&self.inlines(content)),
                content => {
                    out.push('\n');
                    self.blocks(out, content, None);
                }
            }
            out.push_str("</li>\n");
        }
        out.push_str(close);
        out.push('\n');
    }

    /// A GitHub alert: a `div` with its kind as a class and a title (QUO-03).
    fn alert(&mut self, out: &mut String, kind: AlertKind, content: &[Block], toc: Option<&str>) {
        let name = match kind {
            AlertKind::Note => "note",
            AlertKind::Tip => "tip",
            AlertKind::Important => "important",
            AlertKind::Warning => "warning",
            AlertKind::Caution => "caution",
        };
        let title = self.text(labels::alert(kind, self.language));
        out.push_str(&format!(
            "<div class=\"alert alert-{name}\" role=\"note\"><p class=\"alert-title\">{title}</p>\n"
        ));
        self.blocks(out, content, toc);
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
                let content = self.inlines(&cell.content);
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
        let mut wrap = |writer: &mut Self, tag: &str, content: &[Inline]| {
            let content = writer.inlines(content);
            out.push_str(&format!("<{tag}>{content}</{tag}>"));
        };
        match inline {
            Inline::Text(text) => {
                let text = self.text(text);
                out.push_str(&text);
            }
            Inline::Emphasis(content) => wrap(self, "em", content),
            Inline::Strong(content) => wrap(self, "strong", content),
            Inline::Strikethrough(content) => wrap(self, "del", content),
            Inline::Underline(content) => wrap(self, "u", content),
            Inline::Subscript(content) => wrap(self, "sub", content),
            Inline::Superscript(content) => wrap(self, "sup", content),
            Inline::Code(code) => {
                self.chars.code.extend(code.chars());
                out.push_str(&format!("<code>{}</code>", escape(code)));
            }
            Inline::Link {
                url,
                title,
                content,
            } => {
                let content = self.inlines(content);
                match self.href(url) {
                    Some(href) => {
                        let title = title
                            .as_ref()
                            .map(|title| format!(" title=\"{}\"", escape(title)))
                            .unwrap_or_default();
                        out.push_str(&format!("<a href=\"{href}\"{title}>{content}</a>"));
                    }
                    None => out.push_str(&content),
                }
            }
            Inline::Image { src, alt, title } => self.image(out, src, alt, title.as_deref()),
            Inline::Footnote(content) => {
                self.footnotes.push(content.clone());
                let n = self.footnotes.len();
                out.push_str(&format!(
                    "<sup class=\"fn-ref\"><a href=\"#fn:{n}\" id=\"fnref:{n}\" role=\"doc-noteref\">{n}</a></sup>"
                ));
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
                    self.chars.code.extend(latex.chars());
                    out.push_str(&format!("<code class=\"math\">{}</code>", escape(latex)));
                }
            },
        }
    }

    /// A picture as a `data:` URI. A remote one is not fetched: its alt text links to it
    /// (SMP-02). One that cannot be loaded leaves its alt text, with the loader's warning.
    fn image(&mut self, out: &mut String, src: &str, alt: &str, title: Option<&str>) {
        if is_remote(src) {
            self.warn(message::smp_02_remote_image(src));
            let text = self.text(if alt.is_empty() { src } else { alt });
            match self.href(src) {
                Some(href) => out.push_str(&format!(
                    "<a class=\"remote-image\" href=\"{href}\">{text}</a>"
                )),
                None => out.push_str(&text),
            }
            return;
        }
        let loaded = load_picture(src, self.base_dir);
        self.warnings.extend(loaded.warnings);
        let Some(picture) = loaded.value else {
            let text = self.text(alt);
            out.push_str(&text);
            return;
        };
        let media_type = match picture.ext {
            "svg" => "image/svg+xml",
            "jpeg" => "image/jpeg",
            "gif" => "image/gif",
            _ => "image/png",
        };
        let data = base64::engine::general_purpose::STANDARD.encode(&picture.data);
        let title = title
            .map(|title| format!(" title=\"{}\"", escape(title)))
            .unwrap_or_default();
        out.push_str(&format!(
            "<img src=\"data:{media_type};base64,{data}\" alt=\"{}\"{title} width=\"{}\" height=\"{}\">",
            escape(alt),
            picture.width.round(),
            picture.height.round()
        ));
    }

    /// The escaped `href` of a link, `None` for a scheme that could run code (SMP-11).
    fn href(&mut self, url: &str) -> Option<String> {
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

    /// The endnotes: each footnote with a link back to its reference. A footnote inside a
    /// footnote gets the next number.
    fn endnotes(&mut self, out: &mut String) {
        if self.footnotes.is_empty() {
            return;
        }
        let label = labels::footnotes(self.language);
        let back = labels::back_to_text(self.language);
        out.push_str(&format!(
            "<section class=\"footnotes\" role=\"doc-endnotes\" aria-label=\"{label}\"><ol>\n"
        ));
        let mut n = 0;
        while n < self.footnotes.len() {
            let content = self.footnotes[n].clone();
            n += 1;
            let mut note = String::new();
            self.blocks(&mut note, &content, None);
            let backlink = format!(
                " <a href=\"#fnref:{n}\" role=\"doc-backlink\" aria-label=\"{back}\">↩</a>"
            );
            match note.trim_end().strip_suffix("</p>") {
                Some(before) => note = format!("{before}{backlink}</p>\n"),
                None => note.push_str(&backlink),
            }
            out.push_str(&format!("<li id=\"fn:{n}\">{note}</li>\n"));
        }
        out.push_str("</ol></section>\n");
    }

    /// Escapes text shown in the text font, and records its characters.
    fn text(&mut self, text: &str) -> String {
        self.chars.text.extend(text.chars());
        escape(text)
    }

    /// Records the characters a formula's MathML shows: its text, its references decoded,
    /// and the radical sign a root draws from the font.
    fn record_math(&mut self, mathml: &str) {
        if mathml.contains("<msqrt") || mathml.contains("<mroot") {
            self.chars.math.insert('√');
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
                    self.chars.math.extend(decode_reference(name));
                    reference = None;
                }
                (c, Some(name)) => name.push(c),
                (c, None) => {
                    self.chars.math.insert(c);
                }
            }
        }
    }

    fn warn(&mut self, text: Text) {
        self.warnings.push(Warning::new(text));
    }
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
/// ones, read as a browser reads it, without the tabs, line breaks and leading spaces it
/// ignores.
fn unsafe_scheme(url: &str) -> Option<String> {
    let cleaned: String = url
        .trim_start_matches(|c: char| c.is_ascii_control() || c == ' ')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .collect();
    let (scheme, _) = cleaned.split_once(':')?;
    let is_scheme = scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
    let scheme = scheme.to_ascii_lowercase();
    (is_scheme && !SAFE_SCHEMES.contains(&scheme.as_str())).then_some(scheme)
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
    let mut svg = with_view_box(svg[start..].trim_end());
    let ids: BTreeSet<String> = SVG_ID
        .captures_iter(&svg)
        .map(|captures| captures[1].to_owned())
        .collect();
    // The longest first, so that an id is never replaced inside a longer one.
    let mut ids: Vec<String> = ids.into_iter().collect();
    ids.sort_by_key(|id| std::cmp::Reverse(id.len()));
    for id in ids {
        let new = format!("fw-d{number}-{id}");
        svg = svg.replace(&format!("id=\"{id}\""), &format!("id=\"{new}\""));
        // A reference ends where the id's characters end.
        let reference =
            Regex::new(&format!(r"#{}([^\w-]|$)", regex::escape(&id))).expect("valid regex");
        svg = reference
            .replace_all(&svg, format!("#{new}${{1}}").as_str())
            .into_owned();
    }
    svg
}

/// An SVG whose root gives a size but no `viewBox`, given one, so that the page can scale
/// it to the column instead of cropping it.
fn with_view_box(svg: &str) -> String {
    let root_end = svg.find('>').unwrap_or(svg.len());
    let root = &svg[..root_end];
    if root.contains("viewBox") {
        return svg.to_owned();
    }
    let size = |name: &str| {
        let pattern = Regex::new(&format!(r#"\s{name}="([0-9.]+)(px)?""#)).expect("valid regex");
        pattern
            .captures(root)
            .map(|captures| captures[1].to_owned())
    };
    match (size("width"), size("height")) {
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
}
