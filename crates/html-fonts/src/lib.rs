//! The fonts a web page carries (V4-D11, SMP-03): the faces of the fonts Formwork ships
//! that the page shows, reduced to its characters with `skera`, as `@font-face` rules with
//! `data:` URIs. Only the `formwork` CLI links this crate, as the shipped fonts are large:
//! other programs ask the CLI's helper.

use std::sync::LazyLock;

use base64::Engine;
use formwork_fonts::SHIPPED;
use formwork_html_writer::{EmbeddedFonts, FaceRequest, FontEmbedder, css_family};
use read_fonts::collections::IntSet;
use read_fonts::tables::os2::SelectionFlags;
use read_fonts::types::{GlyphId, NameId, Tag};
use read_fonts::{FontRef, TableProvider};
use skera::{
    DEFAULT_LAYOUT_FEATURES, DSIG, EBSC, GLAT, GLOC, JSTF, KERN, KERX, LTSH, MORT, MORX, PCLT,
    Plan, SILF, SILL, SubsetFlags, subset_font,
};

/// The fonts shipped with Formwork, as a [`FontEmbedder`].
#[derive(Debug, Default, Clone, Copy)]
pub struct ShippedFonts;

impl FontEmbedder for ShippedFonts {
    /// Each face asked for, from the shipped face of its family nearest in weight and
    /// style, once per shipped face; a family Formwork does not ship is replaced by its
    /// fallback and listed in `missing`.
    fn embed(&self, faces: &[FaceRequest]) -> Result<EmbeddedFonts, String> {
        let of = |name: &str| -> Vec<&Face> {
            FACES
                .iter()
                .filter(|face| face.family.eq_ignore_ascii_case(name))
                .collect()
        };
        let mut missing: Vec<String> = Vec::new();
        // Each shipped face to embed, once, under the family it serves, with its characters.
        let mut chosen: Vec<(&Face, String, String)> = Vec::new();
        for request in faces {
            let mut family = request.family.as_str();
            let mut candidates = of(family);
            if candidates.is_empty() {
                if !missing.contains(&request.family) {
                    missing.push(request.family.clone());
                }
                family = &request.fallback;
                candidates = of(family);
            }
            let Some(best) = candidates
                .into_iter()
                .min_by_key(|face| face.distance(request.weight, request.italic))
            else {
                continue;
            };
            match chosen
                .iter_mut()
                // CSS compares family names without case.
                .find(|(face, name, _)| {
                    std::ptr::eq(face.data, best.data) && name.eq_ignore_ascii_case(family)
                }) {
                Some((.., chars)) => chars.push_str(&request.chars),
                None => chosen.push((best, family.to_owned(), request.chars.clone())),
            }
        }
        // Each face is subset on its own thread; the rules keep their order.
        let css = std::thread::scope(|scope| {
            let rules: Vec<_> = (chosen.iter())
                .map(|(face, family, chars)| scope.spawn(move || face_rule(face, family, chars)))
                .collect();
            (rules.into_iter())
                .map(|rule| {
                    rule.join()
                        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
                })
                .collect::<Result<String, String>>()
        })?;
        Ok(EmbeddedFonts { css, missing })
    }
}

/// The shipped faces, read once per process: their names and styles, not their data.
static FACES: LazyLock<Vec<Face>> =
    LazyLock::new(|| SHIPPED.iter().filter_map(|data| read_face(data)).collect());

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

/// The family, weights and style of a font file.
fn read_face(data: &'static [u8]) -> Option<Face> {
    let font = FontRef::new(data).ok()?;
    let name = font.name().ok()?;
    let named = |id: NameId| {
        name.name_record()
            .iter()
            .filter(|record| record.name_id() == id)
            // Windows records first: every shipped font has them, in Unicode.
            .min_by_key(|record| record.platform_id() != 3)
            .and_then(|record| record.string(name.string_data()).ok())
            .map(|text| text.chars().collect::<String>())
    };
    let family = named(NameId::TYPOGRAPHIC_FAMILY_NAME).or_else(|| named(NameId::FAMILY_NAME))?;
    let os2 = font.os2().ok()?;
    let weight = os2.us_weight_class();
    // A variable font covers the range of its weight axis.
    let fvar = font.fvar().ok();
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
    let style = os2.fs_selection();
    Some(Face {
        data,
        family,
        weights,
        italic: style.intersects(SelectionFlags::ITALIC | SelectionFlags::OBLIQUE),
    })
}

/// The `@font-face` rule of `face` as `family`, reduced to `chars`.
fn face_rule(face: &Face, family: &str, chars: &str) -> Result<String, String> {
    let subset =
        subset(face.data, chars).ok_or_else(|| format!("the font {family} cannot be reduced"))?;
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
    Ok(format!(
        "@font-face {{ font-family: {}; src: url(data:{media_type};base64,{data}) format(\"{format}\"); font-weight: {weight}; font-style: {style}; font-display: block; }}\n",
        css_family(family)
    ))
}

/// What every subset keeps or drops besides its characters, built once per process.
struct Options {
    dropped_tables: IntSet<Tag>,
    scripts: IntSet<Tag>,
    features: IntSet<Tag>,
    names: IntSet<NameId>,
    languages: IntSet<u16>,
}

