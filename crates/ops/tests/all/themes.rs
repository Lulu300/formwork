//! The theme part of installed profiles (V4-D12): theme profiles, adding, changing and
//! removing a theme, languages without a Word template, and what a conversion with them
//! does: the theme PDF without the CLI that compiles it, and the web page. Acme and Orbis
//! are made up.

use crate::common;

use std::collections::BTreeMap;
use std::path::PathBuf;

use common::{CORP, Home};
use formwork_ops::{
    ConvertRequest, Error, FamilyInfo, Format, ImportOutcome, Mapping, Part, Parts, ProfileFilter,
    ProfileStore, THEME_RECORD, Theme, ThemeEdit, ThemeLook, ThemeSlot, add_theme_variant,
    add_variant, convert, export_profiles, export_theme, import_profiles, list_profiles,
    new_theme_profile, output_paths, read_bundle, read_theme, remove_theme, replace_template,
    save_mapping, set_theme, set_theme_file, set_typography_link,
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
    let made = new_theme_profile(
        store,
        "acme",
        "Rapport Acme",
        report.into(),
        &info,
        &langs,
        false,
    );
    assert!(made.unwrap().warnings.is_empty());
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
            Theme::default().into(),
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
    let entries = read_bundle(&store, &out).unwrap().value;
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
    let changed = set_theme(&store, CORP, None, Some(look.into()))
        .unwrap()
        .value;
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
        .value
        .family;
    assert_eq!(copied.variants["pt"].template, None);
    formwork_ops::remove_variant(&store, CORP, "pt").unwrap();
    formwork_ops::remove_variant(&store, CORP, "es").unwrap();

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

/// A small SVG logo.
const LOGO: &[u8] = b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"120\" height=\"40\"><rect width=\"120\" height=\"40\" fill=\"#5E3A8C\"/></svg>";

/// A one-pixel PNG.
const PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xCF, 0xC0, 0xF0,
    0x1F, 0x00, 0x05, 0x00, 0x01, 0xFF, 0x89, 0x99, 0x3D, 0x1D, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

#[test]
fn an_exported_theme_comes_back_with_its_files_and_they_count_in_the_hash() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    let before = store.load("acme").unwrap().hash().unwrap();
    let folder = home.work().join("look");
    let written = export_theme(&store, "acme", &folder, false).unwrap();
    assert_eq!(
        written,
        [
            folder.join(THEME_RECORD),
            folder.join("theme/custom.css"),
            folder.join("theme/custom.typ"),
            folder.join("texts/en.yaml"),
            folder.join("texts/fr.yaml"),
        ]
    );
    let starter = std::fs::read_to_string(folder.join("theme/custom.typ")).unwrap();
    assert!(starter.contains("profile acme") && starter.contains("#import \"theme.typ\": *"));
    // Exporting again needs force.
    assert!(matches!(
        export_theme(&store, "acme", &folder, false),
        Err(Error::OutputExists(_))
    ));

    // The record names a logo put beside it; the starters come back too.
    std::fs::write(folder.join("theme/logo.svg"), LOGO).unwrap();
    let record = std::fs::read_to_string(folder.join(THEME_RECORD)).unwrap();
    std::fs::write(
        folder.join(THEME_RECORD),
        format!("{record}logo: theme/logo.svg\n"),
    )
    .unwrap();
    let look = read_theme(&folder.join(THEME_RECORD)).unwrap();
    let names: Vec<_> = look.files.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        ["theme/custom.css", "theme/custom.typ", "theme/logo.svg"]
    );
    let saved = set_theme(&store, "acme", None, Some(look)).unwrap();
    assert!(saved.warnings.is_empty(), "{:?}", saved.warnings);
    let package = store.load("acme").unwrap();
    assert_eq!(package.theme_files["theme/logo.svg"], LOGO);
    let with_logo = package.hash().unwrap();
    assert_ne!(with_logo, before, "a logo changes the hash");

    // A new logo under another name replaces the old file; files no setting names stay.
    std::fs::write(folder.join("theme/brand.png"), PNG).unwrap();
    std::fs::write(folder.join("theme/extra.svg"), LOGO).unwrap();
    let record = std::fs::read_to_string(folder.join(THEME_RECORD))
        .unwrap()
        .replace("theme/logo.svg", "theme/brand.png");
    std::fs::write(folder.join(THEME_RECORD), record).unwrap();
    set_theme(
        &store,
        "acme",
        None,
        Some(read_theme(&folder.join(THEME_RECORD)).unwrap()),
    )
    .unwrap();
    let package = store.load("acme").unwrap();
    let names: Vec<_> = package.theme_files.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        ["theme/brand.png", "theme/custom.css", "theme/custom.typ"]
    );
    assert_ne!(package.hash().unwrap(), with_logo);
    // The record without its files keeps the installed ones.
    let kept = set_theme(&store, "acme", Some("memo".parse().unwrap()), None).unwrap();
    assert!(kept.warnings.is_empty());
    assert_eq!(store.load("acme").unwrap().theme_files.len(), 3);
}

