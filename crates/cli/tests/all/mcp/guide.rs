//! The guide resource, and the tool lists of the guide, the user guide and the specification
//! against the tools served.

use std::collections::BTreeMap;

use formwork_core::FrontMatter;
use formwork_core::front_matter::HistoryEntry;
use formwork_core::layout::Layout;
use formwork_core::profile::{FirstH1, Options, PdfEngine, ThematicBreak};
use rmcp::model::ReadResourceRequestParams;
use serde_json::Value;

use crate::common::Home;
use crate::mcp::{Client, connect};

#[tokio::test]
async fn serves_the_guide() {
    let home = Home::new();
    let client = connect(&home).await;

    let resources = client.list_all_resources().await.expect("resources");
    assert_eq!(resources.len(), 1);
    assert_eq!(resources[0].uri, "formwork://guide");

    let guide = guide_text(&client).await;
    assert!(guide.contains("# Writing Markdown for Formwork"));
    let unknown = client
        .read_resource(ReadResourceRequestParams::new("formwork://other"))
        .await;
    assert!(unknown.is_err());

    let info = client.peer_info().expect("server info");
    let instructions = info.instructions.as_deref().expect("instructions");
    assert!(instructions.contains("formwork://guide"));
}

async fn guide_text(client: &Client) -> String {
    let result = client
        .read_resource(ReadResourceRequestParams::new("formwork://guide"))
        .await
        .expect("read guide");
    let value = serde_json::to_value(&result.contents[0]).expect("contents");
    value["text"].as_str().expect("text contents").to_string()
}

/// The guide tells agents how to write formulas and what becomes of a refused one.
#[tokio::test]
async fn the_guide_explains_math() {
    let home = Home::new();
    let guide = guide_text(&connect(&home).await).await;
    let section = guide
        .split("\n## Math\n")
        .nth(1)
        .and_then(|rest| rest.split("\n## ").next())
        .expect("a Math section");
    let words = guide
        .split("\n## Theme words\n")
        .nth(1)
        .and_then(|rest| rest.split("\n## ").next())
        .expect("a Theme words section");
    for needle in ["SMP-19", "`theme_words`", "formwork theme words"] {
        assert!(
            words.contains(needle),
            "the Theme words section misses {needle}"
        );
    }
    for needle in [
        "`$…$`",
        "`$$…$$`",
        "```` ```math ````",
        "`$5 and $10`",
        "`\\tag`",
        "`\\color`",
        "MTH-02",
        "MTH-04",
        "`math: false`",
    ] {
        assert!(section.contains(needle), "the Math section misses {needle}");
    }
}

/// The guide names the front matter keys the themes read.
#[tokio::test]
async fn the_guide_explains_the_theme_keys() {
    let home = Home::new();
    let guide = guide_text(&connect(&home).await).await;
    let section = guide
        .split("\n## Themes\n")
        .nth(1)
        .and_then(|rest| rest.split("\n## ").next())
        .expect("a Themes section");
    for needle in [
        "`abstract`",
        "`history`",
        "`to`",
        "`from`",
        "`organization`",
        "`status`",
        "SMP-12",
    ] {
        assert!(
            section.contains(needle),
            "the Themes section misses {needle}"
        );
    }
}

/// The guide tells agents how to write diagrams and what stays code.
#[tokio::test]
async fn the_guide_explains_mermaid_diagrams() {
    let home = Home::new();
    let guide = guide_text(&connect(&home).await).await;
    let section = guide
        .split("\n## Mermaid diagrams\n")
        .nth(1)
        .and_then(|rest| rest.split("\n## ").next())
        .expect("a Mermaid diagrams section");
    for needle in [
        "```` ```mermaid ````",
        "37 diagram families",
        "body font",
        "`accTitle",
        "`accDescr",
        "MER-02",
        "`mermaid: false`",
        "`convert_docx`",
    ] {
        assert!(
            section.contains(needle),
            "the Mermaid section misses {needle}"
        );
    }
}

