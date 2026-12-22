//! Mermaid diagrams: MD → DOCX draws each fence as a picture, DOCX → MD gives the fence
//! of each unchanged picture back (MER-01, MER-02, MER-03). The renderer is a stand-in:
//! only the CLI links the real one (`crates/cli/tests/all/diagrams.rs`).

use crate::common;

use std::cell::RefCell;
use std::path::Path;

use common::{Sketch, edit_parts, plain, sketch};
use formwork_core::diagram::{DiagramRenderer, DiagramRequest, DiagramResult};
use formwork_core::profile::{BodyStart, FirstH1, Options};
use formwork_core::warning::Location;
use formwork_core::{EmbeddedMetadata, Output, ProfilePackage, Warning};
use formwork_docx::{
    MarkdownFiles, check, docx_to_markdown, markdown_to_docx, parse_markdown, read_metadata,
};
use regex::Regex;
use sha2::{Digest, Sha256};

/// A document with two different diagrams, one in a list item, and text around them.
const TWO_DIAGRAMS: &str = "Orders at Acme:\n\n```mermaid\nflowchart LR\n  A[Orbis] --> B[Globex]\n```\n\n- Then:\n\n  ~~~mermaid\n  sequenceDiagram\n    Orbis->>Globex: \"order\" ; ok\n  ~~~\n\nThe end.\n";

/// A profile whose body replaces the body of a minimal A4 template.
fn package(options: Options) -> ProfilePackage {
    let mut profile = common::profile("mermaid", "Mermaid", BodyStart::ReplaceAll);
    profile.options = Options {
        first_h1: Some(FirstH1::Keep),
        ..options
    };
    ProfilePackage::new(profile, common::minimal_docx("<w:p/>")).expect("profile package")
}

/// `markdown` converted with `renderer` and the default options.
fn convert(markdown: &str, renderer: &dyn DiagramRenderer) -> Output<Vec<u8>> {
    convert_with(markdown, renderer, Options::default())
}

fn convert_with(
    markdown: &str,
    renderer: &dyn DiagramRenderer,
    options: Options,
) -> Output<Vec<u8>> {
    markdown_to_docx(
        markdown,
        Path::new("."),
        &package(options),
        &[],
        true,
        None,
        renderer,
    )
    .expect("MD → DOCX")
}

/// The Markdown files of `docx`, written next to `back.md`.
fn back(docx: &[u8]) -> Output<MarkdownFiles> {
    docx_to_markdown(
        docx,
        &package(Options::default()).profile,
        Path::new("back.md"),
    )
    .expect("DOCX → MD")
}

fn metadata(docx: &[u8]) -> EmbeddedMetadata {
    read_metadata(docx).unwrap().expect("Formwork metadata")
}

/// The keys of the warnings, without those of what the minimal template lacks: styles
/// (TPL-15) and a body font (MER-03).
fn keys(warnings: &[Warning]) -> Vec<&'static str> {
    warnings
        .iter()
        .filter(|w| w.id != "TPL-15" && w.text.key() != "MER-03.no-font")
        .map(|w| w.text.key())
        .collect()
}

/// The parts of `docx` whose name matches `pattern`, with their bytes.
fn parts(docx: &[u8], pattern: &str) -> Vec<(String, Vec<u8>)> {
    let pattern = Regex::new(pattern).unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(docx)).unwrap();
    let names: Vec<String> = archive
        .file_names()
        .map(|name| name.expect("entry name").into_owned())
        .collect();
    names
        .into_iter()
        .filter(|name| pattern.is_match(name))
        .map(|name| {
            let mut data = Vec::new();
            std::io::Read::read_to_end(&mut archive.by_name(&name).unwrap(), &mut data).unwrap();
            (name, data)
        })
        .collect()
}

fn document_xml(docx: &[u8]) -> String {
    String::from_utf8(parts(docx, r"^word/document\.xml$").remove(0).1).unwrap()
}

