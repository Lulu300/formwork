//! The column widths of a table that fits its content (LAY-04). Word fits such a table
//! itself; LibreOffice draws the grid as written, so the grid is estimated from the text.
//! With no font metrics, the estimate is approximate.

use crate::model::Inline;

/// Twips per character of cell text: a little more than an average 11 pt character, so
/// that LibreOffice does not break short words (at 110, "Key" broke as "Ke/y").
const CHAR_WIDTH: u32 = 150;
/// Twips for the cell margins and borders of a column.
const CELL_PADDING: u32 = 300;

/// How much room the text of one cell asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CellText {
    /// The first grid column of the cell.
    pub column: usize,
    /// The grid columns it spans, at least 1.
    pub span: usize,
    /// Characters of its longest word: the narrowest it can be without breaking a word.
    pub word: usize,
    /// Characters of its longest line: the widest it would like to be. `usize::MAX` for
    /// a picture, which takes whatever room the table has.
    pub line: usize,
}

impl CellText {
    /// The room the cell holding `content` asks for. A header cell does not wrap: its
    /// whole lines count as words.
    pub fn new(content: &[Inline], column: usize, span: usize, header: bool) -> Self {
        let mut measure = Measure::default();
        measure.inlines(content);
        measure.end_line();
        Self {
            column,
            span: span.max(1),
            word: if header { measure.line } else { measure.word },
            line: measure.line,
        }
    }
}

/// The estimated grid of a table that fits its content in `available` twips: one width
/// per column, in twips.
///
/// A column needs room for its longest word and wants room for its longest line, at
/// [`CHAR_WIDTH`] per character plus [`CELL_PADDING`]. When every column gets what it
/// wants, the table is narrower than `available`. Otherwise the table takes `available`
/// and the widest columns give up room first: they share a common width, never below what
/// each needs. When even the needs do not fit, every column shrinks in proportion. A cell
/// spanning several columns spreads what they lack evenly over them.
pub(super) fn estimate(cells: &[CellText], columns: usize, available: u32) -> Vec<u32> {
    let mut need = vec![CELL_PADDING; columns];
    let mut want = vec![CELL_PADDING; columns];
    // Single cells first, so that a span only adds what its columns lack.
    let mut ordered: Vec<&CellText> = cells.iter().filter(|c| c.column < columns).collect();
    ordered.sort_by_key(|c| c.span > 1);
    for cell in ordered {
        let range = cell.column..(cell.column + cell.span).min(columns);
        spread(&mut need[range.clone()], twips(cell.word));
        spread(&mut want[range], twips(cell.line.max(cell.word)));
    }
    for (want, need) in want.iter_mut().zip(&need) {
        *want = (*want).max(*need);
    }
    fit(&need, &want, available)
}

