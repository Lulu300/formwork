//! Mermaid diagrams to safe SVG, through the public renderer.

use std::path::{Path, PathBuf};

use formwork_core::diagram::{DiagramFont, DiagramRenderer, DiagramRequest, DiagramResult};
use formwork_mermaid::MermaidRenderer;

/// A bundled font file, standing for the font file of a template.
fn liberation() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fonts/LiberationSans-Regular.ttf")
}

fn request(source: &str, file: Option<PathBuf>) -> DiagramRequest {
    DiagramRequest {
        source: source.to_string(),
        font: DiagramFont {
            family: "Acme Sans".to_string(),
            file,
            bold_file: None,
        },
    }
}

/// Draws one diagram.
fn draw(source: &str, file: Option<PathBuf>) -> DiagramResult {
    MermaidRenderer
        .render(&[request(source, file)])
        .pop()
        .expect("one result per request")
}

/// The SVG of a diagram that must draw.
fn svg(source: &str, file: Option<PathBuf>) -> String {
    match draw(source, file) {
        DiagramResult::Svg { svg, .. } => String::from_utf8(svg).expect("UTF-8 SVG"),
        DiagramResult::Refused(reason) => panic!("refused: {reason}\n{source}"),
    }
}

/// The notes of a diagram that must draw.
fn notes(request: DiagramRequest) -> Vec<String> {
    match MermaidRenderer.render(&[request]).pop() {
        Some(DiagramResult::Svg { notes, .. }) => notes,
        other => panic!("{other:?}"),
    }
}

/// The reason a diagram that must not draw is refused.
fn refusal(source: &str) -> String {
    match draw(source, None) {
        DiagramResult::Refused(reason) => reason,
        DiagramResult::Svg { .. } => panic!("drawn: {source}"),
    }
}

/// Fails unless `svg` parses and is safe to embed: only drawing elements, no CSS, no
/// event handler, no link or image, no filter, and only references inside the file.
fn assert_safe(svg: &str) {
    usvg::Tree::from_str(svg, &usvg::Options::default()).expect("the SVG parses");
    let document = usvg::roxmltree::Document::parse(svg).expect("the SVG is XML");
    for node in document.descendants().filter(|n| n.is_element()) {
        let name = node.tag_name().name();
        assert!(
            matches!(
                name,
                "svg"
                    | "defs"
                    | "g"
                    | "path"
                    | "text"
                    | "clipPath"
                    | "mask"
                    | "linearGradient"
                    | "radialGradient"
                    | "stop"
                    | "pattern"
            ),
            "<{name}> in {svg}"
        );
        for attribute in node.attributes() {
            let (key, value) = (attribute.name(), attribute.value());
            assert!(
                !key.starts_with("on") && !matches!(key, "style" | "class" | "href" | "filter"),
                "{key} on <{name}> in {svg}"
            );
            assert!(
                value.matches("url(").count() == value.matches("url(#").count(),
                "{key}={value} in {svg}"
            );
        }
    }
}

#[test]
fn every_family_draws_a_safe_svg() {
    for (family, source) in FAMILIES {
        for file in [None, Some(liberation())] {
            let drawn = match draw(source, file) {
                DiagramResult::Svg { svg, .. } => String::from_utf8(svg).expect("UTF-8 SVG"),
                DiagramResult::Refused(reason) => panic!("{family} refused: {reason}"),
            };
            assert_safe(&drawn);
            let drawing = drawn.contains("<path") || drawn.contains("<text");
            assert!(drawing, "{family} draws nothing");
        }
    }
}

#[test]
fn the_same_source_gives_the_same_bytes() {
    for (_, source) in FAMILIES.iter().take(8) {
        assert_eq!(svg(source, None), svg(source, None));
        assert_eq!(
            svg(source, Some(liberation())),
            svg(source, Some(liberation()))
        );
    }
}

#[test]
fn without_a_font_file_text_is_outlined() {
    let drawn = svg("flowchart LR\n  A[Acme] --> B[Orbis]", None);
    assert!(!drawn.contains("<text"), "{drawn}");
    assert!(!drawn.contains("font-family"), "{drawn}");
    assert_safe(&drawn);
}

