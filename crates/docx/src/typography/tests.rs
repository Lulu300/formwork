use formwork_core::typography::{Dates, EmDash, Numbers, Quotes, SpaceBefore, TypographyRules};

use super::*;
use crate::parse_markdown;

/// `~` stands for U+00A0 and `^` for U+202F, so expected texts stay readable.
fn ws(text: &str) -> String {
    text.replace('~', "\u{A0}").replace('^', "\u{202F}")
}

/// A typographer for `lang`: the defaults of `base` changed by `change`.
fn made(base: &str, lang: &str, change: impl FnOnce(&mut TypographyRules)) -> Typographer {
    let mut rules = TypographyRules::defaults(base);
    change(&mut rules);
    let made = Typographer::new(rules, lang);
    assert!(made.warnings.is_empty(), "{:?}", made.warnings);
    made.value
}

/// The defaults of `lang`, changed by `change`.
fn rules(lang: &str, change: impl FnOnce(&mut TypographyRules)) -> Typographer {
    made(lang, lang, change)
}

/// Only the rules set by `change` are on, in `lang`.
fn only(lang: &str, change: impl FnOnce(&mut TypographyRules)) -> Typographer {
    made("und", lang, change)
}

fn fr() -> Typographer {
    rules("fr", |_| {})
}

/// The text of one paragraph after the rules.
fn apply(typographer: &Typographer, text: &str) -> String {
    typographer.text(text, true)
}

/// The blocks of `markdown` after the rules.
fn typeset(typographer: &Typographer, markdown: &str) -> Vec<crate::model::Block> {
    let mut blocks = parse_markdown(markdown).value;
    typographer.apply(&mut blocks);
    blocks
}

/// Asserts that each text comes out unchanged.
fn unchanged(typographer: &Typographer, texts: &[&str]) {
    for text in texts {
        assert_eq!(apply(typographer, text), *text, "{text:?} must stay as is");
    }
}

// ---- Dates and numbers catalogue (TYP-03): written before the rules ----

fn dates(format: &str) -> Typographer {
    only("fr", |r| r.dates = Dates::Format(format.into()))
}

fn numbers(style: Numbers) -> Typographer {
    only("fr", |r| r.numbers = style)
}

#[test]
fn typ_03_unambiguous_dates_are_rewritten() {
    let t = dates("d MMMM yyyy");
    assert_eq!(apply(&t, "le 2026-11-12."), "le 12 novembre 2026.");
    assert_eq!(apply(&t, "2026-11-02"), "2 novembre 2026");
    assert_eq!(apply(&t, "(2026-11-12)"), "(12 novembre 2026)");
    assert_eq!(apply(&t, "le 03 novembre 2026"), "le 3 novembre 2026");
    assert_eq!(apply(&t, "le 3 Novembre 2026"), "le 3 novembre 2026");
    assert_eq!(apply(&t, "12 novembre 2026"), "12 novembre 2026");
    let iso = dates("yyyy-MM-dd");
    assert_eq!(apply(&iso, "le 12 novembre 2026"), "le 2026-11-12");
    let english = only("en", |r| r.dates = Dates::Format("dd/MM/yyyy".into()));
    assert_eq!(apply(&english, "On November 12, 2026."), "On 12/11/2026.");
    assert_eq!(apply(&english, "On 12 November 2026."), "On 12/11/2026.");
}

#[test]
fn typ_03_doubtful_dates_stay() {
    let t = dates("d MMMM yyyy");
    unchanged(
        &t,
        &[
            "03/04/2026",
            "12.11.2026",
            "11/12/26",
            "2026-13-01",
            "2026-02-30",
            "2026-11-12T10:00",
            "REF-2026-11-12",
            "2026-11-12-draft",
            "file_2026-11-12",
            "v2026-11-12",
            "1er novembre 2026",
            "novembre 2026",
            "12 brumaire 2026",
            "2026-11",
        ],
    );
    // The language's month names only: an English date in a French variant stays.
    unchanged(&t, &["November 12, 2026"]);
}

