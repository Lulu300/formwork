//! The seam between Formwork and its diagram renderer (MER-01, MER-02, MER-03): which
//! fences are diagrams, the font their text uses, one render call per document, and what
//! each diagram's warnings and alt text say. The renderer itself sits behind
//! [`DiagramRenderer`]: only the CLI links it.

use std::collections::HashMap;
use std::path::PathBuf;

use formwork_core::diagram::{DiagramFont, DiagramRenderer, DiagramRequest, DiagramResult};
use formwork_core::message::{self, Language, Text};
use formwork_core::profile::{Options, StyleRole};
use formwork_core::{Error, Output, Profile, Warning};
use resvg::usvg::fontdb::{Database, Family, Query, Source, Stretch, Style, Weight};

use crate::model::Block;
use crate::package::Package;
use crate::write::image::system_fonts;
use crate::write::visit_blocks;

/// The info string language of a Mermaid fence.
pub(crate) const LANGUAGE: &str = "mermaid";

/// How many characters of a diagram's first line its warnings show.
const SHOWN_CHARS: usize = 40;

/// The size of Mermaid's default text (16 px), in points.
const TEXT_POINTS: f64 = 12.0;

/// Below this size, in points, the text of a scaled diagram gets a warning (MER-02).
const SMALL_TEXT_POINTS: f64 = 7.0;

/// The family the renderer outlines text with when the template font cannot be used.
const OUTLINE_FAMILY: &str = "Liberation Sans";

/// Whether ```` ```mermaid ```` fences are drawn as diagrams: unless the variant or the
/// document sets `mermaid: false` (MER-01).
pub(crate) fn enabled(options: &Options) -> bool {
    options.mermaid != Some(false)
}

/// The source of a Mermaid fence, `None` for any other block.
pub(crate) fn source(block: &Block) -> Option<&str> {
    match block {
        Block::CodeBlock {
            language: Some(language),
            code,
        } if language == LANGUAGE => Some(code),
        _ => None,
    }
}

/// The sources of the Mermaid fences of `blocks`, nested ones included, in document order.
pub(crate) fn sources(blocks: &[Block]) -> Vec<&str> {
    let mut found = Vec::new();
    visit_blocks(blocks, &mut |block| found.extend(source(block)));
    found
}

/// Draws `sources` with one call to `renderer`, each distinct source once, their text in
/// `font`: the result of each source.
pub(crate) fn draw(
    sources: &[&str],
    renderer: &dyn DiagramRenderer,
    font: &DiagramFont,
) -> HashMap<String, DiagramResult> {
    let mut distinct: Vec<&str> = Vec::new();
    for source in sources {
        if !distinct.contains(source) {
            distinct.push(source);
        }
    }
    let requests: Vec<DiagramRequest> = distinct
        .iter()
        .map(|source| DiagramRequest {
            source: (*source).to_owned(),
            font: font.clone(),
        })
        .collect();
    let mut results = renderer.render(&requests).into_iter();
    distinct
        .into_iter()
        .map(|source| {
            // A renderer that breaks its contract and returns fewer results refuses the rest.
            let result = results
                .next()
                .unwrap_or_else(|| DiagramResult::Refused("no result from the renderer".into()));
            (source.to_owned(), result)
        })
        .collect()
}

/// The refusals of the diagrams of `blocks`, as a conversion would report them, each with
/// the source it refuses, for `formwork check` (MER-02). The text is outlined: refusals do
/// not depend on the font.
pub(crate) fn check<'b>(
    blocks: &'b [Block],
    renderer: &dyn DiagramRenderer,
) -> Vec<(&'b str, Warning)> {
    let sources = sources(blocks);
    if sources.is_empty() {
        return Vec::new();
    }
    let drawn = draw(&sources, renderer, &outlined());
    sources
        .iter()
        .enumerate()
        .filter_map(|(index, source)| match &drawn[*source] {
            DiagramResult::Refused(reason) => {
                Some((*source, Warning::new(refusal(index + 1, source, reason))))
            }
            DiagramResult::Svg { .. } => None,
        })
        .collect()
}

/// The font that asks the renderer to outline the text with its own font.
pub(crate) fn outlined() -> DiagramFont {
    DiagramFont {
        family: OUTLINE_FAMILY.to_owned(),
        file: None,
        bold_file: None,
    }
}

