//! The Markdown starter of a profile variant on a synthetic Acme template: its
//! content, and that it converts, checks and comes back from Word without a warning.

use crate::common;

use std::fs;

use common::{Home, docx_with_body};
use formwork_core::profile::{
    BodyStart, DateDefault, Field, FieldDefault, HistoryColumn, HistoryOrder, Target, VersionTable,
};
use formwork_core::{FamilyPackage, Profile};
use formwork_ops::{
    Cancel, ConvertRequest, Error, check_file, convert, document_starter, new_document,
};

const ACME: &str = "acme-note";

fn p(text: &str) -> String {
    format!(r#"<w:p><w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#)
}

fn row(cells: &[&str]) -> String {
    let cells: String = cells
        .iter()
        .map(|c| format!("<w:tc>{}</w:tc>", p(c)))
        .collect();
    format!("<w:tr>{cells}</w:tr>")
}

/// The Acme template: a cover with text, date, version and checkbox places, a version
/// table and the body marker.
fn acme_template() -> Vec<u8> {
    let history = format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/></w:tblPr><w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/></w:tblGrid>{}{}</w:tbl>"#,
        row(&["Version", "Date", "Auteur", "Modifications"]),
        row(&["0.1", "01/2026", "Prénom NOM", "Création"]),
    );
    let body = [
        p("TITRE"),
        p("Client : CLIENT"),
        p("Date d’applicabilité : JJ/MM/AAAA"),
        p("Émis le XX juin 2026"),
        p("Revue : [REVUE]"),
        p("Échéance : [ECHEANCE]"),
        p("Version : x.yz"),
        p("Accessibilité : [X] Libre [ ] Groupe [ ] Limitée"),
        p("Confidentiel : [ ] Oui [ ] Non"),
        p("Liées : [LIEES]"),
        history,
        p("{{body}}"),
    ];
    let heading = r#"<w:style w:type="paragraph" w:styleId="Titre1"><w:name w:val="heading 1"/></w:style></w:styles>"#;
    common::rewrite_parts(docx_with_body(&body.concat()), |name, data| {
        Some(match name {
            "word/styles.xml" => data.replace("</w:styles>", heading),
            _ => data,
        })
    })
}

fn text(placeholder: &str) -> Option<Target> {
    Some(Target::Text {
        placeholder: placeholder.into(),
        occurrence: None,
    })
}

fn choice(label: &str) -> Option<Target> {
    Some(Target::Choice(label.into()))
}

/// Installs [`ACME`]: a French variant and an English copy, with text, two date fields
/// of different formats, a free-text date, a date with a conversion default, a version,
/// two checkbox groups, a disabled field and a version table.
fn install_acme(home: &Home) {
    install_acme_with(home, |_| {});
}

