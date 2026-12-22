//! The recursive-descent parser: sequences, atoms, scripts, groups and delimiters.
//! Derived from tex2word-math, like the module above it; its header lists the changes.

use super::render::push_merge;
use super::symbols::delim_symbol;
use super::{MAX_DEPTH, Node, PResult, refuse};

/// The recursive-descent parser (tex2word-math's design, with strict errors). It reads
/// the characters `s[i..end]`; a sub-parse narrows `end` rather than copying.
pub(super) struct Parser {
    pub(super) s: Vec<char>,
    pub(super) i: usize,
    pub(super) end: usize,
    pub(super) depth: usize,
}

impl Parser {
    pub(super) fn peek(&self) -> Option<char> {
        if self.i < self.end {
            Some(self.s[self.i])
        } else {
            None
        }
    }

    pub(super) fn skip_space(&mut self) {
        while matches!(self.peek(), Some(' ' | '\n' | '\t' | '\r')) {
            self.i += 1;
        }
    }

    /// Parses a sequence (a `{...}` group or the whole formula), up to a `}` or the end.
    pub(super) fn parse_row(&mut self) -> PResult<Node> {
        let mut items: Vec<Node> = Vec::new();
        loop {
            self.skip_space();
            let atom = match self.peek() {
                None | Some('}') => break,
                // A script with nothing before it (`^{14}C`) has an empty base.
                Some('^' | '_') => Node::Row(Vec::new()),
                _ => self.parse_atom()?,
            };
            let atom = self.maybe_scripts(atom)?;
            // Scripts on an empty base before an atom are prescripts: `{}^{14}_{6}C`, or
            // with one script `{}^{14}C`, the other one left empty.
            let follows = self.atom_follows();
            let empty = || Box::new(Node::Row(Vec::new()));
            let atom = match atom {
                Node::SubSup(base, sub, sup) if base.is_empty() && follows => {
                    self.prescripts(sub, sup)?
                }
                Node::Sub(base, sub) if base.is_empty() && follows => {
                    self.prescripts(sub, empty())?
                }
                Node::Sup(base, sup) if base.is_empty() && follows => {
                    self.prescripts(empty(), sup)?
                }
                atom => atom,
            };
            push_merge(&mut items, atom);
        }
        Ok(Node::Row(items))
    }

    /// Prescripts `sub` and `sup` on the atom that comes next, with its own scripts.
    fn prescripts(&mut self, sub: Box<Node>, sup: Box<Node>) -> PResult<Node> {
        let next = match self.peek() {
            Some('^' | '_') => Node::Row(Vec::new()),
            _ => self.parse_atom()?,
        };
        Ok(Node::PreScripts {
            sub,
            sup,
            base: Box::new(self.maybe_scripts(next)?),
        })
    }

    /// Whether an atom comes next in the current sequence.
    fn atom_follows(&mut self) -> bool {
        self.skip_space();
        !matches!(self.peek(), None | Some('}'))
    }

    /// Parses an atom: a `{...}` group, a command or one character. Spaces before it are
    /// skipped, as LaTeX skips them before an argument (`\hat x`, `\frac{a} {b}`).
    pub(super) fn parse_atom(&mut self) -> PResult<Node> {
        if self.depth >= MAX_DEPTH {
            return refuse(format!("nested deeper than {MAX_DEPTH} atoms"));
        }
        self.skip_space();
        self.depth += 1;
        let node = match self.peek() {
            Some('{') => {
                self.i += 1;
                let inner = self.parse_row()?;
                if self.peek() != Some('}') {
                    return refuse("missing }");
                }
                self.i += 1;
                inner
            }
            Some('\\') => self.parse_command()?,
            None | Some('}' | '^' | '_') => return refuse("missing argument"),
            // A comment, a macro parameter and an alignment tab outside an environment
            // are not text in LaTeX: refused rather than shown.
            Some(c @ ('%' | '#' | '&')) => return refuse(format!("bare {c}")),
            // A tie is a space in LaTeX, an unbreakable one.
            Some('~') => {
                self.i += 1;
                Node::Run("\u{a0}".to_string())
            }
            Some(c) => {
                self.i += 1;
                Node::Run(c.to_string())
            }
        };
        self.depth -= 1;
        Ok(node)
    }