#[test]
fn smp_16_a_named_file_that_is_missing_warns_and_one_outside_the_folder_is_refused() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    let folder = home.work().join("look");
    std::fs::create_dir_all(&folder).unwrap();
    let record = folder.join(THEME_RECORD);
    std::fs::write(&record, "base: report\nlogo: theme/logo.svg\n").unwrap();
    let saved = set_theme(&store, "acme", None, Some(read_theme(&record).unwrap())).unwrap();
    let keys: Vec<_> = saved.warnings.iter().map(|w| w.text.key()).collect();
    assert_eq!(keys, ["SMP-16.missing"]);
    // Loading the package says it again.
    let keys: Vec<_> = store
        .load("acme")
        .unwrap()
        .warnings
        .iter()
        .map(|w| w.id)
        .collect();
    assert_eq!(keys, ["SMP-16"]);

    #[cfg(unix)]
    {
        let outside = home.work().join("secret.svg");
        std::fs::write(&outside, LOGO).unwrap();
        std::fs::create_dir_all(folder.join("theme")).unwrap();
        std::os::unix::fs::symlink(&outside, folder.join("theme/logo.svg")).unwrap();
        assert_eq!(key(read_theme(&record)), "usage.theme-file-outside");
    }
}

#[test]
fn a_theme_file_is_set_and_removed_one_by_one() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    let png = home.write("brand.png", PNG);
    let saved = set_theme_file(&store, "acme", ThemeSlot::Logo, Some(&png)).unwrap();
    let theme = saved.value.theme.unwrap();
    assert_eq!(theme.logo.unwrap().as_str(), "theme/logo.png");
    let css = home.write("extra.css", ".fw-title { color: red; }");
    let saved = set_theme_file(&store, "acme", ThemeSlot::Css, Some(&css)).unwrap();
    let custom = saved.value.theme.unwrap().custom.unwrap();
    assert_eq!(custom.css.unwrap().as_str(), "theme/custom.css");
    let names: Vec<String> = store
        .load("acme")
        .unwrap()
        .theme_files
        .into_keys()
        .collect();
    assert_eq!(names, ["theme/custom.css", "theme/logo.png"]);

    // Not a picture: refused, nothing changes.
    let text = home.write("logo.txt", "not a picture");
    assert_eq!(
        key(set_theme_file(&store, "acme", ThemeSlot::Logo, Some(&text))),
        "usage.theme-logo"
    );
    let removed = set_theme_file(&store, "acme", ThemeSlot::Logo, None).unwrap();
    assert_eq!(removed.value.theme.unwrap().logo, None);
    let removed = set_theme_file(&store, "acme", ThemeSlot::Css, None).unwrap();
    assert_eq!(removed.value.theme.unwrap().custom, None);
    assert!(store.load("acme").unwrap().theme_files.is_empty());
    assert_eq!(
        key(set_theme_file(&store, CORP, ThemeSlot::Logo, Some(&png))),
        "usage.no-theme"
    );
}

#[test]
fn n8_one_rule_makes_the_theme_of_a_new_or_an_edited_profile() {
    let installed = Theme {
        accent: Some("#5E3A8C".to_owned().try_into().unwrap()),
        ..Theme::from_base("report".parse().unwrap())
    };
    let base = || ThemeEdit::Set {
        base: Some("memo".parse().unwrap()),
        look: None,
    };
    // A base alone keeps the installed settings, or starts empty for a new profile.
    let edited = base().into_theme(Some(&installed)).unwrap().theme;
    assert_eq!(
        (edited.base_theme().id, edited.accent),
        ("memo", installed.accent.clone())
    );
    let created = base().into_theme(None).unwrap().theme;
    assert_eq!(created, Theme::from_base("memo".parse().unwrap()));
    // A record replaces the installed one; its base loses to an explicit one.
    let look = ThemeEdit::Set {
        base: Some("spec".parse().unwrap()),
        look: Some(Box::new(ThemeLook::from(installed.clone()))),
    };
    assert_eq!(look.into_theme(None).unwrap().theme.base_theme().id, "spec");
    assert_eq!(ThemeEdit::Remove.into_theme(Some(&installed)), None);

    // SMP-04 at creation, as at an edit.
    let home = Home::new();
    let store = home.store();
    let record = formwork_ops::theme_from_yaml("base: report\nsidebar: left\n").unwrap();
    let made = new_theme_profile(
        &store,
        "orbis",
        "Orbis",
        record.into(),
        &FamilyInfo::default(),
        &[],
        false,
    )
    .unwrap();
    let keys: Vec<_> = made.warnings.iter().map(|w| w.id).collect();
    assert_eq!(keys, ["SMP-04"]);
}

