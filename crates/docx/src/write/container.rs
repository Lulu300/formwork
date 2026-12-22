//! Blocks that hold others or stand in a frame: lists, alerts and code blocks.

use formwork_core::profile::StyleRole;
use formwork_core::{Error, message};
use syntect::highlighting::Theme;

use super::numbering::MAX_LEVEL;
use super::table::html_only_table;
use super::xml::{
    HANGING, HIDDEN_MARK, Indent, ParaProps, RunProps, checkbox, element, esc, first_attr,
    first_element, push_text_run, text_run,
};
use super::{ALERT_BOOKMARK, CODE_BOOKMARK, Ctx, LIST_QUOTE_BOOKMARK, Part, Writer, code, xml};
use crate::math;
use crate::math::Display;
use crate::model::{AlertKind, Block, List, ListKind};
use crate::package::REL_STYLES;

/// Code blocks with at most this many lines are kept on one page (COD-09).
const KEEP_TOGETHER_LINES: usize = 10;

/// Lists with at most this many items, nested ones included, are kept on one page with
/// `layout.lists.keep_with_intro` (LAY-21).
const KEEP_TOGETHER_ITEMS: usize = 8;

/// The look of a callout style that a list in its alert takes as direct formatting, so
/// that the list stays inside the alert's border and shading (QUO-03).
#[derive(Clone, Default)]
pub(super) struct Callout {
    /// Its `w:pBdr` and `w:shd`.
    frame: String,
    /// Its `w:spacing`.
    spacing: String,
    /// Its left indent, in twips.
    left: u32,
    /// Its right indent, in twips.
    right: Option<u32>,
}

impl<'a> Writer<'a> {
    /// One `Code Block` paragraph per line, colored when `highlight` is set and the
    /// language is known (COD-01, COD-06). Short blocks stay on one page (COD-09).
    ///
    /// The language goes to the metadata (COD-04), and a hidden bookmark named after
    /// its index spans the paragraphs, so adjacent blocks stay apart on the way back (COD-02).
    pub(super) fn code_block(
        &mut self,
        out: &mut String,
        language: Option<&str>,
        highlight: bool,
        code: &str,
        ctx: Ctx,
    ) -> Result<(), Error> {
        let name = format!("{CODE_BOOKMARK}{}", self.code_languages.len());
        self.code_languages.push(language.map(str::to_owned));
        let start = out.len();
        let style = self.role(StyleRole::CodeBlock)?;
        let lines = match language.filter(|_| highlight) {
            Some(language) => code::highlight(code, Some(language), self.theme()),
            // Plain code needs no theme: the bundled ones stay unloaded.
            None => code::highlight(code, None, &Theme::default()),
        };
        let keep_together = lines.len() <= KEEP_TOGETHER_LINES;
        for (i, tokens) in lines.iter().enumerate() {
            let props = ParaProps {
                keep_next: keep_together && i + 1 < lines.len(),
                indent: ctx.indent_for(StyleRole::CodeBlock),
                ..ParaProps::styled(&style)
            };
            let mut runs = String::new();
            for token in tokens {
                let props = RunProps {
                    color: token.color.clone(),
                    bold: token.bold,
                    italic: token.italic,
                    ..RunProps::default()
                };
                push_text_run(&mut runs, &props, &token.text);
            }
            self.paragraph(out, &props, &runs);
        }
        self.wrap_in_bookmark(out, start, &name);
        Ok(())
    }