/// The guide names every reserved front matter key and every `formwork:` option, read from
/// the core types: a document with each field set renders every key.
#[tokio::test]
async fn the_guide_covers_every_front_matter_key_and_option() {
    let every = FrontMatter {
        title: Some("t".into()),
        subtitle: Some("s".into()),
        author: vec!["a".into()],
        date: Some("2026-01-01".into()),
        version: Some("1.0".into()),
        status: Some("s".into()),
        lang: Some("en".into()),
        profile: Some("p".into()),
        toc: Some(true),
        history: vec![HistoryEntry {
            version: "1.0".into(),
            ..HistoryEntry::default()
        }],
        formwork: Options {
            first_h1: Some(FirstH1::Keep),
            strip_heading_numbers: Some(true),
            date_format: Some("dd/MM/yyyy".into()),
            code_theme: Some("github".into()),
            pdf_engine: Some(PdfEngine::Auto),
            author_separator: Some(", ".into()),
            styles_from_samples: Some(true),
            thematic_break: Some(ThematicBreak::Hidden),
            page_break_after_toc: Some(true),
            toc_update_on_open: Some(true),
            clean_file_names: Some(false),
            math: Some(false),
            mermaid: Some(false),
        },
        theme: Some("paper".into()),
        pdf: Some(formwork_ops::Part::Theme),
        custom: Vec::new(),
    };
    let rendered = every.render();
    let yaml = rendered.trim().trim_matches('-');
    let keys: BTreeMap<String, Value> = serde_saphyr::from_str(yaml).expect("rendered YAML");
    let options = &keys["formwork"];

    let home = Home::new();
    let guide = guide_text(&connect(&home).await).await;
    let names = keys.keys().map(String::as_str).chain(
        options
            .as_object()
            .expect("options mapping")
            .keys()
            .map(String::as_str),
    );
    let mut count = 0;
    for name in names {
        assert!(
            guide.contains(&format!("`{name}`")),
            "the guide misses `{name}`"
        );
        count += 1;
    }
    assert!(count >= 11 + 9, "only {count} keys were checked");
    for marker in ["<!-- pagebreak -->", "<!-- toc -->"] {
        assert!(guide.contains(marker), "the guide misses {marker}");
    }
}

/// Splits a table row into its cells.
fn cells(row: &str) -> Vec<&str> {
    row.trim()
        .trim_matches('|')
        .split('|')
        .map(str::trim)
        .collect()
}

/// The words in backticks.
fn code_words(cell: &str) -> Vec<&str> {
    cell.split('`').skip(1).step_by(2).collect()
}

/// The rows of a Markdown table that start with a tool name in backticks.
fn tool_rows(markdown: &str) -> Vec<Vec<&str>> {
    markdown
        .lines()
        .filter(|line| line.starts_with("| `"))
        .map(cells)
        .collect()
}

/// Compares the tools a document names, once per row, with the tools the server has.
///
/// The message names each tool without a row, each row that names no tool (a renamed or removed
/// tool) and each tool with two rows, so a failure says what to edit.
fn registry_gap(label: &str, served: &[String], documented: &[String]) -> Result<(), String> {
    let mut problems = Vec::new();
    for name in served.iter().filter(|name| !documented.contains(name)) {
        problems.push(format!("`{name}` is served but has no row"));
    }
    for (index, name) in documented.iter().enumerate() {
        if !served.contains(name) {
            problems.push(format!("the row of `{name}` names no served tool"));
        } else if documented[..index].contains(name) {
            problems.push(format!("`{name}` has more than one row"));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!("{label}: {}", problems.join("; ")))
    }
}

/// The tool names of the first cell of each row, in order.
fn row_names(rows: &[Vec<&str>]) -> Vec<String> {
    rows.iter()
        .flat_map(|cells| code_words(cells[0]))
        .map(str::to_string)
        .collect()
}

/// A missing, renamed or repeated row fails with the tool to fix.
#[test]
fn the_registry_check_names_a_missing_renamed_or_repeated_row() {
    let served: Vec<String> = ["alpha", "beta", "gamma"].map(str::to_string).into();
    let table = "| Tool | Does |\n|---|---|\n| `alpha`, `beta` | a |\n| `gamma` | c |\n";
    let names = row_names(&tool_rows(table));
    assert_eq!(registry_gap("T", &served, &names), Ok(()));

    let missing = "| `alpha` | a |\n| `gamma` | c |\n";
    let gap = registry_gap("T", &served, &row_names(&tool_rows(missing)));
    assert_eq!(gap, Err("T: `beta` is served but has no row".into()));

    let renamed = "| `alpha`, `beta_old` | a |\n| `gamma` | c |\n";
    let gap = registry_gap("T", &served, &row_names(&tool_rows(renamed)));
    assert_eq!(
        gap,
        Err(
            "T: `beta` is served but has no row; the row of `beta_old` names no served tool".into()
        )
    );

    let repeated = "| `alpha`, `beta` | a |\n| `gamma` | c |\n| `alpha` | again |\n";
    let gap = registry_gap("T", &served, &row_names(&tool_rows(repeated)));
    assert_eq!(gap, Err("T: `alpha` has more than one row".into()));
}

