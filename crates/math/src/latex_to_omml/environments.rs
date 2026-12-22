//! Reads `\begin{…} … \end{…}`: the body of an environment and its cells.
//! Derived from tex2word-math, like the module above it; its header lists the changes.

use super::parser::Parser;
use super::symbols::environment;
use super::{Node, PResult, refuse};

/// The kind of a LaTeX environment the parser knows.
pub(super) enum Environment {
    /// A matrix, with the delimiters of `pmatrix`, `bmatrix`… (`None`: none).
    Matrix(Option<(&'static str, &'static str)>),
    /// An equation array.
    EqArray,
}

/// Splits an environment body `s[start..]` into rows (top-level `\\`, with an optional
/// `[length]` right after it, or `\cr`) and cells (top-level `&`), as trimmed ranges. `&`
/// and `\\` inside braces or a nested environment do not split. Rows with only empty
/// cells (a final `\\`) are left out. A `[` right after `\\` that holds no length is
/// refused.
fn split_cells(s: &[char], start: usize) -> PResult<Vec<Vec<(usize, usize)>>> {
    let n = s.len();
    let mut rows: Vec<Vec<(usize, usize)>> = Vec::new();
    let mut row: Vec<(usize, usize)> = Vec::new();
    let mut cell_start = start;
    let mut depth = 0_i32;
    let mut env_depth = 0_i32;
    let mut i = start;
    while i < n {
        let c = s[i];
        if c == '\\' {
            let top = depth == 0 && env_depth == 0;
            if i + 1 < n && s[i + 1] == '\\' {
                if !top {
                    i += 2;
                    continue;
                }
                row.push((cell_start, i));
                rows.push(std::mem::take(&mut row));
                // `\\[2pt]` adds space; a `[` after a blank is content (`\\ [a,b]`), as
                // amsmath reads it. `\\*` only forbids a page break: its star is skipped.
                let mut j = i + 2;
                if j < n && s[j] == '*' {
                    j += 1;
                }
                if j < n && s[j] == '[' {
                    let Some(close) = s[j..].iter().position(|&c| c == ']') else {
                        return refuse("missing ] after \\\\[");
                    };
                    if !is_length(&s[j + 1..j + close]) {
                        return refuse("\\\\[…] without a length");
                    }
                    j += close + 1;
                }
                cell_start = j;
                i = j;
                continue;
            }
            // A command, read whole, so that `&` or `\\` in its name never split.
            let mut j = i + 1;
            if j < n && s[j].is_ascii_alphabetic() {
                while j < n && s[j].is_ascii_alphabetic() {
                    j += 1;
                }
            } else if j < n {
                j += 1;
            }
            let name: String = s[i + 1..j].iter().collect();
            match name.as_str() {
                "begin" => env_depth += 1,
                "end" => env_depth -= 1,
                "cr" if top => {
                    row.push((cell_start, i));
                    rows.push(std::mem::take(&mut row));
                    cell_start = j;
                }
                _ => {}
            }
            i = j;
            continue;
        }
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            '&' if depth == 0 && env_depth == 0 => {
                row.push((cell_start, i));
                cell_start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    row.push((cell_start, n));
    rows.push(row);
    Ok(rows
        .into_iter()
        .map(|row| row.into_iter().map(|(a, b)| trim(s, a, b)).collect())
        .filter(|row: &Vec<(usize, usize)>| row.iter().any(|(a, b)| a < b))
        .collect())
}

/// Whether `s` is a TeX length: a signed decimal number and a unit (`2pt`, `-1.5ex`).
fn is_length(s: &[char]) -> bool {
    let text: String = s.iter().collect();
    let text = text.trim();
    let number_end = text
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+')))
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(number_end);
    number.trim_start_matches(['-', '+']).parse::<f64>().is_ok()
        && matches!(
            unit.trim(),
            "pt" | "pc" | "in" | "bp" | "cm" | "mm" | "dd" | "cc" | "sp" | "em" | "ex" | "mu"
        )
}

/// The range `s[start..end]` without its leading and trailing whitespace.
fn trim(s: &[char], mut start: usize, mut end: usize) -> (usize, usize) {
    while start < end && s[start].is_whitespace() {
        start += 1;
    }
    while end > start && s[end - 1].is_whitespace() {
        end -= 1;
    }
    (start, end)
}

// ---------------------------------------------------------------------------
// OMML rendering
// ---------------------------------------------------------------------------

impl Parser {
    /// Parses `\begin{env} … \end{env}` (`\begin` already read). Unknown environments
    /// are refused rather than drawn as a matrix.
    pub(super) fn parse_environment(&mut self) -> PResult<Node> {
        let (start, end) = self.read_group()?;
        let env_raw: String = self.s[start..end].iter().collect();
        let env_raw = env_raw.trim().to_string();
        if env_raw.is_empty() {
            return refuse("\\begin without an environment name");
        }
        let env = env_raw.trim_end_matches('*');
        let Some(kind) = environment(env) else {
            return refuse(format!("unsupported environment {env_raw}"));
        };
        // The options of the starred matrices and of array, aligned and gathered (`[r]`,
        // `[t]`) have no OMML form: refused rather than shown as text.
        if env_raw.ends_with('*') || matches!(env, "array" | "aligned" | "gathered") {
            self.skip_space();
            if self.peek() == Some('[') {
                return refuse(format!("options of {env_raw}"));
            }
        }
        // array and alignat take a column format, read and ignored (a centred matrix).
        if env == "array" || env == "alignat" {
            self.skip_space();
            if self.peek() == Some('{') {
                self.read_group()?;
            }
        }
        let (body_start, body_end) = self.read_env_body(&env_raw)?;
        let after = self.i;
        let rows = split_cells(&self.s[..body_end], body_start)?;
        if rows.is_empty() {
            return refuse(format!("empty {env_raw} environment"));
        }
        let node = match kind {
            Environment::EqArray => Node::EqArray {
                rows: self.parse_cells(rows)?,
            },
            Environment::Matrix(delim) => Node::Matrix {
                rows: self.parse_cells(rows)?,
                delim: delim.map(|(o, c)| (o.to_string(), c.to_string())),
            },
        };
        self.i = after;
        Ok(node)
    }

    /// Parses the cells of an environment, given as ranges by [`split_cells`].
    fn parse_cells(&mut self, rows: Vec<Vec<(usize, usize)>>) -> PResult<Vec<Vec<Node>>> {
        let mut parsed = Vec::with_capacity(rows.len());
        for row in rows {
            let mut cells = Vec::with_capacity(row.len());
            for (cell_start, cell_end) in row {
                cells.push(self.parse_range(cell_start, cell_end)?);
            }
            parsed.push(cells);
        }
        Ok(parsed)
    }

    /// Reads up to the matching `\end{env}` (nesting-aware, starred forms too) and
    /// returns the body's range, the cursor past `\end{env}`. A missing `\end` is refused.
    fn read_env_body(&mut self, env: &str) -> PResult<(usize, usize)> {
        let bpat: Vec<char> = format!("\\begin{{{env}}}").chars().collect();
        let epat: Vec<char> = format!("\\end{{{env}}}").chars().collect();
        let start = self.i;
        let mut depth = 1;
        while self.i < self.end {
            if self.matches(&bpat) {
                depth += 1;
                self.i += bpat.len();
                continue;
            }
            if self.matches(&epat) {
                depth -= 1;
                if depth == 0 {
                    let body_end = self.i;
                    self.i += epat.len();
                    return Ok((start, body_end));
                }
                self.i += epat.len();
                continue;
            }
            self.i += 1;
        }
        refuse(format!("\\begin{{{env}}} without \\end"))
    }
}
