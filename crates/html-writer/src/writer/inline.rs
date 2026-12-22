//! The inline content of a page: text runs' elements, links, footnotes and endnotes,
//! pictures and comments.

use std::sync::LazyLock;

use base64::Engine;
use formwork_core::message;
use formwork_docx::link_scheme;
use formwork_docx::model::{Block, Inline};
use formwork_docx::theme::look::{Role, Word};
use formwork_docx::theme::{is_remote, load_picture, mathml_formula};
use regex::Regex;

use super::{BOLD, Face, PageImage, REGULAR, SAFE_SCHEMES, Writer, escape};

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
    inlines
        .iter()
        .any(|inline| matches!(inline, Inline::Footnote(_)) || has_footnote(inline.children()))
}

/// The scheme of `url` when a page must not link to it (SMP-11): any scheme but the safe
/// ones, read as a browser reads it.
pub(super) fn unsafe_scheme(url: &str) -> Option<String> {
    link_scheme(url).filter(|scheme| !SAFE_SCHEMES.contains(&scheme.as_str()))
}

/// Comment text that cannot end its comment early or open another: `-->`, `--!>` and
/// `<!--` are spaced out, and a leading `>` or `->` or a trailing `<!-` gets a space.
pub(super) fn comment_text(text: &str) -> String {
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

impl<'a> Writer<'a> {
    pub(super) fn inlines(&mut self, inlines: &[Inline]) -> String {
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
    pub(super) fn comment(&mut self, text: &str) -> String {
        let safe = comment_text(text);
        if safe != text {
            self.warn(message::htm_02_comment(text.trim()));
        }
        format!("<!--{safe}-->")
    }

    /// The endnotes: each footnote, written at its reference, with a link back to it.
    pub(super) fn endnotes(&mut self, out: &mut String) {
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
}
