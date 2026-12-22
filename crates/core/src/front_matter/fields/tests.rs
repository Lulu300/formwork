//! Tests of setting values and resolving profile fields.

use super::*;
use crate::front_matter::tests::{field, parsed, profile, resolved, text, texts};

#[test]
fn set_fills_reserved_and_custom_keys() {
    let mut fm = parsed("---\nauthor: [A, B]\nclient: Old\nteam: X\n---\n")
        .value
        .0;
    fm.set("title", "T").unwrap();
    fm.set("author", "C").unwrap();
    fm.set("toc", "true").unwrap();
    fm.set("client", "New").unwrap();
    fm.set("site", "Lyon").unwrap();
    assert_eq!(fm.title.as_deref(), Some("T"));
    assert_eq!(fm.author, ["C"]);
    assert_eq!(fm.toc, Some(true));
    let custom: Vec<_> = fm.custom.iter().map(|(key, _)| key.as_str()).collect();
    assert_eq!(custom, ["client", "team", "site"]);
    assert_eq!(fm.custom[0].1, Value::Scalar("New".into()));
}

#[test]
fn apply_values_follows_the_field_source_and_sets_custom_keys() {
    let profile = profile(vec![
        (
            "issued",
            field("Issued", |f| f.source = Some("date".into())),
        ),
        ("title", field("Title", |_| {})),
    ]);
    let mut fm = parsed("---\ntitle: Old\nauthor: [A, B]\n---\n").value.0;
    let values: Vec<(String, String)> = [
        ("issued", "2026-11-04"),
        ("title", "New"),
        ("client", "ACME"),
        ("author", "A, B"),
        ("subtitle", " "),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    assert!(fm.apply_values(&profile, &values).unwrap());
    assert_eq!(fm.date.as_deref(), Some("2026-11-04"));
    assert_eq!(fm.title.as_deref(), Some("New"));
    assert_eq!(fm.custom, [("client".to_string(), text("ACME"))]);
    // Unchanged and empty values are skipped: the list stays a list.
    assert_eq!(fm.author, ["A", "B"]);
    assert_eq!(fm.subtitle, None);
    assert!(!fm.apply_values(&profile, &values).unwrap());
}

#[test]
fn fmt_06_an_explicit_author_of_several_lines_sets_a_list() {
    // With a field that holds one value, and without any field.
    let with_field = profile(vec![("author", field("Author", |_| {}))]);
    for profile in [&with_field, &profile(vec![])] {
        let mut fm = parsed("---\nauthor: Ann\n---\n").value.0;
        let values = vec![("author".to_string(), "Ann\n Bob \n".to_string())];
        assert!(fm.apply_values(profile, &values).unwrap());
        assert_eq!(fm.author, ["Ann", "Bob"]);
        assert_eq!(fm.render(), "---\nauthor:\n  - Ann\n  - Bob\n---\n");
        assert!(!fm.apply_values(profile, &values).unwrap());
    }
    // The field shows them joined, as it shows a list in the front matter.
    let out = resolved(
        &with_field,
        &FrontMatter::default(),
        &[("author", "Ann\nBob")],
    );
    assert_eq!(texts(&out.unwrap()), ["Ann, Bob"]);
}

#[test]
fn fmt_06_an_empty_author_removes_the_key_unless_a_field_reads_it() {
    let empty = vec![("author".to_string(), " ".to_string())];
    // No field: the authors cleared in the app go.
    let mut fm = parsed("---\nauthor: [Ann, Bob]\ntoc: true\n---\n").value.0;
    assert!(fm.apply_values(&profile(vec![]), &empty).unwrap());
    assert_eq!(fm.render(), "---\ntoc: true\n---\n");
    assert!(!fm.apply_values(&profile(vec![]), &empty).unwrap());
    // A field falls back to its default: the document keeps its value.
    let with_field = profile(vec![("author", field("Author", |_| {}))]);
    let mut fm = parsed("---\nauthor: Ann\n---\n").value.0;
    assert!(!fm.apply_values(&with_field, &empty).unwrap());
    assert_eq!(fm.author, ["Ann"]);
    // `toc: false` is written, never dropped; `history` takes no value.
    let toc = vec![("toc".to_string(), "false".to_string())];
    assert!(fm.apply_values(&with_field, &toc).unwrap());
    assert_eq!(fm.toc, Some(false));
    let history = vec![("history".to_string(), String::new())];
    assert!(fm.apply_values(&with_field, &history).is_err());
}

#[test]
fn tpl_41_several_values_come_from_a_list_lines_or_a_default() {
    let multiple = |join| {
        field("Related", move |f| {
            f.multiple = true;
            f.join = join;
            f.default = Some(FieldDefault::Fixed("Spec A\n\nSpec B".into()));
        })
    };
    let profile = profile(vec![
        ("related", multiple(None)),
        ("scope", multiple(Some(crate::profile::Join::Comma))),
        ("team", field("Team", |_| {})),
    ]);
    let fm = parsed("---\nrelated: [Plan, \"\", Budget]\nscope: Paris\nteam: [X, Y]\n---\n")
        .value
        .0;
    let out = resolved(&profile, &fm, &[]).unwrap();
    // A list gives its items, a scalar one value; a field without `multiple` joins (FMT-06).
    assert_eq!(texts(&out), ["Plan\nBudget", "Paris", "X, Y"]);
    assert_eq!(out.value[0].values, ["Plan", "Budget"]);
    assert_eq!(out.value[2].values, ["X, Y"]);
    // An explicit value and a default give one value per line, empty lines left out.
    let out = resolved(
        &profile,
        &FrontMatter::default(),
        &[("related", "A\r\n B \n")],
    );
    assert_eq!(texts(&out.unwrap()), ["A\nB", "Spec A, Spec B", ""]);
}

#[test]
fn tpl_41_an_explicit_value_of_several_values_sets_a_list() {
    let profile = profile(vec![("related", field("Related", |f| f.multiple = true))]);
    let mut fm = parsed("---\nrelated: [A, B]\n---\n").value.0;
    let values = |text: &str| vec![("related".to_string(), text.to_string())];
    assert!(!fm.apply_values(&profile, &values("A\nB")).unwrap());
    assert!(fm.apply_values(&profile, &values("A\nC\n")).unwrap());
    assert_eq!(fm.items("related"), ["A", "C"]);
    assert_eq!(fm.render(), "---\nrelated:\n  - A\n  - C\n---\n");
}

#[test]
fn tpl_41_several_values_of_a_reserved_key_stay_apart_or_are_refused() {
    let several = |name: &'static str| {
        (
            name,
            field(name, |f| {
                f.multiple = true;
                f.join = Some(crate::profile::Join::Comma);
            }),
        )
    };
    let profile = profile(vec![several("status"), several("date")]);
    let explicit = |key: &str| vec![(key.to_owned(), "Alpha\nBravo".to_owned())];
    let mut fm = FrontMatter::default();
    assert!(fm.apply_values(&profile, &explicit("status")).unwrap());
    // Written and read again, the two values are still two.
    let rendered = fm.render();
    assert_eq!(rendered, "---\nstatus: \"Alpha\\nBravo\"\n---\n");
    let again = parsed(&rendered).value.0;
    assert_eq!(again.items("status"), ["Alpha", "Bravo"]);
    let out = resolve_fields(&profile, &again, &[], false, "en").unwrap();
    assert_eq!(out.value[0].values, ["Alpha", "Bravo"]);
    assert!(!fm.apply_values(&profile, &explicit("status")).unwrap());
    let refused = fm.apply_values(&profile, &explicit("date")).unwrap_err();
    assert!(refused.to_string().contains("`date`"), "{refused}");
    assert_eq!(fm.date, None);
}

