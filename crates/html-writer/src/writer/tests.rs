//! Tests of the page body writer.

use formwork_docx::model::Inline;

use super::inline::{comment_text, unsafe_scheme};
use super::svg::{inline_svg, with_view_box};
use super::*;

#[test]
fn escape_covers_text_and_attributes() {
    assert_eq!(
        escape(r#"<a href="x">&'"#),
        "&lt;a href=&quot;x&quot;&gt;&amp;&#39;"
    );
}

#[test]
fn inline_svg_scopes_every_id_and_its_references() {
    let svg = r##"<?xml version="1.0"?><svg width="10" height="5"><defs><g id="a"/><g id="a1"/><g id="a.b"/></defs><use href="#a"/><use xlink:href="#a1"/><rect fill="url(#a)" stroke="url(#a1)" style="fill:url(#a.b)"/><use href="#a-x"/><use href="#other"/></svg>"##;
    let scoped = inline_svg(svg, 2);
    assert!(
        scoped.starts_with(r#"<svg viewBox="0 0 10 5" "#),
        "{scoped}"
    );
    for expected in [
        r#"id="fw-d2-a""#,
        r#"id="fw-d2-a1""#,
        r#"id="fw-d2-a.b""#,
        r##"href="#fw-d2-a""##,
        r##"xlink:href="#fw-d2-a1""##,
        "url(#fw-d2-a)",
        "url(#fw-d2-a1)",
        "url(#fw-d2-a.b)",
        // A longer name that merely starts with an id is no reference to it.
        r##"href="#a-x""##,
        r##"href="#other""##,
    ] {
        assert!(scoped.contains(expected), "missing {expected}\n{scoped}");
    }
    assert_eq!(inline_svg("<svg/>", 1), "<svg/>");
}

#[test]
fn smp_11_only_safe_schemes_are_links() {
    for url in [
        "https://acme.example",
        "mailto:a@acme.example",
        "#intro",
        "docs/a.md",
    ] {
        assert_eq!(unsafe_scheme(url), None, "{url}");
    }
    for (url, scheme) in [
        ("javascript:alert(1)", "javascript"),
        ("  JavaScript:alert(1)", "javascript"),
        ("java\tscript:alert(1)", "javascript"),
        ("data:text/html,<script>", "data"),
        ("vbscript:x", "vbscript"),
    ] {
        assert_eq!(unsafe_scheme(url).as_deref(), Some(scheme), "{url}");
    }
}

#[test]
fn smp_01_comments_cannot_end_early() {
    assert_eq!(comment_text(" a --> <script> "), " a -- > <script> ");
    assert_eq!(comment_text("x--!>y<!--z"), "x--! >y<! --z");
    assert_eq!(comment_text(">a-"), " >a- ");
    assert_eq!(comment_text(" plain "), " plain ");
}

#[test]
fn mer_01_diagram_ids_are_prefixed_with_their_references() {
    let svg = r##"<?xml version="1.0"?><svg id="m"><marker id="arrow"/><path marker-end="url(#arrow)"/><style>#m .a{}</style><use href="#arrow-head"/><g id="arrow-head"/></svg>"##;
    let inlined = inline_svg(svg, 2);
    assert!(inlined.starts_with("<svg id=\"fw-d2-m\">"), "{inlined}");
    assert!(inlined.contains("url(#fw-d2-arrow)"), "{inlined}");
    assert!(inlined.contains("#fw-d2-m .a"), "{inlined}");
    assert!(inlined.contains("href=\"#fw-d2-arrow-head\""), "{inlined}");
    assert!(inlined.contains("id=\"fw-d2-arrow-head\""), "{inlined}");
    assert!(
        inlined.starts_with("<svg id="),
        "a size-less root is left as is"
    );
    assert_eq!(
        with_view_box("<svg width=\"766\" height=\"98.5\"><g/></svg>"),
        "<svg viewBox=\"0 0 766 98.5\" width=\"766\" height=\"98.5\"><g/></svg>"
    );
    let boxed = "<svg viewBox=\"0 0 1 1\" width=\"5\" height=\"5\"/>";
    assert_eq!(with_view_box(boxed), boxed);
}

/// INL-10: a link inside a link, also under formatting, closes the outer link and
/// the elements open in it, and opens them again after itself.
#[test]
fn inl_10_a_link_in_a_link_closes_and_reopens_the_outer_one() {
    let package =
        formwork_core::family::FamilyPackage::of_built_in_theme("paper".parse().unwrap(), "en")
            .resolve(None)
            .unwrap()
            .value;
    let input = formwork_docx::theme::theme_input("# X\n", &package, &[], true)
        .unwrap()
        .value;
    let theme = package.theme.clone().unwrap_or_default();
    let words = Words::of(&theme, &package, "en");
    let mut writer = Writer::new(
        &input,
        &package,
        Path::new("."),
        &words,
        &formwork_core::diagram::NoRenderer,
    )
    .unwrap();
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
    assert_eq!(
        writer.inlines(&[nested]),
        concat!(
            "<a href=\"https://a.example\"><strong>a </strong></a>",
            "<strong><a href=\"https://b.example\">b</a></strong>",
            "<a href=\"https://a.example\"><strong> c</strong></a>"
        )
    );
    // An inner link at either end leaves no empty piece of the outer one.
    let ends = link(
        "https://a.example",
        vec![link("https://b.example", vec![text("b")]), text(" c")],
    );
    assert_eq!(
        writer.inlines(&[ends]),
        "<a href=\"https://b.example\">b</a><a href=\"https://a.example\"> c</a>"
    );
}
