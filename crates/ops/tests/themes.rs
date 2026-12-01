//! The theme part of installed profiles (V4-D12): theme profiles, adding, changing and
//! removing a theme, languages without a Word template, and what a conversion with them
//! does: the theme PDF without the CLI that compiles it, and the web page. Acme and Orbis
//! are made up.

mod common;

use std::path::PathBuf;

use common::{CORP, Home};
use formwork_ops::{
    ConvertRequest, Error, FamilyInfo, Format, Part, Parts, ProfileFilter, ProfileStore, Theme,
    add_theme_variant, add_variant, convert, export_theme, list_profiles, new_theme_profile,
    output_paths, read_bundle, remove_theme, set_theme,
};

/// The catalog key of an error.
fn key<T>(result: Result<T, Error>) -> &'static str {
    result.err().expect("an error").text().key()
}

/// A theme profile `acme` from the built-in `report`, in French and English.
fn acme(store: &ProfileStore) {
    let info = FamilyInfo {
        organization: Some("Acme".into()),
        kind: Some("Rapport".into()),
        lang: None,
    };
    let langs = ["fr-FR".to_owned(), "en".to_owned()];
    let report = Theme::from_base("report".parse().unwrap());
    new_theme_profile(store, "acme", "Rapport Acme", report, &info, &langs, false).unwrap();
}

/// A Markdown request for `input` to `to`, with no output yet written.
fn request(input: PathBuf, to: &[Format]) -> ConvertRequest {
    ConvertRequest {
        input,
        to: to.to_vec(),
        allow_missing: true,
        ..ConvertRequest::default()
    }
}

#[test]
fn a_theme_profile_has_no_word_template_and_lists_by_part() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    let family = store.load("acme").unwrap().family;
    assert_eq!(family.parts(), Parts::Theme);
    assert_eq!(family.variants.keys().collect::<Vec<_>>(), ["fr", "en"]);
    assert_eq!(family.default_lang, "fr");
    assert_eq!(family.theme.as_ref().unwrap().base_theme().id, "report");
    assert_eq!(family.organization.as_deref(), Some("Acme"));
    let fields: Vec<_> = family.variants["fr"].fields.keys().collect();
    assert_eq!(
        fields,
        ["title", "subtitle", "author", "date", "version", "status"]
    );
    assert!(matches!(
        new_theme_profile(
            &store,
            "acme",
            "Acme",
            Theme::default(),
            &FamilyInfo::default(),
            &[],
            false
        ),
        Err(Error::ProfileExists(_))
    ));

    let ids = |part| {
        let filter = ProfileFilter {
            part: Some(part),
            ..ProfileFilter::default()
        };
        let listed = list_profiles(&store, &filter).unwrap().value;
        listed.into_iter().map(|f| f.id).collect::<Vec<_>>()
    };
    assert_eq!(ids(Part::Theme), ["acme"]);
    assert_eq!(ids(Part::Word), [CORP, "default"]);
    // A whole family saved with a theme setting this Formwork does not know: SMP-04.
    let family = "format_version: 3\nid: acme\nname: Rapport Acme\ndefault_lang: fr\n\
                  theme: { base: report, sidebar: left }\nvariants:\n  fr: { fields: {} }\n";
    let mapping = formwork_ops::Mapping::from_yaml(family).unwrap();
    let saved = formwork_ops::save_mapping(&store, "acme", mapping, None).unwrap();
    let warnings: Vec<_> = saved.warnings.iter().map(|w| w.id).collect();
    assert_eq!(warnings, ["SMP-04"]);
    assert!(saved.value.theme.unwrap().unknown.contains_key("sidebar"));

    let out = home.work().join("acme.formwork-profiles");
    formwork_ops::export_profiles(&store, None, &out, false).unwrap();
    let entries = read_bundle(&store, &out).unwrap();
    let parts: Vec<_> = entries.iter().map(|e| (e.id.as_str(), e.parts)).collect();
    assert_eq!(parts[..2], [("acme", Parts::Theme), (CORP, Parts::Word)]);
}

