//! Tests of date formats, date reading and the date forms of each language.

use super::*;
use crate::front_matter::resolve_fields;
use crate::front_matter::tests::{field, profile, resolved, text, texts};

fn date_text(format: &str, lang: &str, iso: &str) -> String {
    let profile = profile(vec![(
        "date",
        field("d", |f| f.format = Some(format.into())),
    )]);
    let fm = FrontMatter {
        date: Some(iso.into()),
        lang: Some(lang.into()),
        ..FrontMatter::default()
    };
    resolved(&profile, &fm, &[]).unwrap().value.remove(0).text
}

#[test]
fn fmt_07_dates_in_fr_fr() {
    assert_eq!(date_text("dd/MM/yyyy", "fr-FR", "2026-06-05"), "05/06/2026");
    assert_eq!(
        date_text("dd MMMM yyyy", "fr-FR", "2026-02-20"),
        "20 février 2026"
    );
    assert_eq!(
        date_text("dd MMMM yyyy", "fr-FR", "2026-08-01"),
        "01 août 2026"
    );
}

#[test]
fn tpl_05_each_field_has_its_own_date_format() {
    assert_eq!(date_text("MM/yy", "fr-FR", "2026-06-05"), "06/26");
    assert_eq!(
        date_text("dd MMMM yyyy", "en-US", "2026-10-20"),
        "20 October 2026"
    );
    assert_eq!(date_text("MMMM yy", "en-US", "2026-03-09"), "March 26");
}

#[test]
fn date_format_falls_back_to_options() {
    let profile = profile(vec![("date", field("d", |_| {}))]);
    let mut fm = FrontMatter {
        date: Some("2026-10-20".into()),
        ..FrontMatter::default()
    };
    assert_eq!(
        texts(&resolved(&profile, &fm, &[]).unwrap()),
        ["2026-10-20"]
    );
    fm.formwork.date_format = Some("dd/MM/yyyy".into());
    assert_eq!(
        texts(&resolved(&profile, &fm, &[]).unwrap()),
        ["20/10/2026"]
    );
}

#[test]
fn dates_that_cannot_be_formatted_are_kept_with_a_warning() {
    let with_format = |format: &str| {
        profile(vec![(
            "date",
            field("d", |f| f.format = Some(format.into())),
        )])
    };
    let fm = FrontMatter {
        date: Some("next Tuesday".into()),
        ..FrontMatter::default()
    };
    let out = resolved(&with_format("dd/MM/yyyy"), &fm, &[]).unwrap();
    assert_eq!(texts(&out), ["next Tuesday"]);
    assert_eq!(out.warnings[0].id, "FMT-07");

    let fm = FrontMatter {
        date: Some("2026-10-20".into()),
        lang: Some("ja-JP".into()),
        ..FrontMatter::default()
    };
    let out = resolved(&with_format("MMMM"), &fm, &[]).unwrap();
    assert_eq!(texts(&out), ["October"]);
    assert_eq!(out.warnings[0].id, "FMT-07");
}

#[test]
fn versions_are_shown_as_written() {
    let profile = profile(vec![(
        "version",
        field("v", |f| f.format = Some("x.yz".into())),
    )]);
    for written in ["1.2", "1.10", "2.05", "draft"] {
        let fm = FrontMatter {
            version: Some(written.into()),
            ..FrontMatter::default()
        };
        let out = resolved(&profile, &fm, &[]).unwrap();
        assert_eq!(texts(&out), [written]);
        assert!(out.warnings.is_empty());
    }
}

#[test]
fn fmt_07_format_date_follows_the_language() {
    let out = format_date("2026-10-20", "dd MMMM yyyy", Some("fr-FR"));
    assert_eq!(out.value, "20 octobre 2026");
    assert!(out.warnings.is_empty());
    let out = format_date("2026-10-20", "MMMM yy", Some("ja-JP"));
    assert_eq!(out.value, "October 26");
    assert_eq!(out.warnings[0].id, "FMT-07");
    let out = format_date("soon", "dd/MM/yyyy", None);
    assert_eq!(out.value, "soon");
    assert_eq!(out.warnings[0].id, "FMT-07");
}

