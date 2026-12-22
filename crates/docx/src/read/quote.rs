//! Quotes and alerts: their bookmarks, their nesting and their labels.

use formwork_core::message;

use super::styles::Role;
use super::xml::Node;
use super::{Item, Label, Para, Reader, STEP, Scope, flat_text};
use crate::markdown::MAX_DEPTH;
use crate::model::{AlertKind, Block, Inline};
use crate::write::{ALERT_BOOKMARK, LIST_QUOTE_BOOKMARK, QUOTE_BOOKMARK};

impl<'a> Reader<'a> {
    /// The quote bound a bookmark element marks, if it bounds a Formwork quote (QUO-02)
    /// or alert (QUO-05). A quote inside a list item is not restored: its bookmark raises
    /// a warning, and only tells its list items apart. A range opened inside
    /// [`MAX_DEPTH`] others is flattened into them, with a warning.
    pub(super) fn quote_bound(&mut self, bookmark: &Node) -> Option<Item> {
        let id = bookmark.attr("w:id")?.to_owned();
        let name = bookmark.attr("w:name").unwrap_or_default();
        match bookmark.name.as_str() {
            "w:bookmarkStart"
                if name.starts_with(QUOTE_BOOKMARK) || name.starts_with(ALERT_BOOKMARK) =>
            {
                if self.open_quotes.len() >= MAX_DEPTH {
                    self.warn_once(message::htm_01_too_deep(MAX_DEPTH));
                    return None;
                }
                if !self.open_quotes.insert(id.clone()) {
                    return None;
                }
                let alert = name.starts_with(ALERT_BOOKMARK);
                Some(Item::QuoteStart { id, alert })
            }
            "w:bookmarkStart" if name.starts_with(LIST_QUOTE_BOOKMARK) => {
                self.warn(message::quo_02_in_list());
                self.open_list_quotes.insert(id);
                None
            }
            "w:bookmarkEnd" if self.open_quotes.remove(&id) => Some(Item::QuoteEnd(id)),
            "w:bookmarkEnd" => {
                self.open_list_quotes.remove(&id);
                None
            }
            _ => None,
        }
    }

    /// A quote from a run of `Quote` paragraphs; deeper indents were nested quotes (QUO-01).
    pub(super) fn quote(&mut self, paragraphs: Vec<Para>) -> Block {
        let first_indent = paragraphs[0].indent;
        if paragraphs.iter().any(|p| p.indent != first_indent) {
            self.warn_nested_quote();
        }
        Block::Quote(
            paragraphs
                .into_iter()
                .flat_map(|mut p| p.take_blocks())
                .collect(),
        )
    }

    /// A quote rebuilt from the items between its bookmarks, with the lists and code
    /// it holds (QUO-02). Nested quotes are flattened into it (QUO-01).
    pub(super) fn marked_quote(&mut self, mut items: Vec<Item>) -> Block {
        // The quote indents everything it holds by one step: without it, lists and
        // code read as they do outside a quote.
        for item in &mut items {
            if let Item::Para(para) = item {
                para.indent = (para.indent - STEP).max(0);
            }
        }
        if has_nested_quote(&items) {
            self.warn_nested_quote();
        }
        let content = self
            .group(items, Scope::Quote)
            .into_iter()
            .flat_map(|block| match block {
                Block::Quote(content) => content,
                block => vec![block],
            })
            .collect();
        Block::Quote(content)
    }

    /// An alert rebuilt from the items between its bookmarks: the blocks that are not
    /// in the callout style, such as code and lists, go back into it (QUO-05). When the
    /// label paragraph lost its style in Word, the blocks stay as they read. An alert
    /// nested in it, with a range of its own, stays an alert of its own.
    pub(super) fn marked_alert(&mut self, items: Vec<Item>) -> Vec<Block> {
        // The blocks of the nested ranges, which come through grouping in order.
        let mut nested = Vec::new();
        let mut flat = Vec::new();
        for item in nest_quotes(items) {
            match item {
                Item::Quote {
                    content,
                    alert: true,
                } => {
                    for block in self.marked_alert(content) {
                        nested.push(block.clone());
                        flat.push(Item::Block(block));
                    }
                }
                item => flat.push(item),
            }
        }
        let mut blocks = self.group(flat, Scope::Alert);
        let rest: Vec<Block> = blocks.drain(1.min(blocks.len())..).collect();
        let mut next_nested = 0;
        let Some(Block::Alert { kind, content }) = blocks.first_mut() else {
            blocks.extend(rest);
            return blocks;
        };
        for block in rest {
            if nested.get(next_nested) == Some(&block) {
                next_nested += 1;
                content.push(block);
                continue;
            }
            match block {
                // Callout paragraphs after a code block or a list read as an alert of their own.
                Block::Alert {
                    kind: more,
                    content: paragraphs,
                } if more == *kind => content.extend(paragraphs),
                block => content.push(block),
            }
        }
        blocks
    }

