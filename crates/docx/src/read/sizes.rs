//! Sizes a Word document holds and Markdown does not: column widths (TBL-06), and the size
//! of pictures (IMG-02) and diagrams (MER-01).
//!
//! A size is lost when Formwork would write another one, so each is compared with what the
//! writer gives the same content. A document Formwork wrote then gives no warning, also
//! once Word or LibreOffice saved it: LibreOffice writes the widths it draws into every
//! cell, rounded.

use std::collections::HashMap;

use formwork_core::warning::Location;
use formwork_core::{Error, Warning, message};

use super::inline::own_indent;
use super::table::grid_span;
use super::xml::Node;
use super::{Reader, Role, STEP};
use crate::html_table::HtmlTable;
use crate::package::Package;
use crate::write::grid::{CellText, estimate};
use crate::write::image::{self, EMU_PER_TWIP};
use crate::write::xml::HANGING;

/// Widths this close are the same, in twips: one point, which nobody sets on purpose.
const SAME_WIDTH: u32 = 20;
/// Picture sides this close are the same, in EMUs: one pixel, which nobody sets on purpose.
/// LibreOffice makes the smallest pictures half a pixel larger.
const SAME_SIDE: u64 = 9525;
/// The same for a picture at a share of the text width: LibreOffice rounds to a twip, and
/// more would take too many sizes set in Word for one of the shares.
const SAME_SHARE: u64 = EMU_PER_TWIP;
/// The shares of the text width `images.max_width` may set, in percent (LAY-13).
const SHARES: std::ops::RangeInclusive<u8> = 10..=100;

/// Sizes of one kind that were dropped: how many, and where the first one is.
#[derive(Default)]
struct Dropped {
    count: usize,
    first: Option<Location>,
}

impl Dropped {
    fn add(&mut self, location: Option<&Location>) {
        if self.count == 0 {
            self.first = location.cloned();
        }
        self.count += 1;
    }
}

/// What telling a dropped size takes, and the sizes dropped so far.
pub(super) struct Sizes {
    /// Width of the page's text, in twips.
    text_width: u32,
    /// Height of the page's text, in twips.
    text_height: u32,
    /// The indents, in twips, the writer may have placed the paragraph being read at.
    indents: Vec<u32>,
    /// The indent, in twips, of the last alert paragraph read; 0 outside nested alerts.
    alert_indent: u32,
    /// The native size of each image part met, in pixels.
    native: HashMap<String, Option<(f64, f64)>>,
    tables: Dropped,
    pictures: Dropped,
}

impl Sizes {
    pub(super) fn new(package: &Package) -> Result<Self, Error> {
        Ok(Self {
            text_width: crate::write::text_width(package)?,
            text_height: crate::write::text_height(package)?,
            indents: vec![0],
            alert_indent: 0,
            native: HashMap::new(),
            tables: Dropped::default(),
            pictures: Dropped::default(),
        })
    }

    /// Sets the possible indents of the paragraph being read and gives those set before.
    pub(super) fn enter_paragraph(&mut self, indents: Vec<u32>) -> Vec<u32> {
        std::mem::replace(&mut self.indents, indents)
    }
}

