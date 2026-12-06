//! The look of the theme outputs (V4-D11): the manifest of each built-in theme (its
//! design tokens and the front matter keys it reads), the settings of a theme part
//! resolved against it, what a theme shows around the body, and every word a theme shows,
//! in English and French. The Typst PDF and the web page both start from here, so that a
//! theme looks the same in both outputs.

use formwork_core::family::{UNDETERMINED, primary_subtag};
use formwork_core::front_matter::{FrontMatter, Value, format_date};
use formwork_core::message;
use formwork_core::theme::{ColorScheme, HtmlFonts, PageSize, Theme, TocShow};
use formwork_core::{Output, Profile, ProfilePackage, Warning};

use super::{ThemeInput, html_lines, table_grid};
use crate::markdown::parse_with_math;
use crate::model::{AlertKind, Block, Inline, push_inline};
use crate::write::plain_text;

/// The math font of every theme, shipped with Formwork.
const MATH_FONT: &str = "Libertinus Math";

/// The design tokens of a built-in theme and what it reads from the document: its
/// manifest. Both outputs take every default from here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Manifest {
    /// The theme id, as [`formwork_core::theme::BUILT_IN_THEMES`] lists it.
    pub id: &'static str,
    /// The accent colour, `#rrggbb`.
    pub accent: &'static str,
    /// The text font, shipped with Formwork.
    pub text_font: &'static str,
    /// The headings font, shipped with Formwork.
    pub headings_font: &'static str,
    /// The code font, shipped with Formwork.
    pub code_font: &'static str,
    /// The math font, shipped with Formwork.
    pub math_font: &'static str,
    /// The size of the body text in the PDF, in points; the web page scales it.
    pub size: f64,
    /// Whether the title opens a page of its own (a band in the web page).
    pub cover: bool,
    /// Whether headings are numbered.
    pub numbering: bool,
    /// When the table of contents shows.
    pub toc: TocShow,
    /// How many heading levels the table of contents lists.
    pub toc_depth: u8,
    /// Whether the web page has dark colours besides its light ones.
    pub dark: bool,
    /// The colours of code blocks that are dark on the light page too; `None` for code
    /// blocks in the page's own colours.
    pub dark_code: Option<CodeColours>,
    /// Whether footnotes sit in the margin beside their reference.
    pub sidenotes: bool,
    /// Whether the title block is a memo header: To, From, Date and Subject.
    pub memo: bool,
    /// Whether the web page has a top bar and its table of contents in a sidebar.
    pub sidebar: bool,
    /// The word that names the kind of document above its title, if any.
    pub kind: Option<Word>,
    /// Whether a draft (`status` says so, [`is_draft`]) carries a watermark.
    pub watermark: bool,
    /// The front matter keys the theme shows besides the fields: `organization`,
    /// `abstract`, `history`, `to` and `from`.
    pub keys: &'static [&'static str],
}

/// The colours of dark code blocks: the one source the PDF, its code theme and the web
/// page take them from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodeColours {
    /// The block's background, `#rrggbb`.
    pub background: &'static str,
    /// Text that no syntax colours.
    pub text: &'static str,
    /// The language label and the comments.
    pub label: &'static str,
}

/// The dark code blocks of `docs`.
const DARK_CODE: CodeColours = CodeColours {
    background: "#1e2433",
    text: "#EDEADE",
    label: "#7f8ba3",
};