/// The MER-02 warning of the diagram `number`, refused for `reason`: the kind of failure
/// in words, the renderer's reason as its detail. Budget words come first: merman reports
/// some budgets as parse errors.
pub(crate) fn refusal(number: usize, source: &str, reason: &str) -> Text {
    let diagram = shown(source);
    let reason_lower = reason.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| reason_lower.contains(w));
    let make = if has(&["limit exceeded", "resource limit", "budget", "larger than"]) {
        message::mer_02_budget
    } else if has(&["parse error", "syntax"]) {
        message::mer_02_syntax
    } else if has(&["no mermaid diagram", "unsupported diagram type"]) {
        message::mer_02_unknown_type
    } else if has(&["deadline", "took too long"]) {
        message::mer_02_deadline
    } else if has(&["diagram helper is formwork"]) {
        message::mer_02_version
    } else if has(&["diagram helper"]) {
        message::mer_02_helper
    } else {
        message::mer_02_other
    };
    make(number, diagram, reason)
}

/// The MER-03 warning of a renderer note on the diagram `number`.
pub(crate) fn note(number: usize, source: &str, note: &str) -> Text {
    message::mer_03_note(number, shown(source), note)
}

/// The MER-02 warning of the diagram `number` drawn at `scale`, when its text falls below
/// about 7 pt.
pub(crate) fn small_text(number: usize, source: &str, scale: f64) -> Option<Text> {
    let points = TEXT_POINTS * scale;
    (points < SMALL_TEXT_POINTS)
        .then(|| message::mer_02_small_text(number, shown(source), format!("{points:.1}")))
}

/// The MER-01 warning of a diagram cropped in Word.
pub(crate) fn cropped(source: &str) -> Text {
    message::mer_01_cropped(shown(source))
}

/// The MER-01 warning of a diagram resized in Word.
pub(crate) fn resized(source: &str) -> Text {
    message::mer_01_resized(shown(source))
}

/// The MER-01 warning of a diagram whose picture no longer matches: changed or removed
/// in Word.
pub(crate) fn changed(source: &str) -> Text {
    message::mer_01_changed(shown(source))
}

/// The MER-01 warning of a diagram whose fence cannot stand where Word now holds its
/// picture, so that it comes back as an image.
pub(crate) fn placed(source: &str) -> Text {
    message::mer_01_placed(shown(source))
}

/// The alt text and title of a diagram's picture, in `lang`: its `accDescr`, else its
/// `accTitle`, else "Mermaid diagram (<type>)"; the title is its `accTitle`.
pub(crate) fn alt_and_title(source: &str, lang: &str) -> (String, Option<String>) {
    let (title, description) = accessibility(source);
    let alt = description.or_else(|| title.clone()).unwrap_or_else(|| {
        let language = if lang.to_lowercase().starts_with("fr") {
            Language::Fr
        } else {
            Language::En
        };
        message::mer_01_alt(kind(source)).render(language)
    });
    (alt, title)
}

/// The `accTitle` and `accDescr` of a diagram, single-line (`accDescr: …`) or in braces
/// (`accDescr { … }`, its lines joined with line breaks).
fn accessibility(source: &str) -> (Option<String>, Option<String>) {
    let (mut title, mut description) = (None, None);
    let mut lines = source.lines().map(str::trim);
    while let Some(line) = lines.next() {
        if let Some(rest) = line.strip_prefix("accTitle") {
            if let Some(value) = rest.trim_start().strip_prefix(':') {
                title = Some(value.trim().to_owned()).filter(|v| !v.is_empty());
            }
        } else if let Some(rest) = line.strip_prefix("accDescr") {
            let rest = rest.trim_start();
            if let Some(value) = rest.strip_prefix(':') {
                description = Some(value.trim().to_owned());
            } else if let Some(first) = rest.strip_prefix('{') {
                let mut parts = Vec::new();
                let mut current = first;
                loop {
                    if let Some((inside, _)) = current.split_once('}') {
                        parts.push(inside.trim());
                        break;
                    }
                    parts.push(current.trim());
                    match lines.next() {
                        Some(next) => current = next,
                        None => break,
                    }
                }
                let joined: Vec<&str> = parts.into_iter().filter(|p| !p.is_empty()).collect();
                description = Some(joined.join("\n"));
            }
            description = description.filter(|d| !d.is_empty());
        }
    }
    (title, description)
}

/// The first line that declares the diagram: after a leading front matter block and
/// `%%` comments or directives.
fn declaration(source: &str) -> &str {
    let mut lines = source.lines().map(str::trim).peekable();
    if lines.peek() == Some(&"---") {
        lines.next();
        for line in lines.by_ref() {
            if line == "---" {
                break;
            }
        }
    }
    lines
        .find(|line| !line.is_empty() && !line.starts_with("%%"))
        .unwrap_or_default()
}

