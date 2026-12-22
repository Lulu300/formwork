//! The document language in the styles of the synthetic template (TPL-14).

use super::*;

/// Styles proofing in French on `Normal`, a heading and the code style, Dutch on purpose
/// on `Quote`, over English (`en-GB`) document defaults (TPL-14).
fn french_styles() -> String {
    // `attrs` start the `w:style` tag: its type, and `w:default` for `Normal`.
    let style = |attrs: &str, id: &str, name: &str, lang: &str| {
        format!(
            r#"<w:style {attrs} w:styleId="{id}"><w:name w:val="{name}"/><w:rPr><w:lang w:val="{lang}" w:eastAsia="ja-JP"/></w:rPr></w:style>"#
        )
    };
    let paragraph = r#"w:type="paragraph""#;
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles {NAMESPACES}><w:docDefaults><w:rPrDefault><w:rPr><w:lang w:val="en-GB" w:eastAsia="en-US" w:bidi="ar-SA"/></w:rPr></w:rPrDefault></w:docDefaults>{}{}{}{}</w:styles>"#,
        style(
            r#"w:type="paragraph" w:default="1""#,
            "Normal",
            "Normal",
            "fr-FR"
        ),
        style(paragraph, "Heading1", "heading 1", "fr-FR"),
        style(r#"w:type="character""#, "CodeChar", "Code Char", "fr-FR"),
        style(paragraph, "Quote", "Quote", "nl-NL"),
    )
}

/// The styles part and the warnings after [`props::set_language`] with the asked
/// language `asked` and the variant language `variant`.
fn styles_with_language(asked: Option<&str>, variant: &str) -> (String, Vec<Warning>) {
    let body = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document {NAMESPACES}><w:body><w:p/></w:body></w:document>"#
    );
    let mut package = Package::open(&build(&body, &french_styles(), None)).unwrap();
    let mut warnings = Vec::new();
    props::set_language(&mut package, &profile(), asked, variant, &mut warnings).unwrap();
    (part(&package, "word/styles.xml"), warnings)
}