#[test]
fn the_theme_part_is_added_changed_and_removed() {
    let home = Home::new();
    let store = home.store();
    assert_eq!(
        key(export_theme(&store, CORP, &home.work(), false)),
        "usage.no-theme"
    );

    let set = set_theme(&store, CORP, Some("memo".parse().unwrap()), None).unwrap();
    assert_eq!(set.value.parts(), Parts::Both);
    let look = Theme {
        accent: Some("#5E3A8C".to_owned().try_into().unwrap()),
        ..Theme::default()
    };
    let changed = set_theme(&store, CORP, None, Some(look)).unwrap().value;
    let theme = changed.theme.unwrap();
    assert_eq!(theme.base, None);
    assert_eq!(theme.accent.unwrap().as_str(), "#5E3A8C");
    let based = set_theme(&store, CORP, Some("spec".parse().unwrap()), None).unwrap();
    let theme = based.value.theme.unwrap();
    assert_eq!(theme.base_theme().id, "spec");
    assert!(
        theme.accent.is_some(),
        "a base change keeps the other settings"
    );

    // A language without a Word template needs the theme.
    let added = add_theme_variant(&store, CORP, "es", None).unwrap().value;
    let es = &added.variants["es"];
    assert_eq!(
        (&es.template, &es.body, &es.version_table),
        (&None, &None, &None)
    );
    assert_eq!(es.fields, added.variants["en"].fields);
    assert_eq!(
        key(remove_theme(&store, CORP)),
        "usage.theme-needs-templates"
    );
    assert_eq!(
        key(add_theme_variant(&store, CORP, "es", None)),
        "usage.variant-exists"
    );
    // A copy of that language has no Word template either.
    let copied = add_variant(&store, CORP, "pt", Some("es"), None)
        .unwrap()
        .value;
    assert_eq!(copied.variants["pt"].template, None);
    formwork_ops::remove_variant(&store, CORP, "pt").unwrap();
    formwork_ops::remove_variant(&store, CORP, "es").unwrap();

    // The starter files come with the theme engine.
    assert_eq!(
        key(export_theme(&store, CORP, &home.work(), false)),
        "unsupported.theme-engine"
    );
    let removed = remove_theme(&store, CORP).unwrap().value;
    assert_eq!(removed.parts(), Parts::Word);
    assert!(removed.variants.values().all(|v| v.theme.is_none()));
    assert_eq!(
        key(add_theme_variant(&store, CORP, "es", None)),
        "usage.no-theme"
    );
}

