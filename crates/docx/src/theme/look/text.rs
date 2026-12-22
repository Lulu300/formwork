//! The texts a profile sets in the places of a theme.

use formwork_core::{Output, Profile, Warning, message};

use super::Look;
use super::front::long_date;
use crate::markdown::parse_with_math;
use crate::model::{Block, Inline, push_inline};
use crate::theme::{ThemeInput, html_lines, table_grid};
use crate::write::plain_text;

impl Look {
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