#[test]
fn typ_03_unambiguous_numbers_are_rewritten() {
    let t = numbers(Numbers::French);
    assert_eq!(apply(&t, "1234,56"), ws("1^234,56"));
    assert_eq!(apply(&t, "1234.56 €"), ws("1^234,56 €"));
    assert_eq!(apply(&t, "$1234.56"), ws("$1^234,56"));
    assert_eq!(apply(&t, "12.5 %"), "12,5 %");
    assert_eq!(apply(&t, "1,234.56"), ws("1^234,56"));
    assert_eq!(apply(&t, "1.234,56"), ws("1^234,56"));
    assert_eq!(apply(&t, "1,234,567"), ws("1^234^567"));
    assert_eq!(apply(&t, &ws("1~234,5")), ws("1^234,5"));
    assert_eq!(apply(&t, "0,5"), "0,5");
    assert_eq!(apply(&t, "soit 3,14."), "soit 3,14.");
    assert_eq!(apply(&t, "(1234,56)"), ws("(1^234,56)"));

    let german = numbers(Numbers::German);
    assert_eq!(apply(&german, "1234,56 €"), "1.234,56 €");
    assert_eq!(apply(&german, "1,234,567"), "1.234.567");
    let english = numbers(Numbers::English);
    assert_eq!(apply(&english, "1234,56 €"), "1,234.56 €");
    assert_eq!(apply(&english, "0,5 %"), "0.5 %");
    assert_eq!(apply(&english, &ws("1^234^567")), "1,234,567");
    assert_eq!(apply(&english, "1.234,56"), "1,234.56");
    let plain = numbers(Numbers::Plain);
    assert_eq!(apply(&plain, "1,234.56"), "1234,56");
    assert_eq!(apply(&plain, "1.234.567,8"), "1234567,8");
}

#[test]
fn typ_03_doubtful_numbers_stay() {
    for style in [
        Numbers::French,
        Numbers::German,
        Numbers::English,
        Numbers::Plain,
    ] {
        unchanged(
            &numbers(style),
            &[
                // A separator that could be either.
                "1,234",
                "1.234",
                // Versions and section numbers.
                "1.2",
                "version 1.2",
                "v2.0.1",
                "2.0.1",
                "see 3.2.",
                // Years, codes, postal codes, integers without separators.
                "2026",
                "en 2026",
                "12345",
                "75001 Paris",
                "ISO 9001:2015",
                // IP addresses and phone numbers.
                "192.168.1.1",
                "+33 1 23 45 67 89",
                "01 23 45 67 89",
                "06.12.34.56.78",
                // Codes and identifiers, numbers glued to letters.
                "ABC-1234,5",
                "A4",
                "12kg",
                "1234,5kg",
                "1.5x",
                "#1234,5",
                "id_1234,5",
                // Times, ratios and other digit:digit forms.
                "14:30",
                "1:1000",
                // Repeated dots, broken groups, spaces that may part two numbers.
                "1.234.567",
                "12,345,67",
                "1,234.5.6",
                "1 234,56",
                // Negative numbers and ranges.
                "-12,5",
                "10-20",
                "2020–2026",
                // A date the dates rule left.
                "12/11/2026",
            ],
        );
    }
    // Outside French, a lone comma without a currency or percent sign may part two
    // numbers: a pair, coordinates, a list.
    for style in [Numbers::German, Numbers::English, Numbers::Plain] {
        unchanged(
            &numbers(style),
            &["(3,4)", "3,14", "1,5 and 2,5", "48,8566", "0,5", "1234,56"],
        );
    }
}

#[test]
fn typ_03_dates_and_numbers_skip_code_and_urls() {
    let t = rules("fr", |_| {});
    let blocks = typeset(
        &t,
        "`2026-11-12` and `1234,56` at <https://x.org/2026-11-12/1234,56>\n",
    );
    let text = crate::write::plain_text(match &blocks[0] {
        crate::model::Block::Paragraph(content) => content,
        _ => unreachable!(),
    });
    assert_eq!(
        text,
        "2026-11-12 and 1234,56 at https://x.org/2026-11-12/1234,56"
    );
}

// ---- Each rule and each choice on the mockup's sample sentence ----

const SAMPLE: &str = r#""Bonjour! Voici l'exemple: 1234.56 €, le 2026-11-12...""#;