#[test]
fn tpl_41_a_single_value_source_refuses_multiple_values_only_when_used() {
    let release = field("Release", |f| {
        f.multiple = true;
        f.source = Some("version".into());
        f.default = Some(FieldDefault::Fixed("A\nB".into()));
    });
    let profile = profile(vec![("release", release)]);
    let mut fm = FrontMatter::default();
    let error = resolved(&profile, &fm, &[]).unwrap_err();
    assert_eq!(error.text().arg("key"), Some("version"));

    // A document value wins over an invalid default, as does a single explicit value.
    fm.version = Some("1,5".into());
    assert_eq!(texts(&resolved(&profile, &fm, &[]).unwrap()), ["1,5"]);
    let explicit = |value| resolved(&profile, &fm, &[("release", value)]);
    assert_eq!(texts(&explicit("2,0").unwrap()), ["2,0"]);
    assert_eq!(explicit("A\nB").unwrap_err().text(), error.text());
}

#[test]
fn set_rejects_structured_keys_and_bad_booleans() {
    let mut fm = FrontMatter::default();
    for (key, value) in [("history", "x"), ("formwork", "x"), ("toc", "maybe")] {
        assert!(
            matches!(fm.set(key, value), Err(Error::FrontMatter(_))),
            "{key}"
        );
    }
}

