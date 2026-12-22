//! Tests of reading and rendering front matter, and what its test files share.

use super::read::{OPTION_KEYS, read_document};
use super::*;
use crate::profile::Profile;
use crate::profile::{Body, BodyStart, FirstH1};
use indexmap::IndexMap;

pub(super) fn parsed(markdown: &str) -> Output<(FrontMatter, &str)> {
    parse(markdown).unwrap()
}

pub(super) fn text(value: &str) -> Value {
    Value::Scalar(value.to_string())
}

#[test]
fn fmt_01_version_stays_string() {
    let (fm, _) = parsed("---\nversion: 1.10\nflag: no\ncount: 007\n---\n").value;
    assert_eq!(fm.version.as_deref(), Some("1.10"));
    assert_eq!(fm.custom[0], ("flag".to_string(), text("no")));
    assert_eq!(fm.custom[1], ("count".to_string(), text("007")));
}

#[test]
fn fmt_01_version_is_always_rendered_quoted() {
    let fm = FrontMatter {
        version: Some("1.10".to_string()),
        history: vec![HistoryEntry {
            version: "1.0".to_string(),
            date: "2026-09-01".to_string(),
            ..HistoryEntry::default()
        }],
        ..FrontMatter::default()
    };
    let rendered = fm.render();
    assert!(rendered.contains("version: \"1.10\"\n"));
    assert!(rendered.contains("- version: \"1.0\"\n"));
}

#[test]
fn fmt_02_values_are_quoted_only_when_needed() {
    let fm = FrontMatter {
        title: Some("Plain title".to_string()),
        subtitle: Some("Part 1: setup".to_string()),
        status: Some("@draft".to_string()),
        custom: vec![
            ("note".to_string(), text("# not a comment")),
            ("star".to_string(), text("*bold*")),
            ("quoted".to_string(), text("\"hi\" there")),
            ("answer".to_string(), text("no")),
        ],
        ..FrontMatter::default()
    };
    let rendered = fm.render();
    assert!(rendered.contains("title: Plain title\n"));
    assert!(rendered.contains("subtitle: \"Part 1: setup\"\n"));
    assert!(rendered.contains("status: \"@draft\"\n"));
    assert!(rendered.contains("note: \"# not a comment\"\n"));
    assert!(rendered.contains("star: \"*bold*\"\n"));
    assert!(rendered.contains("quoted: \"\\\"hi\\\" there\"\n"));
    assert!(rendered.contains("answer: \"no\"\n"));
    assert_eq!(parsed(&format!("{rendered}body")).value.0, fm);
}

#[test]
fn fmt_01_no_value_is_written_as_a_yaml_null() {
    let fm = FrontMatter {
        custom: vec![
            ("empty".to_string(), text("")),
            (
                "items".to_string(),
                Value::List(vec![text("a"), text(""), text("b")]),
            ),
        ],
        ..FrontMatter::default()
    };
    assert_eq!(fm.render(), "---\nempty:\nitems:\n  - a\n  -\n  - b\n---\n");
}

#[test]
fn fmt_03_bom_and_blank_lines_are_tolerated() {
    let out = parsed("\u{feff}\n\n---\ntitle: A\n---\nBody\n");
    assert_eq!(out.value.0.title.as_deref(), Some("A"));
    assert_eq!(out.value.1, "Body\n");
    assert_eq!(out.warnings.len(), 1);
    assert_eq!(out.warnings[0].id, "FMT-03");
}

#[test]
fn enc_02_a_lone_cr_reads_as_lf() {
    let read = lone_cr_as_lf("---\rtitle: A\r---\r\rBody\r\nCRLF\r".to_string());
    assert_eq!(read, "---\ntitle: A\n---\n\nBody\r\nCRLF\n");
    assert_eq!(parsed(&read).value.0.title.as_deref(), Some("A"));
}

#[test]
fn fmt_01_anchors_aliases_and_merge_keys_are_resolved() {
    let yaml = "---\nbase: &b\n  owner: Acme\n  region: EMEA\n\
                    more: &m {tier: 1, owner: Other}\n\
                    project:\n  name: Globex\n  <<: [*b, *m]\n  region: APAC\n\
                    reviewer: &r Marie\napprover: *r\n---\n";
    let (fm, _) = parsed(yaml).value;
    let map = |entries: &[(&str, &str)]| {
        Value::Map(
            entries
                .iter()
                .map(|(k, v)| (k.to_string(), text(v)))
                .collect(),
        )
    };
    assert_eq!(
        fm.custom[2].1,
        map(&[
            ("name", "Globex"),
            ("owner", "Acme"),
            ("tier", "1"),
            ("region", "APAC")
        ])
    );
    assert_eq!(fm.custom[4], ("approver".to_string(), text("Marie")));
    let quoted = parsed("---\n\"<<\": a\n---\n").value.0;
    assert_eq!(quoted.custom, [("<<".to_string(), text("a"))]);
}

