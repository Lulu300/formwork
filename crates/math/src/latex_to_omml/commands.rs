//! Reads a command and its arguments: fractions, roots, operators, accents, `\text` and
//! `\genfrac`.
//! Derived from tex2word-math, like the module above it; its header lists the changes.

use super::parser::Parser;
use super::render::flatten_text;
use super::symbols::{alphabet, function_name, math_accent, math_symbol, nary_symbol};
use super::{Node, PResult, refuse};

impl Parser {
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per LaTeX command, most of them a few lines"
    )]
    pub(super) fn parse_command(&mut self) -> PResult<Node> {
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
}