/// HarfBuzz's defaults (hb-subset-input.cc), as `skera` documents them.
static OPTIONS: LazyLock<Options> = LazyLock::new(|| {
    let dropped_tables = [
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
    let mut names = IntSet::<NameId>::empty();
    names.insert_range(NameId::from(0)..=NameId::from(6));
    Options {
        dropped_tables,
        scripts,
        features: DEFAULT_LAYOUT_FEATURES.iter().copied().collect(),
        names,
        languages: [0x0409].into_iter().collect(),
    }
});

/// The font `data` reduced to the glyphs of `chars`, with what shaping them needs.
fn subset(data: &[u8], chars: &str) -> Option<Vec<u8>> {
    let font = FontRef::new(data).ok()?;
    let unicodes: IntSet<u32> = chars.chars().map(u32::from).collect();
    let options = &*OPTIONS;
    let plan = Plan::new(
        &IntSet::<GlyphId>::empty(),
        &unicodes,
        &font,
        SubsetFlags::default(),
        &options.dropped_tables,
        &options.scripts,
        &options.features,
        &options.names,
        &options.languages,
    );
    subset_font(&font, &plan).ok()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn face(family: &str, weight: u16, italic: bool, chars: &str) -> FaceRequest {
        FaceRequest {
            family: family.to_owned(),
            fallback: "Inter".to_owned(),
            weight,
            italic,
            chars: chars.to_owned(),
        }
    }

    #[test]
    fn every_shipped_file_is_one_named_face() {
        let faces = &*FACES;
        assert_eq!(faces.len(), SHIPPED.len());
        let families: BTreeSet<&str> = faces.iter().map(|face| face.family.as_str()).collect();
        for family in [
            "Inter",
            "IBM Plex Mono",
            "Libertinus Math",
            "Source Serif 4",
        ] {
            assert!(families.contains(family), "{families:?}");
        }
        assert!(
            faces
                .iter()
                .any(|face| face.italic && face.family == "Inter")
        );
    }

    #[test]
    fn each_face_asked_for_is_embedded_once_and_reduced() {
        let faces = [
            face("Inter", 400, false, "Hello"),
            face("inter", 400, false, "Hi"),
            face("Inter", 600, false, "Title"),
        ];
        let made = ShippedFonts.embed(&faces).unwrap();
        assert!(made.missing.is_empty());
        assert_eq!(made.css.matches("@font-face").count(), 2);
        assert!(made.css.contains("font-weight: 600") && !made.css.contains("italic;"));
        assert!(made.css.len() < 80_000, "{}", made.css.len());
        let font = &made.css[made.css.find("base64,").unwrap() + 7..];
        let font = &font[..font.find(')').unwrap()];
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(font)
            .unwrap();
        let reduced = FontRef::new(&bytes).unwrap();
        // The subset still maps its characters, as a browser needs.
        let cmap = reduced.cmap().unwrap();
        assert!(cmap.map_codepoint('H').is_some() && cmap.map_codepoint('Z').is_none());
    }

    /// The faces of each `@font-face` rule of `css`, in order: family, weight, style and
    /// the decoded font.
    fn rules(css: &str) -> Vec<(String, String, String, Vec<u8>)> {
        let field = |rule: &str, name: &str| {
            let start = rule.find(name).unwrap() + name.len();
            rule[start..start + rule[start..].find(';').unwrap()].to_owned()
        };
        css.lines()
            .map(|rule| {
                let data = field(rule, "base64,");
                let data = &data[..data.find(')').unwrap()];
                (
                    field(rule, "font-family: "),
                    field(rule, "font-weight: "),
                    field(rule, "font-style: "),
                    base64::engine::general_purpose::STANDARD
                        .decode(data)
                        .unwrap(),
                )
            })
            .collect()
    }

    #[test]
    fn rules_follow_the_requests_and_cover_their_characters_on_every_call() {
        let faces = [
            face("Source Serif 4", 700, true, "Serif"),
            face("Inter", 400, false, "Body text"),
            face("IBM Plex Mono", 400, false, "let x = 1;"),
            face("Glossy Sans", 400, true, "Fallback"),
        ];
        let first = ShippedFonts.embed(&faces).unwrap();
        // The cached faces and options give the same page each time.
        assert_eq!(ShippedFonts.embed(&faces).unwrap(), first);
        let rules = rules(&first.css);
        let heads: Vec<_> = rules
            .iter()
            .map(|(family, weight, style, _)| format!("{family} {weight} {style}"))
            .collect();
        assert_eq!(
            heads,
            [
                "\"Source Serif 4\" 700 italic",
                "\"Inter\" 400 normal",
                "\"IBM Plex Mono\" 400 normal",
                "\"Inter\" 400 italic",
            ]
        );
        for ((.., font), request) in rules.iter().zip(&faces) {
            let cmap = FontRef::new(font).unwrap().cmap().unwrap();
            for c in request.chars.chars() {
                assert!(
                    cmap.map_codepoint(c).is_some(),
                    "{c:?} in {}",
                    request.family
                );
            }
        }
    }

    #[test]
    fn smp_03_a_family_formwork_does_not_ship_takes_its_fallback() {
        let made = ShippedFonts
            .embed(&[face("Glossy Sans", 400, false, "a")])
            .unwrap();
        assert_eq!(made.missing, ["Glossy Sans"]);
        assert!(made.css.contains("font-family: \"Inter\""));
    }
}