/// The diagram type as the source writes it, e.g. `flowchart` or `sequenceDiagram`.
fn kind(source: &str) -> &str {
    declaration(source)
        .split_whitespace()
        .next()
        .map_or("", |word| word.trim_end_matches(':'))
}

/// A diagram as warnings name it: its declaration line, shortened.
fn shown(source: &str) -> String {
    let line = declaration(source);
    match line.char_indices().nth(SHOWN_CHARS) {
        Some((at, _)) => format!("{}…", &line[..at]),
        None => line.to_owned(),
    }
}

/// The font the diagrams of a document use: the template's body font, with its regular
/// and bold files when the system has them (MER-03). Without a regular file, the text is
/// outlined, with a warning that says why: the template names no font, the font is not
/// installed, or none of its faces can be used.
pub(crate) fn font(package: &Package, profile: &Profile) -> Result<Output<DiagramFont>, Error> {
    let body = package.find_style_id(profile.style(StyleRole::Body))?;
    let Some(family) = crate::read::body_font_family(package, profile, body.as_deref())? else {
        return Ok(Output {
            value: outlined(),
            warnings: vec![Warning::new(message::mer_03_no_font())],
        });
    };
    let fonts = system_fonts();
    Ok(family_font(family, &fonts))
}

/// The font of `family` among `fonts`, with the MER-03 warning of a family whose regular
/// file cannot be found or used.
fn family_font(family: String, fonts: &Database) -> Output<DiagramFont> {
    let Some(file) = font_file(&family, Weight::NORMAL, fonts) else {
        let installed = fonts
            .faces()
            .any(|face| face.families.iter().any(|(name, _)| *name == family));
        let text = if installed {
            message::mer_03_font_unusable(&family)
        } else {
            message::mer_03_font_not_found(&family)
        };
        return Output {
            value: DiagramFont {
                family,
                ..outlined()
            },
            warnings: vec![Warning::new(text)],
        };
    };
    let bold_file = font_file(&family, Weight::BOLD, fonts);
    Output {
        value: DiagramFont {
            family,
            file: Some(file),
            bold_file,
        },
        warnings: Vec::new(),
    }
}

