//! The `fw-document` settings of a theme: the text slots, the words shown, the colours, the
//! fonts and the date.

use formwork_core::Output;
use formwork_core::theme::{PageSize, TocShow};
use formwork_docx::model::Inline;
use formwork_docx::theme::look::{Front, Look, Role, ThemeTexts, Word};
use formwork_docx::theme::words::Words;
use formwork_docx::theme::{ThemeInput, has_toc, look};

use super::FontRequest;
use crate::body::Body;
use crate::{body, markup};

/// The markup of the theme text slots of a document, `None` for an empty one.
pub(super) struct Slots {
    pub(super) notice: Option<String>,
    pub(super) cover_note: Option<String>,
    pub(super) closing: Option<String>,
}

impl Slots {
    /// The slots of the theme `texts` in the document `input`.
    pub(super) fn of(input: &ThemeInput, texts: &ThemeTexts) -> Output<Self> {
        let mut warnings = Vec::new();
        let mut slot = |paragraphs: &[Vec<Inline>]| {
            let markup = body::slot(input, paragraphs);
            warnings.extend(markup.warnings);
            markup.value
        };
        let slots = Self {
            notice: match texts.notice.is_empty() {
                true => None,
                false => slot(std::slice::from_ref(&texts.notice)),
            },
            cover_note: slot(&texts.cover_note),
            closing: slot(&texts.closing),
        };
        Output {
            value: slots,
            warnings,
        }
    }
}

/// The entries of the `fw-document` dictionary that come from the document and the
/// theme.
pub(super) fn document_settings(
    front: &Front,
    look: &Look,
    texts: &ThemeTexts,
    slots: &Slots,
    words: &Words,
) -> String {
    let content = |text: &str| format!("[{}]", markup::text(text));
    let optional = |text: Option<&str>| text.map_or_else(|| "none".to_owned(), content);
    let array = |items: Vec<String>| match items.len() {
        0 => "()".to_owned(),
        _ => format!("({},)", items.join(", ")),
    };
    let info = front
        .info
        .iter()
        .map(|row| {
            let key = row.key.as_deref().map(markup::string);
            format!(
                "({}, {}, {})",
                key.unwrap_or_else(|| "none".to_owned()),
                content(&row.label),
                content(&row.value)
            )
        })
        .collect();
    let history = front
        .history
        .iter()
        .map(|row| array(row.iter().map(|cell| content(cell)).collect()))
        .collect();
    let authors = front.authors.iter().map(|a| markup::string(a)).collect();
    let paper = match look.page {
        PageSize::Letter => "us-letter",
        PageSize::A4 => "a4",
    };
    let mut settings = String::new();
    let mut set = |key: &str, value: String| settings += &format!("  {key}: {value},\n");
    set("title", optional(front.title.as_deref()));
    set("subtitle", optional(front.subtitle.as_deref()));
    set("organization", optional(front.organization.as_deref()));
    set("kind", optional(front.kind.as_deref()));
    set("info", array(info));
    set("authors", array(authors));
    set("date", optional(front.date.as_deref()));
    set("version", optional(front.version.as_deref()));
    let summary: Vec<String> = front.summary.iter().map(|p| markup::text(p)).collect();
    set(
        "summary",
        match summary.is_empty() {
            true => "none".to_owned(),
            false => format!("[{}]", summary.join("\n\n")),
        },
    );
    set("status", optional(front.status.as_deref()));
    set("history", array(history));
    set("draft", front.draft.to_string());
    set("accent", format!("rgb({})", markup::string(&look.accent)));
    set("paper", markup::string(paper));
    set("size", markup::points(look.manifest.size));
    set("numbering", look.numbering.to_string());
    set("cover", look.cover.to_string());
    set("toc-depth", look.toc_depth.to_string());
    set("header", optional(texts.header.as_deref()));
    set("footer", optional(texts.footer.as_deref()));
    let markup = |slot: &Option<String>| {
        slot.as_ref()
            .map_or_else(|| "none".to_owned(), |m| format!("[{m}]"))
    };
    set("notice", markup(&slots.notice));
    set("cover-note", markup(&slots.cover_note));
    set("strings", strings(words));
    set("alert-colors", alert_colours());
    set(
        "code-colors",
        look.manifest.dark_code.map_or_else(
            || "none".to_owned(),
            |colours| {
                format!(
                    "(background: rgb({}), text: rgb({}), label: rgb({}))",
                    markup::string(colours.background),
                    markup::string(colours.text),
                    markup::string(colours.label)
                )
            },
        ),
    );
    settings
}

/// The themes whose figure captions are numbered with the word "Figure" (their Typst
/// calls `fw-numbered-caption`).
pub(super) const NUMBERED_CAPTIONS: [&str; 3] = ["article", "report", "spec"];

/// The themes whose footer reads "Page 3 of 4" (their Typst calls `fw-page-of`).
pub(super) const PAGE_OF_THEMES: [&str; 1] = ["report"];

