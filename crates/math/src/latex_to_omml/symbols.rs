//! The names LaTeX commands stand for: symbols, operators, delimiters, accents, environments
//! and alphabets.
//! Derived from tex2word-math, like the module above it; its header lists the changes.

use super::environments::Environment;

/// Accent command → combining character (the `chr` of `m:acc`).
pub(super) fn math_accent(name: &str) -> Option<char> {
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
pub(super) fn nary_symbol(name: &str) -> Option<(&'static str, bool)> {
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
pub(super) fn function_name(name: &str) -> Option<&'static str> {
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
pub(super) fn math_symbol(name: &str) -> Option<&'static str> {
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
pub(super) fn delim_symbol(name: &str) -> Option<&'static str> {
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
pub(super) fn environment(env: &str) -> Option<Environment> {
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
pub(super) fn alphabet(style: &str, s: &str) -> String {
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