impl Reader<'_> {
    /// The indents, in twips, the writer takes off the room of a picture in a paragraph of
    /// `role` with the properties `ppr`: the paragraph's own indent, else that of its list
    /// level or quote. A list item in an alert is indented from the text of the alert, and
    /// a quote in a nested alert from the indent of the alert, which its label has.
    pub(super) fn indents_of(&mut self, role: Role, ppr: Option<&Node>) -> Vec<u32> {
        let own = own_indent(ppr);
        let list = self.list_of(role, ppr);
        let twips = |indent: i32| u32::try_from(indent).unwrap_or(0);
        if matches!(role, Role::Callout(_)) && list.is_none() {
            self.sizes.alert_indent = twips(own);
        }
        match (list, own) {
            (Some(list), own) => {
                vec![
                    twips(STEP) * (list.level + 1),
                    twips(own),
                    twips(own) + HANGING,
                ]
            }
            (None, 0) if role == Role::Quote => {
                vec![twips(STEP), twips(STEP) + self.sizes.alert_indent]
            }
            (None, own) => vec![twips(own)],
        }
    }

    /// Whether the picture `drawing` shows of the image `part` has another size than the
    /// writer gives it: its native one, capped to the room of its paragraph, or to the
    /// share of it that a layout may set. Any share counts: the profile may have changed
    /// since. False when either size cannot be told.
    pub(super) fn is_resized(&mut self, drawing: &Node, part: &str, data: &[u8]) -> bool {
        let Some(shown) = extents(drawing).next() else {
            return false;
        };
        let native =
            *(self.sizes.native.entry(part.to_owned())).or_insert_with(|| image::native_size(data));
        let Some(native) = native else {
            return false;
        };
        let same = |max_width: u64, max_height: u64, near: u64| {
            let (written, _) = image::extent(native, max_width, max_height);
            written.0.abs_diff(shown.0) <= near && written.1.abs_diff(shown.1) <= near
        };
        let diagram_height = image::max_diagram_height(self.sizes.text_height);
        let as_written = self.sizes.indents.iter().any(|indent| {
            let room = self.sizes.text_width.saturating_sub(*indent);
            SHARES.rev().any(|share| {
                let width = image::max_width(room, share);
                let near = if share == 100 { SAME_SIDE } else { SAME_SHARE };
                same(width, u64::MAX, near) || same(width, diagram_height, near)
            })
        });
        !as_written
    }

    /// Counts a picture whose size is dropped (IMG-02).
    pub(super) fn count_resized_picture(&mut self) {
        if !self.in_toc() {
            self.sizes.pictures.add(self.location.as_ref());
        }
    }

    /// Counts the table `node`, read as `table` from `rows`, when its columns have widths
    /// of their own (TBL-06): neither equal, as a table over the whole page has them, nor
    /// those the writer estimates for a table that fits its content (LAY-04).
    pub(super) fn table_widths(&mut self, node: &Node, rows: &[&Node], table: &HtmlTable) {
        let properties = node.child("w:tblPr");
        let indent = properties
            .and_then(|p| p.child("w:tblInd"))
            .and_then(|indent| indent.attr("w:w")?.parse().ok())
            .unwrap_or(0);
        let available = self.sizes.text_width.saturating_sub(indent);
        let cells = placed_cells(node, rows, available);
        let widths = || cells.iter().filter_map(|cell| Some((cell, cell.width?)));
        let each = || widths().map(|(cell, width)| width / u32::try_from(cell.span).unwrap_or(1));
        let (Some(least), Some(most)) = (each().min(), each().max()) else {
            return;
        };
        if most - least <= SAME_WIDTH {
            return;
        }
        let mut table = self.with_stored_formulas(table.clone());
        let grid = table.layout();
        let columns = grid.first().map_or(1, Vec::len).max(1);
        let mut texts = Vec::new();
        for cell in &cells {
            // A cell continuing a vertical merge has the content of the one that starts it.
            let Some(&(row, index)) = grid.get(cell.row).and_then(|r| r.get(cell.column)) else {
                continue;
            };
            if row == cell.row {
                let content = &table.rows[row][index].content;
                let header = row < table.header_rows;
                texts.push(CellText::new(
                    content,
                    cell.column,
                    cell.span,
                    header,
                    cell.picture,
                ));
            }
        }
        let estimated = estimate(&texts, columns, available);
        let as_written = widths().all(|(cell, width)| {
            let columns = estimated.iter().skip(cell.column).take(cell.span);
            columns.sum::<u32>().abs_diff(width) <= SAME_WIDTH
        });
        if !as_written && !self.in_toc() {
            self.sizes.tables.add(self.location.as_ref());
        }
    }

    /// Warns about the sizes dropped, once per document and kind.
    pub(super) fn warn_sizes(&mut self) {
        let tables = std::mem::take(&mut self.sizes.tables);
        let pictures = std::mem::take(&mut self.sizes.pictures);
        for (dropped, text) in [
            (tables, message::tbl_06_widths as fn(usize) -> _),
            (pictures, message::img_02_size),
        ] {
            if dropped.count > 0 {
                let mut warning = Warning::new(text(dropped.count));
                if let Some(location) = dropped.first {
                    warning = warning.at(location);
                }
                self.warnings.push(warning);
            }
        }
    }
}

/// A cell of a Word table on its grid.
struct PlacedCell {
    row: usize,
    /// The first grid column of the cell.
    column: usize,
    /// The grid columns it spans, at least 1.
    span: usize,
    /// The width it asks for, in twips; `None` for an automatic one.
    width: Option<u32>,
    /// Its widest picture, in twips.
    picture: u32,
}

/// The cells of the `rows` of `table`, which has `available` twips. A cell takes its own
/// width, else that of its grid columns when the table keeps its grid as it is.
fn placed_cells(table: &Node, rows: &[&Node], available: u32) -> Vec<PlacedCell> {
    let fixed = table
        .child("w:tblPr")
        .and_then(|p| p.child("w:tblLayout"))
        .is_some_and(|layout| layout.attr("w:type") == Some("fixed"));
    let grid: Vec<u32> = table
        .child("w:tblGrid")
        .filter(|_| fixed)
        .into_iter()
        .flat_map(Node::elements)
        .filter_map(|column| column.attr("w:w")?.parse().ok())
        .collect();
    let mut placed = Vec::new();
    for (row, tr) in rows.iter().enumerate() {
        let mut column: usize = tr
            .child("w:trPr")
            .and_then(|p| p.child_val("w:gridBefore")?.parse().ok())
            .unwrap_or(0);
        for cell in tr.elements().filter(|c| c.name == "w:tc") {
            let span = grid_span(cell);
            let of_grid = || {
                grid.get(column..column.saturating_add(span))
                    .map(|c| c.iter().sum())
            };
            placed.push(PlacedCell {
                row,
                column,
                span,
                width: preferred_width(cell, available).or_else(of_grid),
                picture: extents(cell)
                    .map(|(width, _)| u32::try_from(width / EMU_PER_TWIP).unwrap_or(u32::MAX))
                    .max()
                    .unwrap_or(0),
            });
            column = column.saturating_add(span);
        }
    }
    placed
}

/// The width the `cell` of a table with `available` twips asks for, in twips; `None` for
/// an automatic one. A `pct` width counts fiftieths of a percent.
fn preferred_width(cell: &Node, available: u32) -> Option<u32> {
    let width = cell.child("w:tcPr")?.child("w:tcW")?;
    let value: u32 = width.attr("w:w")?.parse().ok().filter(|w| *w > 0)?;
    match width.attr("w:type") {
        Some("dxa") | None => Some(value),
        Some("pct") => u32::try_from(u64::from(available) * u64::from(value) / 5000).ok(),
        _ => None,
    }
}

/// The width and height of each picture in `node`, in EMUs.
fn extents(node: &Node) -> impl Iterator<Item = (u64, u64)> {
    node.descendants("wp:extent", &[])
        .into_iter()
        .filter_map(|extent| {
            let side = |name| extent.attr(name)?.parse().ok();
            Some((side("cx")?, side("cy")?))
        })
}
