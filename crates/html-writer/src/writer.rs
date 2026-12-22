//! The document model → the HTML of a page's body: semantic elements, ids from the heading
//! slugs, endnotes, and every text and attribute escaped (SPEC §12). It also records the
//! characters each font face shows, so that only those faces travel, reduced to them.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use formwork_core::diagram::DiagramRenderer;
use formwork_core::message::Text;
use formwork_core::theme::TocShow;
use formwork_core::{Error, Output, ProfilePackage, Warning};
use formwork_docx::theme::look::{Front, Look, Role, ThemeTexts, Word};
use formwork_docx::theme::words::Words;
use formwork_docx::theme::{Diagram, ThemeInput, draw_diagrams, has_toc};

mod blocks;
mod chars;
mod front;
mod inline;
mod svg;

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

#[cfg(test)]
mod tests;