/// The `w:lang` values of the styles part, defaults first.
fn languages(asked: Option<&str>, variant: &str) -> Vec<String> {
    styles_with_language(asked, variant)
        .0
        .split(r#"<w:lang w:val=""#)
        .skip(1)
        .map(|rest| rest[..rest.find('"').unwrap()].to_owned())
        .collect()
}

#[test]
fn tpl_14_the_document_language_replaces_the_template_one_in_its_styles() {
    // Defaults, Normal and the heading change; the code style and Dutch `Quote` stay.
    assert_eq!(
        languages(Some("en-US"), "fr"),
        ["en-US", "en-US", "en-US", "fr-FR", "nl-NL"]
    );
    // A bare document language takes the template's tag for it, else its usual region.
    assert_eq!(
        languages(Some("en"), "fr"),
        ["en-GB", "en-GB", "en-GB", "fr-FR", "nl-NL"]
    );
    assert_eq!(
        languages(Some("it"), "fr"),
        ["it-IT", "it-IT", "it-IT", "fr-FR", "nl-NL"]
    );
    // The East Asian language of each style stays.
    let normal = style_xml(&styles_with_language(Some("en-US"), "fr").0, "Normal");
    assert!(normal.contains(r#"<w:lang w:val="en-US" w:eastAsia="ja-JP"/>"#));
}

#[test]
fn tpl_14_without_a_document_language_the_variant_one_applies() {
    // English: the template's own English tag, from the defaults.
    assert_eq!(
        languages(None, "en"),
        ["en-GB", "en-GB", "en-GB", "fr-FR", "nl-NL"]
    );
    // A language the template lacks: its usual region, since Word proofs no bare `de`.
    assert_eq!(
        languages(None, "de"),
        ["de-DE", "de-DE", "de-DE", "fr-FR", "nl-NL"]
    );
    // Polish has a usual region; a language with none known leaves the template as it is.
    assert_eq!(
        languages(None, "pl"),
        ["pl-PL", "pl-PL", "pl-PL", "fr-FR", "nl-NL"]
    );
    // Warned, since Word would proof nothing in a bare `eo`.
    let unchanged = ["en-GB", "fr-FR", "fr-FR", "fr-FR", "nl-NL"];
    for asked in [None, Some("eo")] {
        assert_eq!(languages(asked, "eo"), unchanged);
        let warnings = styles_with_language(asked, "eo").1;
        assert_eq!(
            warnings.iter().map(|w| w.id).collect::<Vec<_>>(),
            ["TPL-14"]
        );
    }
    // The template proofs in the variant language already, or the variant has none.
    assert_eq!(languages(None, "fr"), unchanged);
    assert_eq!(languages(None, "und"), unchanged);
    assert!(styles_with_language(None, "und").1.is_empty());
}

/// A heading style proofing in English, a style that is not proofed and the code style,
/// both in English too (TPL-14).
const ENGLISH_STYLES: [&str; 3] = [
    r#"<w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:rPr><w:lang w:val="en-US" w:eastAsia="ja-JP"/></w:rPr></w:style>"#,
    r#"<w:style w:type="paragraph" w:styleId="Verbatim"><w:name w:val="Verbatim"/><w:rPr><w:noProof/><w:lang w:val="en-US"/></w:rPr></w:style>"#,
    r#"<w:style w:type="character" w:styleId="CodeChar"><w:name w:val="Code Char"/><w:rPr><w:lang w:val="en-US"/></w:rPr></w:style>"#,
];

/// A template proofing in French on `Normal`, with the styles `extra`.
fn french_template(extra: &[&str]) -> Vec<u8> {
    let body = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document {NAMESPACES}><w:body><w:p/></w:body></w:document>"#
    );
    let styles = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles {NAMESPACES}><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:rPr><w:lang w:val="fr-FR"/></w:rPr></w:style>{}</w:styles>"#,
        extra.concat()
    );
    build(&body, &styles, None)
}

/// [`profile`] with `align_proofing` set to `align`.
fn aligning(align: bool) -> Profile {
    Profile {
        align_proofing: align,
        ..profile()
    }
}

#[test]
fn tpl_14_styles_in_another_language_warn_until_the_option_aligns_them() {
    let template = french_template(&ENGLISH_STYLES);
    let warning = props::proofing_warning(&template, &aligning(false), "fr")
        .unwrap()
        .unwrap();
    assert_eq!(warning.id, "TPL-14");
    // The code style and the style that is not proofed never count.
    assert_eq!(warning.text.arg("styles"), Some("heading 2"));
    assert_eq!(warning.text.arg("lang"), Some("fr-FR"));
    assert!(
        warning.message.contains("align_proofing"),
        "{}",
        warning.message
    );
    // Silent when every proofed style agrees, and once the option is on.
    let agreeing = french_template(&ENGLISH_STYLES[1..]);
    assert_eq!(
        props::proofing_warning(&agreeing, &aligning(false), "fr").unwrap(),
        None
    );
    assert_eq!(
        props::proofing_warning(&template, &aligning(true), "fr").unwrap(),
        None
    );
    // In an English variant, the French template language is replaced: nothing to say.
    assert_eq!(
        props::proofing_warning(&template, &aligning(false), "en").unwrap(),
        None
    );
}

#[test]
fn tpl_14_align_proofing_gives_the_proofed_styles_the_document_language() {
    let template = french_template(&ENGLISH_STYLES);
    let styles = |align: bool, asked: Option<&str>| {
        let mut package = Package::open(&template).unwrap();
        let mut warnings = Vec::new();
        props::set_language(&mut package, &aligning(align), asked, "fr", &mut warnings).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        part(&package, "word/styles.xml")
    };
    let lang = |styles: &str, id: &str| {
        let style = style_xml(styles, id);
        let at = style.find(r#"<w:lang w:val=""#).unwrap() + r#"<w:lang w:val=""#.len();
        style[at..at + style[at..].find('"').unwrap()].to_owned()
    };
    // Off, as before: the heading keeps the language the template gives it.
    let off = styles(false, None);
    assert_eq!(lang(&off, "Heading2"), "en-US");
    // On, it takes the document language, its East Asian language kept; the style that
    // is not proofed and the code style keep theirs.
    let on = styles(true, None);
    assert!(style_xml(&on, "Heading2").contains(r#"<w:lang w:val="fr-FR" w:eastAsia="ja-JP"/>"#));
    assert_eq!(lang(&on, "Verbatim"), "en-US");
    assert_eq!(lang(&on, "CodeChar"), "en-US");
    // The language asked for the document wins, as for `Normal`.
    let german = styles(true, Some("de"));
    assert_eq!(lang(&german, "Normal"), "de-DE");
    assert_eq!(lang(&german, "Heading2"), "de-DE");
    assert_eq!(lang(&german, "Verbatim"), "en-US");
}
