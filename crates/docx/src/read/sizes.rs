//! Sizes a Word document holds and Markdown does not: column widths (TBL-06), and the size
//! and the crop of pictures (IMG-02) and diagrams (MER-01).
//!
//! Only a size somebody set is worth a warning. One that Formwork writes, or that Word or
//! LibreOffice may have worked out while saving, gives none: a false warning on a document
//! nobody changed is worse than a missed one.

use std::collections::{HashMap, HashSet};

use formwork_core::warning::Location;
use formwork_core::{Error, Warning, message};

use super::inline::own_indent;
use super::table::grid_span;
use super::xml::Node;
use super::{Reader, Role, STEP};
use crate::html_table::MAX_COLUMNS;
use crate::package::Package;
use crate::write::image::{self, EMU_PER_TWIP};
use crate::write::xml::HANGING;

/// Widths this close are the same, in twips: one point, which nobody sets on purpose.
const SAME_WIDTH: u32 = 20;
/// How far from a share of the room Word writes a column it has split or joined, in twips:
/// half a point. Word was up to 9.3 away, for two columns of three joined in every row.
const ROUNDING: u32 = 10;
/// The most shares of the room a width that far from one is still taken for, which covers
/// a column split in two among up to six: with more, widths people type in whole
/// centimetres would pass too.
const ROUNDED_SHARES: u32 = 12;
/// Picture sides this close are the same, in EMUs: LibreOffice rounds the page, its margins
/// and the picture to a twip each.
const SAME_SIDE: u64 = 3 * EMU_PER_TWIP;
/// The shortest side LibreOffice gives a picture, in EMUs.
const LEAST_SIDE: u64 = 23 * EMU_PER_TWIP;
/// The shares of the text width `images.max_width` may set, in percent (LAY-13).
const SHARES: std::ops::RangeInclusive<u8> = 10..=100;

/// A crop below this is none, in thousandths of a percent of the side: a thousandth of the
/// picture, which nobody sees and a rounding may give.
const LEAST_CROP: f64 = 100.0;