#[test]
fn a_language_with_the_theme_only_gets_its_first_word_template() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    let template = home.write("acme-fr.docx", common::docx_of(&["{{title}}", "{{body}}"]));
    let replaced = replace_template(&store, "acme", Some("fr"), &template, false).unwrap();
    let family = store.load("acme").unwrap().family;
    let fr = &family.variants["fr"];
    assert_eq!(fr.template.as_deref(), Some("templates/fr.docx"));
    assert!(fr.body.is_some());
    // The theme stays; English still has the theme only, so the profile stays format 3.
    assert_eq!(family.parts(), Parts::Both);
    assert_eq!(family.format_version(), 3);
    // Fields without a place in the template are disabled, with a warning each.
    let disabled: Vec<_> = fr
        .fields
        .iter()
        .filter(|(_, field)| field.disabled)
        .map(|(key, _)| key.as_str())
        .collect();
    let warned = replaced
        .warnings
        .iter()
        .filter(|w| w.text.key() == "TPL-20.no-place")
        .count();
    assert_eq!(warned, disabled.len());
    assert!(!disabled.is_empty());
    for found in &replaced.value.report.found {
        assert!(!fr.fields[&found.key].disabled);
    }
    // The language now makes a Word document.
    let input = home.write(
        "rapport.md",
        "---\nprofile: acme\nlang: fr\ntitle: Bilan\n---\nTexte.\n",
    );
    let converted = convert(&store, &request(input, &[Format::Docx])).unwrap();
    assert!(converted.value.output.is_file());
}

#[test]
fn theme_previews_are_never_stored_and_word_previews_leave_their_cache_alone() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    // Without the CLI that compiles it, nothing is rendered nor stored.
    let error = formwork_ops::render_theme_preview(&store, home.root(), "acme", None, None);
    assert_eq!(key(error), "pdf.failed");
    assert!(store.load("acme").unwrap().previews.is_empty());
    assert_eq!(
        key(formwork_ops::render_theme_preview(
            &store,
            home.root(),
            CORP,
            None,
            None
        )),
        "usage.no-theme"
    );
    // A theme preview in the cache stays when the Word previews of the profile are shown.
    let cached = home
        .root()
        .join("cache/previews/acme/theme/fr/0123456789abcdef");
    std::fs::create_dir_all(&cached).unwrap();
    std::fs::write(cached.join("1.png"), PNG).unwrap();
    formwork_ops::preview_files(&store, home.root(), "acme", None).unwrap();
    assert!(cached.join("1.png").is_file());
}

#[test]
fn theme_files_that_cannot_serve_or_do_not_fit_are_refused_when_set() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    let before = store.load("acme").unwrap();
    let folder = home.work().join("look");
    let record = home.write(
        "look/theme.yaml",
        "base: report\nlogo: theme/logo.svg\ncustom: { typst: theme/custom.typ }\n",
    );
    // A logo that is not a picture (N3), a custom Typst that is not UTF-8 (F4).
    home.write("look/theme/logo.svg", "not a picture");
    assert_eq!(
        key(set_theme(
            &store,
            "acme",
            None,
            Some(read_theme(&record).unwrap())
        )),
        "usage.theme-logo"
    );
    home.write("look/theme/logo.svg", LOGO);
    home.write("look/theme/custom.typ", b"// caf\xe9\n");
    assert_eq!(
        key(set_theme(
            &store,
            "acme",
            None,
            Some(read_theme(&record).unwrap())
        )),
        "usage.theme-not-utf8"
    );
    // Files past the bound of a package (F2): refused unread, or once together.
    let huge = std::fs::File::create(folder.join("theme/custom.typ")).unwrap();
    huge.set_len(formwork_core::family::MAX_UNKNOWN_BYTES + 1)
        .unwrap();
    assert_eq!(key(read_theme(&record)), "usage.theme-files-too-large");
    let half = vec![b'a'; (formwork_core::family::MAX_UNKNOWN_BYTES / 2 + 1) as usize];
    let css = home.write("half.css", &half);
    let typ = home.write("half.typ", &half);
    set_theme_file(&store, "acme", ThemeSlot::Css, Some(&css)).unwrap();
    assert_eq!(
        key(set_theme_file(&store, "acme", ThemeSlot::Typst, Some(&typ))),
        "usage.theme-files-too-large"
    );
    set_theme_file(&store, "acme", ThemeSlot::Css, None).unwrap();
    assert_eq!(store.load("acme").unwrap().theme_files, before.theme_files);
}

#[test]
fn f3_a_dry_run_lists_the_fields_a_first_template_disables() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    let template = home.write("acme-fr.docx", common::docx_of(&["{{title}}", "{{body}}"]));
    let dry = replace_template(&store, "acme", Some("fr"), &template, true).unwrap();
    assert!(!dry.value.report.disabled.is_empty());
    assert!(!dry.value.report.disabled.contains(&"title".to_owned()));
    assert_eq!(
        store.load("acme").unwrap().family.variants["fr"].template,
        None
    );
    let real = replace_template(&store, "acme", Some("fr"), &template, false).unwrap();
    assert_eq!(real.value.report.disabled, dry.value.report.disabled);

    // A placed field takes the format the template's place shows, as `profile new` (N11).
    let dated = home.write(
        "acme-en.docx",
        common::docx_of(&["Le JJ/MM/AAAA", "{{body}}"]),
    );
    let proposal = formwork_ops::inspect_template(&dated).unwrap().value;
    let (key, proposed) = proposal
        .fields
        .iter()
        .find(|(_, field)| field.format.is_some())
        .expect("a dated place");
    let mut family = store.load("acme").unwrap().family;
    let mut en = family.profile("en").unwrap();
    en.fields.insert(key.clone(), Default::default());
    family.set_profile("en", en);
    let mapping = formwork_ops::Mapping::Family(family);
    formwork_ops::save_mapping(&store, "acme", mapping, None).unwrap();
    replace_template(&store, "acme", Some("en"), &dated, false).unwrap();
    let en = &store.load("acme").unwrap().family.variants["en"];
    assert_eq!(en.fields[key].format, proposed.format);
}