fn sha256(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[test]
fn mer_01_unchanged_diagrams_come_back_as_their_fences() {
    let docx = convert(TWO_DIAGRAMS, &Sketch);
    assert!(keys(&docx.warnings).is_empty(), "{:?}", docx.warnings);
    let xml = document_xml(&docx.value);
    assert_eq!(xml.matches("<w:drawing>").count(), 2, "{xml}");
    assert!(
        !xml.contains("Globex"),
        "the source is not shown as code: {xml}"
    );
    // One entry per diagram, in document order, with the hash of its SVG part.
    let entries = metadata(&docx.value).mermaid;
    let sources: Vec<&str> = entries.iter().map(|e| e.source.as_str()).collect();
    assert_eq!(
        sources,
        [
            "flowchart LR\n  A[Orbis] --> B[Globex]",
            "sequenceDiagram\n  Orbis->>Globex: \"order\" ; ok"
        ]
    );
    let svgs = parts(&docx.value, r"^word/media/.*\.svg$");
    assert_eq!(svgs.len(), 2);
    for entry in &entries {
        assert!(svgs.iter().any(|(_, data)| sha256(data) == entry.hash));
    }
    // With its PNG fallback.
    assert_eq!(parts(&docx.value, r"^word/media/.*\.png$").len(), 2);

    let read = back(&docx.value);
    assert_eq!(read.value.markdown, TWO_DIAGRAMS);
    assert!(read.value.images.is_empty(), "no image to write");
    assert!(read.warnings.is_empty(), "{:?}", read.warnings);
}

#[test]
fn mer_01_a_fence_comes_back_even_when_its_neighbours_change() {
    let docx = convert(TWO_DIAGRAMS, &Sketch);
    let edited = edit_parts(&docx.value, |name, xml| match name {
        "word/document.xml" => xml.replace("The end.", "The very end."),
        _ => xml,
    });
    let read = back(&edited);
    assert_eq!(
        read.value.markdown,
        TWO_DIAGRAMS.replace("The end.", "The very end.")
    );
}

#[test]
fn mer_01_a_picture_resized_in_word_keeps_its_source_with_a_warning() {
    let docx = convert(TWO_DIAGRAMS, &Sketch);
    let resize = Regex::new(r#"cx="\d+" cy="\d+""#).unwrap();
    let resized = edit_parts(&docx.value, |name, xml| match name {
        "word/document.xml" => resize
            .replace_all(&xml, r#"cx="914400" cy="457200""#)
            .into_owned(),
        _ => xml,
    });
    assert_ne!(resized, docx.value);
    let read = back(&resized);
    assert_eq!(read.value.markdown, TWO_DIAGRAMS);
    assert_eq!(keys(&read.warnings), ["MER-01.resized", "MER-01.resized"]);
    assert_eq!(read.warnings[0].text.arg("diagram"), Some("flowchart LR"));
}

#[test]
fn mer_01_a_cropped_picture_keeps_its_source_with_a_warning() {
    let docx = convert(TWO_DIAGRAMS, &Sketch);
    let cropped = edit_parts(&docx.value, |name, xml| match name {
        "word/document.xml" => xml.replacen(
            "<a:stretch>",
            r#"<a:srcRect l="10000" r="5000"/><a:stretch>"#,
            1,
        ),
        _ => xml,
    });
    let read = back(&cropped);
    assert_eq!(read.value.markdown, TWO_DIAGRAMS);
    assert_eq!(keys(&read.warnings), ["MER-01.cropped"]);
    assert!(
        read.warnings[0]
            .message
            .starts_with("Mermaid diagram `flowchart LR` was cropped"),
        "{}",
        read.warnings[0].message
    );
}

#[test]
fn mer_01_a_changed_picture_comes_back_as_an_image() {
    let docx = convert(TWO_DIAGRAMS, &Sketch);
    // An SVG edited in place, as after "Edit picture", has a new hash.
    let changed = edit_parts(&docx.value, |name, xml| {
        if name.ends_with(".svg") && xml.contains("flowchart") {
            xml.replace("#eeeeff", "#ffeeee")
        } else {
            xml
        }
    });
    let read = back(&changed);
    let markdown = &read.value.markdown;
    assert!(
        markdown.contains("![Mermaid diagram (flowchart)](back_assets/image-001.svg)"),
        "{markdown}"
    );
    assert!(
        markdown.contains("~~~mermaid\n  sequenceDiagram"),
        "{markdown}"
    );
    assert_eq!(read.value.images.len(), 1);
    assert_eq!(
        read.value.images[0].path,
        Path::new("back_assets/image-001.svg")
    );
    // Its source is lost: said once, by its first line.
    assert_eq!(keys(&read.warnings), ["MER-01.changed"]);
    assert!(
        read.warnings[0]
            .message
            .starts_with("Mermaid diagram `flowchart LR` was changed or removed in Word"),
        "{}",
        read.warnings[0].message
    );
}

#[test]
fn mer_01_a_picture_with_text_beside_it_is_an_image() {
    let docx = convert("```mermaid\npie\n```\n", &Sketch);
    let typed = edit_parts(&docx.value, |name, xml| match name {
        "word/document.xml" => xml.replacen(
            "</w:drawing></w:r>",
            "</w:drawing></w:r><w:r><w:t>Figure 1</w:t></w:r>",
            1,
        ),
        _ => xml,
    });
    let read = back(&typed);
    assert_eq!(
        read.value.markdown,
        "![Mermaid diagram (pie)](back_assets/image-001.svg)Figure 1\n"
    );
    // The source is dropped, so a warning says so (principle 8).
    let ids: Vec<&str> = read.warnings.iter().map(|w| w.id).collect();
    assert_eq!(ids, ["MER-01"], "{:?}", read.warnings);
}

#[test]
fn mer_01_identical_diagrams_embed_one_part_and_match_in_order() {
    let markdown = "```mermaid\npie\n```\n\nBetween.\n\n```mermaid\npie\n```\n";
    let docx = convert(markdown, &Sketch);
    assert_eq!(parts(&docx.value, r"\.svg$").len(), 1, "IMG-07");
    assert_eq!(metadata(&docx.value).mermaid.len(), 2);
    assert_eq!(back(&docx.value).value.markdown, markdown);
    // A third one in a footnote, drawn from the same picture, links to the same parts.
    let in_note = "```mermaid\npie\n```\n\nNote[^1].\n\n[^1]: ```mermaid\n    pie\n    ```\n";
    let docx = convert(in_note, &Sketch);
    assert_eq!(parts(&docx.value, r"\.(svg|png)$").len(), 2, "IMG-07");
    let (_, footnotes) = &parts(&docx.value, r"footnotes\.xml$")[0];
    assert!(String::from_utf8_lossy(footnotes).contains("<w:drawing>"));
    assert_eq!(back(&docx.value).value.markdown, in_note);

    // Two sources drawn alike share one part, and each picture takes the next entry.
    struct Alike;
    impl DiagramRenderer for Alike {
        fn render(&self, requests: &[DiagramRequest]) -> Vec<DiagramResult> {
            requests.iter().map(|_| sketch("pie")).collect()
        }
    }
    let markdown = "```mermaid\npie\n```\n\nBetween.\n\n```mermaid\n%% Orbis\npie\n```\n";
    let docx = convert(markdown, &Alike);
    assert_eq!(parts(&docx.value, r"\.svg$").len(), 1);
    assert_eq!(back(&docx.value).value.markdown, markdown);
    // Without the first picture, the second takes the first entry.
    let first_gone = edit_parts(&docx.value, |name, xml| match name {
        "word/document.xml" => {
            let start = xml.find("<w:drawing>").unwrap();
            let end = xml.find("</w:drawing>").unwrap() + "</w:drawing>".len();
            format!("{}{}", &xml[..start], &xml[end..])
        }
        _ => xml,
    });
    let read = back(&first_gone);
    assert_eq!(read.value.markdown, "Between.\n\n```mermaid\npie\n```\n");
    // The entry left over is the removed one, which is said.
    assert_eq!(keys(&read.warnings), ["MER-01.changed"]);
}

#[test]
fn mer_01_plain_mode_reads_a_diagram_as_an_image() {
    let docx = convert("```mermaid\nflowchart TD\n  A --> B\n```\n", &Sketch);
    let read = back(&plain(&docx.value));
    assert_eq!(
        read.value.markdown,
        "![Mermaid diagram (flowchart)](back_assets/image-001.svg)\n"
    );
}

#[test]
fn mer_01_a_picture_converted_to_shapes_is_img_09() {
    let docx = convert("Acme.\n\n```mermaid\npie\n```\n", &Sketch);
    let shape = concat!(
        r#"<w:drawing><wp:inline xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing">"#,
        r#"<wp:extent cx="914400" cy="457200"/><wp:docPr id="99" name="Group 99"/>"#,
        r#"<a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup">"#,
        r#"<wpg:wgp xmlns:wpg="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup"><wpg:grpSpPr/></wpg:wgp>"#,
        r#"</a:graphicData></a:graphic></wp:inline></w:drawing>"#
    );
    let shapes = edit_parts(&docx.value, |name, xml| match name {
        "word/document.xml" => {
            let start = xml.find("<w:drawing>").unwrap();
            let end = xml.find("</w:drawing>").unwrap() + "</w:drawing>".len();
            format!("{}{shape}{}", &xml[..start], &xml[end..])
        }
        _ => xml,
    });
    let read = back(&shapes);
    assert_eq!(read.value.markdown, "Acme.\n");
    // The shapes are dropped, and the diagram's source with them: both are said.
    assert_eq!(
        read.warnings
            .iter()
            .map(|w| w.text.key())
            .collect::<Vec<_>>(),
        ["IMG-09.drawing", "MER-01.changed"]
    );
}

#[test]
fn mer_01_mermaid_false_keeps_the_fence_as_code() {
    let markdown = "```mermaid\npie\n```\n";
    let off = Options {
        mermaid: Some(false),
        ..Options::default()
    };
    let docx = convert_with(markdown, &Sketch, off.clone());
    assert!(keys(&docx.warnings).is_empty(), "{:?}", docx.warnings);
    assert!(!document_xml(&docx.value).contains("<w:drawing>"));
    assert!(metadata(&docx.value).mermaid.is_empty());
    assert_eq!(back(&docx.value).value.markdown, markdown);
    // The front matter turns it off too, and wins over the variant.
    let in_front_matter = format!("---\nformwork:\n  mermaid: false\n---\n{markdown}");
    let docx = convert(&in_front_matter, &Sketch);
    assert!(!document_xml(&docx.value).contains("<w:drawing>"));
    let back_on = format!("---\nformwork:\n  mermaid: true\n---\n{markdown}");
    let docx = convert_with(&back_on, &Sketch, off);
    assert!(document_xml(&docx.value).contains("<w:drawing>"));
}

#[test]
fn mer_02_each_refusal_keeps_the_fence_with_its_reason() {
    let cases = [
        (
            "Diagram parse error (flowchart-v2): missing ]",
            "MER-02.syntax",
        ),
        ("No Mermaid diagram type detected", "MER-02.unknown-type"),
        (
            "Flowchart edge limit exceeded: maxEdges budget",
            "MER-02.budget",
        ),
        ("drawing cancelled: deadline_exceeded", "MER-02.deadline"),
        (
            "cannot run the diagram helper /no/formwork: not found",
            "MER-02.helper",
        ),
        (
            "the diagram helper is Formwork 0.0.1 (protocol 1), not 9.9.9 (protocol 1)",
            "MER-02.version",
        ),
    ];
    for (reason, key) in cases {
        let markdown =
            format!("Acme.\n\n```mermaid\npie\n```\n\n```mermaid\nfail: {reason}\n```\n");
        let docx = convert(&markdown, &Sketch);
        assert_eq!(keys(&docx.warnings), [key], "{reason}");
        let refusal = docx.warnings.iter().find(|w| w.id.starts_with("MER-02"));
        let message = &refusal.unwrap().message;
        assert!(
            message.starts_with("Mermaid diagram 2 (`fail:"),
            "{message}"
        );
        assert!(message.ends_with(reason), "{message}");
        // The refused diagram is a code block, recorded nowhere as a diagram.
        let xml = document_xml(&docx.value);
        assert_eq!(xml.matches("<w:drawing>").count(), 1);
        assert!(xml.contains("fail: "), "{xml}");
        assert_eq!(metadata(&docx.value).mermaid.len(), 1);
        let read = back(&docx.value);
        assert_eq!(read.value.markdown, markdown);
        assert!(read.warnings.is_empty(), "{:?}", read.warnings);
    }
}

#[test]
fn mer_02_check_reports_the_same_refusals_unless_mermaid_is_off() {
    let markdown =
        "# Acme\n\n```mermaid\npie\n```\n\n```mermaid\nfail: Diagram parse error (pie)\n```\n";
    let warnings = check(markdown, &Options::default(), &Sketch).unwrap();
    assert_eq!(keys(&warnings), ["MER-02.syntax"]);
    assert!(warnings[0].message.starts_with("Mermaid diagram 2 "));
    // At the line of its fence in the file, front matter included.
    assert_eq!(warnings[0].location, Some(Location::Line(7)));
    let with_front_matter = format!("---\ntitle: Acme\n---\n{markdown}");
    let warnings = check(&with_front_matter, &Options::default(), &Sketch).unwrap();
    assert_eq!(warnings[0].location, Some(Location::Line(10)));
    let off = Options {
        mermaid: Some(false),
        ..Options::default()
    };
    assert!(check(markdown, &off, &Sketch).unwrap().is_empty());
    let in_front_matter = format!("---\nformwork:\n  mermaid: false\n---\n{markdown}");
    assert!(
        check(&in_front_matter, &Options::default(), &Sketch)
            .unwrap()
            .is_empty()
    );
    let back_on = format!("---\nformwork:\n  mermaid: true\n---\n{markdown}");
    assert_eq!(check(&back_on, &off, &Sketch).unwrap().len(), 1);
}

/// Records each call: the requests it got.
#[derive(Default)]
struct Recording(RefCell<Vec<Vec<DiagramRequest>>>);

impl DiagramRenderer for Recording {
    fn render(&self, requests: &[DiagramRequest]) -> Vec<DiagramResult> {
        self.0.borrow_mut().push(requests.to_vec());
        Sketch.render(requests)
    }
}

#[test]
fn mer_01_one_render_call_per_document_and_none_without_diagrams() {
    let recording = Recording::default();
    convert(
        "```mermaid\npie\n```\n\n> ```mermaid\n> graph TD\n> ```\n\nNote.[^1]\n\n[^1]: In a note:\n\n    ```mermaid\n    pie\n    ```\n",
        &recording,
    );
    let calls = recording.0.borrow();
    assert_eq!(calls.len(), 1);
    let sources: Vec<&str> = calls[0].iter().map(|r| r.source.as_str()).collect();
    assert_eq!(sources, ["pie", "graph TD"]);

    let none = Recording::default();
    convert("No diagram here.\n", &none);
    assert!(none.0.borrow().is_empty());
}

#[test]
fn mer_01_typography_never_touches_a_diagram() {
    let source = "sequenceDiagram\n  Orbis->>Globex: \"Bonjour\" : d'accord ?";
    let markdown = format!("Texte : \"citation\".\n\n```mermaid\n{source}\n```\n");
    let mut package = package(Options::default());
    package.lang = "fr".into();
    let recording = Recording::default();
    let docx = markdown_to_docx(
        &markdown,
        Path::new("."),
        &package,
        &[],
        true,
        None,
        &recording,
    )
    .unwrap();
    assert_eq!(recording.0.borrow()[0][0].source, source);
    assert_eq!(metadata(&docx.value).mermaid[0].source, source);
    // The French variant gives the French alt text.
    assert!(
        document_xml(&docx.value).contains(r#"descr="Diagramme Mermaid (sequenceDiagram)""#),
        "{}",
        document_xml(&docx.value)
    );
}

#[test]
fn mer_01_alt_text_and_title_come_from_the_accessibility_lines() {
    let markdown = "```mermaid\nflowchart LR\n  accTitle: Acme flow\n  accDescr: Orders go from Orbis to Globex\n  A --> B\n```\n";
    let xml = document_xml(&convert(markdown, &Sketch).value);
    assert!(
        xml.contains(r#"descr="Orders go from Orbis to Globex" title="Acme flow""#),
        "{xml}"
    );
    let xml = document_xml(&convert("```mermaid\npie\n```\n", &Sketch).value);
    assert!(xml.contains(r#"descr="Mermaid diagram (pie)""#), "{xml}");
}

/// Draws every diagram as an SVG of `width` × `height` px.
struct Sized(u32, u32);

impl DiagramRenderer for Sized {
    fn render(&self, requests: &[DiagramRequest]) -> Vec<DiagramResult> {
        let Sized(width, height) = self;
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}"><rect width="{width}" height="{height}" fill="blue"/></svg>"#
        );
        requests
            .iter()
            .map(|_| DiagramResult::Svg {
                svg: svg.clone().into_bytes(),
                notes: Vec::new(),
            })
            .collect()
    }
}

/// The `wp:extent` of the first picture, in EMUs.
fn extent(docx: &[u8]) -> (u64, u64) {
    let xml = document_xml(docx);
    let found = Regex::new(r#"<wp:extent cx="(\d+)" cy="(\d+)"/>"#)
        .unwrap()
        .captures(&xml)
        .expect("a picture");
    (found[1].parse().unwrap(), found[2].parse().unwrap())
}

#[test]
fn mer_01_a_diagram_has_its_native_size_capped_to_the_text_area() {
    const EMU_PER_PX: u64 = 9525;
    const EMU_PER_TWIP: u64 = 635;
    // The minimal template: A4 with 1440-twip margins.
    let text_width = (11906 - 2 * 1440) * EMU_PER_TWIP;
    let text_height = (16838 - 2 * 1440 - 567) * EMU_PER_TWIP;
    let markdown = "```mermaid\npie\n```\n";

    let docx = convert(markdown, &Sized(400, 200));
    assert_eq!(extent(&docx.value), (400 * EMU_PER_PX, 200 * EMU_PER_PX));
    assert!(keys(&docx.warnings).is_empty());

    // Wide: capped to the text width; its text stays above 7 pt.
    let docx = convert(markdown, &Sized(900, 100));
    assert_eq!(extent(&docx.value).0, text_width);
    assert!(keys(&docx.warnings).is_empty(), "{:?}", docx.warnings);

    // Tall: capped to the text height, with its text below 7 pt.
    let docx = convert(markdown, &Sized(200, 3000));
    assert_eq!(extent(&docx.value).1, text_height);
    assert_eq!(keys(&docx.warnings), ["MER-02.small-text"]);
    assert!(
        docx.warnings
            .last()
            .unwrap()
            .message
            .ends_with("its text is about 3.6 pt"),
        "{:?}",
        docx.warnings
    );
}

/// A minimal template whose `Normal` style names the font `Acme Sans Missing`.
fn template_with_font() -> Vec<u8> {
    let docx = common::minimal_docx("<w:p/>");
    edit_parts(&docx, |name, xml| {
        match name {
        "word/styles.xml" => xml.replace(
            r#"<w:name w:val="Normal"/>"#,
            r#"<w:name w:val="Normal"/><w:rPr><w:rFonts w:ascii="Acme Sans Missing" w:hAnsi="Acme Sans Missing"/></w:rPr>"#,
        ),
        _ => xml,
    }
    })
}

#[test]
fn mer_03_diagram_text_asks_for_the_template_body_font() {
    let mut package = package(Options::default());
    package.template = Some(template_with_font());
    let recording = Recording::default();
    let docx = markdown_to_docx(
        "```mermaid\npie\n```\n\n```mermaid\ngraph\n```\n",
        Path::new("."),
        &package,
        &[],
        true,
        None,
        &recording,
    )
    .unwrap();
    let font = &recording.0.borrow()[0][0].font;
    assert_eq!(font.family, "Acme Sans Missing");
    assert_eq!((&font.file, &font.bold_file), (&None, &None));
    // Not installed: one warning for the document, not one per diagram.
    assert_eq!(keys(&docx.warnings), ["MER-03.font-not-found"]);

    // Without a font in the styles, the theme minor font, as Word picks it.
    let theme = r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Acme"><a:themeElements><a:fontScheme name="Acme"><a:majorFont><a:latin typeface="Orbis Display"/></a:majorFont><a:minorFont><a:latin typeface="Orbis Text"/></a:minorFont></a:fontScheme></a:themeElements></a:theme>"#;
    let mut package = self::package(Options::default());
    package.template = Some(with_theme(&common::minimal_docx("<w:p/>"), theme));
    let recording = Recording::default();
    markdown_to_docx(
        "```mermaid\npie\n```\n",
        Path::new("."),
        &package,
        &[],
        true,
        None,
        &recording,
    )
    .unwrap();
    assert_eq!(recording.0.borrow()[0][0].font.family, "Orbis Text");
}

/// `docx` with a theme part holding `theme`.
fn with_theme(docx: &[u8], theme: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(docx)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let name = file.name().unwrap().into_owned();
        let mut text = String::new();
        std::io::Read::read_to_string(&mut file, &mut text).unwrap();
        if name == "word/_rels/document.xml.rels" {
            text = text.replace(
                "</Relationships>",
                r#"<Relationship Id="rId9" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="theme/theme1.xml"/></Relationships>"#,
            );
        }
        out.start_file(name, options).unwrap();
        std::io::Write::write_all(&mut out, text.as_bytes()).unwrap();
    }
    out.start_file("word/theme/theme1.xml", options).unwrap();
    std::io::Write::write_all(&mut out, theme.as_bytes()).unwrap();
    out.finish().unwrap().into_inner()
}

#[test]
fn mer_03_renderer_notes_become_one_warning_per_diagram() {
    struct Noting;
    impl DiagramRenderer for Noting {
        fn render(&self, requests: &[DiagramRequest]) -> Vec<DiagramResult> {
            requests
                .iter()
                .map(|r| match sketch(&r.source) {
                    DiagramResult::Svg { svg, .. } => DiagramResult::Svg {
                        svg,
                        notes: vec!["text outlined: the font file is not embeddable".into()],
                    },
                    refused => refused,
                })
                .collect()
        }
    }
    let docx = convert("```mermaid\npie\n```\n\n```mermaid\ngraph\n```\n", &Noting);
    assert_eq!(keys(&docx.warnings), ["MER-03.note", "MER-03.note"]);
    assert!(
        docx.warnings
            .last()
            .unwrap()
            .message
            .starts_with("Mermaid diagram 2 (`graph`)")
    );
}

#[test]
fn mer_01_diagrams_in_lists_quotes_and_notes_read_as_fences() {
    let markdown = "- Item:\n\n  ```mermaid\n  pie\n  ```\n\n> Quoted:\n>\n> ```mermaid\n> graph TD\n> ```\n\nNoted.[^1]\n\n[^1]: Here:\n\n    ```mermaid\n    journey\n    ```\n";
    let docx = convert(markdown, &Sketch);
    assert_eq!(metadata(&docx.value).mermaid.len(), 3);
    // Without the read-back hashes, each block is compared by its own model: the
    // diagrams must read back as their fences, not as images.
    let hashes = Regex::new(r"block_hashes(&quot;|&#34;|\x22):\[[^\]]*\]").unwrap();
    let unhashed = edit_parts(&docx.value, |name, xml| {
        if name.starts_with("customXml/item") {
            hashes.replace(&xml, "block_hashes$1:[]").into_owned()
        } else {
            xml
        }
    });
    assert_ne!(unhashed, docx.value, "the hashes were removed");
    let read = back(&unhashed);
    assert!(read.value.images.is_empty(), "{:?}", read.value.markdown);
    assert_eq!(
        parse_markdown(&read.value.markdown).value,
        parse_markdown(markdown).value,
        "{}",
        read.value.markdown
    );
}

/// MER-01 on a file saved by Word for Mac: Formwork's DOCX of the fixture's `input.md`
/// (default profile, `--set title=Acme`), opened and saved once by Word, which renamed the
/// media parts and their relationships and re-encoded the PNG fallbacks. The SVG parts
/// keep their bytes, so every fence comes back as written, the repeated one included.
#[test]
fn mer_01_a_word_saved_file_gives_its_fences_back() {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/mer/MER-01-word-saved");
    let docx = std::fs::read(fixture.join("expected.docx")).unwrap();
    let source = std::fs::read_to_string(fixture.join("input.md")).unwrap();
    // Word renamed the parts Formwork wrote.
    assert!(parts(&docx, r"^word/media/formwork-").is_empty());
    assert_eq!(parts(&docx, r"\.svg$").len(), 2);

    let home = tempfile::tempdir().unwrap();
    let store = formwork_core::profile::ProfileStore::new(home.path().join("profiles"));
    let default = store.load("default").unwrap().resolve(None).unwrap().value;
    let read = docx_to_markdown(&docx, &default.profile, &home.path().join("back.md")).unwrap();
    let body = read
        .value
        .markdown
        .split_once("---\n\n")
        .expect("front matter")
        .1;
    assert_eq!(body, source);
    assert!(read.value.images.is_empty());
    assert!(read.warnings.is_empty(), "{:?}", read.warnings);
}

#[test]
fn mer_03_a_template_that_names_no_font_is_reported() {
    // The minimal template has no font in its styles and no theme.
    let docx = convert("```mermaid\npie\n```\n\n```mermaid\ngraph\n```\n", &Sketch);
    let no_font: Vec<_> = docx
        .warnings
        .iter()
        .filter(|w| w.text.key() == "MER-03.no-font")
        .collect();
    assert_eq!(no_font.len(), 1, "{:?}", docx.warnings);
    // A document without diagrams says nothing about fonts.
    let docx = convert("No diagram.\n", &Sketch);
    assert!(docx.warnings.iter().all(|w| w.id != "MER-03"));
}

#[test]
fn mer_01_a_source_repeated_in_the_document_is_drawn_and_warned_about_once() {
    use formwork_docx::theme::{Diagram, draw_diagrams};

    let markdown = "```mermaid\npie\n```\n\n```mermaid\nfail:no good\n```\n\n```mermaid\npie\n```\n\n```mermaid\nfail:no good\n```\n";
    let blocks = parse_markdown(markdown).value;
    let drawn = draw_diagrams(&blocks, &Sketch, &package(Options::default())).unwrap();
    assert_eq!(drawn.value.len(), 2);
    assert_eq!(keys(&drawn.warnings).len(), 1, "{:?}", drawn.warnings);
    match &drawn.value["pie"] {
        Diagram::Drawn { width, height, .. } => assert_eq!((*width, *height), (320.0, 120.0)),
        other => panic!("not drawn: {other:?}"),
    }
    assert_eq!(drawn.value["fail:no good"], Diagram::Refused);
}