#[test]
fn text_joins_lists_with_the_separator() {
    let fm = parsed("---\nauthor: [A, B]\nteam: [X, Y]\nempty: \"\"\n---\n")
        .value
        .0;
    let mut profile = profile(vec![]);
    assert_eq!(fm.text("author", &profile).as_deref(), Some("A, B"));
    profile.options.author_separator = Some(" & ".into());
    assert_eq!(fm.text("team", &profile).as_deref(), Some("X & Y"));
    assert_eq!(fm.text("empty", &profile), None);
    assert_eq!(fm.text("absent", &profile), None);
}

#[test]
fn resolution_order_is_explicit_then_front_matter_then_default_then_empty() {
    let profile = profile(vec![
        ("title", field("t", |f| f.default = Some("Default".into()))),
        ("status", field("s", |f| f.default = Some("Draft".into()))),
        ("subtitle", field("u", |_| {})),
    ]);
    let fm = FrontMatter {
        title: Some("From front matter".into()),
        ..FrontMatter::default()
    };

    let out = resolved(&profile, &fm, &[]).unwrap();
    assert_eq!(texts(&out), ["From front matter", "Draft", ""]);

    let out = resolved(&profile, &fm, &[("title", "Explicit")]).unwrap();
    assert_eq!(texts(&out), ["Explicit", "Draft", ""]);
}

#[test]
fn source_reads_another_key_including_custom_ones() {
    let profile = profile(vec![
        ("customer", field("c", |f| f.source = Some("client".into()))),
        ("tags", field("g", |_| {})),
    ]);
    let fm = FrontMatter {
        custom: vec![
            ("client".into(), text("ACME")),
            ("tags".into(), Value::List(vec![text("a"), text("b")])),
        ],
        ..FrontMatter::default()
    };
    let out = resolved(&profile, &fm, &[]).unwrap();
    assert_eq!(texts(&out), ["ACME", "a, b"]);
}

#[test]
fn disabled_fields_are_skipped() {
    let profile = profile(vec![
        ("title", field("t", |f| f.disabled = true)),
        ("status", field("s", |_| {})),
    ]);
    let out = resolved(&profile, &FrontMatter::default(), &[]).unwrap();
    assert_eq!(out.value.len(), 1);
    assert_eq!(out.value[0].key, "status");
}

#[test]
fn missing_required_fields_are_listed() {
    let profile = profile(vec![
        ("title", field("t", |f| f.required = true)),
        ("status", field("s", |f| f.required = true)),
        ("subtitle", field("u", |f| f.required = true)),
    ]);
    let fm = FrontMatter {
        status: Some("Ok".into()),
        ..FrontMatter::default()
    };
    match resolved(&profile, &fm, &[]) {
        Err(Error::MissingFields(keys)) => assert_eq!(keys, ["title", "subtitle"]),
        other => panic!("expected MissingFields, got {other:?}"),
    }
    let allowed = resolve_fields(&profile, &fm, &[], true, "und").unwrap();
    assert_eq!(texts(&allowed), ["", "Ok", ""]);
}

#[test]
fn a_default_satisfies_a_required_field() {
    let profile = profile(vec![(
        "status",
        field("s", |f| {
            f.required = true;
            f.default = Some("Draft".into());
        }),
    )]);
    let out = resolved(&profile, &FrontMatter::default(), &[]).unwrap();
    assert_eq!(texts(&out), ["Draft"]);
}