    /// Reads the `^`/`_` scripts after an atom, in any order; a limit function (lim,
    /// max, min…) with scripts becomes a Lim. A second script of the same kind is refused,
    /// as LaTeX does (`x^a^b`).
    fn maybe_scripts(&mut self, base: Node) -> PResult<Node> {
        let (sub, sup) = self.parse_scripts()?;
        // Limit functions (\lim_{x\to 0}, \max_{x\in X}): m:limLow/m:limUpp layout.
        if let Node::Operator(name) = &base
            && is_limit_function(name)
            && (sub.is_some() || sup.is_some())
        {
            return Ok(build_lim(base, sub, sup));
        }
        // The label of a brace goes on the brace's side, as LaTeX sets it
        // (`\overbrace{a+b}^{n}`, `\underbrace{a+b}_{n}`): a limit, not a script.
        let brace = match &base {
            Node::GroupChar { pos, .. } => Some(*pos),
            _ => None,
        };
        Ok(match (brace, sub, sup) {
            (Some("top"), None, Some(lim)) | (Some("bot"), Some(lim), None) => Node::Lim {
                pos: brace.unwrap_or("top"),
                base: Box::new(base),
                lim,
            },
            (_, None, None) => base,
            (_, Some(sb), None) => Node::Sub(Box::new(base), sb),
            (_, None, Some(sp)) => Node::Sup(Box::new(base), sp),
            (_, Some(sb), Some(sp)) => Node::SubSup(Box::new(base), sb, sp),
        })
    }

