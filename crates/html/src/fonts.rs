//! The fonts a page carries: the faces of the fonts Formwork ships that its roles use,
//! reduced to the characters it shows, as `@font-face` rules with `data:` URIs (V4-D11,
//! SMP-03).

use std::collections::BTreeSet;

use base64::Engine;
use formwork_core::message;
use formwork_core::{Output, Warning};
use formwork_fonts::SHIPPED;
use read_fonts::collections::IntSet;
use read_fonts::types::{GlyphId, NameId, Tag};
use read_fonts::{FontRef, TableProvider};
use skera::{
    DEFAULT_LAYOUT_FEATURES, DSIG, EBSC, GLAT, GLOC, JSTF, KERN, KERX, LTSH, MORT, MORX, PCLT,
    Plan, SILF, SILL, SubsetFlags, subset_font,
};

use crate::writer::Chars;

/// Which characters of the page a family shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    /// The text and the headings.
    Text,
    /// Code.
    Code,
    /// Formulas.
    Math,
}

impl Role {
    fn chars(self, chars: &Chars) -> &BTreeSet<char> {
        match self {
            Role::Text => &chars.text,
            Role::Code => &chars.code,
            Role::Math => &chars.math,
        }
    }
}

/// A font family a page asks for, the shipped family that stands in when Formwork does
/// not ship it, and the faces it uses: (weight, italic).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Family {
    name: String,
    fallback: &'static str,
    role: Role,
    faces: &'static [(u16, bool)],
}

impl Family {
    pub(crate) fn new(
        name: &str,
        fallback: &'static str,
        role: Role,
        faces: &'static [(u16, bool)],
    ) -> Self {
        Self {
            name: name.to_owned(),
            fallback,
            role,
            faces,
        }
    }
}

/// One shipped face.
#[derive(Debug, Clone)]
struct Face {
    data: &'static [u8],
    family: String,
    /// The weights it covers: one, or the range of a variable font.
    weights: (u16, u16),
    italic: bool,
}

impl Face {
    /// How far the face is from the one asked for; 0 is a match.
    fn distance(&self, weight: u16, italic: bool) -> u32 {
        let (low, high) = self.weights;
        let off = if weight < low {
            low - weight
        } else {
            weight.saturating_sub(high)
        };
        u32::from(off) + if self.italic == italic { 0 } else { 10_000 }
    }
}

/// The `@font-face` rules of the shipped faces `families` use, each reduced to the
/// characters its role shows in `chars`. A family Formwork does not ship is replaced by
/// its fallback, with an SMP-03 warning once per family; a role the page does not show
/// embeds nothing.
pub(crate) fn embed(families: &[Family], chars: &Chars) -> Output<String> {
    let faces: Vec<Face> = SHIPPED.iter().filter_map(|data| read_face(data)).collect();
    let shipped = |name: &str| -> Vec<&Face> {
        faces
            .iter()
            .filter(|face| face.family.eq_ignore_ascii_case(name))
            .collect()
    };
    let mut warnings = Vec::new();
    let mut warned: Vec<&str> = Vec::new();
    // Each face to embed, once, under the family name it serves, with its characters.
    let mut chosen: Vec<(&Face, String, BTreeSet<char>)> = Vec::new();
    for family in families {
        let shown = family.role.chars(chars);
        if shown.is_empty() {
            continue;
        }
        let mut candidates = shipped(&family.name);
        let mut name = family.name.as_str();
        if candidates.is_empty() {
            if !warned.contains(&name) {
                warned.push(name);
                warnings.push(Warning::new(message::smp_03_font(name, family.fallback)));
            }
            name = family.fallback;
            candidates = shipped(name);
        }
        for &(weight, italic) in family.faces {
            let Some(best) = candidates
                .iter()
                .min_by_key(|face| face.distance(weight, italic))
            else {
                continue;
            };
            match chosen
                .iter_mut()
                .find(|(face, ..)| std::ptr::eq(face.data, best.data))
            {
                Some((.., set)) => set.extend(shown),
                None => chosen.push((best, name.to_owned(), shown.clone())),
            }
        }
    }
    let css = chosen
        .iter()
        .filter_map(|(face, family, shown)| face_rule(face, family, shown))
        .collect();
    Output {
        value: css,
        warnings,
    }
}

/// The family, weights and style of a font file.
fn read_face(data: &'static [u8]) -> Option<Face> {
    let face = ttf_parser::Face::parse(data, 0).ok()?;
    let name = |id: u16| {
        face.names()
            .into_iter()
            .filter(|name| name.name_id == id)
            .find_map(|name| name.to_string())
    };
    let family = name(ttf_parser::name_id::TYPOGRAPHIC_FAMILY)
        .or_else(|| name(ttf_parser::name_id::FAMILY))?;
    let weight = face.weight().to_number();
    // A variable font covers the range of its weight axis.
    let fvar = FontRef::new(data).ok().and_then(|font| font.fvar().ok());
    let axes = fvar.as_ref().and_then(|fvar| fvar.axes().ok());
    let weights = axes
        .and_then(|axes| {
            axes.iter()
                .find(|axis| axis.axis_tag() == Tag::new(b"wght"))
        })
        .map_or((weight, weight), |axis| {
            (
                axis.min_value().to_f64() as u16,
                axis.max_value().to_f64() as u16,
            )
        });
    Some(Face {
        data,
        family,
        weights,
        italic: face.is_italic() || face.is_oblique(),
    })
}