/// Widths between `need` and `want` that add up to at most `available` (see [`estimate`]).
fn fit(need: &[u32], want: &[u32], available: u32) -> Vec<u32> {
    if total(want) <= u64::from(available) {
        return want.to_vec();
    }
    let needed = total(need);
    if needed >= u64::from(available) {
        return need
            .iter()
            .map(|n| u32::try_from(u64::from(*n) * u64::from(available) / needed).unwrap_or(0))
            .collect();
    }
    let capped = |cap: u32| -> Vec<u32> {
        want.iter()
            .zip(need)
            .map(|(want, need)| (*want).min(cap).max(*need))
            .collect()
    };
    // The largest common width that keeps the table within `available`.
    let (mut low, mut high) = (0, available);
    while low < high {
        let mid = low + (high - low).div_ceil(2);
        if total(&capped(mid)) <= u64::from(available) {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    let mut widths = capped(low);
    // The first capped column takes the twips left by rounding, so the table fills the width.
    let rest = u64::from(available) - total(&widths);
    if let Some(index) = (0..widths.len()).find(|&i| want[i] > widths[i]) {
        widths[index] += u32::try_from(rest).unwrap_or(0);
    }
    widths
}

/// Twips for `chars` characters of text in one cell.
fn twips(chars: usize) -> u32 {
    u32::try_from(chars)
        .unwrap_or(u32::MAX)
        .saturating_mul(CHAR_WIDTH)
        .saturating_add(CELL_PADDING)
}

/// Widens `widths` evenly until they add up to at least `room`.
fn spread(widths: &mut [u32], room: u32) {
    let have = total(widths);
    let Some(missing) = u64::from(room).checked_sub(have).filter(|m| *m > 0) else {
        return;
    };
    let count = u64::try_from(widths.len()).unwrap_or(1).max(1);
    let each = u32::try_from(missing.div_ceil(count)).unwrap_or(u32::MAX);
    for width in widths {
        *width = width.saturating_add(each);
    }
}

fn total(widths: &[u32]) -> u64 {
    widths.iter().map(|w| u64::from(*w)).sum()
}

/// The longest word and line of some cell text, in characters.
#[derive(Default)]
struct Measure {
    word: usize,
    line: usize,
    current_word: usize,
    current_line: usize,
}

impl Measure {
    fn inlines(&mut self, inlines: &[Inline]) {
        for inline in inlines {
            match inline {
                Inline::Text(text) | Inline::Code(text) | Inline::Math(text) => self.text(text),
                Inline::Emphasis(content)
                | Inline::Strong(content)
                | Inline::Strikethrough(content)
                | Inline::Underline(content)
                | Inline::Subscript(content)
                | Inline::Superscript(content)
                | Inline::Link { content, .. } => self.inlines(content),
                Inline::LineBreak => self.end_line(),
                // The footnote number.
                Inline::Footnote(_) => self.text("1"),
                Inline::Image { .. } => {
                    self.end_line();
                    self.line = usize::MAX;
                }
                Inline::Comment(_) => {}
            }
        }
    }

    fn text(&mut self, text: &str) {
        for c in text.chars() {
            self.current_line = self.current_line.saturating_add(1);
            if breaks_line(c) {
                self.end_word();
            } else {
                self.current_word += 1;
            }
        }
    }

    fn end_word(&mut self) {
        self.word = self.word.max(self.current_word);
        self.current_word = 0;
    }

    fn end_line(&mut self) {
        self.end_word();
        self.line = self.line.max(self.current_line);
        self.current_line = 0;
    }
}

/// Whether a line may break at `c`: a space that is not a no-break one.
fn breaks_line(c: char) -> bool {
    c.is_whitespace() && !matches!(c, '\u{a0}' | '\u{202f}' | '\u{2007}')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(column: usize, span: usize, word: usize, line: usize) -> CellText {
        CellText {
            column,
            span,
            word,
            line,
        }
    }

    #[test]
    fn lay_04_cells_measure_their_longest_word_and_line() {
        let content = [
            Inline::Text("A long\u{a0}unit text".into()),
            Inline::LineBreak,
            Inline::Strong(vec![Inline::Text("x".into())]),
        ];
        assert_eq!(CellText::new(&content, 1, 0, false), cell(1, 1, 9, 16));
        // A header cell does not wrap.
        assert_eq!(CellText::new(&content, 1, 2, true), cell(1, 2, 16, 16));
        let picture = [Inline::Image {
            src: "a.png".into(),
            alt: "a".into(),
            title: None,
        }];
        assert_eq!(CellText::new(&picture, 0, 1, false).line, usize::MAX);
    }

    #[test]
    fn lay_04_short_columns_fit_their_text() {
        // "Key | Value", one short row: the table is far narrower than the page.
        let cells = [
            cell(0, 1, 3, 3),
            cell(1, 1, 5, 5),
            cell(0, 1, 4, 4),
            cell(1, 1, 2, 2),
        ];
        assert_eq!(estimate(&cells, 2, 9072), [4 * 150 + 300, 5 * 150 + 300]);
    }

    #[test]
    fn lay_04_a_long_column_takes_the_room_the_short_ones_leave() {
        let cells = [
            cell(0, 1, 4, 4),     // Name
            cell(1, 1, 4, 4),     // Unit
            cell(2, 1, 12, 300),  // Description
            cell(1, 1, 20, 20),   // a long unit
            cell(2, 1, 12, 1000), // a longer description
        ];
        let widths = estimate(&cells, 3, 9072);
        assert_eq!(widths, [900, 3300, 9072 - 900 - 3300]);
        // Two long columns share the room equally, the short one keeps its text.
        let cells = [cell(0, 1, 4, 4), cell(1, 1, 8, 400), cell(2, 1, 8, 500)];
        let widths = estimate(&cells, 3, 9072);
        assert_eq!(widths[0], 900);
        assert!(widths[1].abs_diff(widths[2]) <= 1, "{widths:?}");
        assert_eq!(widths.iter().sum::<u32>(), 9072);
    }

    #[test]
    fn lay_04_long_words_shrink_in_proportion_when_nothing_fits() {
        let cells = [cell(0, 1, 50, 50), cell(1, 1, 150, 150)];
        let widths = estimate(&cells, 2, 9072);
        assert!(widths.iter().sum::<u32>() <= 9072);
        assert!(widths[1] > 2 * widths[0], "{widths:?}");
    }

    #[test]
    fn lay_04_spans_spread_over_their_columns() {
        // A wide title across two short columns widens both evenly.
        let cells = [cell(0, 2, 20, 20), cell(0, 1, 1, 1), cell(1, 1, 1, 1)];
        assert_eq!(estimate(&cells, 2, 9072), [1650, 1650]);
        // A span its columns already cover adds nothing.
        let cells = [cell(0, 2, 2, 2), cell(0, 1, 10, 10), cell(1, 1, 10, 10)];
        assert_eq!(estimate(&cells, 2, 9072), [1800, 1800]);
        // Empty columns keep their padding; a picture takes the room left.
        let cells = [cell(0, 1, 0, usize::MAX)];
        assert_eq!(estimate(&cells, 2, 9072), [9072 - 300, 300]);
    }
}