#[test]
fn the_sample_sentence_under_each_language_default() {
    assert_eq!(
        apply(&fr(), SAMPLE),
        ws("«^Bonjour^! Voici l’exemple~: 1^234,56 €, le 12 novembre 2026…^»")
    );
    assert_eq!(
        apply(&rules("en", |_| {}), SAMPLE),
        "“Bonjour! Voici l’exemple: 1234.56 €, le 2026-11-12…”"
    );
    assert_eq!(
        apply(&rules("de", |_| {}), SAMPLE),
        "„Bonjour! Voici l’exemple: 1234.56 €, le 2026-11-12…“"
    );
    unchanged(&rules("it", |_| {}), &[SAMPLE]);
}

#[test]
fn space_before_choices() {
    let text = "Bonjour ! Voici : un test ; vraiment ?";
    let with = |space| apply(&only("fr", |r| r.space_before = space), text);
    assert_eq!(
        with(SpaceBefore::Thin),
        ws("Bonjour^! Voici~: un test^; vraiment^?")
    );
    assert_eq!(
        with(SpaceBefore::Nbsp),
        ws("Bonjour~! Voici~: un test~; vraiment~?")
    );
    assert_eq!(
        with(SpaceBefore::NoSpace),
        "Bonjour! Voici: un test; vraiment?"
    );
    assert_eq!(with(SpaceBefore::Keep), text);
    let thin = only("fr", |r| r.space_before = SpaceBefore::Thin);
    assert_eq!(apply(&thin, "Quoi?!"), ws("Quoi^?!"));
    assert_eq!(apply(&thin, "Note: voir"), ws("Note~: voir"));
    // Not punctuation: times, ratios, words joined by a colon, a mark that starts the text.
    unchanged(
        &thin,
        &["14:30", "3 : 2", "std::vec", "a:b", "?", "! important"],
    );
}