#[test]
fn an_embeddable_font_file_keeps_plain_text_in_the_family_asked() {
    let drawn = svg(
        "flowchart LR\n  A[Acme order] --> B[Orbis]",
        Some(liberation()),
    );
    assert_safe(&drawn);
    let text = drawn.find("<text").expect("real text");
    let element = &drawn[text..drawn[text..].find("</text>").unwrap() + text];
    assert!(element.contains(r#"font-family="Acme Sans""#), "{element}");
    // Placed at its baseline, the same way in Word and LibreOffice (WP-50 §2).
    for loose in [
        "dy=",
        "dominant-baseline",
        "alignment-baseline",
        "<tspan",
        "em\"",
    ] {
        assert!(!drawn.contains(loose), "{loose} in {drawn}");
    }
    assert!(drawn.contains(">Acme order</text>"), "{drawn}");
}

#[test]
fn a_font_whose_licence_forbids_embedding_is_outlined() {
    let folder = tempfile::tempdir().unwrap();
    let restricted = folder.path().join("restricted.ttf");
    std::fs::write(
        &restricted,
        with_fs_type(&std::fs::read(liberation()).unwrap(), 0x0002),
    )
    .unwrap();
    let drawn = svg(
        "flowchart LR\n  A[Acme] --> B[Orbis]",
        Some(restricted.clone()),
    );
    assert!(!drawn.contains("<text"), "{drawn}");
    let said = notes(request("pie\n  \"Acme\": 1", Some(restricted)));
    assert!(said[0].contains("licence"), "{said:?}");
}

#[test]
fn a_font_file_too_large_is_not_read() {
    let folder = tempfile::tempdir().unwrap();
    let large = folder.path().join("large.ttf");
    std::fs::File::create(&large)
        .unwrap()
        .set_len(65 * 1024 * 1024)
        .unwrap();
    let said = notes(request("pie\n  \"Acme\": 1", Some(large)));
    assert!(said[0].contains("larger than 64 MB"), "{said:?}");
}

#[cfg(unix)]
#[test]
fn a_font_path_that_is_not_a_regular_file_is_not_read() {
    let folder = tempfile::tempdir().unwrap();
    let fifo = folder.path().join("font.ttf");
    let made = std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .unwrap();
    assert!(made.success());
    // Reading a FIFO would block until a writer comes: the helper must not open it.
    let said = notes(request("pie\n  \"Acme\": 1", Some(fifo)));
    assert!(said[0].contains("not a regular file"), "{said:?}");
}

/// A flowchart with a bold word, and the request for it with a bold font file.
fn bold_request(bold_file: Option<PathBuf>) -> DiagramRequest {
    let mut request = request(
        "flowchart LR\n  A[\"`**Acme** order`\"] --> B[Orbis]",
        Some(liberation()),
    );
    request.font.bold_file = bold_file;
    request
}

#[test]
fn bold_labels_use_the_bold_font_file() {
    let bold = Path::new(env!("CARGO_MANIFEST_DIR")).join("fonts/LiberationSans-Bold.ttf");
    let results = MermaidRenderer.render(&[bold_request(Some(bold)), bold_request(None)]);
    let texts: Vec<String> = results
        .into_iter()
        .map(|result| match result {
            DiagramResult::Svg { svg, notes } => {
                assert!(notes.is_empty(), "{notes:?}");
                String::from_utf8(svg).unwrap()
            }
            DiagramResult::Refused(reason) => panic!("{reason}"),
        })
        .collect();
    assert!(
        texts[0].contains(r##"font-weight="bold" fill="#333333">Acme</text>"##),
        "{}",
        texts[0]
    );
    // Without a bold file, nothing is synthesized: the regular face measures and draws.
    assert!(!texts[1].contains("font-weight"), "{}", texts[1]);
}

#[test]
fn an_unusable_bold_file_is_noted_and_left_out() {
    let said = notes(bold_request(Some("/no/such/bold.ttf".into())));
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("bold labels drawn in the regular face"),
        "{said:?}"
    );
}

#[test]
fn a_bold_file_without_a_regular_one_is_noted() {
    let mut request = bold_request(Some(liberation()));
    request.font.file = None;
    let said = notes(request);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("without a regular one"), "{said:?}");
}

#[test]
fn a_missing_font_file_is_outlined() {
    let drawn = svg(
        "pie\n  \"Acme\": 3\n  \"Orbis\": 2",
        Some("/no/such/font.ttf".into()),
    );
    assert!(!drawn.contains("<text"), "{drawn}");
}

/// `font` with its OS/2 `fsType` set to `fs_type`.
fn with_fs_type(font: &[u8], fs_type: u16) -> Vec<u8> {
    let mut font = font.to_vec();
    let tables = usize::from(u16::from_be_bytes([font[4], font[5]]));
    let os2 = (0..tables)
        .map(|i| 12 + 16 * i)
        .find(|&record| &font[record..record + 4] == b"OS/2")
        .expect("an OS/2 table");
    let offset = u32::from_be_bytes(font[os2 + 8..os2 + 12].try_into().unwrap()) as usize;
    font[offset + 8..offset + 10].copy_from_slice(&fs_type.to_be_bytes());
    font
}

#[test]
fn injections_do_not_survive() {
    let folder = tempfile::tempdir().unwrap();
    let local = folder.path().join("secret.png");
    std::fs::write(&local, b"not an image").unwrap();
    let sources = [
        "flowchart TD\n  A[\"<script>alert(1)</script>Acme\"] --> B",
        "flowchart TD\n  A[\"<img src=x onerror=alert(1)>Acme\"] --> B",
        "flowchart TD\n  A[\"<foreignObject><div>Acme</div></foreignObject>\"] --> B",
        &format!(
            "flowchart TD\n  A@{{ img: \"file://{}\", label: \"Acme\", pos: \"t\", w: 60, h: 60 }}",
            // Forward slashes: a Windows backslash would be a YAML escape in the quoted value.
            local.display().to_string().replace('\\', "/")
        ),
        "flowchart TD\n  A[Acme] --> B[Orbis]\n  click A href \"javascript:alert(1)\"\n  click B href \"https://example.com\"",
        "%%{init: {\"securityLevel\": \"loose\", \"htmlLabels\": true}}%%\nflowchart TD\n  A[\"<b onclick=alert(1)>Acme</b>\"] --> B",
    ];
    for source in sources {
        for file in [None, Some(liberation())] {
            let drawn = svg(source, file);
            assert_safe(&drawn);
            assert!(!drawn.contains("secret"), "{drawn}");
        }
    }
}

#[test]
fn an_init_directive_still_picks_a_theme() {
    let plain = svg("flowchart TD\n  A[Acme] --> B[Orbis]", None);
    let dark = svg(
        "%%{init: {\"theme\": \"dark\"}}%%\nflowchart TD\n  A[Acme] --> B[Orbis]",
        None,
    );
    assert_ne!(plain, dark);
}

#[test]
fn each_failure_is_a_refusal_with_a_reason() {
    assert!(refusal("flowchart TD\n  A[Acme --> B").contains("parse error"));
    assert!(refusal("notadiagram\n  A --> B").contains("No Mermaid diagram"));
    assert!(refusal("").contains("No Mermaid diagram"));
    let huge: String = (0..1500)
        .map(|i| format!("  N{i} --> N{}\n", i + 1))
        .collect();
    assert!(refusal(&format!("flowchart TD\n{huge}")).contains("maxEdges"));
}

#[test]
fn a_batch_keeps_its_order() {
    let results = MermaidRenderer.render(&[
        request("pie\n  \"Acme\": 1", None),
        request("not mermaid", None),
        request("flowchart TD\n  A[Orbis]", None),
    ]);
    assert!(matches!(results[0], DiagramResult::Svg { .. }));
    assert!(matches!(results[1], DiagramResult::Refused(_)));
    assert!(matches!(results[2], DiagramResult::Svg { .. }));
}

#[test]
fn a_batch_draws_the_same_bytes_as_diagrams_drawn_alone() {
    let bold = Path::new(env!("CARGO_MANIFEST_DIR")).join("fonts/LiberationSans-Bold.ttf");
    let mut batch: Vec<DiagramRequest> = FAMILIES
        .iter()
        .take(6)
        .map(|(_, source)| request(source, Some(liberation())))
        .collect();
    // Fonts change within the batch, and come back.
    batch.insert(2, request("pie\n  \"Acme\": 1", None));
    batch.push(bold_request(Some(bold)));
    batch.push(request(FAMILIES[0].1, Some(liberation())));
    let drawn = MermaidRenderer.render(&batch);
    assert!(drawn.iter().any(|result| matches!(
        result,
        DiagramResult::Svg { svg, .. } if String::from_utf8_lossy(svg).contains("<text")
    )));
    for (request, in_batch) in batch.iter().zip(&drawn) {
        // A thread of its own loads the fonts afresh.
        let request = request.clone();
        let alone = std::thread::spawn(move || MermaidRenderer.render(&[request]).pop())
            .join()
            .unwrap()
            .unwrap();
        assert_eq!(&alone, in_batch);
    }
}

/// One small synthetic source per family merman draws: all 37 of Mermaid 12.3.0.
pub const FAMILIES: [(&str, &str); 37] = [
    (
        "agentflow",
        r#"agentflow-beta
  a["Acme agent"] --> b["Orbis tool"]"#,
    ),
    (
        "architecture",
        r#"architecture-beta
  group shop(cloud)[Acme shop]
  service web(server)[Web] in shop
  service db(database)[Orders] in shop
  web:R --> L:db"#,
    ),
    (
        "block",
        r#"block-beta
  columns 3
  a["Acme"] b["Orbis"] c["Globex"]
  a --> b"#,
    ),
    (
        "c4",
        r#"C4Context
  title Acme orders
  Person(buyer, "Buyer", "Places orders")
  System(shop, "Orbis shop", "Takes orders")
  Rel(buyer, shop, "Uses")"#,
    ),
    (
        "class",
        r#"classDiagram
  class Order {
    +String id
    +total() Money
  }
  Customer --> Order : places"#,
    ),
    (
        "cynefin",
        r#"cynefin-beta
  title Acme practices
  clear
    "Runbook"
  complex
    "Pilot"
  clear --> complex : "Probe""#,
    ),
    (
        "er",
        r#"erDiagram
  CUSTOMER ||--o{ ORDER : places
  CUSTOMER {
    string name
  }"#,
    ),
    (
        "eventmodeling",
        r#"eventmodeling
tf 01 ui Acme.Cart
tf 02 cmd Orbis.AddItem ->> 01
tf 03 evt Globex.ItemAdded ->> 02"#,
    ),
    (
        "flowchart",
        r#"flowchart TD
  A[Acme] --> B{Orbis?}
  B -->|yes| C[Globex]"#,
    ),
    (
        "gantt",
        r#"gantt
  title Orbis rollout
  dateFormat YYYY-MM-DD
  section Plan
  Scope :a1, 2026-01-05, 10d
  Build :after a1, 12d"#,
    ),
    (
        "gitgraph",
        r#"gitGraph
  commit id: "Acme"
  branch orbis
  commit id: "Orbis"
  checkout main
  merge orbis"#,
    ),
    ("info", r#"info"#),
    (
        "ishikawa",
        r#"ishikawa-beta
  Late delivery
  Process
    Slow picking
  Supplier
    Globex delay"#,
    ),
    (
        "journey",
        r#"journey
  title Acme order
  section Buy
    Find item: 5: Buyer
    Pay: 3: Buyer, Orbis"#,
    ),
    (
        "kanban",
        r#"kanban
  todo[To do]
    t1[Acme spec]
  done[Done]
    t2[Orbis link]"#,
    ),
    (
        "mindmap",
        r#"mindmap
  root((Launch))
    Acme
    Orbis
      Globex"#,
    ),
    (
        "packet",
        r#"packet
  0-15: "Source port"
  16-31: "Target port""#,
    ),
    (
        "pie",
        r#"pie title Orders
  "Acme" : 42
  "Orbis" : 31
  "Globex" : 27"#,
    ),
    (
        "quadrantchart",
        r#"quadrantChart
  title Clients
  x-axis Low reach --> High reach
  y-axis Low value --> High value
  Acme: [0.3, 0.6]
  Orbis: [0.7, 0.4]"#,
    ),
    (
        "radar",
        r#"radar-beta
  axis Speed, Quality, Cost
  curve Acme{3,4,2}
  curve Orbis{2,3,5}"#,
    ),
    (
        "railroad",
        r#"railroad-beta
title "Order"
order = sequence(terminal("Acme"), nonterminal("item")) ;
item = terminal("box") ;"#,
    ),
    (
        "railroadAbnf",
        r#"railroad-abnf-beta
order = "Acme" 1*item ;
item = "box" ;"#,
    ),
    (
        "railroadEbnf",
        r#"railroad-ebnf-beta
order = "Acme" , item , { item } ;
item = "box" ;"#,
    ),
    (
        "railroadPeg",
        r#"railroad-peg-beta
order <- "Acme" item+ ;
item <- "box" ;"#,
    ),
    (
        "requirement",
        r#"requirementDiagram
  requirement fast {
    id: 1
    text: Ship in a day
    risk: low
  }
  element acme {
    type: system
  }
  acme - satisfies -> fast"#,
    ),
    (
        "sankey",
        r#"sankey
  Acme, Orbis, 10
  Acme, Globex, 5"#,
    ),
    (
        "sequence",
        r#"sequenceDiagram
  Acme->>Orbis: Order
  Orbis-->>Acme: Done"#,
    ),
    (
        "state",
        r#"stateDiagram-v2
  [*] --> Draft
  Draft --> Sent : submit
  Sent --> [*]"#,
    ),
    (
        "swimlane",
        r#"swimlane-beta LR
  subgraph Acme
    ask[Ask]
  end
  subgraph Orbis
    answer[Answer]
  end
  ask --> answer"#,
    ),
    (
        "timeline",
        r#"timeline
  title Acme history
  2024 : Founded
  2025 : Orbis deal : Globex deal"#,
    ),
    (
        "treemap",
        r#"treemap-beta
"Sales"
  "Acme": 30
  "Orbis": 20"#,
    ),
    (
        "treeView",
        r#"treeView-beta
  "acme"
    "orders"
    "clients""#,
    ),
    (
        "usecase",
        r#"usecase-beta
actor Buyer
Order[Place order]
Buyer --> Order"#,
    ),
    (
        "venn",
        r#"venn-beta
  title Overlap
  set A["Acme"]:10
  set B["Orbis"]:8
  union A,B["Shared"]:3"#,
    ),
    (
        "wardley",
        r#"wardley-beta
title Acme tea
anchor Buyer [0.95, 0.6]
component Cup [0.7, 0.7]
Buyer -> Cup"#,
    ),
    (
        "xychart",
        r#"xychart
  title "Orders"
  x-axis [jan, feb, mar]
  y-axis "Count" 0 --> 100
  bar [30, 60, 45]"#,
    ),
    (
        "zenuml",
        r#"zenuml
  title Order
  Acme->Orbis: Order
  Orbis-->Acme: Done"#,
    ),
];

/// Sources over merman's budgets are refused with merman's own reasons, which
/// `formwork_docx` sorts into MER-02 kinds: the tests there quote these reasons.
#[test]
fn over_budget_sources_are_refused_with_merman_reasons() {
    let edges: String = (0..1500)
        .map(|i| format!("  N{i} --> N{}\n", i + 1))
        .collect();
    assert_eq!(
        refusal(&format!("flowchart TD\n{edges}")),
        "Diagram parse error (flowchart-v2): Flowchart edge limit exceeded: this edge group would create 1 edges, but only 0 of the maxEdges budget remain"
    );
    let long_label = format!("flowchart TD\n  A[{}] --> B", "Acme ".repeat(40_000));
    assert_eq!(
        refusal(&long_label),
        "resource limit `native_font_label_bytes` exceeded during native-font-measurement: actual=200014 maximum=65536 cause=ceiling"
    );
    let big = format!(
        "flowchart TD\n{}",
        "%% Globex padding line\n".repeat(100_000)
    );
    assert!(
        refusal(&big).starts_with("resource limit `max_source_bytes` exceeded during source:"),
        "{}",
        refusal(&big)
    );
}