/// The built-in themes' manifests, in the order of `BUILT_IN_THEMES`.
pub const MANIFESTS: [Manifest; 7] = [
    Manifest {
        id: "paper",
        accent: "#115DF2",
        text_font: "Inter",
        headings_font: "Inter",
        code_font: "IBM Plex Mono",
        math_font: MATH_FONT,
        size: 10.5,
        cover: false,
        numbering: false,
        toc: TocShow::Auto,
        toc_depth: 3,
        dark: true,
        dark_code: None,
        sidenotes: false,
        memo: false,
        sidebar: false,
        kind: None,
        watermark: false,
        keys: &[],
    },
    Manifest {
        id: "article",
        accent: "#1f3a93",
        text_font: "CMU Serif",
        headings_font: "CMU Serif",
        code_font: "CMU Typewriter Text",
        math_font: MATH_FONT,
        size: 10.5,
        cover: false,
        numbering: true,
        toc: TocShow::Auto,
        toc_depth: 3,
        dark: false,
        dark_code: None,
        sidenotes: false,
        memo: false,
        sidebar: false,
        kind: None,
        watermark: false,
        keys: &["abstract"],
    },
    Manifest {
        id: "report",
        accent: "#5E3A8C",
        text_font: "Source Serif 4",
        headings_font: "Inter",
        code_font: "IBM Plex Mono",
        math_font: MATH_FONT,
        size: 10.5,
        cover: true,
        numbering: true,
        toc: TocShow::Auto,
        toc_depth: 2,
        dark: false,
        dark_code: None,
        sidenotes: false,
        memo: false,
        sidebar: false,
        kind: None,
        watermark: false,
        keys: &["organization", "abstract", "history"],
    },
    Manifest {
        id: "memo",
        accent: "#b4441c",
        text_font: "IBM Plex Sans",
        headings_font: "IBM Plex Sans",
        code_font: "IBM Plex Mono",
        math_font: MATH_FONT,
        size: 10.0,
        cover: false,
        numbering: false,
        toc: TocShow::Never,
        toc_depth: 2,
        dark: true,
        dark_code: None,
        sidenotes: false,
        memo: true,
        sidebar: false,
        kind: Some(Word::Memo),
        watermark: false,
        keys: &["organization", "to", "from"],
    },
    Manifest {
        id: "spec",
        accent: "#2b4a5f",
        text_font: "IBM Plex Serif",
        headings_font: "IBM Plex Sans",
        code_font: "IBM Plex Mono",
        math_font: MATH_FONT,
        size: 10.0,
        cover: false,
        numbering: true,
        toc: TocShow::Auto,
        toc_depth: 3,
        dark: true,
        dark_code: None,
        sidenotes: false,
        memo: false,
        sidebar: false,
        kind: Some(Word::Specification),
        watermark: true,
        keys: &["organization", "history"],
    },
    Manifest {
        id: "docs",
        accent: "#4051b5",
        text_font: "Inter",
        headings_font: "Inter",
        code_font: "IBM Plex Mono",
        math_font: MATH_FONT,
        size: 10.5,
        cover: false,
        numbering: false,
        toc: TocShow::Auto,
        toc_depth: 3,
        dark: true,
        dark_code: Some(DARK_CODE),
        sidenotes: false,
        memo: false,
        sidebar: true,
        kind: None,
        watermark: false,
        keys: &["organization"],
    },
    Manifest {
        id: "handout",
        accent: "#8b1e1e",
        text_font: "Libertinus Serif",
        headings_font: "Libertinus Serif",
        code_font: "Libertinus Mono",
        math_font: MATH_FONT,
        size: 11.0,
        cover: false,
        numbering: false,
        toc: TocShow::Auto,
        toc_depth: 1,
        dark: true,
        dark_code: None,
        sidenotes: true,
        memo: false,
        sidebar: false,
        kind: None,
        watermark: false,
        keys: &["abstract"],
    },
];

/// The manifest of the built-in theme `id`; the default theme's for an id Formwork does
/// not ship, which a checked `ThemeId` never is.
pub fn manifest(id: &str) -> &'static Manifest {
    MANIFESTS
        .iter()
        .find(|manifest| manifest.id == id)
        .unwrap_or(&MANIFESTS[0])
}

/// Which family a text is set in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    /// The body text.
    Text,
    /// Headings and the title.
    Headings,
    /// Code spans and blocks.
    Code,
    /// Formulas.
    Math,
}

impl Role {
    /// Every role, in the order the outputs list them.
    pub const ALL: [Role; 4] = [Role::Text, Role::Headings, Role::Code, Role::Math];

    /// The role's name, as the Typst `fonts` dictionary and the CSS tokens key it.
    pub fn name(self) -> &'static str {
        match self {
            Role::Text => "text",
            Role::Headings => "headings",
            Role::Code => "code",
            Role::Math => "math",
        }
    }
}

/// The settings of a theme part resolved against its base theme's manifest: what both
/// outputs follow.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    /// The base theme's manifest.
    pub manifest: &'static Manifest,
    /// The accent colour, `#rrggbb`.
    pub accent: String,
    /// The family of each role, in [`Role::ALL`] order.
    fonts: [String; 4],
    /// Whether the title opens a page of its own (a band in the web page).
    pub cover: bool,
    /// Whether headings are numbered.
    pub numbering: bool,
    /// When the table of contents shows.
    pub toc_show: TocShow,
    /// How many heading levels it lists.
    pub toc_depth: u8,
    /// The paper size of the PDF.
    pub page: PageSize,
    /// The colours of the web page; `Light` for a theme without dark colours.
    pub scheme: ColorScheme,
    /// Whether the web page carries its fonts.
    pub embed_fonts: bool,
    /// The page header pattern, with field tokens; `None` for the theme's own.
    pub header: Option<String>,
    /// The page footer pattern, with field tokens; `None` for the theme's own.
    pub footer: Option<String>,
    /// The theme text slots (4.2): the notice, cover note and closing patterns, with
    /// field tokens and inline Markdown; `None` or `""` shows nothing.
    slots: [Option<String>; 3],
    /// What the theme part sets that the web page of this theme cannot use, as warnings.
    web_warnings: Vec<Warning>,
}