#[test]
fn a_conversion_follows_the_output_rules_and_writes_nothing_without_the_engine() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    let input = home.write(
        "rapport.md",
        "---\nprofile: acme\ntitle: Bilan\n---\nTexte.\n",
    );

    // No Word template: a PDF by default, from the theme; no DOCX. Without the CLI that
    // compiles it, the theme PDF fails and nothing is written.
    let paths = output_paths(&store, &request(input.clone(), &[])).unwrap();
    assert_eq!(paths, [home.work().join("rapport.pdf")]);
    assert_eq!(
        key(convert(&store, &request(input.clone(), &[]))),
        "pdf.failed"
    );
    assert!(!home.work().join("rapport.pdf").exists());
    assert_eq!(
        key(convert(&store, &request(input.clone(), &[Format::Docx]))),
        "usage.no-word-template"
    );
    let page = request(input.clone(), &[Format::Pdf, Format::Html]);
    assert_eq!(
        output_paths(&store, &page).unwrap(),
        [
            home.work().join("rapport.pdf"),
            home.work().join("rapport.html")
        ]
    );
    // The web page is written; the theme PDF fails beside it (D18).
    let partial = convert(&store, &page).unwrap().value;
    assert_eq!(partial.pdf_error.unwrap().text.key(), "pdf.failed");
    assert!(home.work().join("rapport.html").is_file());
    std::fs::remove_file(home.work().join("rapport.html")).unwrap();

    // A built-in theme, without a profile.
    let built_in = ConvertRequest {
        theme: Some("paper".parse().unwrap()),
        ..request(home.write("note.md", "Texte.\n"), &[Format::Html])
    };
    let with_profile = ConvertRequest {
        profile: Some("acme".into()),
        ..built_in.clone()
    };
    assert_eq!(
        key(convert(&store, &with_profile)),
        "usage.theme-and-profile"
    );

    // A Word profile has no web page, and a DOCX never gives one.
    let word = request(home.write("word.md", "Texte.\n"), &[Format::Html]);
    assert_eq!(key(convert(&store, &word)), "usage.no-theme");
    let docx = home.write("plain.docx", common::template());
    assert_eq!(
        key(convert(&store, &request(docx.clone(), &[Format::Html]))),
        "usage.theme-from-docx"
    );
    let themed_docx = ConvertRequest {
        theme: Some("paper".parse().unwrap()),
        ..request(docx, &[])
    };
    assert_eq!(key(convert(&store, &themed_docx)), "usage.theme-from-docx");

    let mut written: Vec<_> = std::fs::read_dir(home.work())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    written.sort();
    assert_eq!(written, ["note.md", "plain.docx", "rapport.md", "word.md"]);
}

#[test]
fn a_web_page_follows_the_output_rules() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    let input = home.write(
        "rapport.md",
        "---\nprofile: acme\ntitle: Bilan\n---\nTexte.\n",
    );
    let page = request(input.clone(), &[Format::Html]);
    let converted = convert(&store, &page).unwrap().value;
    let html = home.work().join("rapport.html");
    assert_eq!(converted.output, html);
    assert_eq!(converted.html.as_ref(), Some(&html));
    assert_eq!(
        (converted.profile.as_str(), converted.lang.as_str()),
        ("acme", "fr")
    );
    let text = std::fs::read_to_string(&html).unwrap();
    assert!(text.contains("<h1 class=\"title\">Bilan</h1>"), "{text}");
    assert!(text.contains("<html lang=\"fr\">"));

    // An existing page: refused before anything is written, replaced, or kept beside.
    assert!(matches!(
        convert(&store, &page),
        Err(Error::OutputExists(_))
    ));
    let keep_both = ConvertRequest {
        on_existing: formwork_ops::OnExisting::KeepBoth,
        ..page.clone()
    };
    let second = convert(&store, &keep_both).unwrap().value;
    assert_eq!(second.html, Some(home.work().join("rapport_2.html")));
    let force = ConvertRequest {
        force: true,
        output: Some(home.work().join("page.htm")),
        ..page.clone()
    };
    assert_eq!(
        convert(&store, &force).unwrap().value.output,
        home.work().join("page.htm")
    );

    // A built-in theme names the page after the input; the result names the theme.
    let built_in = ConvertRequest {
        theme: Some("paper".parse().unwrap()),
        ..request(home.write("note.md", "# Note\n\nTexte.\n"), &[Format::Html])
    };
    let converted = convert(&store, &built_in).unwrap().value;
    assert_eq!(converted.html, Some(home.work().join("note.html")));
    assert_eq!(
        (converted.profile.as_str(), converted.theme.as_deref()),
        ("", Some("paper"))
    );
    // Without the CLI that compiles it, the theme PDF fails beside the written page (D18).
    let both = request(
        home.write("both.md", "Texte.\n"),
        &[Format::Pdf, Format::Html],
    );
    let both = ConvertRequest {
        profile: Some("acme".into()),
        ..both
    };
    let partial = convert(&store, &both).unwrap().value;
    assert_eq!(partial.pdf_error.unwrap().text.key(), "pdf.failed");
    assert_eq!(partial.output, home.work().join("both.html"));
    assert!(home.work().join("both.html").is_file());
}
