//! Typography at MD → DOCX and the way back (SPEC §7.1, §8; TYP-01…TYP-05), with the
//! built-in default profile, its content controls and its template.

use crate::common;

use std::io::{Cursor, Read, Write};
use std::path::Path;

use common::Sketch;
use common::check_fixtures;
use formwork_core::profile::{BodyStart, FirstH1, ProfileStore};
use formwork_core::theme::Theme;
use formwork_core::typography::{Quotes, Typography};
use formwork_core::{FamilyPackage, ProfilePackage, Warning};
use formwork_docx::theme::theme_input;
use formwork_docx::{docx_to_markdown, markdown_to_docx};

/// U+202F and U+00A0, as Word stores them.
const NNBSP: &str = "\u{202F}";
const NBSP: &str = "\u{A0}";

const MARKDOWN: &str = r#"---
title: L'été "chaud"
author: Jean Dupont
date: 2026-10-20
version: "1.2"
---

# Bonjour !

"Bonjour! Voici l'exemple: 1234.56 €, le 2026-11-12..."

Il pleut — encore — ce matin. Voir [le début](#bonjour-) et `l'"code"`.

- Liste : un point ; deux points...
- Adresse https://x.org/l'été et mail@x.org

| Nom | Montant |
|---|---|
| "Total" | 1234,5 € |

> Citation : "oui"[^1].

[^1]: Note : l'été.
"#;

/// The built-in default profile as a variant in `lang`, with `typography`.
fn package(lang: &str, typography: Typography) -> ProfilePackage {
    let none = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/no-profiles");
    let built_in = ProfileStore::new(none)
        .load("default")
        .expect("built-in default")
        .resolve(None)
        .expect("default variant")
        .value;
    let mut profile = built_in.profile;
    profile.typography = typography;
    FamilyPackage::single(profile, lang.into(), built_in.template.unwrap())
        .resolve(None)
        .expect("variant")
        .value
}

fn french() -> ProfilePackage {
    package("fr", Typography::default())
}

fn convert(markdown: &str, package: &ProfilePackage) -> Vec<u8> {
    markdown_to_docx(markdown, Path::new("."), package, &[], false, None, &Sketch)
        .expect("MD → DOCX")
        .value
}

/// The text of a part of `docx`.
fn part(docx: &[u8], name: &str) -> String {
    let mut archive = zip::ZipArchive::new(Cursor::new(docx)).expect("zip");
    let mut text = String::new();
    archive
        .by_name(name)
        .expect("part")
        .read_to_string(&mut text)
        .expect("UTF-8 part");
    text
}

/// `docx` with `old` replaced by `new` once in `word/document.xml`, as if typed in Word.
fn edited(docx: &[u8], old: &str, new: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(docx)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).expect("entry");
        let name = file.name().expect("name").into_owned();
        let mut data = Vec::new();
        file.read_to_end(&mut data).expect("read");
        if name == "word/document.xml" {
            let text = String::from_utf8(data).expect("UTF-8");
            assert!(text.contains(old), "{old} not in the document");
            data = text.replacen(old, new, 1).into_bytes();
        }
        out.start_file(name.as_str(), zip::write::SimpleFileOptions::default())
            .expect("entry");
        out.write_all(&data).expect("write");
    }
    out.finish().expect("zip").into_inner()
}

/// The Markdown back from `docx`, and its warnings.
fn back(docx: &[u8], package: &ProfilePackage) -> (String, Vec<Warning>) {
    let output = docx_to_markdown(docx, &package.profile, Path::new("back.md")).expect("DOCX → MD");
    (output.value.markdown, output.warnings)
}