#[test]
fn fmt_07_dates_are_read_in_every_accepted_form() {
    let fr = Some("fr-FR");
    let en = Some("en");
    for (written, format, lang) in [
        ("2026-12-03", "dd/MM/yyyy", fr),
        ("03/12/2026", "d MMMM yyyy", fr),
        ("3/12/2026", "d MMMM yyyy", fr),
        ("03.12.2026", "d MMMM yyyy", fr),
        ("3 décembre 2026", "dd/MM/yyyy", fr),
        ("3 Décembre 2026", "MM/yy", fr),
        ("3 December 2026", "dd/MM/yyyy", en),
        ("December 3, 2026", "d MMMM yyyy", en),
        ("3 December 2026", "d MMMM yyyy", None),
        ("3 Dezember 2026", "dd.MM.yyyy", Some("de")),
        ("3 diciembre 2026", "dd/MM/yyyy", Some("es-ES")),
        // The field's own display format, whatever it is, English included.
        ("03/12/2026", "dd/MM/yyyy", en),
        ("12-03-2026", "MM-dd-yyyy", fr),
        ("Le 3 décembre 2026", "'Le' d MMMM yyyy", fr),
        ("jeudi 3 décembre 2026", "EEEE d MMMM yyyy", fr),
        ("December 3 2026", "dd/MM/yyyy", en),
        ("3 Dec 2026", "dd/MM/yyyy", en),
        ("03.12.2026", "d MMMM yyyy", Some("de-DE")),
        ("3. Dezember 2026", "d MMMM yyyy", Some("de")),
        ("3 de diciembre de 2026", "d MMMM yyyy", Some("es")),
    ] {
        assert_eq!(
            read_date(written, format, lang).as_deref(),
            Some("2026-12-03"),
            "{written} as {format} in {lang:?}"
        );
    }
    // The French ordinal of the first of the month.
    for written in ["1er décembre 2026", "mardi 1er décembre 2026"] {
        assert_eq!(
            read_date(written, "EEEE d MMMM yyyy", fr).as_deref(),
            Some("2026-12-01"),
            "{written}"
        );
    }
    // A month-only format reads as the first of the month.
    assert_eq!(
        read_date("12/2026", "MM/yyyy", fr).as_deref(),
        Some("2026-12-01")
    );
}

#[test]
fn fmt_07_an_ambiguous_or_impossible_date_is_kept_with_the_accepted_forms() {
    // In English, 03/12/2026 could be the 3rd of December or March 12.
    let out = format_date("03/12/2026", "d MMMM yyyy", Some("en-GB"));
    assert_eq!(out.value, "03/12/2026");
    assert_eq!(out.warnings.len(), 1);
    let text = &out.warnings[0].message;
    assert!(text.contains("could be swapped"), "{text}");
    assert!(
        text.contains("2026-12-31, 31 December 2026, December 31, 2026"),
        "{text}"
    );
    // A day above 12 cannot be a month: the date reads day first.
    let out = format_date("15/01/2027", "d MMMM yyyy", Some("en"));
    assert_eq!(
        (out.value.as_str(), out.warnings),
        ("15 January 2027", vec![])
    );
    // Month first is not an English form, and not ambiguous either.
    let out = format_date("01/15/2027", "d MMMM yyyy", Some("en"));
    assert_eq!(out.value, "01/15/2027");
    let text = &out.warnings[0].message;
    assert!(!text.contains("could be swapped"), "{text}");
    // A day beyond the month is no date, in any form.
    for (written, lang) in [("31/02/2026", "fr"), ("2026-02-31", "fr")] {
        let out = format_date(written, "dd/MM/yyyy", Some(lang));
        assert_eq!(out.value, written);
        assert_eq!(out.warnings[0].id, "FMT-07");
        let text = &out.warnings[0].message;
        assert!(
            text.contains("2026-12-31, 31/12/2026, 31.12.2026, 31 décembre 2026"),
            "{text}"
        );
    }
}