/// The `@font-face` rule of `face` as `family`, reduced to `shown`; `None` when it cannot
/// be reduced.
fn face_rule(face: &Face, family: &str, shown: &BTreeSet<char>) -> Option<String> {
    let subset = subset(face.data, shown)?;
    let (media_type, format) = if subset.starts_with(b"OTTO") {
        ("font/otf", "opentype")
    } else {
        ("font/ttf", "truetype")
    };
    let weight = match face.weights {
        (low, high) if low == high => low.to_string(),
        (low, high) => format!("{low} {high}"),
    };
    let style = if face.italic { "italic" } else { "normal" };
    let data = base64::engine::general_purpose::STANDARD.encode(subset);
    let family: String = family
        .chars()
        .filter(|c| !matches!(c, '"' | '\\' | '<' | '>' | ';' | '{' | '}'))
        .collect();
    Some(format!(
        "@font-face {{ font-family: \"{family}\"; src: url(data:{media_type};base64,{data}) format(\"{format}\"); font-weight: {weight}; font-style: {style}; font-display: block; }}\n"
    ))
}

/// The font `data` reduced to the glyphs of `shown`, with what shaping them needs.
fn subset(data: &[u8], shown: &BTreeSet<char>) -> Option<Vec<u8>> {
    let font = FontRef::new(data).ok()?;
    let unicodes: IntSet<u32> = shown.iter().map(|&c| u32::from(c)).collect();
    // HarfBuzz's defaults (hb-subset-input.cc), as `skera` documents them.
    let dropped: IntSet<Tag> = [
        MORX,
        MORT,
        KERX,
        KERN,
        JSTF,
        DSIG,
        EBSC,
        PCLT,
        LTSH,
        GLAT,
        GLOC,
        SILF,
        SILL,
        Tag::new(b"EBDT"),
        Tag::new(b"EBLC"),
        Tag::new(b"SVG "),
        Tag::new(b"feat"),
    ]
    .into_iter()
    .collect();
    let mut scripts = IntSet::<Tag>::empty();
    scripts.invert();
    let features: IntSet<Tag> = DEFAULT_LAYOUT_FEATURES.iter().copied().collect();
    let mut names = IntSet::<NameId>::empty();
    names.insert_range(NameId::from(0)..=NameId::from(6));
    let languages: IntSet<u16> = [0x0409].into_iter().collect();
    let plan = Plan::new(
        &IntSet::<GlyphId>::empty(),
        &unicodes,
        &font,
        SubsetFlags::default(),
        &dropped,
        &scripts,
        &features,
        &names,
        &languages,
    );
    subset_font(&font, &plan).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(text: &str, code: &str, math: &str) -> Chars {
        Chars {
            text: text.chars().collect(),
            code: code.chars().collect(),
            math: math.chars().collect(),
        }
    }

    #[test]
    fn every_shipped_file_is_one_named_face() {
        let faces: Vec<Face> = SHIPPED.iter().filter_map(|data| read_face(data)).collect();
        assert_eq!(faces.len(), SHIPPED.len());
        let families: BTreeSet<&str> = faces.iter().map(|face| face.family.as_str()).collect();
        for family in ["Inter", "IBM Plex Mono", "Libertinus Math"] {
            assert!(families.contains(family), "{families:?}");
        }
    }

    #[test]
    fn a_used_family_is_embedded_subset_once_per_face() {
        let families = [
            Family::new("Inter", "Inter", Role::Text, &[(400, false), (700, false)]),
            Family::new("inter", "Inter", Role::Text, &[(600, false), (400, false)]),
        ];
        let made = embed(&families, &chars("Hello", "", ""));
        assert!(made.warnings.is_empty(), "{:?}", made.warnings);
        // Regular, Bold and SemiBold, the regular face once.
        assert_eq!(
            made.value.matches("@font-face").count(),
            3,
            "{}",
            made.value
        );
        assert!(made.value.contains("font-weight: 600"));
        // A few letters out of a font of several hundred kilobytes.
        assert!(made.value.len() < 120_000, "{}", made.value.len());
        let font = &made.value[made.value.find("base64,").unwrap() + 7..];
        let font = &font[..font.find(')').unwrap()];
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(font)
            .unwrap();
        let face = ttf_parser::Face::parse(&bytes, 0).unwrap();
        // The subset still maps its characters, as a browser needs.
        assert!(face.glyph_index('H').is_some() && face.glyph_index('Z').is_none());
    }

    #[test]
    fn smp_03_a_family_formwork_does_not_ship_falls_back_once() {
        let families = [
            Family::new("Glossy Sans", "Inter", Role::Text, &[(400, false)]),
            Family::new("Glossy Sans", "Inter", Role::Text, &[(600, false)]),
            Family::new("Glossy Mono", "IBM Plex Mono", Role::Code, &[(400, false)]),
        ];
        let made = embed(&families, &chars("a", "", ""));
        let keys: Vec<_> = made.warnings.iter().map(|w| w.text.key()).collect();
        assert_eq!(keys, ["SMP-03.font"], "no code, so no code font");
        assert!(made.value.contains("font-family: \"Inter\""));
        let math = [Family::new(
            "Libertinus Math",
            "Libertinus Math",
            Role::Math,
            &[(400, false)],
        )];
        assert!(embed(&math, &chars("", "", "")).value.is_empty());
        assert!(!embed(&math, &chars("", "", "∑")).value.is_empty());
    }
}