/// The tool tables of SPEC §13 and of the user guide list the tools the server has, once each,
/// SPEC §13 with their arguments, and the embedded guide names each one.
#[tokio::test]
async fn the_tools_match_spec_13_the_user_guide_and_the_embedded_guide() {
    let docs = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/");
    // SPEC §13 is `docs/spec/mcp.md` and the `mcp-*.md` pages beside it.
    let spec: String = std::fs::read_dir(format!("{docs}spec"))
        .expect("docs/spec")
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            let name = path.file_name().unwrap().to_str().unwrap();
            name == "mcp.md" || (name.starts_with("mcp-") && name.ends_with(".md"))
        })
        .map(|path| std::fs::read_to_string(path).unwrap())
        .collect();
    let user_guide = std::fs::read_to_string(format!("{docs}GUIDE.md")).expect("docs/GUIDE.md");
    // The tool table of the user guide is the only one in its "### mcp" section.
    let section = user_guide
        .split("\n### mcp\n")
        .nth(1)
        .and_then(|rest| rest.split("\n## ").next())
        .expect("the mcp section of docs/GUIDE.md");

    let spec_rows = tool_rows(&spec);
    let mut specified = BTreeMap::new();
    for cells in &spec_rows {
        let names = code_words(cells[0]);
        // A row for several tools has no arguments of its own to compare.
        let arguments = (names.len() == 1).then(|| {
            let mut words: Vec<String> = code_words(cells[1])
                .iter()
                .map(|word| word.trim_end_matches('?').to_string())
                .collect();
            words.sort();
            words
        });
        for name in names {
            specified.insert(name.to_string(), arguments.clone());
        }
    }

    let home = Home::new();
    let client = connect(&home).await;
    let tools = client.list_all_tools().await.expect("tools");
    let guide = guide_text(&client).await;
    let mut served: Vec<String> = tools.iter().map(|tool| tool.name.to_string()).collect();
    served.sort();
    registry_gap("SPEC §13", &served, &row_names(&spec_rows)).unwrap_or_else(|gap| panic!("{gap}"));
    registry_gap("docs/GUIDE.md", &served, &row_names(&tool_rows(section)))
        .unwrap_or_else(|gap| panic!("{gap}"));
    for tool in &tools {
        assert!(
            guide.contains(&format!("`{}`", tool.name)),
            "the guide misses {}",
            tool.name
        );
        let Some(Some(arguments)) = specified.get(tool.name.as_ref()) else {
            continue;
        };
        let schema = Value::Object(tool.input_schema.as_ref().clone());
        let mut properties: Vec<String> = schema["properties"]
            .as_object()
            .map(|map| map.keys().cloned().collect())
            .unwrap_or_default();
        properties.sort();
        assert_eq!(&properties, arguments, "arguments of {}", tool.name);
    }
}

/// The guide's "Layout" section names every key of the `layout` record, read from the core
/// type, and the report and argument names.
#[tokio::test]
async fn the_guide_covers_every_layout_key() {
    let every: Layout = serde_saphyr::from_str(
        "enabled: false\ntables: {width: content, split_rows: false}\n\
         headings: {page_break_before: [1], page_break_after: [2], keep_with_next: true}\n\
         widow_control: true\ntoc_levels: 3\n",
    )
    .unwrap();
    fn keys(value: &Value, found: &mut Vec<String>) {
        if let Value::Object(map) = value {
            for (key, value) in map {
                found.push(key.clone());
                keys(value, found);
            }
        }
    }
    let mut names = vec!["layout".to_owned(), "layout_report".to_owned()];
    keys(&serde_json::to_value(&every).unwrap(), &mut names);
    assert!(names.len() >= 2 + 10, "only {names:?} were checked");

    let home = Home::new();
    let guide = guide_text(&connect(&home).await).await;
    let section = guide
        .split("## Layout")
        .nth(1)
        .and_then(|rest| rest.split("\n## ").next())
        .expect("a Layout section");
    for name in names {
        assert!(
            section.contains(&format!("`{name}`")) || section.contains(&format!("{name}:")),
            "the Layout section misses `{name}`"
        );
    }
}