    fn warn_nested_quote(&mut self) {
        self.warn_once(message::quo_01_nested());
    }
}

/// True when the items of a quote hold a nested quote (QUO-01): a quote paragraph indented
/// deeper than the quote's own content. Content indents are read after the quote's own step:
/// a list item at level `n` sits `n + 1` steps in, and its continuation paragraphs at the
/// same indent as the item.
fn has_nested_quote(items: &[Item]) -> bool {
    // Indent of the list item the following paragraphs continue.
    let mut item_indent = None;
    items.iter().any(|item| {
        let Item::Para(p) = item else {
            item_indent = None;
            return false;
        };
        let quote = p.role == Role::Quote;
        if let Some(list) = &p.list {
            let level = i32::try_from(list.level).expect("list levels are capped at MAX_LEVEL");
            let own = STEP * (level + 1);
            item_indent = Some(p.indent.max(own));
            return quote && p.indent > own;
        }
        match item_indent {
            // A nested quote sits deeper than the item, or off the step grid (see `Ctx::indent`).
            Some(indent) if p.indent > 0 => quote && (p.indent > indent || p.indent % STEP != 0),
            _ => {
                item_indent = None;
                quote && p.indent > 0
            }
        }
    })
}

/// Folds the items between the bounds of each Formwork quote or alert into one item
/// (QUO-02, QUO-05). An alert inside a quote is folded inside the quote's item. A bound
/// without its pair is dropped, its items left in place: styles decide there.
pub(super) fn nest_quotes(items: Vec<Item>) -> Vec<Item> {
    let mut out = Vec::new();
    let mut open: Vec<(String, bool, Vec<Item>)> = Vec::new();
    for item in items {
        match item {
            Item::QuoteStart { id, alert } => open.push((id, alert, Vec::new())),
            Item::QuoteEnd(id) => {
                let Some(depth) = open.iter().rposition(|(start, _, _)| *start == id) else {
                    continue;
                };
                while open.len() > depth + 1 {
                    close_unpaired(&mut open, &mut out);
                }
                if let Some((_, alert, content)) = open.pop() {
                    add_item(&mut open, &mut out, Item::Quote { content, alert });
                }
            }
            item => add_item(&mut open, &mut out, item),
        }
    }
    while !open.is_empty() {
        close_unpaired(&mut open, &mut out);
    }
    out
}

/// Adds an item to the innermost open range, else to `out`.
fn add_item(open: &mut [(String, bool, Vec<Item>)], out: &mut Vec<Item>, item: Item) {
    match open.last_mut() {
        Some((_, _, content)) => content.push(item),
        None => out.push(item),
    }
}

/// Drops the innermost open range, whose end is missing: its items go to the range around it.
fn close_unpaired(open: &mut Vec<(String, bool, Vec<Item>)>, out: &mut Vec<Item>) {
    if let Some((_, _, content)) = open.pop() {
        for item in content {
            add_item(open, out, item);
        }
    }
}

/// An alert from callout paragraphs. Its first line is the type label when `rule`
/// accepts it (QUO-03).
pub(super) fn alert(kind: AlertKind, mut paragraphs: Vec<Para>, rule: Label) -> Block {
    let label = format!("{kind:?}").to_lowercase();
    if let Some(first) = paragraphs
        .first_mut()
        .map(|p| &mut p.content)
        .filter(|_| rule != Label::None)
    {
        let split = first
            .iter()
            .position(|i| matches!(i, Inline::LineBreak))
            .unwrap_or(first.len());
        let head = &first[..split];
        if flat_text(head)
            .trim()
            .trim_end_matches(':')
            .eq_ignore_ascii_case(&label)
            && (rule == Label::Any || is_bold(head))
        {
            first.drain(..(split + 1).min(first.len()));
        }
    }
    Block::Alert {
        kind,
        content: paragraphs
            .iter_mut()
            .flat_map(Para::take_blocks)
            .filter(|block| !matches!(block, Block::Paragraph(c) if c.is_empty()))
            .collect(),
    }
}

/// Whether inlines are bold text, apart from spaces.
fn is_bold(inlines: &[Inline]) -> bool {
    inlines.iter().any(|i| matches!(i, Inline::Strong(_)))
        && inlines.iter().all(|i| match i {
            Inline::Strong(_) => true,
            Inline::Text(text) => text.trim().is_empty(),
            _ => false,
        })
}
