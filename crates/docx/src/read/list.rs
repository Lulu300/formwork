//! List items gathered into nested lists.

use formwork_core::message;

use super::styles::Role;
use super::{Para, Reader};
use crate::model::{Block, Inline, List, ListItem};

impl<'a> Reader<'a> {
    /// Builds the lists of a run of list items and continuation paragraphs (LST-03…08).
    pub(super) fn lists(&mut self, mut run: Vec<Para>, blocks: &mut Vec<Block>) {
        if run.iter().any(|p| p.fake) {
            self.warn(message::lst_07_typed());
        }
        // A list cannot skip a level: each item is at most one level below the previous one.
        let mut previous = None;
        for list in run.iter_mut().filter_map(|p| p.list.as_mut()) {
            list.level = previous.map_or(0, |p: u32| list.level.min(p + 1));
            previous = Some(list.level);
        }
        let mut position = 0;
        blocks.extend(self.list_level(&mut run, &mut position, 0));
    }

    /// Reads the lists at `level`, until an item of a shallower level.
    ///
    /// A new list starts when the kind changes (LST-08) or, at the top level, when
    /// the numbering instance changes, since each Markdown list has its own.
    fn list_level(&mut self, run: &mut [Para], position: &mut usize, level: u32) -> Vec<Block> {
        let mut lists: Vec<List> = Vec::new();
        let mut current_num = String::new();
        while let Some(list_ref) = run.get(*position).and_then(|p| p.list.clone()) {
            if list_ref.level < level {
                break;
            }
            let mut content = run[*position].take_blocks();
            // An item that starts with another block has no text of its own (LST-04).
            content.retain(|block| !matches!(block, Block::Paragraph(c) if c.is_empty()));
            *position += 1;
            let same_list = lists.last().is_some_and(|l| {
                std::mem::discriminant(&l.kind) == std::mem::discriminant(&list_ref.kind)
            }) && (level > 0 || current_num == list_ref.num_id);
            if !same_list {
                lists.push(List {
                    kind: list_ref.kind,
                    items: Vec::new(),
                });
            }
            current_num = list_ref.num_id;
            let mut item = ListItem {
                task: list_ref.task,
                content,
            };
            self.item_body(run, position, level, &mut item);
            if let Some(list) = lists.last_mut() {
                list.items.push(item);
            }
        }
        lists.into_iter().map(Block::List).collect()
    }

    /// Adds continuation paragraphs and nested lists to a list item.
    fn item_body(
        &mut self,
        run: &mut [Para],
        position: &mut usize,
        level: u32,
        item: &mut ListItem,
    ) {
        while let Some(next) = run.get(*position) {
            match &next.list {
                Some(list) if list.level > level => {
                    item.content
                        .extend(self.list_level(run, position, level + 1));
                }
                Some(_) => break,
                None => {
                    let start = *position;
                    while run.get(*position).is_some_and(|p| p.list.is_none()) {
                        *position += 1;
                    }
                    let blocks = self.continuation(&mut run[start..*position]);
                    item.content.extend(blocks);
                }
            }
        }
    }

    /// Continuation paragraphs of a list item: text and code (LST-04).
    fn continuation(&mut self, paragraphs: &mut [Para]) -> Vec<Block> {
        let mut blocks = Vec::new();
        let mut code: Vec<Vec<Inline>> = Vec::new();
        let mut index = None;
        for para in paragraphs {
            if !code.is_empty() && (para.role != Role::CodeBlock || para.code_start) {
                blocks.push(self.code_block(index, &std::mem::take(&mut code)));
            }
            if para.role == Role::CodeBlock {
                if code.is_empty() {
                    index = para.code;
                }
                code.push(std::mem::take(&mut para.content));
            } else {
                blocks.extend(para.take_blocks());
            }
        }
        if !code.is_empty() {
            blocks.push(self.code_block(index, &code));
        }
        blocks
    }
}

/// True when `next` belongs to the same group as `first` (list, code, quote, alert).
/// A paragraph that starts a bookmarked code block, or follows a code separator, starts
/// a new group (COD-02, COD-12).
/// Inside a quote range, an indented quote paragraph continues a list item (QUO-02);
/// elsewhere it is a quote of its own, and so are the list items of a quote in a list
/// item.
pub(super) fn continues(first: &Para, next: &Para, in_quote: bool) -> bool {
    if first.list.is_some() {
        let role = matches!(next.role, Role::Body | Role::CodeBlock)
            || (in_quote && next.role == Role::Quote);
        let same_quote = in_quote || (first.role == Role::Quote) == (next.role == Role::Quote);
        (next.list.is_some() && same_quote) || (next.indent > 0 && role)
    } else {
        next.list.is_none() && next.role == first.role && !next.code_start
    }
}