/// Installs [`ACME`] after `edit` changed its profile.
#[expect(
    clippy::too_many_lines,
    reason = "mostly the literal content of the fixture"
)]
fn install_acme_with(home: &Home, edit: impl Fn(&mut Profile)) {
    let mut profile = common::default_profile();
    profile.id = ACME.into();
    profile.name = "Acme note".into();
    profile.body.start = BodyStart::Marker;
    let fields = [
        (
            "title",
            Field {
                target: text("TITRE"),
                required: true,
                label: Some("Titre du document".into()),
                ..Field::default()
            },
        ),
        (
            "client",
            Field {
                target: text("CLIENT"),
                ..Field::default()
            },
        ),
        (
            "applicable",
            Field {
                target: text("JJ/MM/AAAA"),
                format: Some("dd/MM/yyyy".into()),
                required: true,
                label: Some("Date d’applicabilité".into()),
                ..Field::default()
            },
        ),
        (
            "issued",
            Field {
                target: text("XX juin 2026"),
                source: Some("date".into()),
                format: Some("d MMMM yyyy".into()),
                label: Some("Émis le".into()),
                ..Field::default()
            },
        ),
        (
            "review",
            Field {
                target: text("[REVUE]"),
                format: Some(String::new()),
                label: Some("Revue".into()),
                ..Field::default()
            },
        ),
        (
            "due",
            Field {
                target: text("[ECHEANCE]"),
                format: Some("dd/MM/yyyy".into()),
                default: Some(FieldDefault::Date {
                    date: DateDefault::Conversion,
                }),
                label: Some("Échéance".into()),
                ..Field::default()
            },
        ),
        (
            "version",
            Field {
                target: text("x.yz"),
                format: Some("x.yz".into()),
                ..Field::default()
            },
        ),
        (
            "access",
            Field {
                target: choice("Accessibilité"),
                options: vec!["Libre".into(), "Groupe".into(), "Limitée".into()],
                default: Some(FieldDefault::Fixed("Limitée".into())),
                label: Some("Accessibilité".into()),
                ..Field::default()
            },
        ),
        (
            "confidential",
            Field {
                target: choice("Confidentiel"),
                options: vec!["Oui".into(), "Non".into()],
                ..Field::default()
            },
        ),
        (
            "status",
            Field {
                disabled: true,
                ..Field::default()
            },
        ),
    ];
    for (key, field) in fields {
        profile.fields.insert(key.into(), field);
    }
    profile.version_table = Some(VersionTable {
        header: ["Version", "Date", "Auteur", "Modifications"]
            .map(Into::into)
            .to_vec(),
        columns: vec![
            HistoryColumn::Version,
            HistoryColumn::Date,
            HistoryColumn::Author,
            HistoryColumn::Changes,
        ],
        date_format: Some("MM/yyyy".into()),
        order: HistoryOrder::OldestFirst,
    });
    edit(&mut profile);
    let mut package = FamilyPackage::single(profile.clone(), "fr".into(), acme_template());
    package.family.organization = Some("Acme".into());
    package.family.set_profile("en", profile);
    home.store().save(&package).expect("install Acme");
}

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// The starter of `lang`, today written `TODAY`.
fn starter(home: &Home, lang: &str) -> String {
    let out = document_starter(&home.store(), ACME, Some(lang)).expect("starter");
    assert_eq!(out.warnings, []);
    out.value.replace(&today(), "TODAY")
}

const FRENCH_STARTER: &str = r#"---
# Le profil et sa langue qui convertissent ce document : gardez-les, ou changez-les pour utiliser une autre variante
lang: fr
profile: acme-note
# Titre du document (obligatoire)
# Sans cette ligne, le premier `# Titre` du texte est le titre
title: Titre du document
# Client (facultatif)
client: Client
# Date d’applicabilité (obligatoire). Dates : 2026-12-31, 31/12/2026, 31.12.2026, 31 décembre 2026
applicable: TODAY
# Émis le (facultatif). Dates : 2026-12-31, 31 décembre 2026, 31/12/2026, 31.12.2026
date: TODAY
# Revue (facultatif). Texte libre : aucune mise en forme de date
review: Revue
# Échéance (facultatif). Dates : 2026-12-31, 31/12/2026, 31.12.2026, 31 décembre 2026. Sans cette ligne, la date de la conversion. Retirez le `#` pour donner une date
# due: TODAY
# Version (facultatif). La version actuelle du document, entre guillemets, affichée en couverture. Si `history` contient une version plus élevée, c’est elle qui est utilisée
version: "1.01"
# Accessibilité (facultatif). Au choix : Libre, Groupe, Limitée
access: Limitée
# Confidential (facultatif). Au choix : Oui, Non
confidential: Oui
# Tableau des versions : une entrée par version, de la plus ancienne à la plus récente. La version la plus élevée, ici ou dans la clé `version`, est celle du document.
#   version: numéro de la version, entre guillemets
#   date: jour de la version. Dates : 2026-12-31, 12/2026, 31/12/2026, 31.12.2026, 31 décembre 2026
#   author: auteur de la version
#   changes: ce qui a changé
history:
  - version: "1.00"
    date: TODAY
    author: Auteur
    changes: Première version
  - version: "1.01"
    date: TODAY
    author: Auteur
    changes: Mises à jour
