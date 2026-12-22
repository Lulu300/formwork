//! Modified for Formwork: comments and errors in English; the parser reads ranges of one
//! buffer instead of copying each body into a new parser; it refuses a double script, a
//! stray `}`, a missing argument, an unknown `\left`/`\right` delimiter, an unknown
//! environment, a missing `\end`, an empty matrix or equation array and characters XML
//! forbids, a bare `%`, `#` or `&`, environment options (`array` included) and a `\\[…]`
//! without a length; `\\*` is a row break; `\text{…}` is read as text, spaces included;
//! the depth limit says what it counts; `\operatorname*` drops its star (after a space
//! too) and a line separator in its name is a space; prescripts, one script or two, are
//! `m:sPre`; brace labels are limits; `is_one_operand` tells the reader when an n-ary base
//! needs braces; `\genfrac` is read, a zero thickness giving a fraction without bar;
//! `\limits` and `\nolimits` after an n-ary operator set its `m:limLoc`; a space before
//! an argument is skipped; `parse` prepares the formula first (`prepare.rs`); the parse
//! tree is shared with the Typst and MathML writers, so it tells operator names and
//! `\text` from other upright text and keeps the cells of an equation array.
//! See CHANGES.md.
//!
//! LaTeX → OMML (Office Math Markup Language, the format of Word equations).
//!
//! Derived from [tex2word-math](https://github.com/yfyang86/rstex2word) (MIT, Yifan Yang;
//! its symbol and alphabet tables come from the Python `mathml/symbols.py`): a
//! recursive-descent parser builds a math AST, which is rendered as OMML. Unlike
//! tex2word-math, anything that cannot be written without loss is refused, so that the
//! caller keeps the source instead of losing characters. Added commands:
//! `\underbrace`/`\overbrace` (`m:groupChr`), `\overset`/`\underset`/`\stackrel`
//! (`m:limUpp`/`m:limLow`), limits under `\lim` (`m:limLow`), `\boxed` (`m:borderBox`),
//! `\operatorname*`. Approximations that change only the look: `\widehat` as a narrow
//! hat (U+0302), `aligned` as `m:eqArr` without its `&` marks, the column format of
//! `array` ignored (a centred matrix), `\mathsf`/`\mathtt` upright.

use std::fmt::Write;

use crate::prepare::prepare;
use crate::{Display, MAX_LATEX_BYTES, Refused, is_xml_char};

/// The deepest nesting parsed: atoms inside atoms, an atom being a braced group, a
/// command argument or a script. Real formulas rarely go past 10; the limit keeps the
/// recursive descent well within a 2 MiB thread stack.
pub(crate) const MAX_DEPTH: usize = 64;

/// The math AST (tex2word-math's `Node`, with GroupChar, Lim, EqArray, BorderBox,
/// PreScripts, Operator and Text). [`parse`] builds it for every output.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Node {
    /// Math italic text (a run).
    Run(String),
    /// Upright math letters (`\mathrm`, `\mathsf`, `\mathtt`), a run with `<m:nor/>`.
    Upright(String),
    /// An operator name (`\sin`, `\lim`, `\operatorname{…}`), upright.
    Operator(String),
    /// Text (`\text{…}`), upright, spaces kept.
    Text(String),
    /// A sequence.
    Row(Vec<Node>),
    /// A fraction.
    Frac(Box<Node>, Box<Node>),
    /// Superscript, subscript, both.
    Sup(Box<Node>, Box<Node>),
    Sub(Box<Node>, Box<Node>),
    SubSup(Box<Node>, Box<Node>, Box<Node>),
    /// Square root; n-th root (index, radicand).
    Sqrt(Box<Node>),
    Root(Box<Node>, Box<Node>),
    /// A big n-ary operator (∑, ∫, ∏…); `over_under` sets the limits above and below
    /// rather than beside.
    Nary {
        op: String,
        sub: Option<Box<Node>>,
        sup: Option<Box<Node>>,
        body: Box<Node>,
        over_under: bool,
    },
    /// `\left...\right` delimiters.
    Delim {
        open: String,
        close: String,
        body: Box<Node>,
    },
    /// An accent (`\hat`…); `chr` is the combining character.
    Accent {
        chr: char,
        base: Box<Node>,
    },
    /// A bar above or below (`\overline`, `\underline`).
    Bar {
        top: bool,
        base: Box<Node>,
    },
    /// A matrix, with the delimiters of its environment.
    Matrix {
        rows: Vec<Vec<Node>>,
        delim: Option<(String, String)>,
    },
    /// An equation array (`aligned`, `gathered`): rows of cells split at `&`. OMML
    /// leaves the `&` marks out.
    EqArray {
        rows: Vec<Vec<Node>>,
    },
    /// A bold or italic run (flat text only).
    Styled {
        sty: &'static str,
        text: String,
    },
    /// A fraction without bar (a stack), as in a binomial coefficient.
    Stack(Box<Node>, Box<Node>),
    /// A brace above or below (`\underbrace`, `\overbrace`).
    GroupChar {
        chr: char,
        pos: &'static str,
        base: Box<Node>,
    },
    /// A limit above or below (`\overset`, `\underset`, `\stackrel`, limits under `\lim`).
    Lim {
        pos: &'static str,
        base: Box<Node>,
        lim: Box<Node>,
    },
    /// A box drawn around the content (`\boxed`).
    BorderBox(Box<Node>),
    /// Scripts before a base (`{}^{14}_{6}C`), `m:sPre`.
    PreScripts {
        sub: Box<Node>,
        sup: Box<Node>,
        base: Box<Node>,
    },
}