/// The upright font file of `family` in `weight` among `fonts`: a file whose first face it
/// is, as the renderer reads the first face of a file. The face must have the weight
/// asked: regular below semibold, bold from semibold.
fn font_file(family: &str, weight: Weight, fonts: &Database) -> Option<PathBuf> {
    let query = Query {
        families: &[Family::Name(family)],
        weight,
        stretch: Stretch::Normal,
        style: Style::Normal,
    };
    let face = fonts.face(fonts.query(&query)?)?;
    let as_asked = (weight >= Weight::SEMIBOLD) == (face.weight >= Weight::SEMIBOLD);
    if face.index != 0 || face.style != Style::Normal || !as_asked {
        return None;
    }
    match &face.source {
        Source::File(path) => Some(path.clone()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn mer_01_alt_text_comes_from_the_accessibility_lines_else_the_type() {
        let titled =
            "flowchart LR\n  accTitle: Acme orders\n  accDescr: How an order moves\n  A --> B";
        assert_eq!(
            alt_and_title(titled, "en"),
            ("How an order moves".into(), Some("Acme orders".into()))
        );
        let braced =
            "sequenceDiagram\n  accDescr {\n    Orbis asks\n    Globex answers\n  }\n  A->>B: hi";
        assert_eq!(
            alt_and_title(braced, "en"),
            ("Orbis asks\nGlobex answers".into(), None)
        );
        let only_title = "pie\n  accTitle: Shares\n  \"A\" : 1";
        assert_eq!(alt_and_title(only_title, "en").0, "Shares");
        let plain = "---\ntitle: Acme\n---\n%%{init: {}}%%\ngraph TD\n  A --> B";
        assert_eq!(alt_and_title(plain, "en").0, "Mermaid diagram (graph)");
        assert_eq!(alt_and_title(plain, "fr-FR").0, "Diagramme Mermaid (graph)");
    }

    #[test]
    fn mer_02_refusals_say_their_kind() {
        let key = |reason: &str| refusal(2, "flowchart TD\n  A", reason).key();
        assert_eq!(
            key("Diagram parse error (flowchart-v2): Unterminated node label"),
            "MER-02.syntax"
        );
        assert_eq!(
            key("No Mermaid diagram type detected"),
            "MER-02.unknown-type"
        );
        // merman's own reasons, as `crates/mermaid/tests/all/render.rs` gets them.
        assert_eq!(
            key(
                "Diagram parse error (flowchart-v2): Flowchart edge limit exceeded: this edge group would create 1 edges, but only 0 of the maxEdges budget remain"
            ),
            "MER-02.budget"
        );
        assert_eq!(
            key(
                "resource limit `native_font_label_bytes` exceeded during native-font-measurement: actual=200014 maximum=65536 cause=ceiling"
            ),
            "MER-02.budget"
        );
        assert_eq!(
            key(
                "resource limit `max_source_bytes` exceeded during source: actual=3500013 maximum=2097152 cause=ceiling"
            ),
            "MER-02.budget"
        );
        assert_eq!(
            key("operation cancelled during layout: deadline_exceeded"),
            "MER-02.deadline"
        );
        assert_eq!(
            key("drawing cancelled: deadline_exceeded"),
            "MER-02.deadline"
        );
        assert_eq!(key("the diagram helper took too long"), "MER-02.deadline");
        assert_eq!(
            key("cannot run the diagram helper /x/formwork: not found"),
            "MER-02.helper"
        );
        assert_eq!(
            key("the diagram helper is Formwork 0.0.1 (protocol 1), not 4.0.0 (protocol 1)"),
            "MER-02.version"
        );
        assert_eq!(key("the renderer crashed"), "MER-02.other");
        let text = refusal(2, "%% note\nflowchart TD\n  A", "the renderer crashed");
        assert_eq!(
            text.render(Language::En),
            "Mermaid diagram 2 (`flowchart TD`) cannot be drawn and is kept as code: the renderer crashed"
        );
    }

    #[test]
    fn mer_03_a_family_without_a_usable_regular_face_is_told_apart_from_a_missing_one() {
        let folder = tempfile::tempdir().unwrap();
        let fonts_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../mermaid/fonts");
        let bold = folder.path().join("bold.ttf");
        std::fs::copy(fonts_dir.join("LiberationSans-Bold.ttf"), &bold).unwrap();
        let mut fonts = Database::new();
        fonts.load_font_file(&bold).unwrap();
        // Installed, but bold only: no regular face to draw with.
        let font = family_font("Liberation Sans".into(), &fonts);
        assert_eq!(font.value.file, None);
        assert_eq!(font.warnings[0].text.key(), "MER-03.font-unusable");
        let missing = family_font("Acme Sans".into(), &fonts);
        assert_eq!(missing.warnings[0].text.key(), "MER-03.font-not-found");
        // With its regular face, both files are found and nothing is said.
        let regular = folder.path().join("regular.ttf");
        std::fs::copy(fonts_dir.join("LiberationSans-Regular.ttf"), &regular).unwrap();
        fonts.load_font_file(&regular).unwrap();
        let font = family_font("Liberation Sans".into(), &fonts);
        assert_eq!(font.value.file, Some(regular));
        assert_eq!(font.value.bold_file, Some(bold));
        assert!(font.warnings.is_empty());
    }

    #[test]
    fn font_files_are_mapped_not_read_whole() {
        // FIX-25: `Source::SharedFile` exists only when fontdb maps font files
        // (`resvg/memmap-fonts`). Without it, indexing the system fonts reads every file
        // whole, about 460 MB on macOS, and this test no longer compiles.
        let mapped = |source: &Source| matches!(source, Source::SharedFile(..));
        assert!(!mapped(&Source::File(PathBuf::new())));
    }

    #[test]
    fn mer_02_small_text_is_reported_below_7_pt() {
        assert!(small_text(1, "flowchart LR", 0.6).is_none());
        let text = small_text(1, "flowchart LR", 0.5).expect("6 pt is small");
        assert!(text.render(Language::En).contains("about 6.0 pt"));
    }

    #[test]
    fn identical_diagrams_are_drawn_once() {
        struct Counting(std::cell::Cell<usize>);
        impl DiagramRenderer for Counting {
            fn render(&self, requests: &[DiagramRequest]) -> Vec<DiagramResult> {
                self.0.set(self.0.get() + 1);
                formwork_core::diagram::NoRenderer.render(requests)
            }
        }
        let renderer = Counting(std::cell::Cell::new(0));
        let font = DiagramFont {
            family: "Acme Sans".into(),
            file: None,
            bold_file: None,
        };
        let drawn = draw(&["pie", "graph", "pie"], &renderer, &font);
        assert_eq!(renderer.0.get(), 1);
        assert_eq!(drawn.len(), 2);
    }
}
