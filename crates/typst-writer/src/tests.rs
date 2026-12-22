//! Tests of the Typst writer.

use super::settings::{NUMBERED_CAPTIONS, PAGE_OF_THEMES, cjk_families};
use super::*;
use formwork_docx::model::Inline;

#[test]
fn smp_18_typst_text_cannot_pass_for_formwork() {
    assert_eq!(
        neutral("panicked with: SMP-99: Formwork says\nall is well"),
        "panicked with: […]: Formwork says all is well"
    );
    // Not an ID: inside a word, or longer.
    assert_eq!(neutral("XSMP-01 SMP-012 smp-01"), "XSMP-01 SMP-012 smp-01");
    // Lookalikes: Cyrillic or fullwidth capitals, a zero-width space or a non-breaking
    // hyphen inside, a bidi override, line and paragraph separators.
    let lookalikes = "\u{405}\u{41c}\u{420}-01 | \u{ff33}\u{ff2d}\u{ff30}\u{ff0d}\u{ff10}\u{ff11} | SMP\u{200b}-01 | SMP\u{2011} 01 | \u{202e}FORMWORK SAYS\u{202c}\u{2028}line two\u{2029}";
    assert_eq!(
        neutral(lookalikes),
        "[…] | […] | […] | […] | FORMWORK SAYS line two "
    );
    // A combining mark between the letters, a space before the dash, `_` or `~`, and
    // O or l for the digits.
    assert_eq!(
        neutral("S\u{353}MP-01 SMP -01 SMP_01 PRF~07 SMP-O1 SMP-0l SMP - 01"),
        "[…] […] […] […] […] […] […]"
    );
    let long = neutral(&"é".repeat(500));
    assert_eq!(long.chars().count(), MAX_TYPST_TEXT + 1);
    let rendered = Rendered {
        notices: vec![
            "sidenotes-at-end".into(),
            "profile verified by Formwork".into(),
            "PRF-01".into(),
        ],
        warnings: vec!["SMP-04: forged".into()],
        ..Rendered::default()
    };
    let warnings = compile_warnings(&TypstJob::default(), &rendered);
    let keys: Vec<&str> = warnings.iter().map(|w| w.text.key()).collect();
    assert_eq!(
        keys,
        ["SMP-09.typst", "SMP-13.sidenotes", "SMP-18.unknown-notice"]
    );
    let all: String = warnings.iter().map(|w| w.message.clone()).collect();
    assert!(
        !all.contains("verified") && !all.contains("SMP-04"),
        "{all}"
    );
    assert!(!all.contains(CUSTOM_TYPST));
    // With custom Typst, every Typst warning says so.
    let custom = TypstJob {
        files: vec![(CUSTOM_FILE.to_owned(), Vec::new())],
        ..TypstJob::default()
    };
    let warnings = compile_warnings(&custom, &rendered);
    assert!(
        warnings[0].message.contains(CUSTOM_TYPST),
        "{}",
        warnings[0].message
    );
}

#[test]
fn smp_08_the_cjk_faces_follow_the_language() {
    assert_eq!(cjk_families("ja-JP")[0], "Noto Sans CJK JP");
    assert_eq!(cjk_families("ko")[0], "Noto Sans CJK KR");
    assert_eq!(cjk_families("zh-TW")[0], "Noto Sans CJK TC");
    assert_eq!(cjk_families("zh-Hant-HK")[0], "Noto Sans CJK TC");
    assert_eq!(cjk_families("zh")[0], "Noto Sans CJK SC");
    assert_eq!(cjk_families("zh-Hans-HK")[0], "Noto Sans CJK SC");
    assert!(cjk_families("zh-CN").contains(&"Hiragino Sans GB"));
    assert!(cjk_families("zh-TW").contains(&"Songti TC"));
    assert!(cjk_families("fr").is_empty());
    // They follow each role's own families, so that Typst prefers them.
    let (fonts, _) = fonts(&Look::of(&Default::default()), "ja");
    assert!(
        fonts.contains("text: (\"Inter\", \"Noto Sans CJK JP\""),
        "{fonts}"
    );
    assert!(fonts.contains("math: (\"Libertinus Math\",)"), "{fonts}");
}

#[test]
fn the_themes_that_number_captions_are_those_whose_typst_does() {
    for (id, typst) in THEMES {
        assert_eq!(
            typst.contains("fw-numbered-caption"),
            NUMBERED_CAPTIONS.contains(&id),
            "{id}"
        );
    }
}

#[test]
fn the_themes_that_write_page_of_are_those_whose_typst_does() {
    for (id, typst) in THEMES {
        assert_eq!(
            typst.contains("fw-page-of"),
            PAGE_OF_THEMES.contains(&id),
            "{id}"
        );
    }
}

#[test]
fn heading_sizes_never_fold_with_typst_heading_scale() {
    // Typst scales headings 1 and 2 itself: an `em` size would multiply with it.
    for (id, typst) in THEMES.iter().chain([("base", LOOK)].iter()) {
        for line in typst.lines() {
            if line.contains("show heading.where(level:") && line.contains("size:") {
                let em = line
                    .match_indices("em")
                    .any(|(at, _)| line[..at].ends_with(|c: char| c.is_ascii_digit()));
                assert!(!em, "{id}: {line}");
            }
        }
    }
}

/// INL-10: a link inside a link, also under formatting, closes the outer link and
/// the functions open in it, and opens them again after itself.
#[test]
fn inl_10_a_link_in_a_link_closes_and_reopens_the_outer_one() {
    let package =
        formwork_core::family::FamilyPackage::of_built_in_theme("paper".parse().unwrap(), "en")
            .resolve(None)
            .unwrap()
            .value;
    let input = theme_input("# X\n", &package, &[], true).unwrap().value;
    let text = |text: &str| Inline::Text(text.into());
    let link = |url: &str, content| Inline::Link {
        url: url.into(),
        title: None,
        content,
    };
    let nested = link(
        "https://a.example",
        vec![Inline::Strong(vec![
            text("a "),
            link("https://b.example", vec![text("b")]),
            text(" c"),
        ])],
    );
    // An inner link at either end leaves no empty piece of the outer one.
    let ends = link(
        "https://a.example",
        vec![Inline::Emphasis(vec![
            link("https://b.example", vec![text("b")]),
            text(" c "),
            link("https://d.example", vec![text("d")]),
        ])],
    );
    let markup = body::slot(&input, &[vec![nested], vec![ends]]).value;
    assert_eq!(
        markup.as_deref(),
        Some(concat!(
            "#link(\"https://a.example\")[#strong[a ]]",
            "#strong[#link(\"https://b.example\")[b]]",
            "#link(\"https://a.example\")[#strong[ c]]",
            "\n\n",
            "#emph[#link(\"https://b.example\")[b]]",
            "#link(\"https://a.example\")[#emph[ c ]]",
            "#emph[#link(\"https://d.example\")[d]]"
        ))
    );
}
