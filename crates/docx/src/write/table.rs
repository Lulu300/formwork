//! Tables in the body, Markdown ones and HTML ones with merged cells.

use formwork_core::Error;
use formwork_core::layout::{Padding, TableWidth, Toggle};
use formwork_core::profile::StyleRole;

use super::styles::{HeaderRule, TableStyleFacts, default_borders, header_rule, table_style_facts};
use super::xml::{ParaProps, RunProps, esc};
use super::{Ctx, Writer, grid, numbers};
use crate::html_table;
use crate::html_table::{HtmlCell, HtmlTable, alignment_name};

impl<'a> Writer<'a> {
    /// A table in the profile table style, with repeating header rows, aligned cells and
    /// merged cells (TBL-05…07, TBL-09). It fits its content or spans the text width, as
    /// the layout says (LAY-04), and keeps its rows whole when asked.
    pub(super) fn table(
        &mut self,
        out: &mut String,
        mut table: HtmlTable,
        ctx: Ctx,
    ) -> Result<(), Error> {
        let table_style = self.role(StyleRole::Table)?;
        let cell_style = self.role(StyleRole::TableText)?;
        let grid = table.layout();
        if self.layout.align_numbers {
            numbers::align_number_columns(&mut table, &grid);
        }
        let columns = grid.first().map_or(1, Vec::len).max(1);
        let indent = ctx.indent();
        let width = self.text_width.saturating_sub(indent);
        // Unset width and split rows follow the table style, written on each table so that
        // LibreOffice, which reads neither from a style, gives the same table (LAY-09).
        let style = self.table_style_facts(&table_style)?;
        let fits = match self.layout.table_width {
            Some(table_width) => table_width == TableWidth::Content,
            None => !style.full_width,
        };
        let equal_width = width / columns as u32;
        // LibreOffice draws the header rule under each header row, Word under the last.
        let header_rule = if table.header_rows > 1 {
            header_rule(self.package, &table_style)?
        } else {
            None
        };
        let cell_ctx = Ctx::fresh(ctx.part, StyleRole::TableText);
        let cant_split = match self.layout.split_rows {
            Toggle::Template if style.cant_split == Some(true) => "<w:cantSplit/>",
            Toggle::Template => "",
            Toggle::On => r#"<w:cantSplit w:val="0"/>"#,
            Toggle::Off => "<w:cantSplit/>",
        };
        // The rows come first: the grid of a table that fits its content needs the room
        // their text and pictures take.
        let mut rows = String::new();
        let mut cell_texts = Vec::new();
        for (index, slots) in grid.iter().enumerate() {
            rows += "<w:tr>";
            let header = index < table.header_rows;
            if !cant_split.is_empty() || header {
                let repeat = if header { "<w:tblHeader/>" } else { "" };
                rows += &format!("<w:trPr>{cant_split}{repeat}</w:trPr>");
            }
            let mut column = 0;
            while let Some(&(row, cell_index)) = slots.get(column) {
                let cell = &table.rows[row][cell_index];
                // A cell spanning rows starts a vertical merge that the rows below continue.
                let starts = row == index;
                let border = header_rule.as_ref().and_then(|rule| {
                    header_cell_bottom(rule, index, row + cell.rows - 1, table.header_rows, starts)
                });
                let cell_width = (!fits).then(|| equal_width * cell.columns as u32);
                let props = cell_properties(cell, cell_width, starts, border);
                rows += &format!("<w:tc><w:tcPr>{props}</w:tcPr>");
                let runs = if starts {
                    self.cell_picture = Some(0);
                    let runs = self.inlines(&cell.content, &RunProps::default(), cell_ctx);
                    let picture = self.cell_picture.take().unwrap_or(0);
                    let runs = runs?;
                    cell_texts.push(grid::CellText::new(
                        &cell.content,
                        column,
                        cell.columns,
                        header,
                        picture,
                    ));
                    runs
                } else {
                    String::new()
                };
                let props = ParaProps {
                    align: alignment_name(cell.align),
                    ..ParaProps::styled(&cell_style)
                };
                self.paragraph(&mut rows, &props, &runs);
                rows += "</w:tc>";
                column += cell.columns;
            }
            rows += "</w:tr>";
        }

        let columns_width = if fits {
            grid::estimate(&cell_texts, columns, width)
        } else {
            vec![equal_width; columns]
        };
        // An indented table keeps its right edge on the margin.
        let table_width = match (fits, indent > 0) {
            (true, _) => r#"<w:tblW w:w="0" w:type="auto"/>"#.to_owned(),
            (false, true) => format!(r#"<w:tblW w:w="{width}" w:type="dxa"/>"#),
            (false, false) => r#"<w:tblW w:w="5000" w:type="pct"/>"#.to_owned(),
        };
        let table_indent = if indent > 0 {
            format!(r#"<w:tblInd w:w="{indent}" w:type="dxa"/>"#)
        } else {
            String::new()
        };
        let borders = self.default_borders(style.borders.is_some());
        let cell_margins = cell_margins(self.layout.cell_padding);
        *out += &format!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="{}"/>{table_width}{table_indent}{borders}<w:tblLayout w:type="autofit"/>{cell_margins}<w:tblLook w:val="04A0" w:firstRow="1" w:lastRow="0" w:firstColumn="1" w:lastColumn="0" w:noHBand="0" w:noVBand="1"/></w:tblPr><w:tblGrid>"#,
            esc(&table_style)
        );
        for column_width in &columns_width {
            *out += &format!(r#"<w:gridCol w:w="{column_width}"/>"#);
        }
        *out += "</w:tblGrid>";
        *out += &rows;
        *out += "</w:tbl>";
        Ok(())
    }

    /// What the table style `id` says about borders, width and rows, read once per style.
    fn table_style_facts(&mut self, id: &str) -> Result<TableStyleFacts, Error> {
        if let Some(facts) = self.table_styles.get(id) {
            return Ok(facts.clone());
        }
        let facts = table_style_facts(self.package, Some(id))?;
        self.table_styles.insert(id.to_owned(), facts.clone());
        Ok(facts)
    }

    /// The `w:tblBorders` of `layout.tables.borders`, when the table style draws no border
    /// (`drawn`); empty otherwise (LAY-16).
    fn default_borders(&self, drawn: bool) -> String {
        match self.layout.table_borders {
            Some(borders) if !drawn => default_borders(borders),
            _ => String::new(),
        }
    }
}

/// The table `html` holds when it holds nothing else.
pub(crate) fn html_only_table(html: &str) -> Option<html_table::Parsed<'_>> {
    // The tables of a document were bounded when it was read.
    let mut room = html_table::Room::UNBOUNDED;
    html_table::parse(html, &mut room)
        .filter(|table| table.stray.is_empty() && table.rest.trim().is_empty())
}

/// The `w:tblCellMar` of `layout.tables.cell_padding`: the sides of each pair that is set,
/// in twips (LAY-15).
fn cell_margins(padding: Padding) -> String {
    let side = |name: &str, twips: Option<u32>| {
        twips.map_or_else(String::new, |twips| {
            format!(r#"<w:{name} w:w="{twips}" w:type="dxa"/>"#)
        })
    };
    let (h, v) = (padding.horizontal, padding.vertical);
    if h.is_none() && v.is_none() {
        return String::new();
    }
    let sides = [("top", v), ("left", h), ("bottom", v), ("right", h)];
    let sides: String = sides
        .iter()
        .map(|(name, twips)| side(name, *twips))
        .collect();
    format!("<w:tblCellMar>{sides}</w:tblCellMar>")
}

/// The alignment a `w:jc` value gives, as `left`, `center`, `right` or `both`; `left`
/// without one (the default of a paragraph) and for the `start` and `end` spellings.
pub(crate) fn jc_name(value: Option<&str>) -> &str {
    match value {
        None | Some("start") => "left",
        Some("end") => "right",
        Some(other) => other,
    }
}

/// The bottom border a header cell needs, so that LibreOffice draws the header rule
/// once, under the whole header, as Word does (TBL-11). Word draws the same with or
/// without it.
///
/// `index` is the row of the cell slot, `last` the last row the cell spans, and `starts`
/// is false on the rows a vertical merge continues.
fn header_cell_bottom(
    rule: &HeaderRule,
    index: usize,
    last: usize,
    header_rows: usize,
    starts: bool,
) -> Option<&str> {
    if index != last || index >= header_rows {
        return None;
    }
    if index + 1 < header_rows {
        // A row inside the header: the border between rows, not the rule.
        Some(&rule.inner)
    } else if !starts {
        // LibreOffice takes the bottom of a merged cell from its last row, where it
        // leaves out the table style's first-row borders.
        Some(&rule.rule)
    } else {
        None
    }
}

/// The `w:tcPr` content of one slot of `cell`: its `width` in twips (automatic when unset),
/// the merges (`starts` as in [`header_cell_bottom`]) and its bottom `border`.
fn cell_properties(
    cell: &HtmlCell,
    width: Option<u32>,
    starts: bool,
    border: Option<&str>,
) -> String {
    let mut props = match width {
        Some(width) => format!(r#"<w:tcW w:w="{width}" w:type="dxa"/>"#),
        None => r#"<w:tcW w:w="0" w:type="auto"/>"#.to_owned(),
    };
    if cell.columns > 1 {
        props += &format!(r#"<w:gridSpan w:val="{}"/>"#, cell.columns);
    }
    if cell.rows > 1 {
        props += if starts {
            r#"<w:vMerge w:val="restart"/>"#
        } else {
            "<w:vMerge/>"
        };
    }
    if let Some(border) = border {
        props += &format!("<w:tcBorders>{border}</w:tcBorders>");
    }
    props
}