impl Look {
    /// The look of the theme part `theme`: each setting it leaves unset is its base
    /// theme's.
    pub fn of(theme: &Theme) -> Self {
        let manifest = manifest(theme.base_theme().id);
        let fonts = theme.fonts.clone().unwrap_or_default();
        let text = fonts.text.unwrap_or_else(|| manifest.text_font.to_owned());
        // A text font set alone also sets the headings of a theme that uses one family.
        let headings = fonts.headings.unwrap_or_else(|| {
            if manifest.headings_font == manifest.text_font {
                text.clone()
            } else {
                manifest.headings_font.to_owned()
            }
        });
        let toc = theme.toc.clone().unwrap_or_default();
        let html = theme.html.clone().unwrap_or_default();
        let asked_scheme = html.color_scheme;
        let scheme = match (manifest.dark, asked_scheme.unwrap_or(ColorScheme::Auto)) {
            (false, _) => ColorScheme::Light,
            (true, scheme) => scheme,
        };
        let mut web_warnings = Vec::new();
        if !manifest.dark
            && let Some(asked) = asked_scheme.filter(|scheme| *scheme != ColorScheme::Light)
        {
            let value = match asked {
                ColorScheme::Dark => "dark",
                _ => "auto",
            };
            web_warnings.push(Warning::new(message::smp_12_light_only(
                manifest.id,
                format!("html.color_scheme: {value}"),
            )));
        }
        Self {
            manifest,
            accent: theme
                .accent
                .as_ref()
                .map_or(manifest.accent, |accent| accent.as_str())
                .to_owned(),
            fonts: [
                text,
                headings,
                fonts.code.unwrap_or_else(|| manifest.code_font.to_owned()),
                manifest.math_font.to_owned(),
            ],
            cover: theme.cover.unwrap_or(manifest.cover),
            numbering: theme.numbering.unwrap_or(manifest.numbering),
            toc_show: toc.show.unwrap_or(manifest.toc),
            toc_depth: toc.depth.map_or(manifest.toc_depth, |depth| depth.get()),
            page: theme.page.unwrap_or(PageSize::A4),
            scheme,
            embed_fonts: html.fonts != Some(HtmlFonts::System),
            header: theme.header.clone(),
            footer: theme.footer.clone(),
            slots: [
                theme.notice.clone(),
                theme.cover_note.clone(),
                theme.closing.clone(),
            ],
            web_warnings,
        }
    }

    /// The family of `role`, and the base theme's shipped family that stands in for it
    /// when it is missing (SMP-03).
    pub fn family(&self, role: Role) -> (&str, &'static str) {
        let shipped = match role {
            Role::Text => self.manifest.text_font,
            Role::Headings => self.manifest.headings_font,
            Role::Code => self.manifest.code_font,
            Role::Math => self.manifest.math_font,
        };
        (&self.fonts[role as usize], shipped)
    }

    /// What the theme part sets that this theme cannot use in the PDF (`web` false) or
    /// the web page (`web` true), each with its warning (SMP-12). The PDF uses every
    /// setting.
    pub fn warnings(&self, web: bool) -> Vec<Warning> {
        match web {
            true => self.web_warnings.clone(),
            false => Vec::new(),
        }
    }

    /// The texts the theme part shows around a document, filled with its values: the
    /// page header and footer (`None` when the theme shows its own), dates as the title
    /// block shows them (`lang`), and the theme text slots ([`ThemeTexts`]). A token that
    /// names no field nor front matter key of the document gives a warning (SMP-15); a
    /// slot that holds what it cannot show gives one too (SMP-20).
    pub fn texts(&self, input: &ThemeInput, profile: &Profile, lang: &str) -> Output<ThemeTexts> {
        let mut warnings = Vec::new();
        let mut slot_warnings = Vec::new();
        let mut fill = |pattern: &str| fill_tokens(pattern, input, profile, lang, &mut warnings);
        let header = self.header.as_deref().map(&mut fill);
        let footer = self.footer.as_deref().map(&mut fill);
        let [notice, cover_note, closing] = [0, 1, 2].map(|index| {
            let text = self.slots[index].as_deref().unwrap_or_default();
            let paragraphs = slot_paragraphs(SLOTS[index], text, index == 0, &mut fill);
            slot_warnings.extend(paragraphs.warnings);
            paragraphs.value
        });
        warnings.extend(slot_warnings);
        Output {
            value: ThemeTexts {
                header,
                footer,
                notice: notice.into_iter().next().unwrap_or_default(),
                cover_note,
                closing,
            },
            warnings,
        }
    }
}

/// The texts a theme part shows around a document, its tokens filled.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThemeTexts {
    /// The page header; `None` for the theme's own.
    pub header: Option<String>,
    /// The page footer; `None` for the theme's own.
    pub footer: Option<String>,
    /// The notice, one line above the title or at the top of the cover; empty for none.
    pub notice: Vec<Inline>,
    /// The paragraphs of the cover note, under the title block or at the foot of the
    /// cover; empty for none.
    pub cover_note: Vec<Vec<Inline>>,
    /// The paragraphs of the closing text, after the body and before the footnotes;
    /// empty for none.
    pub closing: Vec<Vec<Inline>>,
}

/// The keys of the theme text slots, as the theme record names them, in [`Look`] order.
const SLOTS: [&str; 3] = ["notice", "cover_note", "closing"];

