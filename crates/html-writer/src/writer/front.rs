//! What a page shows before the document: the top bar, the title block, the theme's text
//! slots, the revision history and the table of contents.

use formwork_docx::model::Inline;
use formwork_docx::theme::look::{Front, Role, ThemeTexts, Word};

use super::{BOLD, SEMIBOLD, Writer, escape};

impl<'a> Writer<'a> {
    /// The top bar of a docs page: the logo, the organization, the title and the version.
    pub(super) fn top_bar(&mut self, out: &mut String, front: &Front, logo: Option<&str>) {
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
    pub(super) fn title_block(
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
    pub(super) fn slot(&mut self, out: &mut String, class: &str, paragraphs: &[Vec<Inline>]) {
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
    pub(super) fn history(&mut self, out: &mut String, front: &Front) {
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
    pub(super) fn toc_html(&mut self, depth: u8, sidebar: bool) -> String {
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
}
