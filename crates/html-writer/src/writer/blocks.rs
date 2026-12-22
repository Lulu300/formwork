//! The blocks of the document: headings, paragraphs, code, diagrams, lists, alerts and
//! tables.

use formwork_core::message;
use formwork_docx::model::{AlertKind, Alignment, Block, Inline, List, ListKind};
use formwork_docx::theme::look::{Role, Word};
use formwork_docx::theme::{Diagram, TableGrid, html_lines, look, mathml_formula, table_grid};

use super::svg::inline_svg;
use super::{MERMAID, REGULAR, SEMIBOLD, TOC_MARK, TocEntry, Writer, escape};
use crate::code;

impl<'a> Writer<'a> {
    pub(super) fn blocks(&mut self, out: &mut String, blocks: &[Block]) {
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
    /// [`ThemeInput::headings`](formwork_docx::theme::ThemeInput::headings) counts them.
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
}