# Table des matières : retirez le `#` pour en demander une (`true`) ou la retirer (`false`)
# toc: true
# Options de ce document, qui remplacent celles du profil : retirez le `#` de `formwork:` et des lignes à garder
# formwork:
#   first_h1: title  # un `# Titre` en tête : `title` (par défaut), `heading` ou `keep`
#   strip_heading_numbers: true  # retirer les numéros manuels comme `1.2` des titres
#   date_format: dd/MM/yyyy  # format de date quand un champ n’en a pas
#   code_theme: InspiredGitHub  # thème de coloration des blocs de code
#   pdf_engine: auto  # moteur du PDF : `auto`, `word` ou `libreoffice`
#   author_separator: ", "  # texte entre plusieurs auteurs
#   styles_from_samples: true  # apprendre les styles des paragraphes d’exemple du modèle
#   thematic_break: rule  # aspect de `---` dans Word : `rule` ou `hidden`
#   page_break_after_toc: true  # commencer le texte sur une nouvelle page après la table des matières
#   toc_update_on_open: false  # Word propose de remplir les numéros de page de la table des matières à l’ouverture
#   clean_file_names: true  # nettoyer les noms des fichiers produits
#   math: true  # lire `$…$` et `$$…$$` comme des formules
#   mermaid: true  # dessiner les blocs de code `mermaid` en images
#   theme: paper  # convertir avec un thème intégré (paper, article, report, memo, spec, docs, handout) au lieu du modèle
#   pdf: word  # ce qui fait le PDF : `word` ou `theme`
---

# Introduction

Écrivez votre document ici, sous l’en-tête YAML. Les titres Markdown deviennent les titres du modèle, et les valeurs ci-dessus remplissent ses champs.
"#;

#[test]
fn the_starter_lists_every_field_with_a_comment_in_the_variant_language() {
    let home = Home::new();
    install_acme(&home);
    assert_eq!(starter(&home, "fr"), FRENCH_STARTER);
    let english = starter(&home, "en");
    for line in [
        "# The profile and its language that convert this document: keep them, or change them to use another variant\nlang: en\n",
        "# Titre du document (required)\n# Without this line, the first `# Heading` of the text is the title\n",
        "# toc: true\n# Options of this document, each overriding the profile's: remove the `#` of `formwork:` and of the lines you keep\n# formwork:\n#   first_h1: title  # a leading `# Heading`: `title` (default), `heading` or `keep`\n",
        "# Émis le (optional). Dates: 2026-12-31, 31 December 2026, December 31, 2026, December 31 2026, 31 Dec 2026\n",
        "# Revue (optional). Free text: no date formatting\n",
        "Without this line, the date of the conversion. Remove the `#` to give a date\n# due: TODAY\n",
        "# Accessibilité (optional). One of: Libre, Groupe, Limitée\n",
        "#   date: day of the version. Dates: 2026-12-31, 12/2026, 31 December 2026, December 31, 2026, December 31 2026, 31 Dec 2026\n",
        "    changes: Updates\n",
        "Write your document here",
    ] {
        assert!(english.contains(line), "{line:?} in {english}");
    }
}

#[test]
fn the_starter_converts_and_checks_without_a_warning_and_comes_back_the_same() {
    let home = Home::new();
    install_acme(&home);
    for lang in ["fr", "en"] {
        let input = home.work().join(format!("starter-{lang}.md"));
        let written = new_document(&home.store(), &input, ACME, Some(lang), false).unwrap();
        assert_eq!(written.value, input);
        let check = check_file(&home.store(), &input, None, &Cancel::default()).unwrap();
        assert_eq!(check, [], "check {lang}");

        let request = ConvertRequest {
            input: input.clone(),
            ..ConvertRequest::default()
        };
        let docx = convert(&home.store(), &request).unwrap();
        assert_eq!(docx.warnings, [], "MD → DOCX {lang}");
        let back = ConvertRequest {
            input: docx.value.output.clone(),
            output: Some(home.work().join(format!("back-{lang}.md"))),
            ..ConvertRequest::default()
        };
        let markdown = convert(&home.store(), &back).unwrap();
        assert_eq!(markdown.warnings, [], "DOCX → MD {lang}");
        let values = |path: &std::path::Path| {
            let text = fs::read_to_string(path).unwrap();
            let fm = formwork_core::front_matter::parse(&text).unwrap().value.0;
            (fm.values(), fm.history)
        };
        assert_eq!(values(&markdown.value.output), values(&input), "{lang}");
    }
}

