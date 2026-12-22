//! The look of the theme outputs (V4-D11): the manifest of each built-in theme (its
//! design tokens and the front matter keys it reads), the settings of a theme part
//! resolved against it, what a theme shows around the body, and every word a theme shows,
//! in English and French. The Typst PDF and the web page both start from here, so that a
//! theme looks the same in both outputs.

mod front;
#[cfg(test)]
mod tests;
mod text;

pub use self::front::{Front, InfoRow, is_draft, language, long_date};
pub use self::text::ThemeTexts;

use formwork_core::theme::{ColorScheme, HtmlFonts, PageSize, Theme, TocShow};
use formwork_core::{Warning, message};

use crate::model::AlertKind;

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
    text: "#edeade",
    label: "#7f8ba3",
};

/// The built-in themes' manifests, in the order of `BUILT_IN_THEMES`.
pub const MANIFESTS: [Manifest; 7] = [
    Manifest {
        id: "paper",
        accent: "#115df2",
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
        accent: "#5e3a8c",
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
        AlertKind::Note => "#115df2",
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
}
