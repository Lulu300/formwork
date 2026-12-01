//! The fonts a page carries: the faces of the shipped fonts its roles use, reduced to the
//! characters it shows, as `@font-face` rules with `data:` URIs (V4-D11, SMP-03).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use base64::Engine;
use formwork_core::message;
use formwork_core::{Output, Warning};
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
    /// The generic CSS family the page falls back to in this role.
    fn fallback(self) -> &'static str {
        match self {
            Role::Text => "sans-serif",
            Role::Code => "monospace",
            Role::Math => "math",
        }
    }

    fn chars(self, chars: &Chars) -> &BTreeSet<char> {
        match self {
            Role::Text => &chars.text,
            Role::Code => &chars.code,
            Role::Math => &chars.math,
        }
    }
}

/// A font family a page asks for, with the faces it uses: (weight, italic).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Family {
    name: String,
    role: Role,
    faces: &'static [(u16, bool)],
}

impl Family {
    pub(crate) fn new(name: &str, role: Role, faces: &'static [(u16, bool)]) -> Self {
        Self {
            name: name.to_owned(),
            role,
            faces,
        }
    }
}

/// One face of a font file in the folder.
#[derive(Debug, Clone)]
struct Face {
    path: PathBuf,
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

/// The `@font-face` rules of the faces `families` use from the fonts in `folder`, each
/// reduced to the characters its role shows in `chars`. A family the page uses that the
/// folder lacks, or that cannot be read, falls back to the reader's fonts with an SMP-03
/// warning, once per family.
pub(crate) fn embed(folder: Option<&Path>, families: &[Family], chars: &Chars) -> Output<String> {
    let faces = folder.map(scan).unwrap_or_default();
    let mut warnings = Vec::new();
    let mut missing: Vec<&str> = Vec::new();
    // Each face to embed, once, with the characters it shows.
    let mut chosen: Vec<(&Face, &str, BTreeSet<char>)> = Vec::new();
    for family in families {
        let shown = family.role.chars(chars);
        if shown.is_empty() || missing.contains(&family.name.as_str()) {
            continue;
        }
        let candidates: Vec<&Face> = faces
            .iter()
            .filter(|face| face.family.eq_ignore_ascii_case(&family.name))
            .collect();
        if candidates.is_empty() {
            missing.push(&family.name);
            warnings.push(Warning::new(message::smp_03_font(
                &family.name,
                family.role.fallback(),
            )));
            continue;
        }
        for &(weight, italic) in family.faces {
            let best = candidates
                .iter()
                .min_by_key(|face| face.distance(weight, italic))
                .expect("a family has a face");
            match chosen.iter_mut().find(|(face, ..)| face.path == best.path) {
                Some((.., set)) => set.extend(shown),
                None => chosen.push((best, &family.name, shown.clone())),
            }
        }
    }
    let mut css = String::new();
    for (face, family, shown) in chosen {
        match face_rule(face, family, &shown) {
            Some(rule) => css.push_str(&rule),
            None if !missing.contains(&family) => {
                missing.push(family);
                warnings.push(Warning::new(message::smp_03_font(family, "sans-serif")));
            }
            None => {}
        }
    }
    Output {
        value: css,
        warnings,
    }
}

/// The faces of the `.ttf` and `.otf` files under `folder`, at any depth. Unreadable files
/// are skipped.
fn scan(folder: &Path) -> Vec<Face> {
    let mut faces = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        let mut paths: Vec<PathBuf> = entries.filter_map(|e| Some(e.ok()?.path())).collect();
        paths.sort();
        for path in paths {
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let extension = path.extension().map(|e| e.to_string_lossy().to_lowercase());
            if matches!(extension.as_deref(), Some("ttf" | "otf"))
                && let Some(face) = read_face(&path)
            {
                faces.push(face);
            }
        }
    }
    faces
}

/// The family, weights and style of the font file at `path`.
fn read_face(path: &Path) -> Option<Face> {
    let data = fs::read(path).ok()?;
    let face = ttf_parser::Face::parse(&data, 0).ok()?;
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
    let fvar = FontRef::new(&data).ok().and_then(|font| font.fvar().ok());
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
        path: path.to_path_buf(),
        family,
        weights,
        italic: face.is_italic() || face.is_oblique(),
    })
}

/// The `@font-face` rule of `face` as `family`, reduced to `shown`; `None` when the file
/// cannot be read or reduced.
fn face_rule(face: &Face, family: &str, shown: &BTreeSet<char>) -> Option<String> {
    let data = fs::read(&face.path).ok()?;
    let subset = subset(&data, shown)?;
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
        .filter(|c| !matches!(c, '"' | '\\'))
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

    /// The Liberation fonts the Mermaid renderer ships, as a stand-in for the shipped set.
    fn liberation() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../mermaid/fonts")
    }

    fn chars(text: &str, code: &str) -> Chars {
        Chars {
            text: text.chars().collect(),
            code: code.chars().collect(),
            math: BTreeSet::new(),
        }
    }

    #[test]
    fn faces_are_found_by_family_and_weight() {
        let faces = scan(&liberation());
        let sans: Vec<_> = faces
            .iter()
            .filter(|face| face.family == "Liberation Sans")
            .collect();
        assert_eq!(sans.len(), 2, "{faces:?}");
        let bold = sans
            .iter()
            .min_by_key(|face| face.distance(700, false))
            .unwrap();
        assert!(bold.path.ends_with("LiberationSans-Bold.ttf"));
    }

    #[test]
    fn a_used_family_is_embedded_subset_once_per_face() {
        let families = [
            Family::new("Liberation Sans", Role::Text, &[(400, false), (400, true)]),
            Family::new("liberation sans", Role::Text, &[(600, false)]),
        ];
        let made = embed(Some(&liberation()), &families, &chars("Hello", ""));
        assert!(made.warnings.is_empty(), "{:?}", made.warnings);
        // Regular serves the italic too; Bold serves 600.
        assert_eq!(
            made.value.matches("@font-face").count(),
            2,
            "{}",
            made.value
        );
        assert!(made.value.contains("font-weight: 700"));
        // A subset of a few letters is far below the 400 KB file.
        assert!(made.value.len() < 60_000, "{}", made.value.len());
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
    fn smp_03_a_missing_family_warns_once_and_an_unused_one_not_at_all() {
        let families = [
            Family::new("Inter", Role::Text, &[(400, false)]),
            Family::new("Inter", Role::Text, &[(600, false)]),
            Family::new("IBM Plex Mono", Role::Code, &[(400, false)]),
        ];
        let made = embed(Some(&liberation()), &families, &chars("a", ""));
        let ids: Vec<_> = made.warnings.iter().map(|w| w.text.key()).collect();
        assert_eq!(ids, ["SMP-03.font"]);
        assert!(made.value.is_empty());
        assert_eq!(embed(None, &families, &chars("a", "b")).warnings.len(), 2);
    }
}