#[test]
fn new_document_refuses_to_overwrite_unless_forced() {
    let home = Home::new();
    install_acme(&home);
    let path = home.write("mine.md", "my text");
    match new_document(&home.store(), &path, ACME, None, false) {
        Err(Error::OutputExists(existing)) => assert_eq!(existing, path),
        other => panic!("expected OutputExists, got {other:?}"),
    }
    assert_eq!(fs::read_to_string(&path).unwrap(), "my text");
    new_document(&home.store(), &path, ACME, None, true).unwrap();
    assert!(fs::read_to_string(&path).unwrap().contains("lang: fr\n"));
    let refused = new_document(&home.store(), &home.work().join("a.docx"), ACME, None, true);
    match refused {
        Err(Error::Unsupported(message)) => assert_eq!(message.key(), "unsupported.starter"),
        other => panic!("expected Unsupported, got {other:?}"),
    }
}

#[test]
fn without_a_version_table_the_starter_gives_the_first_version() {
    let home = Home::new();
    install_acme_with(&home, |profile| profile.version_table = None);
    let fr = starter(&home, "fr");
    assert!(
        fr.contains(
            "# Version (facultatif). La version actuelle du document, entre guillemets, affichée en couverture. Si `history` contient une version plus élevée, c’est elle qui est utilisée\nversion: \"1.00\"\n"
        ),
        "{fr}"
    );
    assert!(!fr.contains("\nhistory:"), "{fr}");
}

#[test]
fn the_history_comment_says_when_the_table_shows_the_newest_version_first() {
    let home = Home::new();
    install_acme_with(&home, |profile| {
        if let Some(table) = &mut profile.version_table {
            table.order = HistoryOrder::NewestFirst;
        }
    });
    assert!(starter(&home, "en").contains("# The document's table shows them newest first.\n"));
}

#[test]
fn natural_dates_and_free_text_convert_without_a_warning() {
    let home = Home::new();
    install_acme(&home);
    let input = home.write(
        "natural.md",
        "---\nprofile: acme-note\nlang: fr\ntitle: Note\napplicable: 3 décembre 2026\n\
         date: 03.12.2026\nreview: fin 2026, à confirmer\nhistory:\n  \
         - { version: \"1.00\", date: 3/12/2026, author: A, changes: B }\n---\n\nBody\n",
    );
    let request = ConvertRequest {
        input,
        ..ConvertRequest::default()
    };
    let docx = convert(&home.store(), &request).unwrap();
    assert_eq!(docx.warnings, []);
    let text = docx_text(&docx.value.output);
    for shown in [
        "03/12/2026",
        "Émis le 3 décembre 2026",
        "fin 2026, à confirmer",
        "12/2026",
    ] {
        assert!(text.contains(shown), "{shown:?} in {text}");
    }
}

#[test]
fn fmt_07_an_ambiguous_english_date_is_kept_with_a_warning_naming_the_forms() {
    let home = Home::new();
    install_acme(&home);
    let input = home.write(
        "ambiguous.md",
        "---\nprofile: acme-note\nlang: en\ntitle: Note\napplicable: 2026-12-03\n\
         date: 03/12/2026\n---\n\nBody\n",
    );
    let request = ConvertRequest {
        input,
        ..ConvertRequest::default()
    };
    let docx = convert(&home.store(), &request).unwrap();
    let warning = docx
        .warnings
        .iter()
        .find(|w| w.id == "FMT-07")
        .expect("FMT-07");
    assert!(
        warning
            .message
            .contains("31 December 2026, December 31, 2026"),
        "{}",
        warning.message
    );
}