/// What somebody did to a picture, that Markdown cannot hold.
#[derive(Clone, Copy)]
pub(super) enum Change {
    /// Cropped, which changes its size too.
    Cropped,
    Resized,
}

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
    resized: Dropped,
    cropped: Dropped,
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
            resized: Dropped::default(),
            cropped: Dropped::default(),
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
    /// since. So does any reduced size about as tall as the page, the cap of a diagram, as
    /// LibreOffice may change the margins. False when either size cannot be told.
    pub(super) fn is_resized(&mut self, drawing: &Node, part: &str, data: &[u8]) -> bool {
        let Some(shown) = extents(drawing).next() else {
            return false;
        };
        let native =
            *(self.sizes.native.entry(part.to_owned())).or_insert_with(|| image::native_size(data));
        let Some(native) = native else {
            return false;
        };
        let near = |a: u64, b: u64| a.max(LEAST_SIDE).abs_diff(b.max(LEAST_SIDE)) <= SAME_SIDE;
        let written = |max_width: u64, max_height: u64| {
            let (size, _) = image::extent(native, max_width, max_height);
            near(size.0, shown.0) && near(size.1, shown.1)
        };
        let page = u64::from(self.sizes.text_height) * EMU_PER_TWIP;
        let fills_page = shown.1 >= page / 10 * 9 && written(u64::MAX, shown.1);
        let capped = self.sizes.indents.iter().any(|indent| {
            let room = self.sizes.text_width.saturating_sub(*indent);
            SHARES
                .rev()
                .any(|share| written(image::max_width(room, share), u64::MAX))
        });
        !fills_page && !capped
    }

    /// Counts a picture whose crop or size is dropped (IMG-02).
    pub(super) fn count_changed_picture(&mut self, change: Change) {
        if !self.in_toc() {
            let dropped = match change {
                Change::Cropped => &mut self.sizes.cropped,
                Change::Resized => &mut self.sizes.resized,
            };
            dropped.add(self.location.as_ref());
        }
    }

    /// Counts the table `node` with these `rows` when its columns have widths of their own
    /// (TBL-06).
    pub(super) fn table_widths(&mut self, node: &Node, rows: &[&Node]) {
        if !self.in_toc() && has_own_widths(node, rows, self.sizes.text_width) {
            self.sizes.tables.add(self.location.as_ref());
        }
    }

    /// Warns about the sizes dropped, once per document and kind.
    pub(super) fn warn_sizes(&mut self) {
        let tables = std::mem::take(&mut self.sizes.tables);
        let resized = std::mem::take(&mut self.sizes.resized);
        let cropped = std::mem::take(&mut self.sizes.cropped);
        for (dropped, text) in [
            (tables, message::tbl_06_widths as fn(usize) -> _),
            (resized, message::img_02_size),
            (cropped, message::img_02_crop),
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

/// Whether the `rows` of `table` have cells of widths Formwork does not write: it writes
/// automatic ones, or equal shares of the page, never both in one table, and neither does
/// Word unless somebody sets a width. A table with a fixed layout has none, as nothing
/// tells who set them: LibreOffice fixes every table at the widths it draws.
fn has_own_widths(table: &Node, rows: &[&Node], text_width: u32) -> bool {
    let property = |name| table.child("w:tblPr").and_then(|p| p.child(name));
    if property("w:tblLayout").is_some_and(|layout| layout.attr("w:type") == Some("fixed")) {
        return false;
    }
    let room = property("w:tblW")
        .filter(|width| width.attr("w:type") == Some("dxa"))
        .and_then(|width| width.attr("w:w")?.parse().ok())
        .filter(|width| *width > 0)
        .unwrap_or(text_width);
    let cells = || {
        rows.iter()
            .flat_map(|row| row.elements().filter(|c| c.name == "w:tc"))
    };
    let automatic =
        cells().any(|cell| width_of(cell).and_then(|w| w.attr("w:type")) == Some("auto"));
    // The width of each cell, and of each column it spans.
    let widths: Vec<(u32, u32)> = cells()
        .filter_map(|cell| {
            let width = preferred_width(cell, room)?;
            let span = u32::try_from(grid_span(cell)).unwrap_or(u32::MAX);
            Some((width, width / span))
        })
        .collect();
    if automatic && !widths.is_empty() {
        return true;
    }
    let each = || widths.iter().map(|(_, column)| *column);
    let (Some(least), Some(most)) = (each().min(), each().max()) else {
        return false;
    };
    if most - least <= SAME_WIDTH {
        return false;
    }
    // Word joins the columns that no row tells apart: a cell then holds several shares of
    // the room without spanning columns.
    let share = widths
        .iter()
        .fold(0, |share, (width, _)| gcd(share, *width));
    let shares = room / share.max(1);
    let columns = u32::from(MAX_COLUMNS);
    let uneven = shares > columns || room % share.max(1) >= columns;
    // Word writes what it has split or joined in twips; a percentage is somebody's.
    let percent = cells().any(|cell| width_of(cell).and_then(|w| w.attr("w:type")) == Some("pct"));
    uneven && (percent || !(rows_fill(rows, room) && rounded_shares(&widths, room)))
}

/// Whether every row that has widths still adds up to the `room`, within the rounding of
/// its cells: a split or a join keeps the width of a row, setting one column changes it.
fn rows_fill(rows: &[&Node], room: u32) -> bool {
    rows.iter().all(|row| {
        let (mut total, mut cells) = (0, 0);
        for cell in row.elements().filter(|c| c.name == "w:tc") {
            if let Some(width) = preferred_width(cell, room) {
                total += u64::from(width);
                cells += 1;
            }
        }
        cells == 0 || total.abs_diff(u64::from(room)) <= u64::from(ROUNDING) * cells
    })
}

/// Whether every width is a whole number of one share of the `room`, as Word rounds them.
fn rounded_shares(widths: &[(u32, u32)], room: u32) -> bool {
    (1..=ROUNDED_SHARES).any(|shares| {
        let share = f64::from(room) / f64::from(shares);
        widths.iter().all(|(width, _)| {
            let whole = (f64::from(*width) / share).round();
            whole >= 1.0 && (f64::from(*width) - whole * share).abs() <= f64::from(ROUNDING)
        })
    })
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// The `w:tcW` of a `cell`.
fn width_of(cell: &Node) -> Option<&Node> {
    cell.child("w:tcPr")?.child("w:tcW")
}

/// The width the `cell` of a table with `available` twips asks for, in twips; `None` for
/// an automatic one. A `pct` width counts fiftieths of a percent.
fn preferred_width(cell: &Node, available: u32) -> Option<u32> {
    let width = width_of(cell)?;
    let value: u32 = width.attr("w:w")?.parse().ok().filter(|w| *w > 0)?;
    match width.attr("w:type") {
        Some("dxa") | None => Some(value),
        Some("pct") => u32::try_from(u64::from(available) * u64::from(value) / 5000).ok(),
        _ => None,
    }
}

/// The `a:blip` of each picture in `drawing` that is cropped: its source rectangle leaves
/// out a part of the image, or adds a margin to it.
pub(super) fn cropped_blips(drawing: &Node) -> HashSet<*const Node> {
    let is_cropped = |rect: &Node| {
        ["l", "t", "r", "b"]
            .iter()
            .filter_map(|side| rect.attr(side))
            .any(|share| {
                // `10000`, or `10%` in a strict document.
                let share = match share.strip_suffix('%') {
                    Some(percent) => percent.parse().map(|p: f64| p * 1000.0),
                    None => share.parse(),
                };
                share.is_ok_and(|share| share.abs() >= LEAST_CROP)
            })
    };
    drawing
        .descendants("pic:blipFill", &[])
        .into_iter()
        .filter(|fill| fill.child("a:srcRect").is_some_and(is_cropped))
        .filter_map(|fill| fill.child("a:blip"))
        .map(std::ptr::from_ref)
        .collect()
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