#[test]
fn quotes_choices() {
    let text = r#"Il dit "oui" puis " non "."#;
    let with = |quotes| apply(&only("fr", |r| r.quotes = quotes), text);
    assert_eq!(with(Quotes::French), ws("Il dit «^oui^» puis «^non^»."));
    assert_eq!(with(Quotes::English), "Il dit “oui” puis “non”.");
    assert_eq!(with(Quotes::German), "Il dit „oui“ puis „non“.");
    assert_eq!(with(Quotes::Keep), text);
    let french = only("fr", |r| r.quotes = Quotes::French);
    // Guillemets typed by hand get their thin spaces.
    assert_eq!(apply(&french, "« oui »"), ws("«^oui^»"));
    assert_eq!(apply(&french, "«oui»"), ws("«^oui^»"));
    // An unpaired quote, an inch mark: left as they are.
    unchanged(&french, &[r#"un écran 12" large"#, r#"il dit "oui"#]);
    let english = only("en", |r| r.quotes = Quotes::English);
    assert_eq!(apply(&english, "'yes', she said"), "‘yes’, she said");
}

#[test]
fn nested_quotes_take_the_second_level_marks() {
    let text = r#""il dit "non" enfin""#;
    let with = |quotes| apply(&only("fr", |r| r.quotes = quotes), text);
    assert_eq!(with(Quotes::French), ws("«^il dit “non” enfin^»"));
    assert_eq!(with(Quotes::English), "“il dit ‘non’ enfin”");
    assert_eq!(with(Quotes::German), "„il dit ‚non‘ enfin“");
    // A third level takes the first-level marks again.
    let english = only("en", |r| r.quotes = Quotes::English);
    assert_eq!(apply(&english, r#""a "b "c" b" a""#), "“a ‘b “c” b’ a”");
    // Quotes that do not pair up are all left as written.
    for quotes in [Quotes::French, Quotes::English, Quotes::German] {
        unchanged(
            &only("fr", |r| r.quotes = quotes),
            &[
                r#""il dit "non" enfin"#,
                r#"il dit "non"" enfin"#,
                r#""a" 12" b"#,
            ],
        );
    }
}

#[test]
fn single_quotes_pair_as_second_level_quotes() {
    let with = |quotes| {
        apply(
            &only("fr", |r| {
                r.quotes = quotes;
                r.apostrophe = true;
            }),
            "il dit 'oui', l'été",
        )
    };
    assert_eq!(with(Quotes::French), "il dit “oui”, l’été");
    assert_eq!(with(Quotes::English), "il dit ‘oui’, l’été");
    assert_eq!(with(Quotes::German), "il dit ‚oui‘, l’été");
    // Without a quotes rule, the pair stays as written; the apostrophe still changes.
    assert_eq!(with(Quotes::Keep), "il dit 'oui', l’été");
    // Inside double quotes.
    let french = only("fr", |r| {
        r.quotes = Quotes::French;
        r.apostrophe = true;
    });
    assert_eq!(apply(&french, r#""il dit 'oui'""#), ws("«^il dit “oui”^»"));
    // A single quote that closes nothing is an apostrophe.
    assert_eq!(apply(&french, "the students' books"), "the students’ books");
    // A quoted phrase pairs, at each level of each language.
    for (quotes, expected) in [
        (Quotes::French, "un “mot cité” ici"),
        (Quotes::English, "un ‘mot cité’ ici"),
        (Quotes::German, "un ‚mot cité‘ ici"),
    ] {
        let t = only("fr", |r| {
            r.quotes = quotes;
            r.apostrophe = true;
        });
        assert_eq!(apply(&t, "un 'mot cité' ici"), expected);
    }
}

#[test]
fn typ_03_single_quotes_in_doubt_are_apostrophes() {
    for quotes in [
        Quotes::French,
        Quotes::English,
        Quotes::German,
        Quotes::Keep,
    ] {
        let t = only("en", |r| {
            r.quotes = quotes;
            r.apostrophe = true;
        });
        for (text, expected) in [
            // Elisions, possessives and decades: apostrophes.
            (
                "Back in the '90s, the students' books",
                "Back in the ’90s, the students’ books",
            ),
            ("rock 'n' roll", "rock ’n’ roll"),
            // A foot mark after a digit stays.
            ("'tis 5' long", "’tis 5' long"),
            ("a 5' board and 'tis", "a 5' board and ’tis"),
            // A pair across two sentences, or with a stray quote in the paragraph: none
            // pairs.
            ("'Yes. No' he said", "’Yes. No’ he said"),
            (
                "'yes' and the students' books",
                "’yes’ and the students’ books",
            ),
        ] {
            assert_eq!(apply(&t, text), expected, "{quotes:?}: {text:?}");
        }
    }
}

#[test]
fn apostrophe_and_ellipsis() {
    let apostrophe = only("fr", |r| r.apostrophe = true);
    assert_eq!(apply(&apostrophe, "l'été, don't"), "l’été, don’t");
    assert_eq!(apply(&apostrophe, "'tis"), "’tis");
    unchanged(&apostrophe, &["5'", "a ' b"]);
    let ellipsis = only("fr", |r| r.ellipsis = true);
    assert_eq!(apply(&ellipsis, "Et puis..."), "Et puis…");
    unchanged(&ellipsis, &["....", ".."]);
    let off = only("fr", |r| {
        r.apostrophe = false;
        r.ellipsis = false;
    });
    unchanged(&off, &["l'été..."]);
}

#[test]
fn em_dash_choices() {
    let text = "Il pleut — encore — ce matin";
    let with = |dash| apply(&only("fr", |r| r.em_dash = dash), text);
    assert_eq!(with(EmDash::Keep), text);
    assert_eq!(with(EmDash::Semicolon), "Il pleut; encore; ce matin");
    assert_eq!(with(EmDash::Comma), "Il pleut, encore, ce matin");
    assert_eq!(with(EmDash::Colon), "Il pleut: encore: ce matin");
    assert_eq!(with(EmDash::EnDash), "Il pleut – encore – ce matin");
    assert_eq!(with(EmDash::Parentheses), "Il pleut (encore) ce matin");
    let parentheses = only("fr", |r| r.em_dash = EmDash::Parentheses);
    assert_eq!(
        apply(&parentheses, "Il pleut — encore. Puis"),
        "Il pleut (encore). Puis"
    );
    // Dashes pair up within their sentence only.
    assert_eq!(
        apply(&parentheses, "Il pleut — encore. Puis il neige — beaucoup."),
        "Il pleut (encore). Puis il neige (beaucoup)."
    );
    assert_eq!(
        apply(
            &parentheses,
            "Il pleut — encore — ce matin. Puis il neige — beaucoup !"
        ),
        "Il pleut (encore) ce matin. Puis il neige (beaucoup) !"
    );
    // Three dashes in a sentence: the third closes at the end of the sentence.
    assert_eq!(apply(&parentheses, "A — b — c — d. E"), "A (b) c (d). E");
    // A lone dash in a sentence that ends in code stays.
    let code = typeset(&parentheses, "A — b `c`\n");
    assert_eq!(code, parse_markdown("A — b `c`\n").value);
    // With French spacing, the semicolon gets its thin space.
    assert_eq!(apply(&fr(), "Il pleut — encore"), ws("Il pleut^; encore"));
}

#[test]
fn em_dash_only_as_punctuation() {
    for dash in [
        EmDash::Semicolon,
        EmDash::Comma,
        EmDash::Colon,
        EmDash::EnDash,
        EmDash::Parentheses,
    ] {
        unchanged(
            &only("fr", |r| r.em_dash = dash),
            &[
                // Ranges and compounds: no spaces around the dash.
                "1990—2000",
                "pages 10—20",
                "Jean—Paul",
                // Not between words: the start or the end of the text.
                "— Bonjour, dit-il.",
                "Fin —",
                // An en dash or a hyphen is not an em dash.
                "A – B",
                "A - B",
            ],
        );
    }
}

// ---- Exclusions (TYP-01) ----

/// The paragraph texts of `markdown` after French typography, code kept apart.
fn typed(markdown: &str) -> Vec<crate::model::Block> {
    typeset(&fr(), markdown)
}

#[test]
fn typ_01_code_urls_and_emails_are_left() {
    use crate::model::{Block, Inline};
    let blocks = typed(
        "Voir `a: \"b\"...` et https://x.org/a?b=1:2 ou <mail@x.org> : \"ok\"\n\n\
         ```\nlet a = \"b\"; // l'été...\n```\n",
    );
    let Block::Paragraph(content) = &blocks[0] else {
        panic!("{blocks:?}")
    };
    assert_eq!(content[1], Inline::Code("a: \"b\"...".into()));
    let text = crate::write::plain_text(content);
    assert!(text.contains("https://x.org/a?b=1:2"), "{text}");
    assert!(text.contains("mail@x.org"), "{text}");
    assert!(text.ends_with(&ws("~: «^ok^»")), "{text}");
    assert_eq!(
        blocks[1],
        Block::CodeBlock {
            language: None,
            code: "let a = \"b\"; // l'été...".into()
        }
    );
    // Bare URLs and addresses inside plain text.
    unchanged(
        &fr(),
        &[
            "ftp://x.org/a...b",
            "www.x.org/l'été",
            "jean.o'neil@x.org",
            "mailto:a@x.org?subject=Hi!",
        ],
    );
}

#[test]
fn typ_01_link_targets_and_titles_are_left() {
    use crate::model::{Block, Inline};
    let blocks = typed("[l'été...](https://x.org/l'été... \"l'été\")\n");
    let Block::Paragraph(content) = &blocks[0] else {
        panic!()
    };
    assert_eq!(
        content[0],
        Inline::Link {
            url: "https://x.org/l'été...".into(),
            title: Some("l'été".into()),
            content: vec![Inline::Text("l’été…".into())],
        }
    );
}

#[test]
fn typ_01_comments_and_math_are_left_and_html_text_is_typeset() {
    use crate::model::{Block, Inline};
    let blocks = typed(
        "<!-- l'été... -->\n\n<table><tr><td rowspan=\"2\">l'été...</td><td>a</td></tr>\
         <tr><td>\"b\"</td></tr></table>\n\n\
         Texte <!-- \"a\" --> fin\n",
    );
    assert_eq!(blocks[0], Block::Comment("l'été...".into()));
    // A merged-cell table: its cells are typeset, its tags and attributes are not.
    let Block::Html(html) = &blocks[1] else {
        panic!("{blocks:?}")
    };
    assert!(html.contains(r#"<td rowspan="2">l’été…</td>"#), "{html}");
    assert!(html.contains(&ws("<td>«^b^»</td>")), "{html}");
    let Block::Paragraph(content) = &blocks[2] else {
        panic!()
    };
    assert_eq!(content[1], Inline::Comment("\"a\"".into()));
}

#[test]
fn rules_reach_every_kind_of_body_text() {
    use crate::model::{Block, Inline};
    let blocks = typed(
        "# L'été\n\n- l'été\n\n> l'été\n\n| l'été |\n|---|\n| l'été |\n\n\
         Note[^1] et **l**'été\n\n[^1]: l'été\n",
    );
    let mut texts = Vec::new();
    crate::write::visit_blocks(&blocks, &mut |block| match block {
        Block::Heading { content, .. } | Block::Paragraph(content) => {
            texts.push(crate::write::plain_text(content));
        }
        Block::Table(table) => {
            for cell in table.header.iter().chain(table.rows.iter().flatten()) {
                texts.push(crate::write::plain_text(cell));
            }
        }
        _ => {}
    });
    assert!(texts.iter().all(|text| !text.contains('\'')), "{texts:?}");
    assert_eq!(texts.len(), 7, "{texts:?}");
    // The apostrophe sees the letter in the run before it.
    let Block::Paragraph(content) = &blocks[4] else {
        panic!()
    };
    assert!(
        content.contains(&Inline::Text("’été".into())),
        "{content:?}"
    );
}

#[test]
fn a_bad_date_format_turns_the_dates_rule_off_with_a_warning() {
    let mut rules = TypographyRules::defaults("fr");
    rules.dates = Dates::Format("dd MMMMM yyyy".into());
    let made = Typographer::new(rules, "fr");
    assert_eq!(made.warnings[0].id, "FMT-07");
    unchanged(&made.value, &["le 2026-11-12"]);
}

// ---- Hyphenation (TYP-05) ----

const SETTINGS_REL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings";
const W: &str =
    r#"<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#;

/// The built-in template, with `settings` as its settings part.
fn template_with(settings: &str) -> Package {
    let family = formwork_core::family::built_in_default().unwrap();
    let template = family.templates.values().next().unwrap();
    let mut package = Package::open(template).unwrap();
    package.set_part("word/settings.xml", settings.as_bytes().to_vec());
    package
}

fn settings(package: &Package) -> &str {
    package.part_str("word/settings.xml").unwrap()
}

#[test]
fn typ_05_hyphenation_goes_after_the_settings_that_come_before_it() {
    let mut package = template_with(&format!(
        r#"{W}<w:zoom w:percent="100"/><w:defaultTabStop w:val="720"/><w:compat/></w:settings>"#
    ));
    set_hyphenation(&mut package, true).unwrap();
    set_hyphenation(&mut package, true).unwrap();
    assert_eq!(
        settings(&package),
        format!(
            r#"{W}<w:zoom w:percent="100"/><w:defaultTabStop w:val="720"/><w:autoHyphenation/><w:compat/></w:settings>"#
        )
    );
    set_hyphenation(&mut package, false).unwrap();
    assert_eq!(
        settings(&package),
        format!(
            r#"{W}<w:zoom w:percent="100"/><w:defaultTabStop w:val="720"/><w:compat/></w:settings>"#
        )
    );
}

#[test]
fn typ_05_hyphenation_replaces_the_template_setting() {
    let mut package = template_with(&format!(
        r#"{W}<w:compat/><w:autoHyphenation w:val="false"/></w:settings>"#
    ));
    set_hyphenation(&mut package, true).unwrap();
    assert_eq!(
        settings(&package),
        format!(r#"{W}<w:compat/><w:autoHyphenation/></w:settings>"#)
    );
    let mut empty = template_with(&format!("{W}</w:settings>"));
    set_hyphenation(&mut empty, true).unwrap();
    assert_eq!(
        settings(&empty),
        format!("{W}<w:autoHyphenation/></w:settings>")
    );
}

#[test]
fn typ_05_a_template_without_settings_gets_them_only_to_turn_hyphenation_on() {
    let without = || {
        let mut package = template_with("");
        let rels = "word/_rels/document.xml.rels";
        let link =
            format!(r#"<Relationship Id="rId5" Type="{SETTINGS_REL}" Target="settings.xml"/>"#);
        let kept = package.part_str(rels).unwrap().replace(&link, "");
        package.set_part(rels, kept.into_bytes());
        package
    };
    let mut off = without();
    set_hyphenation(&mut off, false).unwrap();
    assert_eq!(off.main_related(SETTINGS_REL).unwrap(), None);
    let mut on = without();
    set_hyphenation(&mut on, true).unwrap();
    let part = on.main_related(SETTINGS_REL).unwrap().unwrap();
    assert!(on.part_str(&part).unwrap().contains("<w:autoHyphenation/>"));
}

#[test]
fn typ_01_code_like_html_tags_are_left_and_other_tags_typeset() {
    let markdown = "Voir <samp>l'été...</samp>, <var>a's</var> et <span title=\"x\">c'est...</span> ici.\n\n\
                    <pre>\nlet a = \"b\"; // l'été...\n</pre>\n\n\
                    <div><code>x: \"y\"</code> puis c'est fini...</div>\n";
    let typographer = fr().keep_code_tags(markdown);
    let blocks = typeset(&typographer, markdown);
    let texts: Vec<String> = blocks
        .iter()
        .map(|block| match block {
            crate::model::Block::Paragraph(content) => crate::write::plain_text(content),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(texts[0], "Voir l'été..., a's et c’est… ici.");
    assert!(
        texts[1].contains("let a = \"b\"; // l'été..."),
        "{:?}",
        texts[1]
    );
    assert!(texts[2].contains("x: \"y\""), "{:?}", texts[2]);
    assert!(texts[2].ends_with("puis c’est fini…"), "{:?}", texts[2]);
}

/// [`Line::apply`] as it was: one `Vec::splice` per edit, from the last.
fn apply_by_splice(line: &mut Line, mut edits: Vec<Edit>) {
    edits.sort_by_key(|(range, _)| Reverse(range.start));
    let mut limit = usize::MAX;
    for (range, text) in edits {
        if range.end > limit {
            continue;
        }
        let neighbour = if range.is_empty() {
            [Some(range.start), range.start.checked_sub(1)]
                .into_iter()
                .flatten()
                .find_map(|i| line.chars.get(i).and_then(|ch| ch.slot))
        } else {
            line.chars[range.start].slot
        };
        let Some(slot) = neighbour else {
            continue;
        };
        limit = range.start;
        let new = text.chars().map(|c| Ch {
            c,
            slot: Some(slot),
            free: true,
        });
        line.chars.splice(range, new);
    }
}

#[test]
fn edits_made_in_one_pass_are_those_made_one_by_one() {
    let mut seed: u64 = 11;
    let mut next = |below: usize| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as usize % below
    };
    for _ in 0..3000 {
        let chars: Vec<Ch> = (0..next(8))
            .map(|i| Ch {
                c: char::from(b'a' + i as u8),
                slot: (next(4) > 0).then(|| next(3)),
                free: true,
            })
            .collect();
        let edits: Vec<Edit> = (0..next(5))
            .map(|_| {
                let start = next(chars.len() + 1);
                let end = start + next(chars.len() + 1 - start).min(2);
                let text = ["", "X", "YZ"][next(3)].to_owned();
                (start..end, text)
            })
            .collect();
        let (mut fast, mut slow) = (
            Line {
                chars: chars.clone(),
            },
            Line { chars },
        );
        fast.apply(edits.clone());
        apply_by_splice(&mut slow, edits.clone());
        let view = |line: &Line| -> Vec<(char, Option<usize>)> {
            line.chars.iter().map(|ch| (ch.c, ch.slot)).collect()
        };
        assert_eq!(view(&fast), view(&slow), "{edits:?}");
    }
}

#[test]
fn typ_01_many_rules_in_one_paragraph_run_in_linear_time() {
    let typographer = fr().keep_code_tags(&"<code>x'y</code> <kbd>a — b</kbd> ".repeat(2000));
    let time = |count: usize| {
        let text = "l'été — « x » \"a\" 'bb' 1234,5 € 2026-11-12... ok ; ".repeat(count);
        let start = std::time::Instant::now();
        typographer.text(&text, true);
        start.elapsed().as_secs_f64()
    };
    time(100);
    let (small, large) = (time(1000), time(2000));
    // Quadratic work would take 4 times as long; leave room for a busy machine.
    assert!(large < small * 3.0 + 0.05, "{small} s, then {large} s");
}