#[test]
fn n10_a_custom_theme_is_flagged_before_and_after_an_import() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    let css = home.write("extra.css", ".fw-title { color: red; }");
    set_theme_file(&store, "acme", ThemeSlot::Css, Some(&css)).unwrap();
    let out = home.work().join("acme.formwork-profile");
    formwork_ops::export_profile(&store, "acme", &out, false).unwrap();
    let other = Home::new();
    let entries = read_bundle(&other.store(), &out).unwrap().value;
    assert!(entries[0].custom_theme);
    let imported = formwork_ops::import_profiles(&other.store(), &out, &Default::default())
        .unwrap()
        .value;
    assert!(imported[0].custom_theme);
}

#[test]
fn n7_theme_previews_of_a_removed_language_or_theme_go() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    let cache = home.root().join("cache/previews/acme/theme");
    for lang in ["fr", "en", "de"] {
        std::fs::create_dir_all(cache.join(lang).join("key")).unwrap();
    }
    formwork_ops::preview_files(&store, home.root(), "acme", None).unwrap();
    assert!(cache.join("fr").is_dir() && cache.join("en").is_dir());
    assert!(!cache.join("de").exists(), "no such language");
    set_theme(&store, CORP, Some("memo".parse().unwrap()), None).unwrap();
    let corp = home
        .root()
        .join("cache/previews")
        .join(CORP)
        .join("theme/en");
    std::fs::create_dir_all(&corp).unwrap();
    remove_theme(&store, CORP).unwrap();
    formwork_ops::preview_files(&store, home.root(), CORP, None).unwrap();
    assert!(!corp.exists(), "no theme part");
}

/// A theme profile's form lists its fields, which have no target, and their values reach
/// the web page (WP-56 §1); a Word profile's form keeps only the fields with a target.
#[test]
fn a_theme_profile_form_lists_its_fields_and_their_values_reach_the_page() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    let input = home.write("rapport.md", "---\nprofile: acme\n---\nTexte.\n");
    let form = formwork_ops::form(&store, &input, None, None).unwrap();
    let keys: Vec<_> = form
        .fields
        .iter()
        .map(|f| (f.key.as_str(), f.word))
        .collect();
    assert_eq!(
        keys,
        [
            ("title", false),
            ("subtitle", false),
            ("author", false),
            ("date", false),
            ("version", false),
            ("status", false)
        ]
    );
    let page = ConvertRequest {
        values: [("title".to_owned(), "Bilan Orbis".to_owned())].into(),
        write_back: false,
        ..request(input, &[Format::Html])
    };
    let converted = convert(&store, &page).unwrap().value;
    let html = std::fs::read_to_string(converted.html.unwrap()).unwrap();
    assert!(
        html.contains("<h1 class=\"title\">Bilan Orbis</h1>"),
        "{html:.400}"
    );

    let word = home.write("note.md", "---\nprofile: corp\n---\nBody\n");
    let form = formwork_ops::form(&store, &word, None, None).unwrap();
    assert!(form.fields.iter().all(|field| field.word));
}

/// Saves the settings `yaml` over the French variant of `acme`.
fn save_fr(store: &ProfileStore, yaml: &str) {
    let mapping = Mapping::from_yaml(yaml).unwrap();
    let saved = save_mapping(store, "acme", mapping, Some("fr")).unwrap();
    // The word key of a later Formwork is kept, with SMP-04 as its only warning.
    let ids: Vec<_> = saved.warnings.iter().map(|w| w.id).collect();
    assert!(ids.iter().all(|id| *id == "SMP-04"), "{:?}", saved.warnings);
}

/// Every 4.2 key in the French override of `acme`, and the PDF choice of English.
const TEXTS: &str = "theme:
  header: \"{title} (fr)\"
  footer: Page {page}
  notice: A notice
  cover_note: A cover note
  closing: \"\"
  words:
    contents: Sommaire
    other-word: kept
  typography:
    quotes: french
  pdf: default
";