/// The paragraphs the theme text slot `slot` shows for `text`: its inline Markdown, each
/// text and link address through `fill`. A picture shows as its alt text, raw HTML and
/// block syntax as their text, with one warning naming the slot (SMP-20); a link that
/// could run code keeps its text only (LNK-10). With `one_line`, as for the notice, the
/// paragraphs and line breaks join into one line.
fn slot_paragraphs(
    slot: &str,
    text: &str,
    one_line: bool,
    fill: &mut dyn FnMut(&str) -> String,
) -> Output<Vec<Vec<Inline>>> {
    let parsed = parse_with_math(text, false);
    let mut slot_text = SlotText {
        fill,
        not_inline: false,
    };
    let mut warnings = Vec::new();
    for warning in parsed.warnings {
        match warning.id {
            "LNK-10" => warnings.push(Warning::new(warning.text)),
            // Raw HTML, an unused footnote: what a slot cannot show.
            _ => slot_text.not_inline = true,
        }
    }
    let mut paragraphs = Vec::new();
    for block in &parsed.value {
        slot_text.block(block, &mut paragraphs);
    }
    paragraphs.retain(|paragraph| !plain_text(paragraph).trim().is_empty());
    if one_line && !paragraphs.is_empty() {
        let mut line = Vec::new();
        for (index, paragraph) in paragraphs.into_iter().enumerate() {
            if index > 0 {
                push_inline(&mut line, Inline::Text(" ".to_owned()));
            }
            for inline in paragraph {
                match inline {
                    Inline::LineBreak => push_inline(&mut line, Inline::Text(" ".to_owned())),
                    inline => push_inline(&mut line, inline),
                }
            }
        }
        paragraphs = vec![line];
    }
    if slot_text.not_inline {
        warnings.push(Warning::new(message::smp_20_not_inline(slot)));
    }
    Output {
        value: paragraphs,
        warnings,
    }
}

/// The reading of one theme text slot: what it fills its texts with, and whether it
/// met what a slot cannot show (SMP-20).
struct SlotText<'a> {
    fill: &'a mut dyn FnMut(&str) -> String,
    not_inline: bool,
}

impl SlotText<'_> {
    /// The paragraphs `block` shows: a paragraph as it is, any other block as the
    /// paragraphs of its text.
    fn block(&mut self, block: &Block, out: &mut Vec<Vec<Inline>>) {
        if !matches!(block, Block::Paragraph(_)) {
            self.not_inline = true;
        }
        match block {
            Block::Paragraph(content) | Block::Heading { content, .. } => {
                let paragraph = self.inlines(content);
                out.push(paragraph);
            }
            Block::List(list) => {
                for item in &list.items {
                    for block in &item.content {
                        self.block(block, out);
                    }
                }
            }
            Block::Quote(content) | Block::Alert { content, .. } => {
                for block in content {
                    self.block(block, out);
                }
            }
            Block::CodeBlock { code: text, .. } | Block::Math(text) => {
                out.push(vec![Inline::Text(text.clone())]);
            }
            Block::Table(_) | Block::Html(_) => match table_grid(block) {
                Some(grid) => {
                    for row in grid.value.rows {
                        let cells: Vec<String> = row
                            .iter()
                            .map(|cell| plain_text(&self.inlines(&cell.content)))
                            .collect();
                        out.push(vec![Inline::Text(cells.join(" · "))]);
                    }
                }
                None => {
                    if let Block::Html(html) = block {
                        out.extend(
                            html_lines(html)
                                .into_iter()
                                .map(|line| vec![Inline::Text(line)]),
                        );
                    }
                }
            },
            Block::ThematicBreak | Block::PageBreak | Block::Toc | Block::Comment(_) => {}
        }
    }

    /// `inlines` as a slot shows them: texts and link addresses filled, a picture as
    /// its alt text, raw HTML (underline, subscript, superscript, a comment) and a
    /// footnote as their text.
    fn inlines(&mut self, inlines: &[Inline]) -> Vec<Inline> {
        let mut out = Vec::new();
        for inline in inlines {
            let shown = match inline {
                Inline::Text(text) => Inline::Text((self.fill)(text)),
                Inline::Emphasis(content) => Inline::Emphasis(self.inlines(content)),
                Inline::Strong(content) => Inline::Strong(self.inlines(content)),
                Inline::Strikethrough(content) => Inline::Strikethrough(self.inlines(content)),
                Inline::Code(code) => Inline::Code(code.clone()),
                Inline::Link {
                    url,
                    title,
                    content,
                } => Inline::Link {
                    url: (self.fill)(url),
                    title: title.clone(),
                    content: self.inlines(content),
                },
                Inline::LineBreak => Inline::LineBreak,
                Inline::Math(latex) => Inline::Text(latex.clone()),
                Inline::Image { alt, .. } => {
                    self.not_inline = true;
                    Inline::Text(alt.clone())
                }
                Inline::Underline(content)
                | Inline::Subscript(content)
                | Inline::Superscript(content) => {
                    self.not_inline = true;
                    Inline::Text(plain_text(&self.inlines(content)))
                }
                Inline::Footnote(content) => {
                    self.not_inline = true;
                    let mut paragraphs = Vec::new();
                    for block in content {
                        self.block(block, &mut paragraphs);
                    }
                    let texts: Vec<String> = paragraphs.iter().map(|p| plain_text(p)).collect();
                    Inline::Text(format!(" {}", texts.join(" ")))
                }
                Inline::Comment(_) => {
                    self.not_inline = true;
                    continue;
                }
            };
            push_inline(&mut out, shown);
        }
        out
    }
}