    /// Whether the last visible paragraph in `out` is a code block line, bookmark tags
    /// apart (COD-12). Hidden paragraphs, such as HTML comments, take no room in Word.
    pub(super) fn ends_with_code(&mut self, out: &str) -> Result<bool, Error> {
        if self.code_languages.is_empty() {
            // No code block written yet.
            return Ok(false);
        }
        let style = self.role(StyleRole::CodeBlock)?;
        let code_line = format!(r#"<w:p><w:pPr><w:pStyle w:val="{}"/>"#, esc(&style));
        let hidden = format!("{HIDDEN_MARK}</w:pPr>");
        let mut rest = without_trailing_bookmarks(out);
        while rest.ends_with("</w:p>")
            && let Some(at) = rest.rfind("<w:p>")
        {
            let last = &rest[at..];
            if !last.contains(&hidden) {
                return Ok(last.starts_with(&code_line));
            }
            rest = without_trailing_bookmarks(&rest[..at]);
        }
        Ok(false)
    }

    /// Wraps what was written to `out` since `start` in a hidden bookmark: its start
    /// goes into the first paragraph and its end into the last one, as Word places them.
    pub(super) fn wrap_in_bookmark(&mut self, out: &mut String, start: usize, name: &str) {
        if out.len() == start {
            return;
        }
        let id = self.next_bookmark_id;
        self.next_bookmark_id += 1;
        let end = format!(r#"<w:bookmarkEnd w:id="{id}"/>"#);
        match out.strip_suffix("</w:p>") {
            Some(body) => out.insert_str(body.len(), &end),
            None => out.push_str(&end),
        }
        let mut at = start;
        if out[at..].starts_with("<w:p>") {
            at += "<w:p>".len();
            if out[at..].starts_with("<w:pPr>") {
                at += out[at..].find("</w:pPr>").expect("closed w:pPr") + "</w:pPr>".len();
            }
        }
        out.insert_str(
            at,
            &format!(r#"<w:bookmarkStart w:id="{id}" w:name="{}"/>"#, esc(name)),
        );
    }

    /// A list with its own numbering instance (LST-01…04, LST-06). With
    /// `lists.keep_with_intro`, the item paragraphs of a short list, nested ones included,
    /// keep with the next one and their lines together, all but the last (LAY-21).
    pub(super) fn list(&mut self, out: &mut String, list: &List, ctx: Ctx) -> Result<(), Error> {
        // A list in a list item is part of the outer list's count.
        let outermost = self.layout.keep_list_intro && ctx.part == Part::Main && ctx.list.is_none();
        if outermost {
            let items = item_count(list);
            self.list_kept = if items <= KEEP_TOGETHER_ITEMS {
                items
            } else {
                0
            };
        }
        let mut level = ctx.list.map_or(0, |l| l + 1);
        if level > MAX_LEVEL {
            level = MAX_LEVEL;
            if !self.depth_warned {
                self.depth_warned = true;
                self.warn(message::lst_03_too_deep());
            }
        }
        let (role, ordered, start) = match list.kind {
            ListKind::Bullet => (StyleRole::ListBullet, false, 1),
            ListKind::Ordered { start } => (StyleRole::ListNumber, true, start),
        };
        let list_style = self.role(role)?;
        // Inside a quote the paragraphs look like the quote; the list style only
        // supplies the numbering (QUO-02).
        let style = if ctx.quote > 0 && !is_callout(ctx.role) {
            self.role(StyleRole::Quote)?
        } else {
            list_style.clone()
        };
        // Inside an alert the items keep the list style, which reads back as a list, and
        // take the callout's frame, so that they stay inside it (QUO-03).
        let callout = match is_callout(ctx.role) {
            true => Some(self.callout(ctx.role)?),
            false => None,
        };
        let num_id = self.numbering.instance(
            self.package,
            &list_style,
            ordered,
            level,
            start,
            &mut self.warnings,
        )?;
        let item_ctx = Ctx {
            list: Some(level),
            ..ctx
        };
        for item in &list.items {
            let (first, rest) = match item.content.split_first() {
                Some((Block::Paragraph(content), rest)) => (Some(content), rest),
                _ => (None, item.content.as_slice()),
            };
            let mut runs = String::new();
            if let Some(checked) = item.task {
                self.w14_parts.insert(ctx.part);
                runs += &checkbox(checked);
                runs += &text_run(&RunProps::default(), " ");
            }
            if let Some(content) = first {
                runs += &self.inlines(content, &RunProps::default(), item_ctx)?;
            }
            let kept = self.list_kept > 1;
            self.list_kept = self.list_kept.saturating_sub(1);
            let props = ParaProps {
                keep_next: kept,
                keep_lines: kept,
                num: Some((level, num_id)),
                // Inside a quote, the quote indent adds to the list indent (QUO-02).
                indent: (ctx.quote > 0 && callout.is_none()).then_some(Indent {
                    left: item_ctx.indent(),
                    hanging: HANGING,
                }),
                ..ParaProps::styled(&style)
            };
            let mut ppr = props.xml();
            if let Some(callout) = &callout {
                // The number starts where the callout text does, one step in per level.
                let outer = Ctx { list: None, ..ctx };
                let left = outer.callout_left() + xml::INDENT_STEP * u32::from(level) + HANGING;
                let right = callout
                    .right
                    .map(|right| format!(r#" w:right="{right}""#))
                    .unwrap_or_default();
                let end = ppr.len() - "</w:pPr>".len();
                ppr.insert_str(
                    end,
                    &format!(
                        r#"{}<w:ind w:left="{left}"{right} w:hanging="{HANGING}"/>"#,
                        callout.spacing
                    ),
                );
                let at = ppr.find("</w:numPr>").expect("numbered") + "</w:numPr>".len();
                ppr.insert_str(at, &callout.frame);
            }
            self.paragraph_xml(out, &ppr, &runs);
            // Continuation blocks: indented under the item, without a number (LST-04).
            self.blocks(out, rest, item_ctx)?;
        }
        if outermost {
            self.list_kept = 0;
        }
        Ok(())
    }

    /// An alert: a bold label line, then the content, all in the callout style (QUO-03).
    /// The alert is wrapped in a hidden bookmark, also inside a quote (QUO-05).
    pub(super) fn alert(
        &mut self,
        out: &mut String,
        kind: AlertKind,
        content: &[Block],
        ctx: Ctx,
    ) -> Result<(), Error> {
        let (role, label) = match kind {
            AlertKind::Note => (StyleRole::CalloutNote, "Note"),
            AlertKind::Tip => (StyleRole::CalloutTip, "Tip"),
            AlertKind::Important => (StyleRole::CalloutImportant, "Important"),
            AlertKind::Warning => (StyleRole::CalloutWarning, "Warning"),
            AlertKind::Caution => (StyleRole::CalloutCaution, "Caution"),
        };
        let bold = RunProps {
            bold: true,
            ..RunProps::default()
        };
        let alert_left = match ctx.alert {
            0 => self.callout(role)?.left,
            _ => ctx.alert_left,
        };
        let inner = Ctx {
            role,
            alert: ctx.alert.saturating_add(1),
            alert_left,
            ..ctx
        };
        let start = out.len();
        self.styled_paragraph(out, role, inner, &text_run(&bold, label))?;
        self.blocks(out, content, inner)?;
        // In a list item, the alert is marked as a quote there: not restored, reported.
        let prefix = match ctx.list {
            Some(_) => LIST_QUOTE_BOOKMARK,
            None => ALERT_BOOKMARK,
        };
        self.quote_marks += 1;
        let name = format!("{prefix}{}", self.quote_marks);
        self.wrap_in_bookmark(out, start, &name);
        Ok(())
    }

    /// The look of the callout style of `role`, from the styles part (QUO-03).
    fn callout(&mut self, role: StyleRole) -> Result<Callout, Error> {
        let id = self.role(role)?;
        if let Some(callout) = self.callouts.get(&id) {
            return Ok(callout.clone());
        }
        let styles = match self.package.main_related(REL_STYLES)? {
            Some(part) => self.package.part_str(&part).unwrap_or_default(),
            None => "",
        };
        let ppr = element(styles, "style", "styleId", &id).and_then(|s| first_element(s, "pPr"));
        let callout = ppr.map_or_else(Callout::default, |ppr| {
            let twips = |attr| first_attr(ppr, "ind", attr).and_then(|v| v.parse().ok());
            let part = |name| first_element(ppr, name).unwrap_or_default();
            Callout {
                frame: format!("{}{}", part("pBdr"), part("shd")),
                // Not the character spacing of the paragraph mark (`w:val`).
                spacing: Some(part("spacing"))
                    .filter(|spacing| !spacing.contains("w:val"))
                    .unwrap_or_default()
                    .to_owned(),
                left: twips("left").unwrap_or(0),
                right: twips("right"),
            }
        });
        self.callouts.insert(id, callout.clone());
        Ok(callout)
    }
}

/// The items of `list`, those of the lists nested in its items included (LAY-21).
fn item_count(list: &List) -> usize {
    list.items
        .iter()
        .map(|item| {
            let nested: usize = item
                .content
                .iter()
                .map(|block| match block {
                    Block::List(list) => item_count(list),
                    _ => 0,
                })
                .sum();
            1 + nested
        })
        .sum()
}

/// Gives the last paragraph of `xml` from `start` a `w:keepNext`, right after its style as
/// the schema orders it, unless it has one (LAY-21).
pub(super) fn keep_last_with_next(xml: &mut String, start: usize) {
    const KEEP_NEXT: &str = "<w:keepNext/>";
    let Some(found) = xml[start..].rfind("<w:p>") else {
        return;
    };
    let at = start + found + "<w:p>".len();
    let Some(props) = xml[at..].strip_prefix("<w:pPr>") else {
        xml.insert_str(at, &format!("<w:pPr>{KEEP_NEXT}</w:pPr>"));
        return;
    };
    let style = match props.strip_prefix("<w:pStyle ") {
        Some(rest) => rest
            .find("/>")
            .map_or(0, |end| "<w:pStyle ".len() + end + 2),
        None => 0,
    };
    let insert = at + "<w:pPr>".len() + style;
    if !xml[insert..].starts_with(KEEP_NEXT) {
        xml.insert_str(insert, KEEP_NEXT);
    }
}

/// Whether `role` is the style of an alert's paragraphs (QUO-03).
fn is_callout(role: StyleRole) -> bool {
    matches!(
        role,
        StyleRole::CalloutNote
            | StyleRole::CalloutTip
            | StyleRole::CalloutImportant
            | StyleRole::CalloutWarning
            | StyleRole::CalloutCaution
    )
}

/// Whether the first paragraph `block` writes shows text that can follow the number of
/// its footnote: a paragraph, a heading, a list item, an alert's label, also inside quotes.
pub(super) fn starts_with_text(block: &Block) -> bool {
    match block {
        Block::Paragraph(_) | Block::Heading { .. } | Block::List(_) | Block::Alert { .. } => true,
        Block::Quote(content) => content.first().is_some_and(starts_with_text),
        _ => false,
    }
}

/// Whether the first thing `block` writes is a table, also inside quotes (TBL-10).
pub(super) fn starts_with_table(block: &Block) -> bool {
    match block {
        Block::Table(_) => true,
        Block::Html(html) => html_only_table(html).is_some(),
        Block::Quote(content) => content.first().is_some_and(starts_with_table),
        _ => false,
    }
}

/// Whether the last thing in `xml` is a table, bookmark tags apart (TBL-10).
pub(super) fn ends_with_table(xml: &str) -> bool {
    without_trailing_bookmarks(xml).ends_with("</w:tbl>")
}

/// Whether the first thing `block` writes is a code block, also inside quotes (COD-12).
/// A refused display formula is written as one (MTH-02).
pub(super) fn starts_with_code(block: &Block) -> bool {
    match block {
        Block::CodeBlock { .. } => true,
        Block::Math(latex) => math::to_omml(latex, Display::Block).is_err(),
        Block::Quote(content) => content.first().is_some_and(starts_with_code),
        _ => false,
    }
}

/// `xml` without the bookmark tags it ends with.
fn without_trailing_bookmarks(xml: &str) -> &str {
    let mut rest = xml;
    while rest.ends_with("/>")
        && let Some(at) = rest.rfind('<')
        && (rest[at..].starts_with("<w:bookmarkEnd") || rest[at..].starts_with("<w:bookmarkStart"))
    {
        rest = &rest[..at];
    }
    rest
}