/// The text of the body of a DOCX, its paragraphs one per line.
fn docx_text(path: &std::path::Path) -> String {
    let mut archive = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(&mut archive.by_name("word/document.xml").unwrap(), &mut xml)
        .unwrap();
    let paragraphs = regex::Regex::new(r"(?s)<w:p[ >].*?</w:p>").unwrap();
    let runs = regex::Regex::new(r"<w:t(?: [^>]*)?>([^<]*)</w:t>").unwrap();
    paragraphs
        .find_iter(&xml)
        .map(|p| {
            runs.captures_iter(p.as_str())
                .map(|c| c[1].to_owned())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The keys of the front matter of `starter`, in order.
fn keys(starter: &str) -> Vec<String> {
    let fm = starter.split("---\n").nth(1).expect("a front matter");
    (fm.lines())
        .filter(|line| !line.starts_with([' ', '#']))
        .map(|line| line.split(':').next().unwrap().to_owned())
        .collect()
}

#[test]
fn a_language_without_a_word_template_starts_with_title_date_and_version() {
    let home = Home::new();
    let store = home.store();
    let info = formwork_ops::FamilyInfo {
        lang: None,
        ..formwork_ops::FamilyInfo::default()
    };
    let report = formwork_ops::Theme::from_base("report".parse().unwrap());
    let langs = ["fr".to_owned()];
    formwork_ops::new_theme_profile(
        &store,
        "orbis",
        "Orbis",
        report.into(),
        &info,
        &langs,
        false,
    )
    .unwrap();
    let theme = document_starter(&store, "orbis", Some("fr")).unwrap();
    assert_eq!(theme.warnings, []);
    assert_eq!(
        keys(&theme.value),
        [
            "lang", "profile", "title", "subtitle", "author", "date", "version", "status"
        ]
    );
    assert!(!theme.value.contains("history:"), "{}", theme.value);

    // A theme language of a Word profile: the fields it copied, without a history, as
    // the theme has no version table.
    install_acme(&home);
    formwork_ops::set_theme(&store, ACME, Some("report".parse().unwrap()), None).unwrap();
    formwork_ops::add_theme_variant(&store, ACME, "de", None).unwrap();
    let german = starter(&home, "de");
    for key in ["title", "date", "version"] {
        assert!(keys(&german).iter().any(|k| k == key), "{key} in {german}");
    }
    assert!(!german.contains("history:"), "{german}");

    for (id, lang) in [("orbis", "fr"), (ACME, "de")] {
        let input = home.work().join(format!("starter-{id}.md"));
        new_document(&store, &input, id, Some(lang), false).unwrap();
        assert_eq!(
            check_file(&store, &input, None, &Cancel::default()).unwrap(),
            [],
            "check {id}"
        );
        let request = ConvertRequest {
            input,
            to: vec![formwork_ops::Format::Html],
            ..ConvertRequest::default()
        };
        let page = convert(&store, &request).unwrap();
        // Without the CLI that runs the page helper, the fonts stay named (SMP-07).
        let ids: Vec<&str> = page.warnings.iter().map(|w| w.id).collect();
        assert_eq!(ids, ["SMP-07"], "MD → HTML {id}: {:?}", page.warnings);
    }
}

/// Adds to [`ACME`] a `multiple` text field with a default of two lines, a `multiple`
/// author field, and two fields that read `client` and fill a property.
fn add_list_and_property_fields(profile: &mut Profile) {
    let fields = [
        (
            "related",
            Field {
                target: text("[LIEES]"),
                multiple: true,
                default: Some(FieldDefault::Fixed("Spec A\nSpec B".into())),
                label: Some("Documents liés".into()),
                ..Field::default()
            },
        ),
        (
            "writers",
            Field {
                source: Some("author".into()),
                target: Some(Target::Property("Author".into())),
                multiple: true,
                label: Some("Rédacteurs".into()),
                ..Field::default()
            },
        ),
        (
            "client_property",
            Field {
                source: Some("client".into()),
                target: Some(Target::Property("Company".into())),
                ..Field::default()
            },
        ),
        (
            "client_custom",
            Field {
                source: Some("client".into()),
                target: Some(Target::Property("Customer".into())),
                ..Field::default()
            },
        ),
    ];
    for (key, field) in fields {
        profile.fields.insert(key.into(), field);
    }
}

#[test]
fn tpl_41_a_multiple_field_is_a_list_with_a_comment_and_converts_without_a_warning() {
    let home = Home::new();
    install_acme_with(&home, add_list_and_property_fields);
    let text = starter(&home, "fr");
    for expected in [
        "# Documents liés (facultatif). Plusieurs valeurs : une liste, une valeur par élément\nrelated:\n  - Spec A\n  - Spec B\n",
        // A single sample is still a list.
        "# Rédacteurs (facultatif). Un nom, ou une liste avec un nom par élément",
    ] {
        assert!(text.contains(expected), "{expected:?} in {text}");
    }
    let en = starter(&home, "en");
    assert!(en.contains("Several values: a list, one value per item\nrelated:\n  - Spec A\n"));
    assert!(en.contains("One name, or a list with one name per item; the names are joined"));
    assert!(!en.contains("related: Spec A"), "{en}");

    let input = home.work().join("lists.md");
    new_document(&home.store(), &input, ACME, Some("fr"), false).unwrap();
    assert_eq!(
        check_file(&home.store(), &input, None, &Cancel::default()).unwrap(),
        []
    );
    let request = ConvertRequest {
        input,
        ..ConvertRequest::default()
    };
    let docx = convert(&home.store(), &request).unwrap();
    assert_eq!(docx.warnings, []);
    // The two values are two lines of one paragraph, which the text helper runs together.
    let shown = docx_text(&docx.value.output);
    assert!(shown.contains("Liées : Spec ASpec B"), "{shown}");
}

#[test]
fn tpl_40_a_line_read_by_several_fields_names_the_properties_it_also_fills() {
    let home = Home::new();
    install_acme_with(&home, add_list_and_property_fields);
    let fr = starter(&home, "fr");
    assert!(
        fr.contains("# Client (facultatif). Remplit aussi la propriété du document Company. Remplit aussi la propriété du document Customer\nclient: Client\n"),
        "{fr}"
    );
    // The first field of the line is no "also".
    assert!(
        !fr.contains("Remplit aussi la propriété du document Author"),
        "{fr}"
    );
}

#[test]
fn the_starter_shows_every_front_matter_option_and_it_parses_when_uncommented() {
    let home = Home::new();
    install_acme(&home);
    let text = starter(&home, "en");
    let (front, _) = text
        .strip_prefix("---\n")
        .unwrap()
        .split_once("\n---\n")
        .unwrap();
    // Remove the `#` of the block and of `toc` only, as the comments tell.
    let block = front.split("# formwork:\n").nth(1).unwrap();
    let uncommented = format!(
        "---\nprofile: acme-note\ntoc: true\nformwork:\n{}\n---\n",
        block
            .lines()
            .map(|l| l.strip_prefix("# ").unwrap())
            .collect::<Vec<_>>()
            .join("\n")
    );
    let parsed = formwork_core::front_matter::parse(&uncommented).unwrap();
    assert_eq!(parsed.warnings, [], "{uncommented}");
    let fm = parsed.value.0;
    assert_eq!(fm.toc, Some(true));
    assert!(fm.theme.is_some() && fm.pdf.is_some());
    // Every option of the document is set, so none is missing from the starter.
    let options = serde_json::to_value(&fm.formwork).unwrap();
    assert_eq!(options.as_object().unwrap().len(), 13, "{options}");
}

#[test]
fn the_starter_of_the_built_in_profile_converts_without_a_warning() {
    let home = Home::new();
    let input = home.work().join("default.md");
    new_document(&home.store(), &input, "default", None, false).unwrap();
    assert_eq!(
        check_file(&home.store(), &input, None, &Cancel::default()).unwrap(),
        []
    );
    let request = ConvertRequest {
        input,
        ..ConvertRequest::default()
    };
    assert_eq!(convert(&home.store(), &request).unwrap().warnings, []);
}