/// The front matter keys a token of a theme text may always name, whether the document
/// gives them or not.
const TOKEN_KEYS: [&str; 9] = [
    "title",
    "subtitle",
    "author",
    "date",
    "version",
    "status",
    "lang",
    "profile",
    "organization",
];

/// `pattern` with each `{key}` replaced by the document's value, empty when it has none,
/// as the texts of a theme show it: `{organization}` falls back on the profile
/// family's, and a date shows as in the title block. A key that is neither a field of
/// `profile`, nor a front matter key, nor in the document gives a warning (SMP-15).
fn fill_tokens(
    pattern: &str,
    input: &ThemeInput,
    profile: &Profile,
    lang: &str,
    warnings: &mut Vec<Warning>,
) -> String {
    let fm = &input.front_matter;
    let mut filled = String::new();
    let mut rest = pattern;
    while let Some((before, after)) = rest.split_once('{') {
        let Some((key, after)) = after.split_once('}') else {
            break;
        };
        filled.push_str(before);
        let value = match key {
            "organization" => input.organization.clone(),
            "date" => fm.text(key, profile).map(|date| long_date(&date, lang)),
            key => fm.text(key, profile),
        };
        let known = TOKEN_KEYS.contains(&key)
            || profile.fields.contains_key(key)
            || fm.custom.iter().any(|(name, _)| name == key);
        if value.is_none() && !known {
            let warning = Warning::new(message::smp_15_token(format!("{{{key}}}")));
            if !warnings.contains(&warning) {
                warnings.push(warning);
            }
        }
        filled.push_str(&value.unwrap_or_default());
        rest = after;
    }
    filled.push_str(rest);
    filled
}

/// The language a theme output is written in: the document's tag, else the variant's,
/// and its primary subtag (`en` when undetermined), which picks the words.
pub fn language(input: &ThemeInput, package: &ProfilePackage) -> (String, String) {
    let tag = input
        .front_matter
        .lang
        .clone()
        .unwrap_or_else(|| package.lang.clone());
    let primary = match primary_subtag(&tag) {
        lang if lang == UNDETERMINED => "en".to_owned(),
        lang => lang,
    };
    (tag, primary)
}

/// What a theme shows around the body: the title block, the abstract and the revision
/// history, from the document's fields and the front matter keys its manifest reads.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Front {
    /// The title.
    pub title: Option<String>,
    /// The subtitle.
    pub subtitle: Option<String>,
    /// The organization above the title (`organization`).
    pub organization: Option<String>,
    /// The kind of document above the title, in the document's language.
    pub kind: Option<&'static str>,
    /// The rows of the title block. A memo has To, From, Date and Subject; any other
    /// theme the fields but the title and subtitle.
    pub info: Vec<InfoRow>,
    /// The authors.
    pub authors: Vec<String>,
    /// The date, as shown.
    pub date: Option<String>,
    /// The version.
    pub version: Option<String>,
    /// The status.
    pub status: Option<String>,
    /// The paragraphs of the abstract (`abstract`: a text, or a list of paragraphs).
    pub summary: Vec<String>,
    /// The revision history (`history`): version, date, author and changes of each row.
    pub history: Vec<[String; 4]>,
    /// Whether the document is a draft and the theme marks drafts with a watermark.
    pub draft: bool,
    /// The keys the theme reads that hold what it cannot show (SMP-14).
    pub warnings: Vec<Warning>,
}

/// One row of the title block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InfoRow {
    /// The field key, e.g. `version`; `None` for a row of a memo header.
    pub key: Option<String>,
    /// The label, in the document's language or the profile's.
    pub label: String,
    /// The value, as shown.
    pub value: String,
}