impl Node {
    /// Whether the node is an empty group (`{}`, or the base of `^{14}`).
    pub(crate) fn is_empty(&self) -> bool {
        matches!(self, Node::Row(items) if items.is_empty())
    }
}

/// A parse result.
type PResult<T> = Result<T, Refused>;

/// A refusal with its reason.
fn refuse<T>(reason: impl Into<String>) -> PResult<T> {
    Err(Refused::new(reason))
}

/// The kind of a LaTeX environment the parser knows.
enum Environment {
    /// A matrix, with the delimiters of `pmatrix`, `bmatrix`… (`None`: none).
    Matrix(Option<(&'static str, &'static str)>),
    /// An equation array.
    EqArray,
}

/// The recursive-descent parser (tex2word-math's design, with strict errors). It reads
/// the characters `s[i..end]`; a sub-parse narrows `end` rather than copying.
struct Parser {
    s: Vec<char>,
    i: usize,
    end: usize,
    depth: usize,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        if self.i < self.end {
            Some(self.s[self.i])
        } else {
            None
        }
    }

    fn skip_space(&mut self) {
        while matches!(self.peek(), Some(' ' | '\n' | '\t' | '\r')) {
            self.i += 1;
        }
    }

    /// Parses a sequence (a `{...}` group or the whole formula), up to a `}` or the end.
    fn parse_row(&mut self) -> PResult<Node> {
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
    fn parse_atom(&mut self) -> PResult<Node> {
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
    fn parse_scripts(&mut self) -> PResult<(Option<Box<Node>>, Option<Box<Node>>)> {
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
    fn read_name(&mut self) -> String {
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

    #[expect(
        clippy::too_many_lines,
        reason = "one arm per LaTeX command, most of them a few lines"
    )]
    fn parse_command(&mut self) -> PResult<Node> {
        let name = self.read_name();
        match name.as_str() {
            "frac" | "dfrac" | "tfrac" | "cfrac" => {
                let num = self.parse_atom()?;
                let den = self.parse_atom()?;
                Ok(Node::Frac(Box::new(num), Box::new(den)))
            }
            "sqrt" => {
                self.skip_space();
                if self.peek() == Some('[') {
                    let idx = self.read_bracket()?;
                    let rad = self.parse_atom()?;
                    Ok(Node::Root(Box::new(idx), Box::new(rad)))
                } else {
                    Ok(Node::Sqrt(Box::new(self.parse_atom()?)))
                }
            }
            "text" => Ok(Node::Text(self.parse_text()?)),
            // Upright math: \mathrm; \mathsf and \mathtt fall back to it.
            "mathrm" | "mathsf" | "mathtt" => Ok(Node::Upright(flatten_text(&self.parse_atom()?)?)),
            "operatorname" => {
                // `\operatorname *{…}` is starred too, as LaTeX reads it.
                self.skip_space();
                if self.peek() == Some('*') {
                    self.i += 1;
                }
                // A line or paragraph separator is a space in a name, as in `\text`.
                let name = flatten_text(&self.parse_atom()?)?
                    .chars()
                    .map(|c| match c {
                        '\u{85}' | '\u{2028}' | '\u{2029}' => ' ',
                        c => c,
                    })
                    .collect();
                Ok(Node::Operator(name))
            }
            // Bold applies to flat text only; a structure (\mathbf{x+y}) is flattened to
            // its text, which keeps the content and loses the structure (as tex2word-math).
            "mathbf" | "boldsymbol" | "bm" => {
                let text = flatten_text(&self.parse_atom()?)?;
                Ok(Node::Styled { sty: "b", text })
            }
            "mathit" => Ok(Node::Run(flatten_text(&self.parse_atom()?)?)),
            // Math class wrappers change only the spacing: the content passes through.
            "mathbin" | "mathrel" | "mathop" | "mathord" | "mathopen" | "mathclose"
            | "mathpunct" | "mathinner" => self.parse_atom(),
            // Double-struck, script and fraktur alphabets: Unicode math letters.
            "mathbb" | "mathcal" | "mathscr" | "mathfrak" => {
                let text = flatten_text(&self.parse_atom()?)?;
                Ok(Node::Run(alphabet(&name, &text)))
            }
            "binom" | "dbinom" | "tbinom" => {
                let n = self.parse_atom()?;
                let k = self.parse_atom()?;
                Ok(Node::Delim {
                    open: "(".into(),
                    close: ")".into(),
                    body: Box::new(Node::Stack(Box::new(n), Box::new(k))),
                })
            }
            "genfrac" => self.parse_genfrac(),
            "pmod" => Ok(Node::Row(vec![
                Node::Run(" (".into()),
                Node::Operator("mod".into()),
                Node::Run(" ".into()),
                self.parse_atom()?,
                Node::Run(")".into()),
            ])),
            "bmod" => Ok(Node::Operator("mod".into())),
            "underbrace" => {
                let base = self.parse_atom()?;
                Ok(Node::GroupChar {
                    chr: '\u{23df}', // ⏟
                    pos: "bot",
                    base: Box::new(base),
                })
            }
            "overbrace" => {
                let base = self.parse_atom()?;
                Ok(Node::GroupChar {
                    chr: '\u{23de}', // ⏞
                    pos: "top",
                    base: Box::new(base),
                })
            }
            "underset" => {
                let lim = self.parse_atom()?;
                let base = self.parse_atom()?;
                Ok(Node::Lim {
                    pos: "bot",
                    base: Box::new(base),
                    lim: Box::new(lim),
                })
            }
            "overset" | "stackrel" => {
                let lim = self.parse_atom()?;
                let base = self.parse_atom()?;
                Ok(Node::Lim {
                    pos: "top",
                    base: Box::new(base),
                    lim: Box::new(lim),
                })
            }
            "boxed" => Ok(Node::BorderBox(Box::new(self.parse_atom()?))),
            "left" => self.parse_delim(),
            "right" => refuse("\\right without \\left"),
            "begin" => self.parse_environment(),
            "end" => refuse("\\end without \\begin"),
            "overline" => Ok(Node::Bar {
                top: true,
                base: Box::new(self.parse_atom()?),
            }),
            "underline" => Ok(Node::Bar {
                top: false,
                base: Box::new(self.parse_atom()?),
            }),
            // Symbols, functions, accents and big operators, from the tables.
            _ => {
                if let Some(chr) = math_accent(&name) {
                    return Ok(Node::Accent {
                        chr,
                        base: Box::new(self.parse_atom()?),
                    });
                }
                if let Some((op, over_under)) = nary_symbol(&name) {
                    // `\limits` and `\nolimits` right after the operator set where its
                    // limits go, against the operator's default.
                    self.skip_space();
                    let over_under = if self.at_command("limits") {
                        self.i += "\\limits".len();
                        true
                    } else if self.at_command("nolimits") {
                        self.i += "\\nolimits".len();
                        false
                    } else {
                        over_under
                    };
                    let (sub, sup) = self.parse_scripts()?;
                    let body = self.parse_operand()?;
                    return Ok(Node::Nary {
                        op: op.to_string(),
                        sub,
                        sup,
                        body: Box::new(body),
                        over_under,
                    });
                }
                if let Some(f) = function_name(&name) {
                    return Ok(Node::Operator(f.to_string()));
                }
                if let Some(sym) = math_symbol(&name) {
                    return Ok(Node::Run(sym.to_string()));
                }
                refuse(format!("unsupported command \\{name}"))
            }
        }
    }

    /// The operand of an n-ary operator: the next atom, with its scripts. One atom only,
    /// as LaTeX binds it (the operand of `\sum_{i=1}^n i + j` is `i`, not `i + j`).
    fn parse_operand(&mut self) -> PResult<Node> {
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
    fn parse_delim(&mut self) -> PResult<Node> {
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

    /// Parses the arguments of `\genfrac{left}{right}{thickness}{style}{num}{den}` (the
    /// command read): a fraction, with a bar unless the thickness is zero, between the
    /// delimiters when they are given. The style only sets the size, which Word chooses;
    /// any other thickness is refused.
    fn parse_genfrac(&mut self) -> PResult<Node> {
        let open = self.group_delim()?;
        let close = self.group_delim()?;
        let (start, end) = self.read_group()?;
        let thickness: String = self.s[start..end]
            .iter()
            .filter(|c| !c.is_whitespace())
            .collect();
        // A length such as `0pt` or `0.0em`: its number, the unit left out.
        let zero = thickness
            .trim_end_matches(|c: char| c.is_ascii_alphabetic())
            .parse::<f64>()
            .is_ok_and(|value| value == 0.0);
        let bar = match thickness.as_str() {
            "" => true,
            _ if zero => false,
            _ => return refuse("\\genfrac with a rule thickness other than 0 or the default"),
        };
        let (start, end) = self.read_group()?;
        let style: String = self.s[start..end]
            .iter()
            .filter(|c| !c.is_whitespace())
            .collect();
        if !matches!(style.as_str(), "" | "0" | "1" | "2" | "3") {
            return refuse("\\genfrac with an unknown style");
        }
        let num = Box::new(self.parse_atom()?);
        let den = Box::new(self.parse_atom()?);
        let fraction = if bar {
            Node::Frac(num, den)
        } else {
            Node::Stack(num, den)
        };
        Ok(if open.is_empty() && close.is_empty() {
            fraction
        } else {
            Node::Delim {
                open,
                close,
                body: Box::new(fraction),
            }
        })
    }

    /// A delimiter given as a group argument (`{(}`, `{\langle}`, `{}`): its character,
    /// empty for none.
    fn group_delim(&mut self) -> PResult<String> {
        let (start, end) = self.read_group()?;
        let after = self.i;
        if self.s[start..end].iter().all(|c| c.is_whitespace()) {
            return Ok(String::new());
        }
        let outer_end = self.end;
        self.i = start;
        self.end = end;
        let delim = self.read_delim();
        self.skip_space();
        let whole = self.i == end;
        self.end = outer_end;
        self.i = after;
        let delim = delim?;
        if !whole {
            return refuse("\\genfrac delimiter of more than one token");
        }
        Ok(delim)
    }

    /// Parses `s[start..end]` as a sequence, which must use all of it (a stray `}` is
    /// refused), then restores the outer range. The cursor is left at `end`.
    fn parse_range(&mut self, start: usize, end: usize) -> PResult<Node> {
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
    fn read_group(&mut self) -> PResult<(usize, usize)> {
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

    /// Reads `\text{…}` as text, after the command: spaces are kept (a run of them as
    /// one, as LaTeX does), braces only group, and the escapes `\{ \} \% \& \_ \# \$ \ `
    /// give their character. Anything else LaTeX would read as a command or as math is
    /// refused.
    fn parse_text(&mut self) -> PResult<String> {
        let (start, end) = self.read_group()?;
        let mut text = String::new();
        let mut k = start;
        while k < end {
            let c = self.s[k];
            k += 1;
            match c {
                '{' | '}' => {}
                '\\' => match self.s.get(k) {
                    Some(&escaped) if k < end && "{}%&_#$ ".contains(escaped) => {
                        text.push(escaped);
                        k += 1;
                    }
                    _ => return refuse("unsupported command in \\text"),
                },
                '~' => text.push('\u{a0}'),
                '$' => return refuse("math inside \\text"),
                c if c.is_whitespace() => {
                    if !text.ends_with(' ') {
                        text.push(' ');
                    }
                }
                c => text.push(c),
            }
        }
        Ok(text)
    }

    /// Parses `\begin{env} … \end{env}` (`\begin` already read). Unknown environments
    /// are refused rather than drawn as a matrix.
    fn parse_environment(&mut self) -> PResult<Node> {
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

    fn matches(&self, pat: &[char]) -> bool {
        self.i + pat.len() <= self.end && self.s[self.i..self.i + pat.len()] == *pat
    }

    /// Reads the delimiter after `\left` or `\right`: one character, a command, or `.`
    /// (none). One LaTeX does not know is refused rather than dropped.
    fn read_delim(&mut self) -> PResult<String> {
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
    fn read_bracket(&mut self) -> PResult<Node> {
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
    fn at_command(&self, name: &str) -> bool {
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

/// Parses LaTeX math into the tree every output is written from, after the preparation
/// for its display ([`prepare`]).
///
/// Anything that cannot be written without loss is refused, so that the caller keeps
/// the `$latex$` source and nothing is lost silently. Every output refuses the same.
pub(crate) fn parse(latex: &str, display: Display) -> Result<Node, Refused> {
    let latex = prepare(latex, display);
    let latex = latex.as_str();
    if latex.len() > MAX_LATEX_BYTES {
        return refuse(format!("formula longer than {MAX_LATEX_BYTES} bytes"));
    }
    if let Some(c) = latex.chars().find(|&c| !is_xml_char(c)) {
        return refuse(format!("invalid character U+{:04X}", u32::from(c)));
    }
    let s: Vec<char> = latex.chars().collect();
    let mut p = Parser {
        end: s.len(),
        s,
        i: 0,
        depth: 0,
    };
    let node = p.parse_row()?;
    if p.peek().is_some() {
        return refuse("unmatched }");
    }
    Ok(node)
}

/// Converts LaTeX math to a whole `<m:oMath>…</m:oMath>` element.
pub(crate) fn convert(latex: &str, display: Display) -> Result<String, Refused> {
    Ok(format!(
        "<m:oMath>{}</m:oMath>",
        render(&parse(latex, display)?)
    ))
}

/// Whether the whole of `latex` is one operand of an n-ary operator (one atom with its
/// scripts), as the parser binds it: the reader braces any other n-ary base.
pub(crate) fn is_one_operand(latex: &str) -> bool {
    let s: Vec<char> = latex.chars().collect();
    let mut p = Parser {
        end: s.len(),
        s,
        i: 0,
        depth: 0,
    };
    p.parse_operand().is_ok() && {
        p.skip_space();
        p.peek().is_none()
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

/// Accent command → combining character (the `chr` of `m:acc`).
fn math_accent(name: &str) -> Option<char> {
    Some(match name {
        "hat" | "widehat" => '\u{0302}', // \widehat as a narrow hat: same content
        "tilde" | "widetilde" => '\u{0303}',
        "bar" => '\u{0304}',
        "vec" | "overrightarrow" => '\u{20D7}',
        "dot" => '\u{0307}',
        "ddot" => '\u{0308}',
        "dddot" => '\u{20DB}',
        "check" => '\u{030C}',
        "breve" => '\u{0306}',
        "acute" => '\u{0301}',
        "grave" => '\u{0300}',
        "mathring" => '\u{030A}',
        // \not: the negation slash (combining), \not= gives ≠
        "not" => '\u{0338}',
        _ => return None,
    })
}

/// Big n-ary operators: `(character, over_under)`; sums set their limits above and
/// below, integrals beside.
fn nary_symbol(name: &str) -> Option<(&'static str, bool)> {
    Some(match name {
        "sum" => ("∑", true),
        "prod" => ("∏", true),
        "coprod" => ("∐", true),
        "bigcup" => ("⋃", true),
        "bigcap" => ("⋂", true),
        "bigsqcup" => ("⨆", true),
        "bigvee" => ("⋁", true),
        "bigwedge" => ("⋀", true),
        "bigoplus" => ("⨁", true),
        "bigotimes" => ("⨂", true),
        "bigodot" => ("⨀", true),
        "int" => ("∫", false),
        "iint" => ("∬", false),
        "iiint" => ("∭", false),
        "oint" => ("∮", false),
        _ => return None,
    })
}

/// Math function names (upright).
fn function_name(name: &str) -> Option<&'static str> {
    Some(match name {
        "sin" => "sin",
        "cos" => "cos",
        "tan" => "tan",
        "cot" => "cot",
        "sec" => "sec",
        "csc" => "csc",
        "sinh" => "sinh",
        "cosh" => "cosh",
        "tanh" => "tanh",
        "coth" => "coth",
        "arcsin" => "arcsin",
        "arccos" => "arccos",
        "arctan" => "arctan",
        "log" => "log",
        "ln" => "ln",
        "lg" => "lg",
        "exp" => "exp",
        "lim" => "lim",
        "limsup" => "lim sup",
        "liminf" => "lim inf",
        "max" => "max",
        "min" => "min",
        "inf" => "inf",
        "sup" => "sup",
        "det" => "det",
        "gcd" => "gcd",
        "deg" => "deg",
        "dim" => "dim",
        "ker" => "ker",
        "hom" => "hom",
        "arg" => "arg",
        "Pr" => "Pr",
        "mod" | "bmod" => "mod",
        _ => return None,
    })
}

/// Ordinary symbols (Greek letters, binary operators, relations, arrows, logic, sets…).
#[expect(clippy::too_many_lines, reason = "a symbol table, one entry per line")]
fn math_symbol(name: &str) -> Option<&'static str> {
    Some(match name {
        // ---- Greek, small letters ----
        "alpha" => "α",
        "beta" => "β",
        "gamma" => "γ",
        "delta" => "δ",
        "epsilon" => "ϵ",
        "varepsilon" => "ε",
        "zeta" => "ζ",
        "eta" => "η",
        "theta" => "θ",
        "vartheta" => "ϑ",
        "iota" => "ι",
        "kappa" => "κ",
        "lambda" => "λ",
        "mu" => "μ",
        "nu" => "ν",
        "xi" => "ξ",
        "pi" => "π",
        "varpi" => "ϖ",
        "rho" => "ρ",
        "varrho" => "ϱ",
        "sigma" => "σ",
        "varsigma" => "ς",
        "tau" => "τ",
        "upsilon" => "υ",
        "phi" => "ϕ",
        "varphi" => "φ",
        "chi" => "χ",
        "psi" => "ψ",
        "omega" => "ω",
        // ---- Greek, capitals ----
        "Gamma" => "Γ",
        "Delta" => "Δ",
        "Theta" => "Θ",
        "Lambda" => "Λ",
        "Xi" => "Ξ",
        "Pi" => "Π",
        "Sigma" => "Σ",
        "Upsilon" => "Υ",
        "Phi" => "Φ",
        "Psi" => "Ψ",
        "Omega" => "Ω",
        // ---- Binary operators ----
        "times" => "×",
        "div" => "÷",
        "pm" => "±",
        "mp" => "∓",
        "cdot" => "⋅",
        "ast" => "∗",
        "star" => "⋆",
        "circ" => "∘",
        "bullet" => "∙",
        "oplus" => "⊕",
        "ominus" => "⊖",
        "otimes" => "⊗",
        "odot" => "⊙",
        "cup" => "∪",
        "cap" => "∩",
        "setminus" | "smallsetminus" => "∖",
        "wedge" | "land" => "∧",
        "vee" | "lor" => "∨",
        "sqcup" => "⊔",
        "sqcap" => "⊓",
        // ---- Relations ----
        "leq" | "le" => "≤",
        "geq" | "ge" => "≥",
        "neq" | "ne" => "≠",
        "equiv" => "≡",
        "approx" => "≈",
        "cong" => "≅",
        "sim" => "∼",
        "simeq" => "≃",
        "propto" => "∝",
        "ll" => "≪",
        "gg" => "≫",
        "subset" => "⊂",
        "supset" => "⊃",
        "subseteq" => "⊆",
        "supseteq" => "⊇",
        "in" => "∈",
        "notin" => "∉",
        "ni" => "∋",
        "perp" | "bot" => "⊥",
        "parallel" => "∥",
        "mid" => "∣",
        "models" => "⊨",
        "vdash" => "⊢",
        "prec" => "≺",
        "succ" => "≻",
        "lhd" | "vartriangleleft" => "⊲",
        "rhd" | "vartriangleright" => "⊳",
        "unlhd" | "trianglelefteq" => "⊴",
        "unrhd" | "trianglerighteq" => "⊵",
        "ntrianglelefteq" => "⋬",
        "ntrianglerighteq" => "⋭",
        "nmid" => "∤",
        "nparallel" => "∦",
        "upharpoonright" | "restriction" => "↾",
        "upharpoonleft" => "↿",
        "downharpoonright" => "⇂",
        "downharpoonleft" => "⇃",
        // ---- Arrows ----
        "to" | "rightarrow" => "→",
        "leftarrow" | "gets" => "←",
        "leftrightarrow" => "↔",
        "Rightarrow" => "⇒",
        "Leftarrow" => "⇐",
        "Leftrightarrow" => "⇔",
        "mapsto" => "↦",
        "hookrightarrow" => "↪",
        "uparrow" => "↑",
        "downarrow" => "↓",
        "longrightarrow" => "⟶",
        "longleftarrow" => "⟵",
        "implies" => "⟹",
        "iff" => "⟺",
        // ---- Logic, sets, miscellaneous ----
        "forall" => "∀",
        "exists" => "∃",
        "nexists" => "∄",
        "neg" | "lnot" => "¬",
        "nabla" => "∇",
        "partial" => "∂",
        "infty" => "∞",
        "emptyset" | "varnothing" => "∅",
        "angle" => "∠",
        "triangle" => "△",
        "square" => "□",
        "diamond" => "⋄",
        "aleph" => "ℵ",
        "hbar" => "ℏ",
        "ell" => "ℓ",
        "Re" => "ℜ",
        "Im" => "ℑ",
        "wp" => "℘",
        "prime" => "′",
        "dagger" => "†",
        "ddagger" => "‡",
        "top" => "⊤",
        "surd" => "√",
        "flat" => "♭",
        "sharp" => "♯",
        // ---- Dots ----
        "cdots" => "⋯",
        "ldots" | "dots" => "…",
        "vdots" => "⋮",
        "ddots" => "⋱",
        // ---- Escaped literals ----
        "{" => "{",
        "}" => "}",
        "|" => "‖",
        "%" => "%",
        "&" => "&",
        "#" => "#",
        "_" => "_",
        "$" => "$",
        "backslash" => "\\",
        "langle" => "⟨",
        "rangle" => "⟩",
        "lceil" => "⌈",
        "rceil" => "⌉",
        "lfloor" => "⌊",
        "rfloor" => "⌋",
        // ---- Spaces, by LaTeX width, as Unicode spaces ----
        // `\,` thin, `\:` medium, `\;` thick, `\quad` em, `\qquad` two em; `\!` (negative
        // thin space) has no Unicode form and gives nothing; `\ ` is about a thin space.
        "," | "thinspace" | " " => "\u{2009}", // thin space
        ":" => "\u{2005}",                     // medium: four-per-em space
        ";" => "\u{2004}",                     // thick: three-per-em space
        "quad" => "\u{2003}",                  // em space
        "qquad" => "\u{2003}\u{2003}",         // two em spaces
        "!" => "",                             // negative thin space: nothing
        _ => return None,
    })
}

/// `\left`/`\right` delimiter commands → character, `None` for an unknown one.
fn delim_symbol(name: &str) -> Option<&'static str> {
    Some(match name {
        "lbrace" | "{" => "{",
        "rbrace" | "}" => "}",
        "lbrack" => "[",
        "rbrack" => "]",
        "vert" | "lvert" | "rvert" => "|",
        "Vert" | "lVert" | "rVert" | "|" => "‖",
        "langle" => "⟨",
        "rangle" => "⟩",
        "lceil" => "⌈",
        "rceil" => "⌉",
        "lfloor" => "⌊",
        "rfloor" => "⌋",
        "backslash" => "\\",
        "uparrow" => "↑",
        "downarrow" => "↓",
        _ => return None,
    })
}

/// The environments the parser knows (name without its `*`).
fn environment(env: &str) -> Option<Environment> {
    Some(match env {
        "matrix" | "smallmatrix" | "array" | "alignat" => Environment::Matrix(None),
        "pmatrix" => Environment::Matrix(Some(("(", ")"))),
        "bmatrix" => Environment::Matrix(Some(("[", "]"))),
        "Bmatrix" => Environment::Matrix(Some(("{", "}"))),
        "vmatrix" => Environment::Matrix(Some(("|", "|"))),
        "Vmatrix" => Environment::Matrix(Some(("‖", "‖"))),
        "cases" => Environment::Matrix(Some(("{", ""))),
        "aligned" | "align" | "gathered" => Environment::EqArray,
        _ => return None,
    })
}

/// Math alphabets: ASCII letters and digits → Unicode math letters (double-struck,
/// script, fraktur).
fn alphabet(style: &str, s: &str) -> String {
    s.chars()
        .map(|c| alpha_char(style, c).unwrap_or(c))
        .collect()
}

fn nth(table: &str, i: usize) -> Option<char> {
    table.chars().nth(i)
}

fn alpha_char(style: &str, c: char) -> Option<char> {
    let upper = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let idx = upper.find(c);
    match style {
        "mathbb" => {
            if let Some(i) = idx {
                return nth("𝔸𝔹ℂ𝔻𝔼𝔽𝔾ℍ𝕀𝕁𝕂𝕃𝕄ℕ𝕆ℙℚℝ𝕊𝕋𝕌𝕍𝕎𝕏𝕐ℤ", i);
            }
            if c.is_ascii_lowercase() {
                return char::from_u32(0x1D552 + (c as u32 - 'a' as u32));
            }
            if c.is_ascii_digit() {
                return char::from_u32(0x1D7D8 + (c as u32 - '0' as u32));
            }
            None
        }
        "mathcal" | "mathscr" => idx.and_then(|i| nth("𝒜ℬ𝒞𝒟ℰℱ𝒢ℋℐ𝒥𝒦ℒℳ𝒩𝒪𝒫𝒬ℛ𝒮𝒯𝒰𝒱𝒲𝒳𝒴𝒵", i)),
        "mathfrak" => {
            if let Some(i) = idx {
                return nth("𝔄𝔅ℭ𝔇𝔈𝔉𝔊ℌℑ𝔍𝔎𝔏𝔐𝔑𝔒𝔓𝔔ℜ𝔖𝔗𝔘𝔙𝔚𝔛𝔜ℨ", i);
            }
            if c.is_ascii_lowercase() {
                return char::from_u32(0x1D51E + (c as u32 - 'a' as u32));
            }
            None
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Merges adjacent runs and drops empty ones.
fn push_merge(items: &mut Vec<Node>, atom: Node) {
    if let Node::Run(s) = &atom {
        if s.is_empty() {
            return;
        }
        if let Some(Node::Run(prev)) = items.last_mut() {
            prev.push_str(s);
            return;
        }
    }
    items.push(atom);
}

/// Flattens a node to plain text (for `\mathrm` and the like).
///
/// A math structure (fraction, root, script…) is refused: flattening would lose it.
fn flatten_text(node: &Node) -> PResult<String> {
    match node {
        Node::Run(s) | Node::Upright(s) | Node::Operator(s) | Node::Text(s) => Ok(s.clone()),
        Node::Row(items) => {
            let mut out = String::new();
            for item in items {
                out.push_str(&flatten_text(item)?);
            }
            Ok(out)
        }
        _ => refuse("math structure inside \\mathrm or a similar command"),
    }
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

/// Escapes XML text or an attribute value; `"` too, for attributes. The input holds
/// only characters XML allows (checked by [`convert`]).
fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}

/// A math italic run; `xml:space` keeps a leading or trailing space.
fn run(s: &str) -> String {
    if s.is_empty() {
        return String::new();
    }
    let space = if s.starts_with(' ') || s.ends_with(' ') {
        " xml:space=\"preserve\""
    } else {
        ""
    };
    format!("<m:r><m:t{space}>{}</m:t></m:r>", escape(s))
}

/// An upright run (`<m:nor/>` turns off the math italic).
fn upright(s: &str) -> String {
    if s.is_empty() {
        return String::new();
    }
    format!(
        "<m:r><m:rPr><m:nor/></m:rPr><m:t xml:space=\"preserve\">{}</m:t></m:r>",
        escape(s)
    )
}

/// Renders a node as the content of a container (`m:e`, `m:num`…), at least one run.
fn cell(node: &Node) -> String {
    let r = render(node);
    if r.is_empty() {
        "<m:r><m:t></m:t></m:r>".to_string()
    } else {
        r
    }
}

/// Renders the math AST as OMML.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per node type, each its own XML element"
)]
fn render(node: &Node) -> String {
    match node {
        Node::Run(s) => run(s),
        Node::Upright(s) | Node::Operator(s) | Node::Text(s) => upright(s),
        Node::Row(items) => items.iter().map(render).collect(),
        Node::Frac(num, den) => format!(
            "<m:f><m:fPr><m:type m:val=\"bar\"/></m:fPr><m:num>{}</m:num><m:den>{}</m:den></m:f>",
            cell(num),
            cell(den)
        ),
        Node::Sup(base, sup) => format!(
            "<m:sSup><m:e>{}</m:e><m:sup>{}</m:sup></m:sSup>",
            cell(base),
            cell(sup)
        ),
        Node::Sub(base, sub) => format!(
            "<m:sSub><m:e>{}</m:e><m:sub>{}</m:sub></m:sSub>",
            cell(base),
            cell(sub)
        ),
        Node::SubSup(base, sub, sup) => format!(
            "<m:sSubSup><m:e>{}</m:e><m:sub>{}</m:sub><m:sup>{}</m:sup></m:sSubSup>",
            cell(base),
            cell(sub),
            cell(sup)
        ),
        Node::Sqrt(rad) => format!(
            "<m:rad><m:radPr><m:degHide m:val=\"1\"/></m:radPr><m:deg/><m:e>{}</m:e></m:rad>",
            cell(rad)
        ),
        Node::Root(index, rad) => format!(
            "<m:rad><m:radPr><m:degHide m:val=\"0\"/></m:radPr><m:deg>{}</m:deg><m:e>{}</m:e></m:rad>",
            cell(index),
            cell(rad)
        ),
        Node::Nary {
            op,
            sub,
            sup,
            body,
            over_under,
        } => {
            let limloc = if *over_under { "undOvr" } else { "subSup" };
            let (lower_hide, lower_xml) = match sub {
                Some(n) => ("0", render(n)),
                None => ("1", String::new()),
            };
            let (upper_hide, upper_xml) = match sup {
                Some(n) => ("0", render(n)),
                None => ("1", String::new()),
            };
            format!(
                "<m:nary><m:naryPr><m:chr m:val=\"{}\"/><m:limLoc m:val=\"{limloc}\"/>\
                 <m:subHide m:val=\"{lower_hide}\"/><m:supHide m:val=\"{upper_hide}\"/></m:naryPr>\
                 <m:sub>{lower_xml}</m:sub><m:sup>{upper_xml}</m:sup><m:e>{}</m:e></m:nary>",
                escape(op),
                cell(body)
            )
        }
        Node::Delim { open, close, body } => format!(
            "<m:d><m:dPr><m:begChr m:val=\"{}\"/><m:endChr m:val=\"{}\"/></m:dPr><m:e>{}</m:e></m:d>",
            escape(open),
            escape(close),
            cell(body)
        ),
        Node::Accent { chr, base } => format!(
            "<m:acc><m:accPr><m:chr m:val=\"{}\"/></m:accPr><m:e>{}</m:e></m:acc>",
            escape(&chr.to_string()),
            cell(base)
        ),
        Node::Bar { top, base } => format!(
            "<m:bar><m:barPr><m:pos m:val=\"{}\"/></m:barPr><m:e>{}</m:e></m:bar>",
            if *top { "top" } else { "bot" },
            cell(base)
        ),
        Node::Styled { sty, text } => {
            if text.is_empty() {
                String::new()
            } else {
                format!(
                    "<m:r><m:rPr><m:sty m:val=\"{}\"/></m:rPr><m:t xml:space=\"preserve\">{}</m:t></m:r>",
                    sty,
                    escape(text)
                )
            }
        }
        Node::Stack(num, den) => format!(
            "<m:f><m:fPr><m:type m:val=\"noBar\"/></m:fPr><m:num>{}</m:num><m:den>{}</m:den></m:f>",
            cell(num),
            cell(den)
        ),
        Node::Matrix { rows, delim } => {
            let ncols = rows.iter().map(Vec::len).max().unwrap_or(0);
            let mut m = String::from("<m:m>");
            for row in rows {
                m.push_str("<m:mr>");
                for c in 0..ncols {
                    let content = row
                        .get(c)
                        .map_or_else(|| "<m:r><m:t></m:t></m:r>".to_string(), cell);
                    let _ = write!(m, "<m:e>{content}</m:e>");
                }
                m.push_str("</m:mr>");
            }
            m.push_str("</m:m>");
            match delim {
                Some((open, close)) => format!(
                    "<m:d><m:dPr><m:begChr m:val=\"{}\"/><m:endChr m:val=\"{}\"/></m:dPr><m:e>{}</m:e></m:d>",
                    escape(open),
                    escape(close),
                    m
                ),
                None => m,
            }
        }
        Node::EqArray { rows } => {
            let mut out = String::from("<m:eqArr>");
            for row in rows {
                // The cells side by side, their & marks left out.
                let mut items = Vec::new();
                for node in row {
                    match node {
                        Node::Row(nodes) => {
                            for node in nodes {
                                push_merge(&mut items, node.clone());
                            }
                        }
                        node => push_merge(&mut items, node.clone()),
                    }
                }
                let _ = write!(out, "<m:e>{}</m:e>", cell(&Node::Row(items)));
            }
            out.push_str("</m:eqArr>");
            out
        }
        // A brace above sits on the base's baseline only with `vertJc bot`: without it,
        // Word lowers and shrinks the base.
        Node::GroupChar { chr, pos, base } => format!(
            "<m:groupChr><m:groupChrPr><m:chr m:val=\"{}\"/><m:pos m:val=\"{pos}\"/>{}\
             </m:groupChrPr><m:e>{}</m:e></m:groupChr>",
            escape(&chr.to_string()),
            if *pos == "top" {
                "<m:vertJc m:val=\"bot\"/>"
            } else {
                ""
            },
            cell(base)
        ),
        Node::PreScripts { sub, sup, base } => format!(
            "<m:sPre><m:sub>{}</m:sub><m:sup>{}</m:sup><m:e>{}</m:e></m:sPre>",
            cell(sub),
            cell(sup),
            cell(base)
        ),
        Node::Lim { pos, base, lim } => format!(
            "<m:lim{}><m:e>{}</m:e><m:lim>{}</m:lim></m:lim{}>",
            if *pos == "top" { "Upp" } else { "Low" },
            cell(base),
            cell(lim),
            if *pos == "top" { "Upp" } else { "Low" }
        ),
        Node::BorderBox(base) => format!("<m:borderBox><m:e>{}</m:e></m:borderBox>", cell(base)),
    }
}

#[cfg(test)]
mod tests;