#[test]
fn fmt_06_authors_are_joined_with_the_separator() {
    let mut profile = profile(vec![("author", field("a", |_| {}))]);
    let mut fm = FrontMatter {
        author: vec!["Jean".into(), "Marie".into()],
        ..FrontMatter::default()
    };
    assert_eq!(
        texts(&resolved(&profile, &fm, &[]).unwrap()),
        ["Jean, Marie"]
    );

    profile.options.author_separator = Some(" & ".into());
    assert_eq!(
        texts(&resolved(&profile, &fm, &[]).unwrap()),
        ["Jean & Marie"]
    );

    fm.formwork.author_separator = Some("; ".into());
    assert_eq!(
        texts(&resolved(&profile, &fm, &[]).unwrap()),
        ["Jean; Marie"]
    );
}

#[test]
fn wrd_11_set_list_and_remove() {
    let (mut fm, _) = parsed("---\nauthor: A\ntags: [x]\ntitle: T\n---\n").value;
    fm.set_list("author", vec!["A".into(), "B".into()]).unwrap();
    fm.set_list("tags", vec!["y".into(), "z".into()]).unwrap();
    fm.set_list("title", vec!["U".into(), "V".into()]).unwrap();
    assert!(fm.set_list("date", vec!["U".into(), "V".into()]).is_err());
    assert_eq!(fm.author, ["A", "B"]);
    assert_eq!(
        fm.custom[0],
        ("tags".to_string(), Value::List(vec![text("y"), text("z")]))
    );
    assert_eq!(fm.title.as_deref(), Some("U\nV"));
    fm.remove("title");
    fm.remove("tags");
    fm.remove("author");
    fm.remove("missing");
    assert_eq!(fm, FrontMatter::default());
}

fn date_default(date: crate::profile::DateDefault) -> FieldDefault {
    FieldDefault::Date { date }
}

#[test]
fn d8_defaults_fill_only_fields_the_document_leaves_empty() {
    use crate::profile::DateDefault::{Conversion, File};
    let mut dated = profile(vec![
        ("status", field("s", |f| f.default = Some("Draft".into()))),
        (
            "date",
            field("d", |f| f.default = Some(date_default(Conversion))),
        ),
        (
            "issued",
            field("i", |f| f.default = Some(date_default(File))),
        ),
        (
            "scanned",
            field("c", |f| f.default = Some(date_default(File))),
        ),
    ]);
    // Before settling, a date default stands for no value.
    let out = resolved(&dated, &FrontMatter::default(), &[]).unwrap();
    assert_eq!(texts(&out), ["Draft", "", "", ""]);

    let dates = DefaultDates {
        conversion: "2026-11-15".into(),
        file: Some("2026-11-02".into()),
    };
    settle_date_defaults(&mut dated, &dates);
    let out = resolved(&dated, &FrontMatter::default(), &[]).unwrap();
    assert_eq!(
        texts(&out),
        ["Draft", "2026-11-15", "2026-11-02", "2026-11-02"]
    );

    // The document's value wins over every kind of default, and an explicit one wins
    // over the document.
    let fm = parsed("---\nstatus: Final\ndate: 2026-01-05\nissued: 2026-02-01\n---\n")
        .value
        .0;
    let out = resolved(&dated, &fm, &[("issued", "2026-03-01")]).unwrap();
    assert_eq!(
        texts(&out),
        ["Final", "2026-01-05", "2026-03-01", "2026-11-02"]
    );

    // An unknown file date leaves the field without a default.
    let mut unknown = profile(vec![(
        "issued",
        field("i", |f| f.default = Some(date_default(File))),
    )]);
    settle_date_defaults(
        &mut unknown,
        &DefaultDates {
            conversion: "2026-11-15".into(),
            file: None,
        },
    );
    assert_eq!(unknown.fields["issued"].default, None);
}

#[test]
fn values_list_every_key_with_a_text() {
    let fm = parsed(
        "---\nclient: ACME\ntitle: T\nauthor: [A, B]\ntoc: true\nempty: \"\"\nnested: { a: 1 }\nteam: [X, Y]\nhistory:\n  - { version: \"1.0\", date: 2026-01-01 }\n---\n",
    )
    .value
    .0;
    assert_eq!(
        fm.values(),
        [
            ("title".to_string(), "T".to_string()),
            ("author".into(), "A, B".into()),
            ("client".into(), "ACME".into()),
            ("team".into(), "X, Y".into()),
        ]
    );
}