impl Front {
    /// The front of `input` for the theme `manifest`, its words and dates in `lang`, a
    /// primary subtag such as `fr`.
    pub fn of(input: &ThemeInput, manifest: &Manifest, lang: &str) -> Self {
        let fm = &input.front_matter;
        let reads = |key: &str| manifest.keys.contains(&key);
        let mut warnings = Vec::new();
        // The texts of a key the theme reads, a list giving one text per item.
        let mut texts = |key: &str| match reads(key) {
            true => custom_texts(fm, key, &mut warnings),
            false => Vec::new(),
        };
        let names = |items: Vec<String>| (!items.is_empty()).then(|| items.join(", "));
        let to = names(texts("to"));
        let from = names(texts("from"));
        let summary = texts("abstract");
        // A profile whose fields leave out the title still shows the front matter's.
        let title = input
            .field("title")
            .or(fm.title.as_deref())
            .map(str::to_owned);
        let subtitle = input
            .field("subtitle")
            .or(fm.subtitle.as_deref())
            .map(str::to_owned);
        let date = input.field("date").map(|date| long_date(date, lang));
        let version = input.field("version").map(str::to_owned);
        let info = if manifest.memo {
            let from = from.or_else(|| input.field("author").map(str::to_owned));
            let dated = match (&date, &version) {
                (Some(date), Some(version)) => {
                    Some(format!("{date} · {} {version}", Word::Version.text(lang)))
                }
                (date, _) => date.clone(),
            };
            let subject = match (&title, &subtitle) {
                (Some(title), Some(subtitle)) => Some(format!("{title} — {subtitle}")),
                (title, _) => title.clone(),
            };
            [
                (Word::To, to),
                (Word::From, from),
                (Word::Date, dated),
                (Word::Subject, subject),
            ]
            .into_iter()
            .filter_map(|(word, value)| {
                Some(InfoRow {
                    key: None,
                    label: word.text(lang).to_owned(),
                    value: value?,
                })
            })
            .collect()
        } else {
            input
                .fields
                .iter()
                .filter(|field| field.key != "title" && field.key != "subtitle")
                .map(|field| {
                    let label = match (&field.label, field.key.as_str()) {
                        (None, "author") if fm.author.len() > 1 => {
                            Word::Authors.text(lang).to_owned()
                        }
                        _ => field.shown_label(lang),
                    };
                    let value = match field.key.as_str() {
                        "date" => long_date(&field.text, lang),
                        _ => field.text.clone(),
                    };
                    InfoRow {
                        key: Some(field.key.clone()),
                        label,
                        value,
                    }
                })
                .collect()
        };
        let history = match reads("history") {
            true => fm
                .history
                .iter()
                .map(|entry| {
                    [
                        entry.version.clone(),
                        short_date(&entry.date, lang),
                        entry.author.clone().unwrap_or_default(),
                        entry.changes.clone().unwrap_or_default(),
                    ]
                })
                .collect(),
            false => Vec::new(),
        };
        Self {
            organization: input.organization.clone().filter(|_| reads("organization")),
            kind: manifest.kind.map(|word| word.text(lang)),
            authors: fm.author.clone(),
            summary,
            status: input.field("status").map(str::to_owned),
            draft: manifest.watermark && input.field("status").is_some_and(is_draft),
            warnings,
            title,
            subtitle,
            info,
            date,
            version,
            history,
        }
    }
}

/// The texts of the custom front matter key `key`: its text, or one per item of its list,
/// blank ones left out. A mapping, or a list inside the list, is left out with a warning
/// (SMP-14): a theme shows texts only.
fn custom_texts(fm: &FrontMatter, key: &str, warnings: &mut Vec<Warning>) -> Vec<String> {
    let Some((_, value)) = fm.custom.iter().find(|(name, _)| name == key) else {
        return Vec::new();
    };
    let items = match value {
        Value::List(items) => items.iter().collect(),
        value => vec![value],
    };
    let mut texts = Vec::new();
    for item in items {
        match item {
            Value::Scalar(text) if !text.trim().is_empty() => texts.push(text.trim().to_owned()),
            Value::Scalar(_) => {}
            _ => {
                warnings.push(Warning::new(message::smp_14_not_text(key)));
                return Vec::new();
            }
        }
    }
    texts
}

/// Whether a `status` says the document is a draft: it starts with the word "draft" or
/// "brouillon", in any case.
pub fn is_draft(status: &str) -> bool {
    let status = status.trim().to_lowercase();
    ["draft", "brouillon"].iter().any(|word| {
        status
            .strip_prefix(word)
            .is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
    })
}

/// An ISO `YYYY-MM-DD` date as a theme shows it, `20 November 2026` or `20 novembre
/// 2026`; any other text, or a language without month names, stays as written.
pub fn long_date(text: &str, lang: &str) -> String {
    named_date(text, "d MMMM yyyy", lang)
}

/// An ISO date in a table, `2 Oct 2026`; others as [`long_date`].
fn short_date(text: &str, lang: &str) -> String {
    named_date(text, "d MMM yyyy", lang)
}

/// `text` in `format` when it is an ISO date and `lang` has month names; else as written.
fn named_date(text: &str, format: &str, lang: &str) -> String {
    let iso = text.len() == 10
        && text.char_indices().all(|(i, c)| {
            matches!(i, 4 | 7) && c == '-' || !matches!(i, 4 | 7) && c.is_ascii_digit()
        });
    if !iso {
        return text.to_owned();
    }
    let date = format_date(text, format, Some(lang));
    match date.warnings.is_empty() {
        true => date.value,
        false => text.to_owned(),
    }
}

