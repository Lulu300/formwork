//! The column widths of a table that fits its content (LAY-04). Word fits such a table
//! itself; LibreOffice draws the grid as written, so the grid is estimated from the text.
//! With no font metrics, the estimate is approximate.

use crate::model::Inline;

/// Twips per character of cell text: a little more than an average 11 pt character, so
/// that LibreOffice does not break short words (at 110, "Key" broke as "Ke/y").
const CHAR_WIDTH: u32 = 150;
/// Twips for the cell margins and borders of a column.
const CELL_PADDING: u32 = 300;

/// How much room one cell asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CellText {
    /// The first grid column of the cell.
    pub column: usize,
    /// The grid columns it spans, at least 1.
    pub span: usize,
    /// Whether it is in a header row.
    pub header: bool,
    /// Characters of its longest word: the narrowest it can be without breaking a word.
    pub word: usize,
    /// Characters of its longest line: the widest it would like to be.
    pub line: usize,
    /// Twips of its widest picture, which never wraps.
    pub picture: u32,
}

impl CellText {
    /// The room the cell holding `content`, with pictures `picture` twips wide at most,
    /// asks for.
    pub fn new(content: &[Inline], column: usize, span: usize, header: bool, picture: u32) -> Self {
        let mut measure = Measure::default();
        measure.inlines(content);
        measure.end_line();
        Self {
            column,
            span: span.max(1),
            header,
            word: measure.word,
            line: measure.line,
            picture,
        }
    }

    /// Twips the cell asks for at `level` (see [`estimate`]).
    fn room(&self, level: usize) -> u32 {
        let chars = match level {
            // A header word may break only when nothing else fits.
            0 if self.header => 0,
            0 | 1 => self.word,
            // A header line does not wrap while there is room.
            2 if self.header => self.line,
            2 => self.word,
            _ => self.line,
        };
        twips(chars).max(self.picture.saturating_add(CELL_PADDING))
    }
}

/// The estimated grid of a table that fits its content in `available` twips: one width
/// per column, in twips.
///
/// Each column has four widths, from the least it can take to what it wants, at
/// [`CHAR_WIDTH`] per character plus [`CELL_PADDING`], a picture at its own width:
/// 0. its longest body word;
/// 1. and its longest header word;
/// 2. and its whole header lines;
/// 3. its longest line.
///
/// The table takes the widest level that fits, and shares the room left towards the next
/// one: the columns under a common width get all they want, the widest ones share the
/// rest. When every column wants no more than its level 3, the table is narrower than
/// `available`. When even the body words do not fit, the narrow columns keep what they
/// want and the over-wide ones (a URL, a long word) share what is left; only when every
/// column would break a word do all shrink in proportion. A cell spanning several columns
/// spreads what they lack evenly over them.
pub(super) fn estimate(cells: &[CellText], columns: usize, available: u32) -> Vec<u32> {
    // Single cells first, so that a span only adds what its columns lack.
    let mut ordered: Vec<&CellText> = cells.iter().filter(|c| c.column < columns).collect();
    ordered.sort_by_key(|c| c.span > 1);
    let mut levels: Vec<Vec<u32>> = Vec::with_capacity(4);
    for level in 0..4 {
        let mut widths = match levels.last() {
            Some(below) => below.clone(),
            None => vec![CELL_PADDING; columns],
        };
        for cell in &ordered {
            let range = cell.column..(cell.column + cell.span).min(columns);
            spread(&mut widths[range], cell.room(level));
        }
        levels.push(widths);
    }
    let fits = |widths: &[u32]| total(widths) <= u64::from(available);
    if let Some(level) = (0..4).rev().find(|&level| fits(&levels[level])) {
        return match levels.get(level + 1) {
            Some(target) => share(&levels[level], target, available),
            None => levels[level].clone(),
        };
    }
    let widths = share(&vec![0; columns], &levels[3], available);
    if widths
        .iter()
        .zip(&levels[0])
        .all(|(width, word)| width < word)
    {
        let words = total(&levels[0]);
        return levels[0]
            .iter()
            .map(|w| u32::try_from(u64::from(*w) * u64::from(available) / words).unwrap_or(0))
            .collect();
    }
    widths
}