#[test]
fn theme_texts_save_export_and_come_back_from_the_folder() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    save_fr(&store, TEXTS);
    let before = store.load("acme").unwrap();
    let own = before.family.variants["fr"].theme.clone().unwrap();
    assert_eq!(own.notice.as_deref(), Some("A notice"));
    assert_eq!(own.closing.as_deref(), Some(""));
    assert_eq!(own.words["contents"], "Sommaire");
    assert!(own.typography.is_some());

    let folder = home.work().join("look");
    export_theme(&store, "acme", &folder, false).unwrap();
    let fr = std::fs::read_to_string(folder.join("texts/fr.yaml")).unwrap();
    assert!(
        fr.contains("notice: A notice") && fr.contains("contents: Sommaire"),
        "{fr}"
    );
    assert!(!fr.contains("pdf"), "{fr}");
    // The 26 words: the changed one as a value, the 24 others commented with their word.
    assert!(
        fr.contains("  # note: Remarque") && fr.contains("  # of: sur"),
        "{fr}"
    );
    assert_eq!(fr.matches("\n  # ").count(), 25, "{fr}");
    // English inherits the family texts as comments, and lists its words under a comment.
    let en = std::fs::read_to_string(folder.join("texts/en.yaml")).unwrap();
    assert!(en.contains("# words:\n#   note: Note\n"), "{en}");

    // Reading the folder back leaves the profile as it was, the PDF choice included.
    let look = read_theme(&folder.join(THEME_RECORD)).unwrap();
    assert_eq!(look.texts.keys().collect::<Vec<_>>(), ["en", "fr"]);
    set_theme(&store, "acme", None, Some(look)).unwrap();
    assert_eq!(
        store.load("acme").unwrap().family.variants,
        before.family.variants
    );

    // An edited file replaces its language's texts and words, and keeps its PDF choice.
    std::fs::write(folder.join("texts/fr.yaml"), "words:\n  of: de\n").unwrap();
    let look = read_theme(&folder.join(THEME_RECORD)).unwrap();
    set_theme(&store, "acme", None, Some(look)).unwrap();
    let own = store.load("acme").unwrap().family.variants["fr"]
        .theme
        .clone()
        .unwrap();
    assert_eq!(
        own.words.iter().collect::<Vec<_>>(),
        [(&"of".to_owned(), &"de".to_owned())]
    );
    assert_eq!((own.header, own.typography), (None, None));
    assert_eq!(own.pdf, Some(formwork_core::theme::ThemePdf::Default));
}

#[test]
fn a_look_without_texts_leaves_the_languages_and_one_for_an_unknown_language_changes_nothing() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    save_fr(&store, TEXTS);
    let before = store.load("acme").unwrap();
    let folder = home.work().join("look");
    export_theme(&store, "acme", &folder, false).unwrap();

    // A 4.1 folder has no texts/: the overrides stay.
    std::fs::remove_dir_all(folder.join("texts")).unwrap();
    let look = read_theme(&folder.join(THEME_RECORD)).unwrap();
    assert!(look.texts.is_empty());
    set_theme(&store, "acme", None, Some(look)).unwrap();
    assert_eq!(
        store.load("acme").unwrap().family.variants,
        before.family.variants
    );

    // A file for a language the profile lacks is refused, and the other file is not applied.
    std::fs::create_dir(folder.join("texts")).unwrap();
    std::fs::write(folder.join("texts/fr.yaml"), "header: Changed\n").unwrap();
    std::fs::write(folder.join("texts/de.yaml"), "header: Kopf\n").unwrap();
    let look = read_theme(&folder.join(THEME_RECORD)).unwrap();
    let refused = set_theme(&store, "acme", None, Some(look));
    let error = refused.expect_err("an error");
    assert_eq!(error.text().key(), "usage.theme-texts-lang");
    assert_eq!(error.text().arg("lang"), Some("de"));
    assert_eq!(
        store.load("acme").unwrap().family.variants,
        before.family.variants
    );
}

#[test]
fn typography_null_relinks_and_link_and_unlink_copy_and_drop_the_typography() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    save_fr(&store, TEXTS);
    save_fr(&store, "theme:\n  header: Kept\n  typography: null\n");
    let own = store.load("acme").unwrap().family.variants["fr"]
        .theme
        .clone()
        .unwrap();
    assert_eq!(
        (own.header.as_deref(), own.typography.is_none()),
        (Some("Kept"), true)
    );

    // Unlink copies the variant's typography; a second unlink keeps the copy.
    save_fr(&store, "typography:\n  quotes: german\n");
    set_typography_link(&store, "acme", Some("fr"), true).unwrap();
    let family = store.load("acme").unwrap().family;
    let copied = family.variants["fr"].theme.clone().unwrap().typography;
    assert_eq!(copied, Some(family.variants["fr"].typography.clone()));
    save_fr(&store, "typography:\n  quotes: french\n");
    set_typography_link(&store, "acme", Some("fr"), true).unwrap();
    let family = store.load("acme").unwrap().family;
    assert_eq!(
        family.variants["fr"].theme.as_ref().unwrap().typography,
        copied
    );

    // Link drops it, and an override that held nothing else goes with it.
    set_typography_link(&store, "acme", Some("fr"), false).unwrap();
    let own = store.load("acme").unwrap().family.variants["fr"]
        .theme
        .clone()
        .unwrap();
    assert!(own.typography.is_none() && own.header.as_deref() == Some("Kept"));
    set_typography_link(&store, "acme", Some("en"), true).unwrap();
    set_typography_link(&store, "acme", Some("en"), false).unwrap();
    assert!(
        store.load("acme").unwrap().family.variants["en"]
            .theme
            .is_none()
    );
    assert!(matches!(
        set_typography_link(&store, "acme", Some("de"), true),
        Err(Error::Profile(_))
    ));
    store.remove("acme").unwrap();
    assert!(matches!(
        set_typography_link(&store, "acme", None, true),
        Err(Error::ProfileNotFound(_))
    ));
}