/// The kinds of GitHub alert, in the order of the [`Word`] titles.
pub const ALERTS: [AlertKind; 5] = [
    AlertKind::Note,
    AlertKind::Tip,
    AlertKind::Important,
    AlertKind::Warning,
    AlertKind::Caution,
];

/// The name of an alert kind, as the themes name it: `note`, `tip`…
pub fn alert_name(kind: AlertKind) -> &'static str {
    match kind {
        AlertKind::Note => "note",
        AlertKind::Tip => "tip",
        AlertKind::Important => "important",
        AlertKind::Warning => "warning",
        AlertKind::Caution => "caution",
    }
}

/// The colour of an alert kind on a light page.
pub fn alert_colour(kind: AlertKind) -> &'static str {
    match kind {
        AlertKind::Note => "#115DF2",
        AlertKind::Tip => "#1a7f37",
        AlertKind::Important => "#8250df",
        AlertKind::Warning => "#9a6700",
        AlertKind::Caution => "#cf222e",
    }
}

/// The words a theme output shows on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Word {
    /// The title of an alert.
    Alert(AlertKind),
    /// The title of the table of contents.
    Contents,
    /// The title of the table of contents in a sidebar.
    OnThisPage,
    /// The label of the footnotes of a web page.
    Footnotes,
    /// The label of a link from a footnote back to its reference.
    BackToText,
    /// The title of the abstract.
    Abstract,
    /// The title of the revision history.
    History,
    /// A version, in the history and the title block.
    Version,
    /// A date.
    Date,
    /// One author.
    Author,
    /// Several authors.
    Authors,
    /// The status of the document.
    Status,
    /// The changes of a version, in the history.
    Changes,
    /// The kind of a memo.
    Memo,
    /// Who a memo is for.
    To,
    /// Who a memo is from.
    From,
    /// What a memo is about.
    Subject,
    /// The kind of a specification.
    Specification,
    /// The watermark of a draft.
    Draft,
    /// A numbered picture.
    Figure,
    /// A page, as in "Page 3 of 4".
    Page,
    /// The "of" of "Page 3 of 4".
    Of,
}

impl Word {
    /// Every word, alert titles first, for the outputs that take them all at once.
    pub const ALL: [Word; 26] = [
        Word::Alert(AlertKind::Note),
        Word::Alert(AlertKind::Tip),
        Word::Alert(AlertKind::Important),
        Word::Alert(AlertKind::Warning),
        Word::Alert(AlertKind::Caution),
        Word::Contents,
        Word::OnThisPage,
        Word::Footnotes,
        Word::BackToText,
        Word::Abstract,
        Word::History,
        Word::Version,
        Word::Date,
        Word::Author,
        Word::Authors,
        Word::Status,
        Word::Changes,
        Word::Memo,
        Word::To,
        Word::From,
        Word::Subject,
        Word::Specification,
        Word::Draft,
        Word::Figure,
        Word::Page,
        Word::Of,
    ];

    /// The key of the word in the outputs: an alert kind's name, or `contents`,
    /// `history`, `page`…
    pub fn key(self) -> &'static str {
        match self {
            Word::Alert(kind) => alert_name(kind),
            Word::Contents => "contents",
            Word::OnThisPage => "on-this-page",
            Word::Footnotes => "footnotes",
            Word::BackToText => "back-to-text",
            Word::Abstract => "abstract",
            Word::History => "history",
            Word::Version => "version",
            Word::Date => "date",
            Word::Author => "author",
            Word::Authors => "authors",
            Word::Status => "status",
            Word::Changes => "changes",
            Word::Memo => "memo",
            Word::To => "to",
            Word::From => "from",
            Word::Subject => "subject",
            Word::Specification => "specification",
            Word::Draft => "draft",
            Word::Figure => "figure",
            Word::Page => "page",
            Word::Of => "of",
        }
    }

    /// The word in the document's language `lang`, a primary subtag such as `fr`:
    /// French for `fr`, else English.
    pub fn text(self, lang: &str) -> &'static str {
        let (en, fr) = match self {
            Word::Alert(AlertKind::Note) => ("Note", "Remarque"),
            Word::Alert(AlertKind::Tip) => ("Tip", "Astuce"),
            Word::Alert(AlertKind::Important) => ("Important", "Important"),
            Word::Alert(AlertKind::Warning) => ("Warning", "Avertissement"),
            Word::Alert(AlertKind::Caution) => ("Caution", "Attention"),
            Word::Contents => ("Contents", "Table des matières"),
            Word::OnThisPage => ("On this page", "Sur cette page"),
            Word::Footnotes => ("Footnotes", "Notes"),
            Word::BackToText => ("Back to the text", "Retour au texte"),
            Word::Abstract => ("Abstract", "Résumé"),
            Word::History => ("Revision history", "Historique des versions"),
            Word::Version => ("Version", "Version"),
            Word::Date => ("Date", "Date"),
            Word::Author => ("Author", "Auteur"),
            Word::Authors => ("Authors", "Auteurs"),
            Word::Status => ("Status", "Statut"),
            Word::Changes => ("Changes", "Modifications"),
            Word::Memo => ("Memo", "Note"),
            Word::To => ("To", "À"),
            Word::From => ("From", "De"),
            Word::Subject => ("Subject", "Objet"),
            Word::Specification => ("Specification", "Spécification"),
            Word::Draft => ("Draft", "Brouillon"),
            Word::Figure => ("Figure", "Figure"),
            Word::Page => ("Page", "Page"),
            Word::Of => ("of", "sur"),
        };
        if lang == "fr" { fr } else { en }
    }
}