/// The words of the theme's own that this document shows, for SMP-19: "Page" and "of"
/// in a theme that writes them, the title of the contents, the title block's parts, the
/// alerts of the body (nested ones too) and, with a caption in a theme that numbers
/// them, "Figure".
pub(super) fn shown_words(
    input: &ThemeInput,
    front: &Front,
    look: &Look,
    body: &Body,
) -> Vec<Word> {
    let mut shown = Vec::new();
    if PAGE_OF_THEMES.contains(&look.manifest.id) {
        shown.extend([Word::Page, Word::Of]);
    }
    let toc = look.toc_show == TocShow::Always
        || look.toc_show == TocShow::Auto && has_toc(&input.blocks);
    let parts = [
        (toc, Word::Contents),
        (front.draft, Word::Draft),
        (!front.summary.is_empty(), Word::Abstract),
        (!front.history.is_empty(), Word::History),
        (
            body.captions && NUMBERED_CAPTIONS.contains(&look.manifest.id),
            Word::Figure,
        ),
    ];
    shown.extend(
        parts
            .into_iter()
            .filter(|(on, _)| *on)
            .map(|(_, word)| word),
    );
    shown.extend(body.alerts.iter().map(|kind| Word::Alert(*kind)));
    shown
}

/// Every word the themes show, in the document's language, as a Typst dictionary keyed
/// as `fw-string` asks: the alert kinds, `contents`, `page`…
fn strings(words: &Words) -> String {
    let entries: String = Word::ALL
        .iter()
        .map(|word| {
            format!(
                "{}: {}, ",
                markup::string(word.key()),
                markup::string(&words.resolve(*word).0)
            )
        })
        .collect();
    format!("({entries})")
}

/// The colour of each alert kind, as a Typst dictionary.
fn alert_colours() -> String {
    let entries: String = look::ALERTS
        .iter()
        .map(|kind| {
            format!(
                "{}: rgb({}), ",
                look::alert_name(*kind),
                markup::string(look::alert_colour(*kind))
            )
        })
        .collect();
    format!("({entries})")
}

/// The `fonts` entry of the `fw-document` dictionary and the fonts to check: each family
/// the theme part names comes first, its base theme's family for that role after it, then,
/// but for formulas, the Chinese, Japanese or Korean families of the document's language
/// tag `lang` ([`cjk_families`]), so that Typst prefers them to any other installed face
/// the engine loads for those characters (SMP-08).
pub(super) fn fonts(look: &Look, lang: &str) -> (String, Vec<FontRequest>) {
    let mut requests: Vec<FontRequest> = Vec::new();
    let mut argument = String::from("(");
    for role in Role::ALL {
        let (family, shipped) = look.family(role);
        let mut families = vec![family];
        if family != shipped {
            families.push(shipped);
            if !requests.iter().any(|r| r.family == family) {
                requests.push(FontRequest {
                    family: family.to_owned(),
                    fallback: shipped.to_owned(),
                });
            }
        }
        if role != Role::Math {
            families.extend(cjk_families(lang));
        }
        let list: Vec<String> = families.iter().map(|f| markup::string(f)).collect();
        argument += &format!("{}: ({},), ", role.name(), list.join(", "));
    }
    argument.push(')');
    (argument, requests)
}

/// The installed families that draw Chinese, Japanese or Korean in the way the language
/// tag `lang` asks, most wanted first: Han characters are drawn differently in each
/// (SMP-08). The script subtag wins over the region (`zh-Hans-HK` is simplified); `zh`
/// alone is simplified. Noto CJK (Linux and others) first, then macOS's and Windows'
/// families. None for any other language.
pub fn cjk_families(lang: &str) -> &'static [&'static str] {
    let lang = lang.to_ascii_lowercase().replace('_', "-");
    let subtags: Vec<&str> = lang.split('-').collect();
    let traditional = match (subtags.contains(&"hans"), subtags.contains(&"hant")) {
        (true, _) => false,
        (_, true) => true,
        _ => subtags.iter().any(|tag| matches!(*tag, "tw" | "hk" | "mo")),
    };
    match subtags[0] {
        "ja" => &[
            "Noto Sans CJK JP",
            "Noto Sans JP",
            "Hiragino Sans",
            "Hiragino Kaku Gothic ProN",
            "Yu Gothic",
            "Meiryo",
            "Noto Serif CJK JP",
        ],
        "ko" => &[
            "Noto Sans CJK KR",
            "Noto Sans KR",
            "Apple SD Gothic Neo",
            "Malgun Gothic",
            "Noto Serif CJK KR",
        ],
        "zh" if traditional => &[
            "Noto Sans CJK TC",
            "Noto Sans TC",
            "PingFang TC",
            "Songti TC",
            "Microsoft JhengHei",
            "MingLiU",
            "AR PL UMing TW",
            "Noto Serif CJK TC",
        ],
        "zh" => &[
            "Noto Sans CJK SC",
            "Noto Sans SC",
            "PingFang SC",
            "Hiragino Sans GB",
            "Songti SC",
            "Microsoft YaHei",
            "SimSun",
            "WenQuanYi Zen Hei",
            "Noto Serif CJK SC",
        ],
        _ => &[],
    }
}

/// The date of an ISO `YYYY-MM-DD` text, if it is one.
pub(super) fn iso_date(text: &str) -> Option<(i32, u8, u8)> {
    let mut parts = text.trim().splitn(3, '-');
    let year = parts.next()?.parse().ok()?;
    let month = parts
        .next()?
        .parse()
        .ok()
        .filter(|m| (1..=12).contains(m))?;
    let day = parts
        .next()?
        .parse()
        .ok()
        .filter(|d| (1..=31).contains(d))?;
    Some((year, month, day))
}