#[test]
fn fmt_01_nested_aliases_fail_fast_past_the_budget() {
    // "Billion laughs": eight levels of ten aliases would expand to 10^8 scalars.
    let mut yaml = String::from("---\nl0: &l0 [a, a, a, a, a, a, a, a, a, a]\n");
    for level in 1..8 {
        let items = vec![format!("*l{}", level - 1); 10].join(", ");
        yaml.push_str(&format!("l{level}: &l{level} [{items}]\n"));
    }
    yaml.push_str("---\n");
    let started = std::time::Instant::now();
    let error = parse(&yaml).expect_err("the expansion is refused");
    assert!(started.elapsed() < std::time::Duration::from_secs(1));
    assert!(error.to_string().contains("FMT-01"), "{error}");
    // A front matter within the budget still loads.
    let small = "---\nl0: &l0 [a, a]\nl1: [*l0, *l0]\n---\n";
    assert!(parse(small).is_ok());
}

#[test]
fn fmt_01_plain_nulls_are_no_value() {
    let yaml = "---\nempty:\nnothing: null\ntilde: ~\nlist: [a, null]\nquoted: \"null\"\n---\n";
    let (fm, _) = parsed(yaml).value;
    let values: Vec<_> = fm.custom.iter().map(|(_, value)| value.clone()).collect();
    assert_eq!(
        values,
        [
            text(""),
            text(""),
            text(""),
            Value::List(vec![text("a"), text("")]),
            text("null")
        ]
    );
    // Only the list and the quoted string hold a text.
    let values = fm.values();
    assert_eq!(values[0], ("list".to_string(), "a".to_string()));
    assert_eq!(values[1].0, "quoted");
    assert_eq!(values.len(), 2);
}

#[test]
fn enc_01_bom_is_stripped_without_warning() {
    let out = parsed("\u{feff}---\ntitle: A\n---\nBody");
    assert_eq!(out.value.0.title.as_deref(), Some("A"));
    assert!(out.warnings.is_empty());
    let plain = parsed("\u{feff}Just text");
    assert_eq!(plain.value.1, "Just text");
}

#[test]
fn fmt_04_only_the_top_block_is_front_matter() {
    let out = parsed("# Title\n\n---\ntitle: A\n---\n");
    assert_eq!(out.value.0, FrontMatter::default());
    assert_eq!(out.value.1, "# Title\n\n---\ntitle: A\n---\n");

    let out = parsed("---\ntitle: A\n---\nText\n\n---\nlater: x\n---\n");
    assert_eq!(out.value.0.title.as_deref(), Some("A"));
    assert!(out.value.0.custom.is_empty());
    assert_eq!(out.value.1, "Text\n\n---\nlater: x\n---\n");
}

#[test]
fn fmt_04_unclosed_block_is_body() {
    let out = parsed("---\nSome text\n");
    assert_eq!(out.value.1, "---\nSome text\n");
}

#[test]
fn fmt_05_unknown_keys_keep_source_order() {
    let (fm, _) = parsed("---\nzeta: 1\ntitle: T\nalpha: [a, b]\n---\n").value;
    assert_eq!(
        fm.custom,
        vec![
            ("zeta".to_string(), text("1")),
            ("alpha".to_string(), Value::List(vec![text("a"), text("b")])),
        ]
    );
    assert!(
        fm.render()
            .ends_with("zeta: 1\nalpha:\n  - a\n  - b\n---\n")
    );
}

#[test]
fn fmt_06_author_accepts_string_or_list() {
    let (one, _) = parsed("---\nauthor: Jean Dupont\n---\n").value;
    assert_eq!(one.author, ["Jean Dupont"]);
    let (many, _) = parsed("---\nauthor:\n  - Jean\n  - Marie\n---\n").value;
    assert_eq!(many.author, ["Jean", "Marie"]);
}

#[test]
fn fmt_08_toml_front_matter_is_ignored_with_warning() {
    let source = "+++\ntitle = \"A\"\n+++\nBody\n";
    let out = parsed(source);
    assert_eq!(out.value.0, FrontMatter::default());
    assert_eq!(out.value.1, source);
    assert_eq!(out.warnings[0].id, "FMT-08");
}

#[test]
fn comments_are_ignored() {
    let (fm, _) = parsed("---\n# Cover\ntitle: A  # shown\n---\n").value;
    assert_eq!(fm.title.as_deref(), Some("A"));
}

#[test]
fn crlf_line_endings_are_understood() {
    let out = parsed("---\r\ntitle: A\r\n---\r\nBody\r\n");
    assert_eq!(out.value.0.title.as_deref(), Some("A"));
    assert_eq!(out.value.1, "Body\r\n");
}