#[test]
fn a_bundle_keeps_every_theme_text_word_and_typography() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    save_fr(&store, TEXTS);
    let bundle = home.work().join("team.formwork-profiles");
    export_profiles(&store, Some(&["acme".to_owned()]), &bundle, false).unwrap();

    let fresh = Home::new();
    let imported = import_profiles(&fresh.store(), &bundle, &BTreeMap::new()).unwrap();
    assert_eq!(imported.value[0].outcome, ImportOutcome::Added);
    let theirs = fresh.store().load("acme").unwrap();
    let ours = store.load("acme").unwrap();
    assert_eq!(theirs.family.variants, ours.family.variants);
    assert_eq!(theirs.hash().unwrap(), ours.hash().unwrap());
}

#[test]
fn a_copied_language_follows_the_family_texts_and_words() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    save_fr(&store, TEXTS);
    add_theme_variant(&store, "acme", "de", Some("fr")).unwrap();
    let own = store.load("acme").unwrap().family.variants["de"]
        .theme
        .clone()
        .unwrap();
    // No text or word of French; the typography and the PDF choice are copied.
    assert_eq!(
        (
            own.header,
            own.footer,
            own.notice,
            own.cover_note,
            own.closing
        ),
        (None, None, None, None, None)
    );
    assert!(own.words.is_empty());
    assert!(own.typography.is_some());
    assert_eq!(own.pdf, Some(formwork_core::theme::ThemePdf::Default));
}

#[test]
fn smp_19_is_one_warning_for_a_pdf_and_a_web_page() {
    let home = Home::new();
    let store = home.store();
    acme(&store);
    add_theme_variant(&store, "acme", "pl", None).unwrap();
    let input = home.write(
        "pl.md",
        "---\nprofile: acme\nlang: pl\n---\n# Tytul\n\n> [!NOTE]\n> Tekst.[^1]\n\n[^1]: Przypis.\n",
    );
    let both = request(input, &[Format::Pdf, Format::Html]);
    let warnings = convert(&store, &both).unwrap().warnings;
    let smp_19: Vec<_> = warnings.iter().filter(|w| w.id == "SMP-19").collect();
    assert_eq!(smp_19.len(), 1, "{warnings:?}");
    // The PDF's footer shows "Page" and "of"; only the page shows the alert as well.
    let message = &smp_19[0].message;
    assert!(
        message.contains("Note") && message.contains("Page"),
        "{message}"
    );
}

/// A DOCX, a PDF and a web page parse the document once: each output and each warning is
/// the one its format alone gives, and the English words of the PDF and the page are one
/// SMP-19.
#[test]
fn a_multi_format_conversion_gives_what_each_format_gives_alone() {
    let home = Home::new();
    let store = home.store();
    set_theme(&store, CORP, Some("report".parse().unwrap()), None).unwrap();
    add_variant(&store, CORP, "pl", None, None).unwrap();
    let input = home.write(
        "pl.md",
        "---\nprofile: corp\nlang: pl\n---\n# Tytul\n\nTekst $x^2$.\n\n> [!NOTE]\n> Tekst.[^1]\n\n[^1]: Przypis.\n\n<!-- uwaga -->\n",
    );
    let into = |folder: &str, to: &[Format], name: &str| ConvertRequest {
        output: Some(home.work().join(folder).join(name)),
        pdf_engine: Some(formwork_ops::PdfEngine::Theme),
        ..request(input.clone(), to)
    };
    let three = [Format::Docx, Format::Pdf, Format::Html];
    let all = convert(&store, &into("all", &three, "pl.docx")).unwrap();
    let docx = convert(&store, &into("docx", &[Format::Docx], "pl.docx")).unwrap();
    let html = convert(&store, &into("html", &[Format::Html], "pl.html")).unwrap();

    // Without the CLI the PDF fails beside the written outputs (D18).
    assert!(all.value.pdf_error.is_some());
    assert_eq!(
        common::docx_text(&all.value.output),
        common::docx_text(&docx.value.output)
    );
    let page = |converted: &formwork_ops::Converted| {
        std::fs::read_to_string(converted.html.as_ref().unwrap()).unwrap()
    };
    assert_eq!(page(&all.value), page(&html.value));
    let warnings = &all.warnings;
    for alone in docx.warnings.iter().chain(&html.warnings) {
        assert!(
            alone.id == "SMP-19" || warnings.contains(alone),
            "{alone:?} missing from {warnings:?}"
        );
    }
    let smp_19: Vec<_> = warnings.iter().filter(|w| w.id == "SMP-19").collect();
    assert_eq!(smp_19.len(), 1, "{warnings:?}");
    let message = &smp_19[0].message;
    assert!(
        message.contains("Note") && message.contains("Page"),
        "{message}"
    );
    let unique: std::collections::BTreeSet<_> = warnings.iter().map(|w| &w.message).collect();
    assert_eq!(unique.len(), warnings.len(), "{warnings:?}");
}