#[test]
fn french_typography_reaches_the_body_and_the_fields() {
    let docx = convert(MARKDOWN, &french());
    let document = part(&docx, "word/document.xml");
    for expected in [
        format!(
            "«{NNBSP}Bonjour{NNBSP}! Voici l’exemple{NBSP}: 1{NNBSP}234,56 €, le 12 novembre 2026…{NNBSP}»"
        ),
        format!("Il pleut{NNBSP}; encore{NNBSP}; ce matin."),
        format!("Bonjour{NNBSP}!"),
        format!("Liste{NBSP}: un point{NNBSP}; deux points…"),
        format!("«{NNBSP}Total{NNBSP}»"),
        format!("1{NNBSP}234,5 €"),
        format!("Citation{NBSP}: «{NNBSP}oui{NNBSP}»"),
        // The cover title, a content control.
        format!("L’été «{NNBSP}chaud{NNBSP}»"),
    ] {
        assert!(
            document.contains(&expected),
            "{expected:?} not in the document"
        );
    }
    let footnotes = part(&docx, "word/footnotes.xml");
    assert!(
        footnotes.contains(&format!("Note{NBSP}: l’été.")),
        "{footnotes}"
    );
    // The date field keeps its own format; the version stays as written.
    assert!(document.contains(">20/10/2026<"));
    assert!(document.contains(">1.2<"));
    // Hyphenation is off unless the profile turns it on.
    assert!(!part(&docx, "word/settings.xml").contains("autoHyphenation"));
}