/// Widths between `floor` and `target` that add up to `available` (`floor` fits): every
/// column gets its target up to a common width, never less than its floor.
fn share(floor: &[u32], target: &[u32], available: u32) -> Vec<u32> {
    let capped = |cap: u32| -> Vec<u32> {
        target
            .iter()
            .zip(floor)
            .map(|(target, floor)| (*target).min(cap).max(*floor))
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
    let rest = u64::from(available).saturating_sub(total(&widths));
    if let Some(index) = (0..widths.len()).find(|&i| target[i] > widths[i]) {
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
                // Pictures count by their width (`CellText::picture`).
                Inline::Image { .. } | Inline::Comment(_) => {}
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

    /// A4 with 2.5 cm margins.
    const WIDTH: u32 = 9071;

    /// The cells of a table: one header row, then the body rows.
    fn cells(header: &[&str], rows: &[&[&str]]) -> Vec<CellText> {
        let row = |cells: &[&str], header: bool| -> Vec<CellText> {
            cells
                .iter()
                .enumerate()
                .map(|(column, text)| {
                    CellText::new(&[Inline::Text((*text).into())], column, 1, header, 0)
                })
                .collect()
        };
        let mut all = row(header, true);
        for cells in rows {
            all.extend(row(cells, false));
        }
        all
    }

    /// The longest body word of each column, in twips.
    fn body_words(cells: &[CellText], columns: usize) -> Vec<u32> {
        (0..columns)
            .map(|column| {
                cells
                    .iter()
                    .filter(|c| c.column == column && !c.header)
                    .map(|c| twips(c.word))
                    .max()
                    .unwrap_or(0)
            })
            .collect()
    }

    /// Asserts that the grid of `cells` fits `WIDTH` and that no column but `over_wide`
    /// is narrower than its longest body word.
    fn assert_short_words_kept(cells: &[CellText], columns: usize, over_wide: &[usize]) {
        let widths = estimate(cells, columns, WIDTH);
        assert!(total(&widths) <= u64::from(WIDTH), "{widths:?}");
        for (column, (width, word)) in widths.iter().zip(body_words(cells, columns)).enumerate() {
            if !over_wide.contains(&column) {
                assert!(*width >= word, "column {column}: {widths:?}");
            }
        }
    }

    fn cell(column: usize, span: usize, word: usize, line: usize) -> CellText {
        CellText {
            column,
            span,
            header: false,
            word,
            line,
            picture: 0,
        }
    }

    #[test]
    fn lay_04_cells_measure_their_longest_word_and_line() {
        let content = [
            Inline::Text("A long\u{a0}unit text".into()),
            Inline::LineBreak,
            Inline::Strong(vec![Inline::Text("x".into())]),
        ];
        assert_eq!(CellText::new(&content, 1, 0, false, 0), cell(1, 1, 9, 16));
        let header = CellText::new(&content, 1, 2, true, 0);
        assert_eq!((header.room(0), header.room(1)), (300, twips(9)));
        assert_eq!(header.room(2), twips(16));
        let picture = [Inline::Image {
            src: "a.png".into(),
            alt: "a".into(),
            title: None,
        }];
        let picture = CellText::new(&picture, 0, 1, false, 960);
        assert_eq!(
            (picture.word, picture.room(0), picture.room(3)),
            (0, 1260, 1260)
        );
    }

    #[test]
    fn lay_04_short_columns_fit_their_text() {
        let cells = cells(&["Key", "Value"], &[&["Speed", "12"], &["Unit", "km/h"]]);
        assert_eq!(estimate(&cells, 2, WIDTH), [twips(5), twips(5)]);
    }

    #[test]
    fn lay_04_a_long_column_takes_the_room_the_short_ones_leave() {
        let long = "word ".repeat(300);
        let cells = cells(
            &["Name", "Unit", "Description"],
            &[&["Speed", "km/h", &long], &["Load", "kilograms", "short"]],
        );
        let widths = estimate(&cells, 3, WIDTH);
        assert_eq!(widths, [twips(5), twips(9), WIDTH - twips(5) - twips(9)]);
        // Two long columns share the room equally; the short one keeps its text.
        let cells = [cell(0, 1, 4, 4), cell(1, 1, 8, 400), cell(2, 1, 8, 500)];
        let widths = estimate(&cells, 3, WIDTH);
        assert_eq!(widths[0], twips(4));
        assert!(widths[1].abs_diff(widths[2]) <= 1, "{widths:?}");
        assert_eq!(total(&widths), u64::from(WIDTH));
    }

    #[test]
    fn lay_04_a_url_leaves_the_short_columns_whole() {
        let url = format!("https://example.com/{}", "a/very/long/path".repeat(7));
        let cells = cells(
            &["Id", "Name", "Link"],
            &[&["1", "Identifier", &url], &["2", "Configuration", "short"]],
        );
        assert_short_words_kept(&cells, 3, &[2]);
        // The header word too.
        assert!(estimate(&cells, 3, WIDTH)[0] >= twips(2));
    }

    #[test]
    fn lay_04_a_long_word_leaves_the_short_columns_whole() {
        let word = "Donaudampfschifffahrtsgesellschaftskapitaenswitwenrentenversicherung";
        let cells = cells(
            &["Code", "Term", "Note"],
            &[&["A", word, "Kept"], &["B", "Administration", "Value"]],
        );
        assert_short_words_kept(&cells, 3, &[1]);
        assert!(estimate(&cells, 3, WIDTH)[0] >= twips(4), "Code");
    }

    #[test]
    fn lay_04_many_columns_keep_their_body_words() {
        let header = [
            "Quarter one revenue",
            "Quarter two revenue",
            "Quarter three revenue",
            "Quarter four revenue",
            "Annual total",
            "Growth rate",
            "Region name",
            "Manager",
        ];
        let cells = cells(
            &header,
            &[
                &[
                    "1200", "1350", "1400", "1500", "5450", "4.5 %", "Northern", "Alice",
                ],
                &[
                    "900", "950", "1000", "1100", "3950", "3.2 %", "Southern", "Robert",
                ],
            ],
        );
        assert_short_words_kept(&cells, 8, &[]);
    }

    #[test]
    fn lay_04_long_headers_wrap_before_a_body_word_breaks() {
        let cells = cells(
            &[
                "Identification number of the registered participant",
                "Year of first registration in the programme",
                "Status",
            ],
            &[&["1", "2020", "Active"], &["2", "2021", "Inactive"]],
        );
        assert_short_words_kept(&cells, 3, &[]);
        let widths = estimate(&cells, 3, WIDTH);
        // Header words stay whole too: "Identification", "registration".
        assert!(
            widths[0] >= twips(14) && widths[1] >= twips(12),
            "{widths:?}"
        );
    }

    #[test]
    fn lay_04_only_long_words_everywhere_shrink_in_proportion() {
        let cells = [cell(0, 1, 50, 50), cell(1, 1, 150, 150)];
        let widths = estimate(&cells, 2, WIDTH);
        assert!(total(&widths) <= u64::from(WIDTH));
        assert!(widths[1] > 2 * widths[0], "{widths:?}");
    }

    #[test]
    fn lay_04_spans_spread_over_their_columns_and_pictures_keep_their_width() {
        // A wide title across two short columns widens both evenly.
        let cells = [cell(0, 2, 20, 20), cell(0, 1, 1, 1), cell(1, 1, 1, 1)];
        assert_eq!(estimate(&cells, 2, WIDTH), [1650, 1650]);
        // A span its columns already cover adds nothing.
        let cells = [cell(0, 2, 2, 2), cell(0, 1, 10, 10), cell(1, 1, 10, 10)];
        assert_eq!(estimate(&cells, 2, WIDTH), [1800, 1800]);
        // A 64-pixel picture (960 twips) and its caption.
        let picture = CellText {
            picture: 960,
            ..cell(0, 1, 0, 0)
        };
        let cells = [picture, cell(1, 1, 5, 20)];
        assert_eq!(estimate(&cells, 2, WIDTH), [1260, twips(20)]);
    }
}