/// A document output that fails stops the theme PDF compiling beside it: the error comes
/// at once and the helper is killed.
#[cfg(unix)]
#[test]
fn a_failed_document_stops_the_theme_pdf_compiling_beside_it() {
    use std::os::unix::fs::PermissionsExt;
    use std::time::{Duration, Instant};

    let home = Home::new();
    let store = home.store();
    set_theme(&store, CORP, Some("report".parse().unwrap()), None).unwrap();
    let started = home.root().join("helper.pid");
    let cli = home.root().join("formwork");
    let helper = format!(
        "#!/bin/sh\necho $$ > '{}'\nexec sleep 60\n",
        started.display()
    );
    std::fs::write(&cli, helper).unwrap();
    std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();
    let input = home.write("plan.md", "---\nprofile: corp\ntitle: Plan\n---\nText.\n");
    // The DOCX cannot be written over a folder.
    let output = home.work().join("plan.docx");
    std::fs::create_dir_all(&output).unwrap();
    let both = ConvertRequest {
        output: Some(output),
        pdf_engine: Some(formwork_ops::PdfEngine::Theme),
        force: true,
        diagram_cli: Some(cli),
        ..request(input, &[Format::Docx, Format::Pdf])
    };

    let begun = Instant::now();
    assert!(convert(&store, &both).is_err());
    assert!(begun.elapsed() < Duration::from_secs(10));
    let pid = std::fs::read_to_string(&started).unwrap_or_default();
    while !pid.trim().is_empty() && running(pid.trim()) {
        assert!(
            begun.elapsed() < Duration::from_secs(10),
            "the helper was not killed"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Whether the process `pid` still runs.
#[cfg(unix)]
fn running(pid: &str) -> bool {
    std::process::Command::new("kill")
        .args(["-0", pid])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// The gallery's tiles of every theme go through one run of the helper, which gets one job
/// per theme and draws each tile at the width asked; no store is involved.
#[cfg(unix)]
#[test]
fn the_gallery_tiles_of_all_themes_are_drawn_by_one_helper_run() {
    use std::os::unix::fs::PermissionsExt;

    let home = Home::new();
    let runs = home.root().join("runs");
    let request = home.root().join("request.json");
    let cli = home.root().join("formwork");
    let page = home.root().join("page.png");
    std::fs::write(&page, PNG).unwrap();
    let themes: Vec<formwork_ops::ThemeId> = formwork_ops::BUILT_IN_THEMES
        .iter()
        .map(|theme| theme.id.parse().unwrap())
        .collect();
    // A helper that counts its runs, keeps its request, and answers each job in turn.
    let mut script = format!(
        "#!/bin/sh\nrequest=$(cat)\nprintf '%s' \"$request\" > '{}'\n\
         folder=$(printf '%s' \"$request\" | sed -n 's/.*\"folder\":\"\\([^\"]*\\)\".*/\\1/p')\n\
         echo run >> '{}'\n\
         echo '{{\"protocol\":{},\"version\":\"{}\"}}'\n",
        request.display(),
        runs.display(),
        formwork_ops::theme_pdf::PROTOCOL,
        env!("CARGO_PKG_VERSION"),
    );
    for n in 0..themes.len() {
        script.push_str(&format!(
            "cp '{}' \"$folder/made-{n}-0\"\necho '{{\"rendered\":{{\"files\":1,\"pages\":1,\"missing_fonts\":[]}}}}'\n",
            page.display()
        ));
    }
    std::fs::write(&cli, script).unwrap();
    std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();

    let tiles = formwork_ops::theme_pdf::render_gallery_tiles(
        &themes,
        "en",
        280,
        Some(&cli),
        &formwork_ops::Cancel::default(),
    );
    assert_eq!(tiles.len(), themes.len());
    assert!(tiles.iter().all(|tile| tile.as_deref().ok() == Some(PNG)));
    assert_eq!(std::fs::read_to_string(&runs).unwrap(), "run\n");
    // One job per theme, each page drawn once at a width of 280 px (about 34 ppi per cm).
    let request: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&request).unwrap()).unwrap();
    let jobs = request["jobs"].as_array().unwrap();
    assert_eq!(jobs.len(), themes.len());
    let ppi = jobs[0]["render"]["png"]["ppi"].as_f64().unwrap();
    assert!((ppi - 280.0 / (210.0 / 25.4)).abs() < 0.01, "{ppi}");
    assert_eq!(jobs[0]["render"]["png"]["pages"], 1);
}

/// Runs `render` while a fake helper that tells its pid and then waits is the CLI, cancels
#[cfg(unix)]
#[test]
fn a_theme_preview_rendered_before_shows_again_from_the_zip_directories_alone() {
    use std::os::unix::fs::PermissionsExt;

    let home = Home::new();
    let store = home.store();
    acme(&store);
    let mut package = store.load("acme").unwrap();
    package.theme_files.insert(
        "theme/logo.svg".into(),
        b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>".repeat(9),
    );
    package
        .unknown_files
        .insert("notes.txt".into(), b"kept as it is".repeat(9));
    store.save(&package).unwrap();
    // A helper that counts its runs and draws one page, a copy of `page`, into the
    // exchange folder its request names.
    let runs = home.root().join("runs");
    let cli = home.root().join("formwork");
    let page = home.root().join("page.png");
    std::fs::write(&page, PNG).unwrap();
    let script = format!(
        "#!/bin/sh\nfolder=$(sed -n 's/.*\"folder\":\"\\([^\"]*\\)\".*/\\1/p')\n\
         echo run >> '{}'\ncp '{}' \"$folder/made-0-0\"\n\
         echo '{{\"protocol\":{},\"version\":\"{}\"}}'\n\
         echo '{{\"rendered\":{{\"files\":1,\"pages\":1,\"missing_fonts\":[]}}}}'\n",
        runs.display(),
        page.display(),
        formwork_ops::theme_pdf::PROTOCOL,
        env!("CARGO_PKG_VERSION"),
    );
    std::fs::write(&cli, script).unwrap();
    std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();
    let render = || {
        let cancel = formwork_ops::Cancel::default();
        formwork_ops::render_theme_pages(&store, home.root(), "acme", None, Some(&cli), 1, &cancel)
            .unwrap()
    };
    let first = render();
    assert_eq!(first.value.files.len(), 1);
    // Damaged where only a whole read looks: a load fails, the render made before shows.
    let file = store.dir().unwrap().join("acme.formwork-profile");
    for entry in ["theme/logo.svg", "notes.txt"] {
        crate::previews::damage(&file, entry);
    }
    assert!(store.load("acme").is_err());
    assert_eq!(render(), first);
    assert_eq!(std::fs::read_to_string(&runs).unwrap(), "run\n");
}

/// it once the helper started, and checks that the helper is killed and that no file
/// named `cached` (the render's cache entry) was kept.
#[cfg(unix)]
fn cancelled_render_kills_its_helper(
    cached: &str,
    render: impl FnOnce(
        &ProfileStore,
        &std::path::Path,
        &std::path::Path,
        &formwork_ops::Cancel,
    ) -> Result<(), Error>
    + Send,
) {
    use std::os::unix::fs::PermissionsExt;
    use std::time::{Duration, Instant};

    let home = Home::new();
    let store = home.store();
    acme(&store);
    let started = home.root().join("helper.pid");
    let cli = home.root().join("formwork");
    std::fs::write(
        &cli,
        format!(
            "#!/bin/sh\necho $$ > '{}'\nexec sleep 60\n",
            started.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();

    let cancel = formwork_ops::Cancel::default();
    let outcome = std::thread::scope(|scope| {
        let run = scope.spawn(|| render(&store, home.root(), &cli, &cancel));
        let deadline = Instant::now() + Duration::from_secs(10);
        while !std::fs::read_to_string(&started).is_ok_and(|pid| !pid.trim().is_empty()) {
            assert!(Instant::now() < deadline, "the helper never started");
            std::thread::sleep(Duration::from_millis(10));
        }
        cancel.cancel();
        run.join().unwrap()
    });
    assert!(formwork_ops::Cancel::caused(&outcome.unwrap_err()));
    let pid = std::fs::read_to_string(&started).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while running(pid.trim()) {
        assert!(Instant::now() < deadline, "the helper was not killed");
        std::thread::sleep(Duration::from_millis(10));
    }
    let kept = files_under(&home.root().join("cache/previews/acme"));
    assert!(!kept.iter().any(|path| path.ends_with(cached)), "{kept:?}");
}

/// The files anywhere under `folder`, none when it does not exist.
#[cfg(unix)]
fn files_under(folder: &std::path::Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    entries
        .flatten()
        .flat_map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => files_under(&entry.path()),
            _ => vec![entry.path()],
        })
        .collect()
}

#[cfg(unix)]
#[test]
fn a_cancelled_theme_render_kills_its_helper_and_fails_quietly() {
    cancelled_render_kills_its_helper("render.json", |store, home, cli, cancel| {
        formwork_ops::render_theme_pages(store, home, "acme", None, Some(cli), 1, cancel).map(drop)
    });
}

#[cfg(unix)]
#[test]
fn a_cancelled_web_page_render_kills_its_helper_and_is_never_cached() {
    cancelled_render_kills_its_helper("page.html", |store, home, cli, cancel| {
        formwork_ops::render_theme_page_cached(store, home, "acme", None, Some(cli), cancel)
            .map(drop)
    });
}
