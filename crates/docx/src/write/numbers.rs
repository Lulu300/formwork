//! The columns of numbers of a table, right-aligned with `layout.tables.align_numbers`
//! (LAY-20), so that amounts line up in a table written without `---:`.

use std::sync::LazyLock;

use regex::Regex;

use super::plain_text;
use crate::html_table::{Grid, HtmlTable};
use crate::model::Alignment;

/// A number or an amount, as French, English and German write them (`1 234,50`,
/// `1,234.50`, `1.234,50`): a sign, a currency symbol or code before or after, a percent
/// sign or a short unit after.
static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    let currency = r"[€$£¥₹₽₩₺₪₫฿¢₣₦₱₴₸₿]|[A-Z]{1,2}\$|EUR|USD|GBP|CHF|JPY|CNY|CAD|AUD|NZD|SEK|NOK|DKK|PLN|CZK|HUF|RON|BGN|RUB|INR|BRL|MXN|ZAR|KRW|SGD|HKD|TRY|AED|SAR|XOF|XAF|MAD|TND|DZD";
    // A unit, a currency or a percent sign after the number, and a second one after a
    // space (`1 200 € HT`).
    let unit = r"[\p{L}°²³µ/%‰€$£¥₹₽₩₺₪₫฿¢₣₦₱₴₸₿]{1,4}";
    let pattern = format!(
        r"(?x)^
        (?:[-+−–±]\s*)?
        (?:(?:{currency})\s*)?
        (?:[-+−–±]\s*)?
        (?:
            [0-9]{{1,3}}(?:,[0-9]{{3}})+
          | [0-9]{{1,3}}(?:\.[0-9]{{3}})+
          | [0-9]{{1,3}}(?:[\x20\u{{a0}}\u{{202f}}\u{{2009}}][0-9]{{3}})+
          | [0-9]{{1,3}}(?:['’][0-9]{{3}})+
          | [0-9]+
        )
        (?:[.,][0-9]+)?
        (?:\s*{unit}(?:\s+{unit})?)?
        $"
    );
    Regex::new(&pattern).expect("valid regex")
});

/// Right-aligns each column of `table` whose body cells all hold a number or an amount,
/// its header cells too, laid out on `grid` (LAY-20). Empty cells and a lone dash do not
/// count, but the column needs one number. A column with an alignment of its own in any
/// cell (`:--`, `---:`, `align`) keeps it, and a cell spanning columns belongs to none.
pub(super) fn align_number_columns(table: &mut HtmlTable, grid: &Grid) {
    let width = grid.first().map_or(0, Vec::len);
    for column in 0..width {
        // The cells of the column, each once: those that start in a row of the grid and
        // cover this column alone.
        let cells: Vec<(usize, usize)> = grid
            .iter()
            .enumerate()
            .filter_map(|(index, slots)| {
                let (row, cell) = *slots.get(column)?;
                (row == index && table.rows[row][cell].columns == 1).then_some((row, cell))
            })
            .collect();
        if cells
            .iter()
            .any(|&(row, cell)| table.rows[row][cell].align != Alignment::None)
        {
            continue;
        }
        let texts: Vec<String> = cells
            .iter()
            .filter(|&&(row, _)| row >= table.header_rows)
            .map(|&(row, cell)| plain_text(&table.rows[row][cell].content))
            .filter(|text| !is_blank(text))
            .collect();
        if !texts.is_empty() && texts.iter().all(|text| is_number(text)) {
            for (row, cell) in cells {
                table.rows[row][cell].align = Alignment::Right;
            }
        }
    }
}

/// Whether a cell's text holds nothing a column needs to align: spaces, or a dash that
/// stands for no value.
fn is_blank(text: &str) -> bool {
    matches!(text.trim(), "" | "-" | "–" | "—")
}

/// Whether `text` is a number or an amount; an amount in parentheses is a negative one.
fn is_number(text: &str) -> bool {
    let text = text.trim();
    let text = text
        .strip_prefix('(')
        .and_then(|inner| inner.strip_suffix(')'))
        .unwrap_or(text);
    NUMBER.is_match(text.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lay_20_numbers_and_amounts_in_each_form() {
        for number in [
            "42",
            "1 234,50",
            "1\u{a0}234,50 €",
            "1\u{202f}234,50\u{a0}€",
            "1,234.50",
            "1.234,50",
            "1'234.50",
            "-12",
            "+3,5",
            "−7",
            "€1,234.50",
            "$ 12",
            "-$5",
            "US$ 12",
            "12 €",
            "EUR 1 200",
            "1 200 EUR",
            "1 200 € HT",
            "12 %",
            "12%",
            "3,5 kg",
            "120 km/h",
            "20 °C",
            "15 k€",
            "(1 234,50)",
            "0.5",
        ] {
            assert!(is_number(number), "{number:?}");
        }
        for text in [
            "",
            "n/a",
            "abc",
            "Q1 2024",
            "1.2.3",
            "12/03/2024",
            "2024-01-15",
            "12:30",
            "01 23 45 67 89",
            "12 months",
            "ISO 9001",
            "1,2,3",
        ] {
            assert!(!is_number(text), "{text:?}");
        }
    }
}