#[test]
fn fmt_07_date_forms_name_iso_the_field_format_and_the_language_forms() {
    assert_eq!(
        date_forms("MM/yy", Some("fr")),
        [
            "2026-12-31",
            "12/26",
            "31/12/2026",
            "31.12.2026",
            "31 décembre 2026"
        ]
    );
    assert_eq!(
        date_forms("d MMMM yyyy", Some("de-DE")),
        [
            "2026-12-31",
            "31 Dezember 2026",
            "31.12.2026",
            "31. Dezember 2026"
        ]
    );
    assert_eq!(
        date_forms("dd/MM/yyyy", Some("es")),
        [
            "2026-12-31",
            "31/12/2026",
            "31 de diciembre de 2026",
            "31 diciembre 2026"
        ]
    );
    assert_eq!(
        date_forms("dd/MM/yyyy", Some("ja")),
        ["2026-12-31", "31/12/2026"]
    );
}

#[test]
fn fmt_07_french_writes_the_first_of_the_month_1er_as_word_does() {
    // What French Word shows (checked in Word, 2026-12-11).
    for (format, first, second) in [
        ("d MMMM yyyy", "1er septembre 2026", "2 septembre 2026"),
        ("dd MMMM yyyy", "01 septembre 2026", "02 septembre 2026"),
        (
            "EEEE d MMMM yyyy",
            "mardi 1er septembre 2026",
            "mercredi 2 septembre 2026",
        ),
        ("d/MM/yyyy", "1/09/2026", "2/09/2026"),
        ("d MMM yyyy", "1 sept. 2026", "2 sept. 2026"),
    ] {
        for (iso, shown) in [("2026-09-01", first), ("2026-09-02", second)] {
            let out = format_date(iso, format, Some("fr-FR"));
            assert_eq!(out.value, shown, "{format}");
            assert!(out.warnings.is_empty(), "{format}");
            // The round trip: what is shown reads back as the same date.
            assert_eq!(
                read_date(&out.value, format, Some("fr-FR")).as_deref(),
                Some(iso),
                "{format}"
            );
        }
    }
    // Both written forms are read; other languages keep the digit.
    assert_eq!(
        read_date("1 septembre 2026", "d MMMM yyyy", Some("fr")).as_deref(),
        Some("2026-09-01")
    );
    assert_eq!(
        format_date("2026-09-01", "d MMMM yyyy", Some("en")).value,
        "1 September 2026"
    );
    assert_eq!(
        format_date("2026-09-01", "d MMMM yyyy", Some("es")).value,
        "1 septiembre 2026"
    );
}

#[test]
fn fmt_07_fields_accept_natural_dates() {
    assert_eq!(
        date_text("d MMMM yyyy", "fr-FR", "03/12/2026"),
        "3 décembre 2026"
    );
    assert_eq!(
        date_text("dd/MM/yyyy", "fr", "3 décembre 2026"),
        "03/12/2026"
    );
    assert_eq!(date_text("MM/yyyy", "en", "December 3, 2026"), "12/2026");
}

#[test]
fn fmt_07_a_free_text_field_keeps_its_value_as_written() {
    let free = profile(vec![
        ("date", field("d", |f| f.format = Some(String::new()))),
        ("due", field("u", |f| f.format = Some(String::new()))),
    ]);
    let mut fm = FrontMatter {
        date: Some("fin 2026".into()),
        custom: vec![("due".into(), text("2026-12-03"))],
        ..FrontMatter::default()
    };
    fm.formwork.date_format = Some("dd/MM/yyyy".into());
    let out = resolved(&free, &fm, &[]).unwrap();
    assert_eq!(texts(&out), ["fin 2026", "2026-12-03"]);
    assert!(out.warnings.is_empty());
    assert!(is_free_text(&free.fields["due"]));
}