#[test]
fn empty_block_and_no_block() {
    assert_eq!(
        parsed("---\n---\nBody").value,
        (FrontMatter::default(), "Body")
    );
    assert_eq!(parsed("Body").value, (FrontMatter::default(), "Body"));
}

#[test]
fn invalid_yaml_and_wrong_shapes_fail() {
    for source in [
        "---\ntitle: [unclosed\n---\n",
        "---\n- a\n- b\n---\n",
        "---\ntoc: maybe\n---\n",
        "---\ntitle:\n  - a\n---\n",
        "---\nhistory:\n  - date: 2026-01-01\n---\n",
    ] {
        assert!(
            matches!(parse(source), Err(Error::FrontMatter(_))),
            "{source}"
        );
    }
}

/// Fails to compile when `Options` gains a field, and fails to pass when
/// `OPTION_KEYS` does not list it.
#[test]
fn option_keys_match_the_fields_of_options() {
    let every_option = Options {
        first_h1: Some(FirstH1::Keep),
        strip_heading_numbers: Some(true),
        date_format: Some("dd/MM/yyyy".to_string()),
        code_theme: Some("github".to_string()),
        pdf_engine: Some(crate::profile::PdfEngine::Auto),
        author_separator: Some(", ".to_string()),
        styles_from_samples: Some(true),
        thematic_break: Some(crate::profile::ThematicBreak::Rule),
        page_break_after_toc: Some(true),
        toc_update_on_open: Some(true),
        clean_file_names: Some(false),
        math: Some(false),
        mermaid: Some(false),
    };
    let yaml = serde_saphyr::to_string(&every_option).unwrap();
    let Some(Value::Map(entries)) = read_document(&yaml).unwrap() else {
        panic!("options must serialize to a mapping");
    };
    let mut serialized: Vec<_> = entries.iter().map(|(key, _)| key.as_str()).collect();
    let mut listed = OPTION_KEYS.to_vec();
    serialized.sort_unstable();
    listed.sort_unstable();
    assert_eq!(serialized, listed);
}

/// `formwork: theme` names a built-in theme beside the options; it is no option.
#[test]
fn the_formwork_theme_and_pdf_are_read_apart_from_the_options() {
    let out = parsed("---\nformwork:\n  theme: paper\n  pdf: theme\n  math: false\n---\n");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let fm = &out.value.0;
    assert_eq!(fm.theme.as_deref(), Some("paper"));
    assert_eq!(fm.pdf, Some(Part::Theme));
    assert_eq!(fm.formwork.math, Some(false));
    assert!(
        fm.render()
            .contains("formwork:\n  math: false\n  theme: paper\n  pdf: theme\n"),
        "{}",
        fm.render()
    );
    let alone = parsed("---\nformwork:\n  theme: memo\n---\n").value.0;
    assert_eq!(alone.formwork, Options::default());
    assert_eq!(alone.render(), "---\nformwork:\n  theme: memo\n---\n");
    let word = parsed("---\nformwork:\n  pdf: word\n---\n").value.0;
    assert_eq!(word.pdf, Some(Part::Word));
    for bad in ["  theme: [a]\n", "  pdf: typst\n"] {
        assert!(matches!(
            parse(&format!("---\nformwork:\n{bad}---\n")),
            Err(Error::FrontMatter(_))
        ));
    }
}

/// Formwork 4.0 cannot read `pdf_engine: theme`: a document asks with `pdf: theme`.
#[test]
fn fmt_12_a_theme_pdf_engine_is_dropped_with_a_warning() {
    for engine in ["theme", "typst"] {
        let markdown = format!("---\nformwork:\n  pdf_engine: {engine}\n  math: false\n---\n");
        let out = parsed(&markdown);
        assert_eq!(out.warnings.len(), 1, "{engine}");
        assert_eq!(out.warnings[0].text, message::fmt_12_theme_engine(engine));
        let fm = &out.value.0;
        assert_eq!((fm.formwork.pdf_engine, fm.pdf), (None, None));
        assert_eq!(fm.formwork.math, Some(false));
    }
}

/// Formwork 4.9 cannot read `pdf_engine: onlyoffice`: the conversion chooses it.
#[test]
fn fmt_12_an_onlyoffice_pdf_engine_is_dropped_with_a_warning() {
    let out = parsed("---\nformwork:\n  pdf_engine: onlyoffice\n  math: false\n---\n");
    assert_eq!(out.warnings.len(), 1);
    assert_eq!(out.warnings[0].text, message::fmt_12_onlyoffice_engine());
    let fm = &out.value.0;
    assert_eq!(
        (fm.formwork.pdf_engine, fm.formwork.math),
        (None, Some(false))
    );
    assert!(!fm.render().contains("pdf_engine"));
}

