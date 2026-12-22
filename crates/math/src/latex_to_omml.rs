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

use parser::Parser;
use render::render;

use crate::prepare::prepare;
use crate::{Display, MAX_LATEX_BYTES, Refused, is_xml_char};

mod commands;
mod environments;
mod parser;
mod render;
mod symbols;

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

#[cfg(test)]
mod tests;