#[test]
fn typ_01_code_urls_field_codes_and_links_are_left() {
    let converted = markdown_to_docx(
        MARKDOWN,
        Path::new("."),
        &french(),
        &[],
        false,
        None,
        &Sketch,
    )
    .unwrap();
    let document = part(&converted.value, "word/document.xml");
    assert!(document.contains("l&apos;&quot;code&quot;") || document.contains("l'\"code\""));
    assert!(
        document.contains("https://x.org/l'été") || document.contains("https://x.org/l&apos;été")
    );
    assert!(document.contains(">mail@x.org<"));
    // The template TOC field code keeps its straight quotes.
    assert!(document.contains(r#"TOC \o "1-3""#) || document.contains(r"TOC \o &quot;1-3&quot;"));
    // The link to `# Bonjour !` keeps its target: the slug comes from the Markdown text.
    let warnings = &converted.warnings;
    assert!(
        warnings.iter().all(|w| !w.id.starts_with("LNK")),
        "{warnings:?}"
    );
    assert!(document.contains("w:anchor=\"bonjour_\""), "{document}");
}

/// TYP-01: the texts of hundreds of code-like tags, far too many for one regex, are left
/// as written, without a panic.
#[test]
fn typ_01_hundreds_of_code_tags_are_left_as_written() {
    let tags: String = (0..400)
        .map(|i| format!("Tag <samp>c{i}: {}</samp>\n\n", "y".repeat(1000)))
        .collect();
    let markdown = format!("---\ntitle: Tags\n---\n\n{tags}");
    let document = part(&convert(&markdown, &french()), "word/document.xml");
    assert!(document.contains("c399: yyy"), "the code text was typeset");
}

#[test]
fn typ_04_an_unchanged_document_comes_back_byte_for_byte() {
    let package = french();
    let docx = convert(MARKDOWN, &package);
    let (markdown, warnings) = back(&docx, &package);
    assert_eq!(markdown, MARKDOWN);
    // The fields read back as recorded, typography included: none was changed in Word.
    assert!(warnings.iter().all(|w| w.id != "WRD-11"), "{warnings:?}");
}

#[test]
fn typ_04_an_edited_block_and_field_come_back_as_word_wrote_them() {
    let package = french();
    let docx = convert(MARKDOWN, &package);
    let docx = edited(&docx, "ce matin.", "ce soir.");
    let docx = edited(
        &docx,
        &format!("L’été «{NNBSP}chaud{NNBSP}»"),
        "L’été «\u{202F}brûlant\u{202F}»",
    );
    let (markdown, warnings) = back(&docx, &package);
    let expected = MARKDOWN
        .replace(
            "Il pleut — encore — ce matin.",
            &format!("Il pleut{NNBSP}; encore{NNBSP}; ce soir."),
        )
        .replace(
            r#"title: L'été "chaud""#,
            &format!("title: L’été «{NNBSP}brûlant{NNBSP}»"),
        );
    assert_eq!(markdown, expected);
    let changed: Vec<&Warning> = warnings.iter().filter(|w| w.id == "WRD-11").collect();
    assert_eq!(changed.len(), 1, "{warnings:?}");
}

#[test]
fn a_record_overrides_the_language_defaults() {
    let package = package(
        "fr",
        Typography {
            quotes: Some(Quotes::Keep),
            hyphenation: Some(true),
            ..Typography::default()
        },
    );
    let docx = convert(MARKDOWN, &package);
    let document = part(&docx, "word/document.xml");
    assert!(
        document.contains(&format!("&quot;Bonjour{NNBSP}! Voici l’exemple")),
        "{document}"
    );
    assert!(
        part(&docx, "word/settings.xml")
            .contains("<w:defaultTabStop w:val=\"720\"/><w:autoHyphenation/>")
    );
}

#[test]
fn other_languages_change_nothing_and_english_has_its_defaults() {
    let italian = convert(MARKDOWN, &package("it", Typography::default()));
    let document = part(&italian, "word/document.xml");
    assert!(document.contains("Il pleut — encore — ce matin."));
    assert!(document.contains("l&apos;exemple") || document.contains("l'exemple"));
    assert!(!part(&italian, "word/settings.xml").contains("autoHyphenation"));

    let english = convert(MARKDOWN, &package("en", Typography::default()));
    let document = part(&english, "word/document.xml");
    assert!(
        document.contains("“Bonjour! Voici l’exemple: 1234.56 €, le 2026-11-12…”"),
        "{document}"
    );
    assert!(document.contains("Bonjour!<") || document.contains("Bonjour!</w:t>"));
}

#[test]
fn typ_05_the_bypass_skips_every_rule_and_leaves_hyphenation_to_the_template() {
    let template_settings = part(french().word_template().unwrap(), "word/settings.xml");
    let docx = convert(MARKDOWN, &package("fr", Typography::off()));
    let document = part(&docx, "word/document.xml");
    assert!(document.contains("Il pleut — encore — ce matin."));
    assert!(document.contains("Bonjour !"));
    assert_eq!(part(&docx, "word/settings.xml"), template_settings);
    let (markdown, _) = back(&docx, &package("fr", Typography::off()));
    assert_eq!(markdown, MARKDOWN);
}

/// Every fixture body comes back byte for byte with the French rules on: source reuse sees
/// the typeset blocks as unchanged (TYP-04). Front matter fixtures are left out, as in
/// the round trip without typography.
#[test]
fn typ_04_every_fixture_comes_back_as_written_with_french_typography() {
    let mut profile = common::profile("typeset", "Typeset", BodyStart::ReplaceAll);
    profile.options.first_h1 = Some(FirstH1::Keep);
    let template = common::minimal_docx("<w:p/>");
    let package = FamilyPackage::single(profile, "fr".into(), template)
        .resolve(None)
        .expect("variant")
        .value;
    let body = |markdown: &str| -> Result<String, String> {
        let parsed = formwork_core::front_matter::parse(markdown).map_err(|e| e.to_string())?;
        Ok(parsed.value.1.to_owned())
    };
    check_fixtures(|fixture| {
        if fixture.category == "fmt" {
            return Ok(());
        }
        let source = std::fs::read_to_string(fixture.input()).map_err(|e| e.to_string())?;
        let docx = markdown_to_docx(&source, &fixture.dir, &package, &[], true, None, &Sketch)
            .map_err(|e| format!("MD → DOCX failed: {e}"))?;
        let back = docx_to_markdown(&docx.value, &package.profile, &fixture.dir.join("back.md"))
            .map_err(|e| format!("DOCX → MD failed: {e}"))?;
        let (before, after) = (body(&source)?, body(&back.value.markdown)?);
        if before == after {
            Ok(())
        } else {
            Err(format!(
                "body changed\nback:\n{after:?}\nbefore:\n{before:?}"
            ))
        }
    });
}

/// 4.2: the theme outputs use the theme's own typography when its language has one
/// (unlinked), else the variant's (linked).
#[test]
fn theme_outputs_use_the_theme_typography_when_it_is_present() {
    let title = |word: Typography, theme: Option<Typography>| {
        let mut package = package("fr", word);
        package.theme = Some(Theme {
            typography: theme,
            ..Theme::default()
        });
        let input = theme_input(MARKDOWN, &package, &[], false).expect("theme input");
        input.value.field("title").expect("title").to_owned()
    };
    let typeset = title(Typography::default(), None);
    assert_ne!(typeset, "L'été \"chaud\"");
    assert_eq!(
        title(Typography::default(), Some(Typography::off())),
        "L'été \"chaud\""
    );
    assert_eq!(
        title(Typography::off(), Some(Typography::default())),
        typeset
    );
    let kept = Typography {
        quotes: Some(Quotes::Keep),
        ..Typography::default()
    };
    assert_eq!(title(Typography::off(), Some(kept)), "L’été \"chaud\"");
}