#[cfg(test)]
mod tests {
    use formwork_core::theme::{Accent, HtmlSettings, ThemeFonts, ThemeToc};

    use super::*;

    #[test]
    fn every_theme_has_a_manifest_in_order() {
        let ids: Vec<_> = formwork_core::theme::BUILT_IN_THEMES
            .iter()
            .map(|theme| theme.id)
            .collect();
        let manifests: Vec<_> = MANIFESTS.iter().map(|manifest| manifest.id).collect();
        assert_eq!(ids, manifests);
        for manifest in MANIFESTS {
            assert!((1..=6).contains(&manifest.toc_depth), "{}", manifest.id);
            assert!(Accent::try_from(manifest.accent.to_owned()).is_ok());
        }
    }

    #[test]
    fn unset_settings_take_the_base_theme_tokens() {
        let report = Look::of(&Theme::from_base("report".parse().unwrap()));
        assert_eq!(report.accent, "#5E3A8C");
        assert!(report.cover && report.numbering && report.toc_depth == 2);
        assert_eq!(report.family(Role::Headings), ("Inter", "Inter"));
        assert_eq!(report.scheme, ColorScheme::Light);
        let theme = Theme {
            accent: Some(Accent::try_from("#06344E".to_owned()).unwrap()),
            fonts: Some(ThemeFonts {
                text: Some("Acme Sans".into()),
                ..ThemeFonts::default()
            }),
            cover: Some(false),
            toc: Some(ThemeToc {
                show: Some(TocShow::Never),
                depth: None,
                ..ThemeToc::default()
            }),
            ..Theme::from_base("paper".parse().unwrap())
        };
        let paper = Look::of(&theme);
        assert_eq!(paper.accent, "#06344E");
        assert_eq!(paper.family(Role::Text), ("Acme Sans", "Inter"));
        // Paper sets its headings in its text font, so they follow it.
        assert_eq!(paper.family(Role::Headings), ("Acme Sans", "Inter"));
        assert!(!paper.cover && paper.toc_show == TocShow::Never);
        let article = Look::of(&Theme::from_base("article".parse().unwrap()));
        assert_eq!(
            article.family(Role::Code),
            ("CMU Typewriter Text", "CMU Typewriter Text")
        );
    }

    #[test]
    fn smp_12_settings_a_theme_cannot_use_warn() {
        let theme = Theme {
            html: Some(HtmlSettings {
                color_scheme: Some(ColorScheme::Dark),
                fonts: None,
                ..HtmlSettings::default()
            }),
            logo: Some("theme/logo.svg".to_owned().try_into().unwrap()),
            ..Theme::from_base("report".parse().unwrap())
        };
        let look = Look::of(&theme);
        let keys = |web| -> Vec<&str> {
            look.warnings(web)
                .iter()
                .map(|warning| warning.text.key())
                .collect::<Vec<_>>()
        };
        // The logo and the custom files are used: they give no warning.
        assert!(keys(false).is_empty());
        assert_eq!(keys(true), ["SMP-12.light-only"]);
        let paper = Theme {
            html: theme.html.clone(),
            ..Theme::from_base("paper".parse().unwrap())
        };
        assert!(Look::of(&paper).warnings(true).is_empty());
    }

    #[test]
    fn every_word_has_english_and_french() {
        for word in Word::ALL {
            assert!(!word.text("en").is_empty() && !word.text("fr").is_empty());
        }
        let keys: std::collections::BTreeSet<_> = Word::ALL.iter().map(|w| w.key()).collect();
        assert_eq!(keys.len(), Word::ALL.len());
        assert_eq!(Word::Of.text("fr"), "sur");
        assert_eq!(Word::Contents.text("de"), "Contents");
    }

    #[test]
    fn dates_show_with_month_names_and_drafts_are_found() {
        assert_eq!(long_date("2026-11-20", "en"), "20 November 2026");
        assert_eq!(long_date("2026-11-20", "fr"), "20 novembre 2026");
        assert_eq!(short_date("2026-10-02", "en"), "2 Oct 2026");
        assert_eq!(long_date("Q4 2026", "en"), "Q4 2026");
        assert_eq!(long_date("2026-13-40", "en"), "2026-13-40");
        assert!(is_draft("Draft") && is_draft("Brouillon v2") && is_draft(" DRAFT: review"));
        for status in ["Final", "Final (no longer a draft)", "Drafted", "Projet"] {
            assert!(!is_draft(status), "{status}");
        }
    }
}