#[test]
fn wrd_11_parse_date_reverses_format_date() {
    let fr = Some("fr-FR");
    for (text, format, lang) in [
        ("12 juin 2026", "dd MMMM yyyy", fr),
        ("12 JUIN 2026", "dd MMMM yyyy", fr),
        ("12\u{a0}juin  2026", "dd MMMM yyyy", fr),
        ("12/06/2026", "dd/MM/yyyy", None),
        ("12/6/26", "dd/MM/yy", None),
        ("June 12, 2026", "MMMM dd, yyyy", None),
    ] {
        let iso = parse_date(text, format, lang);
        assert_eq!(iso.as_deref(), Some("2026-06-12"), "{text}");
    }
    for (text, format) in [
        ("1er juin 2026", "dd MMMM yyyy"),
        ("31/02/2026", "dd/MM/yyyy"),
        ("12/06/2026 x", "dd/MM/yyyy"),
        ("12 juin 2026", "dd/MM/yyyy"),
        // No year: not a date.
        ("12/06", "dd/MM"),
    ] {
        assert_eq!(parse_date(text, format, fr), None, "{text}");
    }
    // No day: the first of the month.
    for (text, format) in [("06/26", "MM/yy"), ("juin 2026", "MMMM yyyy")] {
        let iso = parse_date(text, format, fr);
        assert_eq!(iso.as_deref(), Some("2026-06-01"), "{text}");
    }
    assert_eq!(
        parse_date("29 février 2028", "dd MMMM yyyy", fr).as_deref(),
        Some("2028-02-29")
    );
    // Every date `format_date` writes reads back.
    let date = format_date("2026-12-01", "dd MMMM yyyy", fr).value;
    assert_eq!(
        parse_date(&date, "dd MMMM yyyy", fr).as_deref(),
        Some("2026-12-01")
    );
}

/// 2026-11-12 is a Thursday.
const DATED: [(&str, &str, &str); 7] = [
    ("en", "Thursday 12 November 2026", "12 Nov 2026"),
    ("fr", "jeudi 12 novembre 2026", "12 nov. 2026"),
    ("de", "Donnerstag 12 November 2026", "12 Nov. 2026"),
    ("es", "jueves 12 noviembre 2026", "12 nov. 2026"),
    ("it", "giovedì 12 novembre 2026", "12 nov 2026"),
    ("nl", "donderdag 12 november 2026", "12 nov. 2026"),
    ("pt", "quinta-feira 12 novembro 2026", "12 nov. 2026"),
];

#[test]
fn d9_new_tokens_in_every_language_format_and_read_back() {
    for (lang, long, short) in DATED {
        let out = format_date("2026-11-12", "EEEE d MMMM yyyy", Some(lang));
        assert_eq!(out.value, long, "{lang}");
        assert!(out.warnings.is_empty(), "{lang}");
        assert_eq!(
            format_date("2026-11-12", "dd MMM yyyy", Some(lang)).value,
            short,
            "{lang}"
        );
        for (text, format) in [(long, "EEEE d MMMM yyyy"), (short, "dd MMM yyyy")] {
            assert_eq!(
                parse_date(text, format, Some(lang)).as_deref(),
                Some("2026-11-12"),
                "{lang}: {text}"
            );
            // Names of another language read back too, e.g. a document without `lang`.
            assert_eq!(
                parse_date(text, format, None).as_deref(),
                Some("2026-11-12"),
                "{lang}: {text} without a language"
            );
        }
    }
    // `d` drops the leading zero, `dd` keeps it; both read one or two digits.
    assert_eq!(format_date("2026-03-05", "d/MM/yy", None).value, "5/03/26");
    assert_eq!(
        parse_date("5/03/26", "d/MM/yy", None).as_deref(),
        Some("2026-03-05")
    );
    // Months whose short name starts another one read the right month.
    for month in 1..=12 {
        let iso = format!("2026-{month:02}-01");
        for (lang, _, _) in DATED {
            let text = format_date(&iso, "d MMM yyyy", Some(lang)).value;
            assert_eq!(
                parse_date(&text, "d MMM yyyy", Some(lang)).as_deref(),
                Some(iso.as_str()),
                "{lang}: {text}"
            );
        }
    }
}