    /// Reads `_lower` and `^upper`, in any order, at most one of each. `\limits` and
    /// `\nolimits` are skipped: the n-ary layout already comes from the operator.
    #[allow(
        clippy::type_complexity,
        reason = "the pair matches the operator's optional lower and upper scripts"
    )]
    pub(super) fn parse_scripts(&mut self) -> PResult<(Option<Box<Node>>, Option<Box<Node>>)> {
        let mut sub = None;
        let mut sup = None;
        loop {
            self.skip_space();
            if self.at_command("limits") {
                self.i += "\\limits".len();
                continue;
            }
            if self.at_command("nolimits") {
                self.i += "\\nolimits".len();
                continue;
            }
            let slot = match self.peek() {
                Some('_') => &mut sub,
                Some('^') => &mut sup,
                _ => break,
            };
            if slot.is_some() {
                return refuse("double subscript or superscript");
            }
            self.i += 1;
            self.skip_space();
            *slot = Some(Box::new(self.parse_atom()?));
        }
        Ok((sub, sup))
    }

    /// Reads a command name (letters) or one control symbol, after the `\`.
    pub(super) fn read_name(&mut self) -> String {
        self.i += 1; // the '\'
        match self.peek() {
            Some(c) if c.is_ascii_alphabetic() => {
                let start = self.i;
                while matches!(self.peek(), Some(c) if c.is_ascii_alphabetic()) {
                    self.i += 1;
                }
                self.s[start..self.i].iter().collect()
            }
            Some(c) => {
                self.i += 1;
                c.to_string()
            }
            None => String::new(),
        }
    }

    /// The operand of an n-ary operator: the next atom, with its scripts. One atom only,
    /// as LaTeX binds it (the operand of `\sum_{i=1}^n i + j` is `i`, not `i + j`).
    pub(super) fn parse_operand(&mut self) -> PResult<Node> {
        self.skip_space();
        match self.peek() {
            None | Some('}') => Ok(Node::Row(Vec::new())),
            _ => {
                let a = self.parse_atom()?;
                self.maybe_scripts(a)
            }
        }
    }

    /// Parses `\left<open> … \right<close>` (`\left` already read).
    pub(super) fn parse_delim(&mut self) -> PResult<Node> {
        let open = self.read_delim()?;
        let start = self.i;
        let mut depth = 1;
        while self.i < self.end {
            if self.at_command("left") {
                depth += 1;
                self.i += "\\left".len();
                continue;
            }
            if self.at_command("right") {
                depth -= 1;
                if depth == 0 {
                    let body_end = self.i;
                    self.i += "\\right".len();
                    let close = self.read_delim()?;
                    let after = self.i;
                    let body = self.parse_range(start, body_end)?;
                    self.i = after;
                    return Ok(Node::Delim {
                        open,
                        close,
                        body: Box::new(body),
                    });
                }
                self.i += "\\right".len();
                continue;
            }
            // A control symbol (`\\`, `\{`) is skipped whole.
            self.i += if self.s[self.i] == '\\' { 2 } else { 1 };
        }
        refuse("\\left without \\right")
    }

    /// Parses `s[start..end]` as a sequence, which must use all of it (a stray `}` is
    /// refused), then restores the outer range. The cursor is left at `end`.
    pub(super) fn parse_range(&mut self, start: usize, end: usize) -> PResult<Node> {
        let outer_end = self.end;
        self.i = start;
        self.end = end;
        let node = self.parse_row()?;
        if self.peek().is_some() {
            return refuse("unmatched }");
        }
        self.end = outer_end;
        Ok(node)
    }

    /// Reads a balanced `{...}` group and returns the range inside the braces, the cursor
    /// past the closing one. A missing group or `}` is refused.
    pub(super) fn read_group(&mut self) -> PResult<(usize, usize)> {
        self.skip_space();
        if self.peek() != Some('{') {
            return refuse("missing {");
        }
        self.i += 1;
        let start = self.i;
        let mut depth = 1;
        while self.i < self.end {
            match self.s[self.i] {
                '\\' => {
                    self.i += 2;
                    continue;
                }
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        self.i += 1;
                        return Ok((start, self.i - 1));
                    }
                }
                _ => {}
            }
            self.i += 1;
        }
        refuse("missing }")
    }

    pub(super) fn matches(&self, pat: &[char]) -> bool {
        self.i + pat.len() <= self.end && self.s[self.i..self.i + pat.len()] == *pat
    }

    /// Reads the delimiter after `\left` or `\right`: one character, a command, or `.`
    /// (none). One LaTeX does not know is refused rather than dropped.
    pub(super) fn read_delim(&mut self) -> PResult<String> {
        self.skip_space();
        match self.peek() {
            Some('\\') => {
                let name = self.read_name();
                match delim_symbol(&name) {
                    Some(symbol) => Ok(symbol.to_string()),
                    None => refuse(format!("unsupported delimiter \\{name}")),
                }
            }
            Some('.') => {
                self.i += 1;
                Ok(String::new())
            }
            Some(c) => {
                let symbol = match c {
                    '(' | ')' | '[' | ']' | '|' | '/' => c,
                    '<' => '⟨',
                    '>' => '⟩',
                    _ => return refuse(format!("unsupported delimiter {c}")),
                };
                self.i += 1;
                Ok(symbol.to_string())
            }
            None => refuse("missing delimiter"),
        }
    }

    /// Reads an optional `[...]` group and parses its content as math.
    pub(super) fn read_bracket(&mut self) -> PResult<Node> {
        self.i += 1; // the '['
        let start = self.i;
        while self.peek().is_some() && self.peek() != Some(']') {
            self.i += 1;
        }
        if self.peek() != Some(']') {
            return refuse("missing ] after \\sqrt[");
        }
        let body_end = self.i;
        let node = self.parse_range(start, body_end)?;
        self.i = body_end + 1;
        Ok(node)
    }

    /// Whether the cursor is on the whole command `\name` (not on `\namex`).
    pub(super) fn at_command(&self, name: &str) -> bool {
        if self.peek() != Some('\\') {
            return false;
        }
        let mut k = self.i + 1;
        for pc in name.chars() {
            if k >= self.end || self.s[k] != pc {
                return false;
            }
            k += 1;
        }
        !(k < self.end && self.s[k].is_ascii_alphabetic())
    }
}

/// Limit functions, whose scripts go under them (`\lim_{x\to 0}`, `\max_{x\in X}`).
/// The names are those of `function_name` (`\limsup` is "lim sup").
fn is_limit_function(name: &str) -> bool {
    matches!(
        name,
        "lim" | "lim sup" | "lim inf" | "max" | "min" | "sup" | "inf" | "det" | "gcd" | "Pr"
    )
}

/// Builds a limit: with both scripts, the subscript goes under (m:limLow) and the
/// superscript stays a superscript.
fn build_lim(base: Node, sub: Option<Box<Node>>, sup: Option<Box<Node>>) -> Node {
    let base = Box::new(base);
    match (sub, sup) {
        (Some(sb), None) => Node::Lim {
            pos: "bot",
            base,
            lim: sb,
        },
        (None, Some(sp)) => Node::Lim {
            pos: "top",
            base,
            lim: sp,
        },
        (Some(sb), Some(sp)) => {
            let low = Node::Lim {
                pos: "bot",
                base,
                lim: sb,
            };
            Node::Sup(Box::new(low), sp)
        }
        (None, None) => *base,
    }
}

// ---------------------------------------------------------------------------
// Symbol tables (LaTeX command → Unicode)
// ---------------------------------------------------------------------------
