//! Tests of the sample document of a variant.

use super::*;

fn field(target: &str) -> Field {
    Field {
        target: Some(target.parse().unwrap()),
        ..Field::default()
    }
}

/// A profile with labelled, unlabelled, date, version, choice and disabled fields.
fn profile() -> Profile {
    let mut profile: Profile = serde_json::from_value(serde_json::json!({
        "id": "corp", "name": "Corp", "template": "t.docx", "body": { "start": "marker" }
    }))
    .unwrap();
    let mut title = field("cc:title");
    title.label = Some("Titre du document".into());
    let mut issued = field("text:JJ/MM/AAAA");
    issued.source = Some("date".into());
    issued.format = Some("dd/MM/yyyy".into());
    let mut version = field("text:x.yz");
    version.format = Some("x.yz".into());
    let mut access = field("choice:Accès");
    access.options = vec!["Libre".into(), "Limitée".into()];
    let mut status = field("cc:status");
    status.disabled = true;
    for (key, field) in [
        ("title", title),
        ("subtitle", field("cc:subtitle")),
        ("approval_owner", field("text:Prénom NOM")),
        ("issued", issued),
        ("version", version),
        ("access", access),
        ("status", status),
    ] {
        profile.fields.insert(key.into(), field);
    }
    profile
}

fn front_matter(markdown: &str) -> FrontMatter {
    formwork_core::front_matter::parse(markdown)
        .unwrap()
        .value
        .0
}

#[test]
fn the_sample_fills_every_enabled_field_in_the_variant_language() {
    let markdown = sample_markdown(&profile(), "fr", "2026-11-16").unwrap();
    let fm = front_matter(&markdown);
    assert_eq!(fm.title.as_deref(), Some("Titre du document"));
    assert_eq!(fm.subtitle.as_deref(), Some("Sous-titre"));
    assert_eq!(fm.date.as_deref(), Some("2026-11-16"));
    assert_eq!(fm.version.as_deref(), Some("1.00"));
    assert_eq!(fm.status, None, "a disabled field stays empty");
    assert_eq!(fm.lang.as_deref(), Some("fr"));
    assert_eq!(fm.profile.as_deref(), Some("corp"));
    let custom: Vec<(&str, String)> = fm
        .custom
        .iter()
        .map(|(key, value)| (key.as_str(), format!("{value:?}")))
        .collect();
    assert_eq!(
        custom,
        [
            ("approval_owner", "Scalar(\"Approval owner\")".to_string()),
            ("access", "Scalar(\"Libre\")".to_string()),
        ]
    );
    let entry = &fm.history[0];
    assert_eq!(
        (entry.version.as_str(), entry.date.as_str()),
        ("1.00", "2026-11-16")
    );
    assert_eq!(entry.changes.as_deref(), Some("Première version"));
    assert_eq!(entry.author.as_deref(), Some("Auteur"));
    for heading in [
        "\n# Introduction\n",
        "\n## Objet\n",
        "\n## Prochaines étapes\n",
    ] {
        assert!(markdown.contains(heading), "{heading:?} in {markdown}");
    }
}

#[test]
fn other_languages_get_their_own_words_or_english() {
    let german = sample_markdown(&profile(), "de", "2026-11-16").unwrap();
    assert!(german.contains("subtitle: Untertitel"), "{german}");
    assert!(german.contains("## Nächste Schritte"), "{german}");
    let other = sample_markdown(&profile(), "und", "2026-11-16").unwrap();
    let fm = front_matter(&other);
    assert_eq!(fm.subtitle.as_deref(), Some("Subtitle"));
    assert_eq!(fm.lang, None);
    assert_eq!(fm.history[0].changes.as_deref(), Some("First version"));
}

#[test]
fn a_choice_takes_its_default_and_a_bad_version_format_the_plainest_one() {
    let mut profile = profile();
    profile.fields["access"].default = Some(FieldDefault::Fixed("Limitée".into()));
    profile.fields["version"].format = Some("v1".into());
    let fm = front_matter(&sample_markdown(&profile, "en", "2026-11-16").unwrap());
    assert!(
        fm.custom
            .iter()
            .any(|(key, value)| key == "access" && format!("{value:?}").contains("Limitée"))
    );
    assert_eq!(fm.version.as_deref(), Some("1.0"));
}

#[test]
fn fields_sharing_a_source_take_the_value_of_the_first() {
    // O2: a second field reading `title` does not overwrite its sample value.
    let mut profile = profile();
    let mut footer = field("text:TITRE");
    footer.source = Some("title".into());
    profile.fields.insert("footer_title".into(), footer);
    let fm = front_matter(&sample_markdown(&profile, "fr", "2026-11-16").unwrap());
    assert_eq!(fm.title.as_deref(), Some("Titre du document"));
}

#[test]
fn readable_keys() {
    assert_eq!(ENGLISH.readable("issued-on_date"), "Issued on date");
    assert_eq!(FRENCH.readable("status"), "Statut");
    assert_eq!(ENGLISH.readable(""), "");
}