#[test]
fn fmt_07_word_date_formats_format_and_parse() {
    let (en, fr) = (Some("en"), Some("fr"));
    let ldml = |word: &str| {
        let out = word_to_ldml(word);
        assert_eq!(out.warnings, [], "{word}");
        out.value
    };
    assert_eq!(ldml("M/d/yyyy"), "M/d/yyyy");
    assert_eq!(ldml("dddd d MMMM yyyy"), "EEEE d MMMM yyyy");
    assert_eq!(ldml("ddd d MMM yy"), "EEE d MMM yy");
    assert_eq!(ldml("d/M/y"), "d/M/yy");
    assert_eq!(ldml("d 'de' MMMM 'de' yyyy"), "d 'de' MMMM 'de' yyyy");
    assert_eq!(ldml("'mars' d"), "'mars' d");
    for (word, ldml_format) in [
        ("dddd d MMMM yyyy", "EEEE d MMMM yyyy"),
        ("M/d/yyyy", "M/d/yyyy"),
        ("ddd dd/MM/yyyy", "EEE dd/MM/yyyy"),
        ("d 'de' MMMM 'de' yyyy", "d 'de' MMMM 'de' yyyy"),
    ] {
        assert_eq!(ldml(word), ldml_format);
        assert_eq!(ldml_to_word(ldml_format), word);
    }
    // Times are no dates: their letters stay text, with a warning.
    let time = word_to_ldml("dd/MM/yyyy HH:mm");
    assert_eq!(time.value, "dd/MM/yyyy 'HH':'mm'");
    assert_eq!(time.warnings.len(), 1);
    assert_eq!(time.warnings[0].id, "FMT-07");
    let cases = [
        ("M/d/yyyy", en, "3/4/2026"),
        ("dddd d MMMM yyyy", fr, "mercredi 4 mars 2026"),
        ("dddd d MMMM yyyy", en, "Wednesday 4 March 2026"),
        ("ddd d MMM yyyy", fr, "mer. 4 mars 2026"),
        ("ddd, MMM d, yyyy", en, "Wed, Mar 4, 2026"),
    ];
    for (word, lang, shown) in cases {
        // As a field takes it from the control, and as the control holds it.
        for format in [ldml(word), word.to_owned()] {
            let out = format_date("2026-03-04", &format, lang);
            assert_eq!(out.value, shown, "{format}");
            assert_eq!(out.warnings, []);
            assert_eq!(
                read_date(shown, &format, lang).as_deref(),
                Some("2026-03-04")
            );
        }
    }
    assert_eq!(parse_date("jeu. 4 mars 2026", "EEE d MMM yyyy", fr), None);
}

#[test]
fn wrd_11_a_weekday_is_checked_against_the_date() {
    let fr = Some("fr");
    let format = "EEEE d MMMM yyyy";
    assert_eq!(
        parse_date("jeudi 12 novembre 2026", format, fr).as_deref(),
        Some("2026-11-12")
    );
    assert_eq!(parse_date("vendredi 12 novembre 2026", format, fr), None);
    assert_eq!(
        parse_date("JEUDI 12 NOVEMBRE 2026", format, fr).as_deref(),
        Some("2026-11-12")
    );
    // A weekday alone is no date.
    assert_eq!(parse_date("jeudi", "EEEE", fr), None);
    // A date that does not exist is neither written nor read.
    assert_eq!(
        format_date("2026-02-30", "EEEE", fr).warnings[0].id,
        "FMT-07"
    );
    assert_eq!(parse_date("lundi 30 février 2026", format, fr), None);
}

#[test]
fn d9_names_follow_the_document_else_the_variant_language() {
    assert_eq!(date_lang(Some("fr-FR"), "en"), Some("fr-FR"));
    assert_eq!(date_lang(None, "de"), Some("de"));
    assert_eq!(date_lang(None, "und"), None);
    assert_eq!(date_lang(None, "ja"), None);

    let profile = profile(vec![(
        "date",
        field("d", |f| f.format = Some("d MMMM yyyy".into())),
    )]);
    let fm = FrontMatter {
        date: Some("2026-11-12".into()),
        ..FrontMatter::default()
    };
    let text = |fm: &FrontMatter, variant: &str| {
        resolve_fields(&profile, fm, &[], false, variant)
            .unwrap()
            .value
            .remove(0)
            .text
    };
    assert_eq!(text(&fm, "es"), "12 noviembre 2026");
    assert_eq!(text(&fm, "und"), "12 November 2026");
    let french = FrontMatter {
        lang: Some("fr".into()),
        ..fm
    };
    assert_eq!(text(&french, "es"), "12 novembre 2026");
}