#[test]
fn unknown_formwork_key_warns() {
    let out = parsed("---\nformwork:\n  first_h1: keep\n  colour: red\n---\n");
    assert_eq!(out.warnings.len(), 1);
    assert_eq!(out.warnings[0].id, "FMT-05");
    assert!(out.warnings[0].message.contains("colour"));
    assert_eq!(out.value.0.formwork.first_h1, Some(FirstH1::Keep));
}

#[test]
fn unknown_history_key_warns() {
    let out = parsed("---\nhistory:\n  - { version: \"1.0\", date: 2026-09-01, ticket: X }\n---\n");
    assert_eq!(out.warnings[0].id, "FMT-05");
    assert_eq!(out.value.0.history.len(), 1);
}

fn full_front_matter() -> FrontMatter {
    FrontMatter {
        title: Some("Spécifications: v2".to_string()),
        subtitle: Some("Module facturation".to_string()),
        author: vec!["Jean Dupont".to_string(), "Marie Martin".to_string()],
        date: Some("2026-10-20".to_string()),
        version: Some("1.20".to_string()),
        status: Some("Validé".to_string()),
        lang: Some("fr-FR".to_string()),
        profile: Some("acme-report".to_string()),
        toc: Some(true),
        history: vec![
            HistoryEntry {
                version: "1.0".to_string(),
                date: "2026-09-01".to_string(),
                author: Some("Jean Dupont".to_string()),
                changes: Some("Création".to_string()),
            },
            HistoryEntry {
                version: "1.2".to_string(),
                date: "2026-10-20".to_string(),
                author: None,
                changes: None,
            },
        ],
        formwork: Options {
            first_h1: Some(FirstH1::Keep),
            strip_heading_numbers: Some(true),
            date_format: Some("dd/MM/yyyy".to_string()),
            author_separator: Some(" / ".to_string()),
            ..Options::default()
        },
        theme: Some("report".to_string()),
        pdf: Some(Part::Theme),
        custom: vec![
            ("client".to_string(), text("ACME")),
            (
                "tags".to_string(),
                Value::List(vec![text("a"), text("b: c")]),
            ),
            (
                "contact".to_string(),
                Value::Map(vec![
                    ("name".to_string(), text("Léa")),
                    (
                        "phones".to_string(),
                        Value::List(vec![text("01"), text("02")]),
                    ),
                    ("empty".to_string(), Value::Map(vec![])),
                ]),
            ),
            (
                "matrix".to_string(),
                Value::List(vec![
                    Value::List(vec![text("1"), text("2")]),
                    Value::Map(vec![("k".to_string(), text("v"))]),
                    Value::List(vec![]),
                ]),
            ),
        ],
    }
}

#[test]
fn round_trip_with_every_reserved_key_and_nested_custom_values() {
    let fm = full_front_matter();
    let rendered = fm.render();
    let document = format!("{rendered}Body\n");
    let out = parsed(&document);
    assert_eq!(out.value.0, fm);
    assert_eq!(out.value.1, "Body\n");
    assert!(out.warnings.is_empty());
    assert!(rendered.starts_with("---\ntitle: \"Spécifications: v2\"\nsubtitle:"));
}

#[test]
fn empty_front_matter_renders_nothing() {
    assert_eq!(FrontMatter::default().render(), "");
}

pub(super) fn field(
    target: &str,
    configure: impl FnOnce(&mut crate::profile::Field),
) -> crate::profile::Field {
    let mut field = crate::profile::Field {
        target: Some(Target::Property(target.to_string())),
        ..Default::default()
    };
    configure(&mut field);
    field
}

pub(super) fn profile(fields: Vec<(&str, crate::profile::Field)>) -> Profile {
    Profile {
        id: "test".to_string(),
        name: "Test".to_string(),
        template: Some("t.docx".to_string()),
        output_name: None,
        body: Body {
            start: BodyStart::Marker,
        },
        fields: fields
            .into_iter()
            .map(|(key, field)| (key.to_string(), field))
            .collect::<IndexMap<_, _>>(),
        version_table: None,
        styles: Default::default(),
        options: Options::default(),
        typography: Default::default(),
        layout: Default::default(),
        page_numbers: Default::default(),
        align_proofing: false,
        option_aliases: Default::default(),
        linked_properties: Default::default(),
    }
}

pub(super) fn resolved(
    profile: &Profile,
    fm: &FrontMatter,
    explicit: &[(&str, &str)],
) -> Result<Output<Vec<ResolvedField>>, Error> {
    let explicit: Vec<_> = explicit
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    resolve_fields(profile, fm, &explicit, false, "und")
}

pub(super) fn texts(output: &Output<Vec<ResolvedField>>) -> Vec<&str> {
    output.value.iter().map(|f| f.text.as_str()).collect()
}
