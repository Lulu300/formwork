//! The web page of synthetic documents: every block and inline, escaping, links and ids,
//! one self-contained file and the fonts setting (SPEC §12, SMP rows).

use std::path::Path;

use formwork_core::diagram::{DiagramRenderer, DiagramRequest, DiagramResult, NoRenderer};
use formwork_core::theme::{HtmlFonts, HtmlSettings, Theme, ThemeFonts};
use formwork_core::{FamilyPackage, ProfilePackage};
use formwork_html_fonts::ShippedFonts;
use formwork_html_writer::{FontEmbedder, write};

/// A one-pixel PNG.
const PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xCF, 0xC0, 0xF0,
    0x1F, 0x00, 0x05, 0x00, 0x01, 0xFF, 0x89, 0x99, 0x3D, 0x1D, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// Draws every diagram as the same small SVG, with an id of its own.
struct Drawer;

impl DiagramRenderer for Drawer {
    fn render(&self, requests: &[DiagramRequest]) -> Vec<DiagramResult> {
        requests
            .iter()
            .map(|request| match request.source.contains("broken") {
                true => DiagramResult::Refused("parse error: broken".into()),
                false => DiagramResult::Svg {
                    svg: br##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><defs><linearGradient id="g"><stop offset="0" stop-color="#abc"/><stop offset="1" stop-color="#123"/></linearGradient></defs><rect width="20" height="10" fill="url(#g)"/></svg>"##.to_vec(),
                    notes: Vec::new(),
                },
            })
            .collect()
    }
}

/// The variant of the built-in theme `paper`, in `lang`.
fn paper(lang: &str) -> ProfilePackage {
    FamilyPackage::of_built_in_theme("paper".parse().unwrap(), lang)
        .resolve(None)
        .unwrap()
        .value
}

/// The page of `markdown` with `package`, its fonts embedded as the CLI's helper does,
/// and its warning ids.
fn page_with(markdown: &str, package: &ProfilePackage, dir: &Path) -> (String, Vec<String>) {
    let job = write(markdown, dir, package, &[], false, &Drawer).unwrap();
    let fonts = ShippedFonts.embed(&job.value.faces).unwrap();
    let mut warnings = job.warnings;
    warnings.extend(job.value.font_warnings(&fonts.missing));
    let ids = warnings.iter().map(|w| w.text.key().to_owned()).collect();
    (job.value.page(&fonts.css), ids)
}

fn page(markdown: &str) -> (String, Vec<String>) {
    let dir = tempfile::tempdir().unwrap();
    page_with(markdown, &paper("en"), dir.path())
}

#[test]
fn every_block_and_inline_has_its_element() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("dot.png"), PNG).unwrap();
    let markdown = r#"---
title: Orbis plan
subtitle: Rollout
author: [Ann, Bob]
date: 2026-11-20
version: "1.2"
status: Draft
---
<!-- toc -->

# Intro

Text *em* **strong** ~~del~~ <u>u</u> H<sub>2</sub>O x<sup>2</sup> `code`
line\
break and a note[^1] and [a link](https://acme.example "Acme") to [Goals](#goals).

## Goals

- one
- [ ] todo
- [x] done

3. three
4. four

> quoted

> [!WARNING]
> Careful.

| Left | Right |
|:-----|------:|
| a    | b     |

<table><tr><th colspan="2">Merged</th></tr><tr><td>1</td><td>2</td></tr></table>

---

<!-- pagebreak -->

```rust
fn main() {}
```

```mermaid
flowchart LR
  A --> B
```

![A dot](dot.png "Dot")

Inline $x^2$ math and $\foo{y}$.

$$
a + b
$$

<!-- a note to editors -->

[^1]: The note.
"#;
    let (html, warnings) = page_with(markdown, &paper("en"), dir.path());
    for expected in [
        "<h1 class=\"title\">Orbis plan</h1>",
        "<p class=\"subtitle\">Rollout</p>",
        "<div class=\"fw-row-author\"><dt>Authors</dt><dd>Ann, Bob</dd></div>",
        "<div class=\"fw-row-version\"><dt>Version</dt><dd>1.2</dd></div>",
        "<div class=\"fw-row-status\"><dt>Status</dt><dd>Draft</dd></div>",
        "<nav class=\"fw-toc\"",
        "<a href=\"#goals\">Goals</a>",
        "<h1 id=\"intro\">Intro</h1>",
        "<h2 id=\"goals\">Goals</h2>",
        "<em>em</em>",
        "<strong>strong</strong>",
        "<del>del</del>",
        "<u>u</u>",
        "<sub>2</sub>",
        "<sup>2</sup>",
        "<code>code</code>",
        "line<br>",
        "<a href=\"https://acme.example\" title=\"Acme\">a link</a>",
        "<sup class=\"fn-ref\"><a href=\"#fn:1\" id=\"fnref:1\" role=\"doc-noteref\">1</a></sup>",
        // A mixed list keeps the bullets of its plain items (LST-06).
        "<ul>\n<li>one</li>",
        "<li class=\"task\"><input type=\"checkbox\" disabled> todo</li>",
        "<li class=\"task\"><input type=\"checkbox\" checked disabled> done</li>",
        "<ol start=\"3\">",
        "<blockquote>",
        "<div class=\"alert alert-warning\" role=\"note\"><p class=\"alert-title\">Warning</p>",
        "<th style=\"text-align:left\">Left</th>",
        "<td style=\"text-align:right\">b</td>",
        "<th colspan=\"2\">Merged</th>",
        "<hr>",
        "<div class=\"page-break\"></div>",
        "<pre class=\"code\" data-lang=\"rust\"><code><span class=\"hl-",
        "<figure class=\"diagram\" role=\"img\" aria-label=\"Mermaid diagram (flowchart)\"><svg",
        "url(#fw-d1-",
        "<figure class=\"picture\"><img src=\"data:image/png;base64,",
        "alt=\"A dot\" title=\"Dot\" width=\"1\" height=\"1\">",
        "<math><msup><mi>x</mi><mn>2</mn></msup></math>",
        "<code class=\"math\">\\foo{y}</code>",
        "<math display=\"block\">",
        "<!--a note to editors-->",
        "<section class=\"footnotes\" role=\"doc-endnotes\"",
        "<li id=\"fn:1\" value=\"1\"><p>The note. <a href=\"#fnref:1\" role=\"doc-backlink\"",
    ] {
        assert!(html.contains(expected), "missing {expected}\n{html}");
    }
    // The TOC replaces its marker; the comment is no warning (SMP-01).
    assert_eq!(html.matches("<nav").count(), 1);
    // The refused formula stays code, with the theme outputs' warning (MTH-02).
    let refused: Vec<_> = warnings
        .iter()
        .filter(|w| w.starts_with("MTH-02"))
        .collect();
    assert_eq!(refused, ["MTH-02.refused-theme"], "{warnings:?}");
    assert!(!warnings.iter().any(|w| w.starts_with("SMP-01")));
}

#[test]
fn hostile_markdown_stays_text() {
    let markdown = r#"---
title: "<script>alert(1)</script>"
lang: 'en"><script>x</script>'
---
# Head <img src=x onerror=alert(1)>

<script>alert(2)</script>

<div onclick="alert(3)">click</div>

[bad](javascript:alert(4)) [bad2](JaVa&#x09;script:alert(5)) [odd](view-source:x) [ok](<a"b.md>)

![x" onerror="alert(6)](https://evil.example/a.png)

`<script>` and <!-- --><script>alert(7)</script><!-- -->

```html
<script>alert(8)</script>
```

| <b onmouseover=alert(9)>x</b> |
|---|
| y |

<table><tr><td onclick="alert(10)"><script>alert(11)</script>z</td></tr></table>
"#;
    let (html, warnings) = page(markdown);
    let lower = html.to_lowercase();
    assert!(!lower.contains("<script"), "{html}");
    assert!(!lower.contains("javascript:"), "{html}");
    // No tag carries an event handler: hostile attributes are only escaped text.
    let handler = regex::Regex::new(r"<[a-z][^>]*\son[a-z]+=").unwrap();
    assert!(!handler.is_match(&lower), "{html}");
    assert!(
        html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"),
        "{html}"
    );
    assert!(html.contains("<a href=\"a&quot;b.md\">ok</a>"), "{html}");
    assert!(!lower.contains("view-source:"), "{html}");
    // Script links are left out of every output (LNK-10), other odd schemes of the page.
    assert!(
        warnings.iter().any(|w| w == "LNK-10.script-link"),
        "{warnings:?}"
    );
    assert!(
        warnings.iter().any(|w| w == "SMP-11.unsafe-link"),
        "{warnings:?}"
    );
    assert!(
        warnings.iter().any(|w| w == "SMP-02.remote-image"),
        "{warnings:?}"
    );
    assert!(
        warnings.iter().any(|w| w.starts_with("HTM-01")),
        "{warnings:?}"
    );
}

#[test]
fn links_reach_their_heading_ids() {
    let markdown = "Intro.\n\n# Sécurité\n\n# Sécurité\n\n## Plan & coûts\n\nSee [one](#sécurité), [two](#sécurité-1), [three](#plan--coûts) and [four](#none).\n";
    let (html, warnings) = page(markdown);
    for id in ["sécurité", "sécurité-1", "plan--coûts"] {
        assert!(html.contains(&format!(" id=\"{id}\"")), "{id}\n{html}");
        assert!(html.contains(&format!("href=\"#{id}\"")), "{id}");
    }
    // A link to no heading is kept, with a warning, as in the DOCX (LNK-01).
    assert!(html.contains("href=\"#none\""), "{html}");
    assert_eq!(warnings, ["LNK-01.no-heading"]);
}

#[test]
fn the_page_holds_everything_it_shows() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("dot.png"), PNG).unwrap();
    let markdown = "# T\n\n![dot](dot.png) ![far](https://acme.example/far.png)\n\n```mermaid\nflowchart LR\n  A --> B\n```\n";
    let (html, warnings) = page_with(markdown, &paper("en"), dir.path());
    // No resource comes from outside the page; a remote picture is only a link (SMP-02).
    for resource in [
        "src=\"http",
        "src=\"//",
        "url(http",
        "url(//",
        "@import",
        "<link",
        "<script",
    ] {
        assert!(!html.contains(resource), "{resource}");
    }
    assert!(
        html.contains("<a class=\"remote-image\" href=\"https://acme.example/far.png\">far</a>")
    );
    assert!(html.contains("Content-Security-Policy\" content=\"default-src 'none'"));
    // Only the page's own style element, by its hash; no base or form target.
    for directive in [
        "style-src-elem 'sha256-",
        "style-src-attr 'unsafe-inline'",
        "base-uri 'none'",
        "form-action 'none'",
    ] {
        assert!(html.contains(directive), "{directive}");
    }
    assert!(!html.contains("style-src 'unsafe-inline'"));
    assert_eq!(html.matches("<style>").count(), 1);
    assert!(html.contains("@media (prefers-color-scheme: dark)"));
    assert_eq!(warnings, ["SMP-02.remote-image"], "{warnings:?}");
}

#[test]
fn smp_03_fonts_are_embedded_subset_or_left_to_the_system() {
    let markdown = "# Title\n\nPlain text and `code`.\n";
    let dir = tempfile::tempdir().unwrap();
    // The shipped fonts: Inter for the text, IBM Plex Mono for the code, reduced to the
    // page's characters; only the faces it shows: regular and the title's bold, no italic.
    let (html, warnings) = page_with(markdown, &paper("fr"), dir.path());
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(html.contains("font-family: \"Inter\"; src: url(data:font/ttf;base64,"));
    assert!(html.contains("font-family: \"IBM Plex Mono\"; src: url(data:font/otf;base64,"));
    assert_eq!(
        html.matches("@font-face").count(),
        3,
        "Inter 400 and 700, Plex Mono"
    );
    let (italic, bold) = (
        "font-style: italic; font-display",
        "font-weight: 700; font-style",
    );
    assert!(!html.contains(italic) && html.contains(bold));
    let (styled, _) = page_with("Some *em* and **strong**.\n", &paper("en"), dir.path());
    assert!(styled.contains(italic) && styled.contains(bold));
    assert!(!styled.contains(".hl-"), "no code, no code colours");
    assert!(
        !html.contains("Libertinus Math\"; src"),
        "no formula, no math font"
    );
    let (math, _) = page_with("$\\sqrt{2}$\n", &paper("en"), dir.path());
    assert!(
        math.contains("Libertinus Math\"; src"),
        "a formula embeds the math font"
    );
    assert!(html.len() < 200_000, "{}", html.len());
    assert!(html.contains("<html lang=\"fr\">"));

    // A family Formwork does not ship: named first, the shipped one embedded instead.
    let mut package = paper("en");
    package.theme = Some(Theme {
        fonts: Some(ThemeFonts {
            text: Some("Glossy Sans".into()),
            ..ThemeFonts::default()
        }),
        ..Theme::default()
    });
    let (html, warnings) = page_with(markdown, &package, dir.path());
    assert_eq!(warnings, ["SMP-03.font"]);
    assert!(html.contains("--fw-font-text: \"Glossy Sans\", \"Inter\", system-ui"));
    assert!(html.contains("font-family: \"Inter\"; src"));

    // `html: { fonts: system }`: none.
    package.theme.as_mut().unwrap().html = Some(HtmlSettings {
        fonts: Some(HtmlFonts::System),
        ..HtmlSettings::default()
    });
    let (html, warnings) = page_with(markdown, &package, dir.path());
    assert!(
        !html.contains("@font-face") && warnings.is_empty(),
        "{warnings:?}"
    );
}

#[test]
fn mer_02_a_refused_diagram_stays_code() {
    let markdown = "```mermaid\nbroken\n```\n";
    let (html, warnings) = page(markdown);
    assert!(html.contains("<pre class=\"code\" data-lang=\"mermaid\"><code>broken</code></pre>"));
    assert!(
        warnings.iter().any(|w| w.starts_with("MER-02")),
        "{warnings:?}"
    );
    // Without a renderer: the same, never a lost diagram.
    let dir = tempfile::tempdir().unwrap();
    let job = write(markdown, dir.path(), &paper("en"), &[], false, &NoRenderer).unwrap();
    assert!(job.value.body.contains("data-lang=\"mermaid\""));
}

#[test]
fn lnk_01_a_heading_in_a_footnote_has_its_id_and_its_place_in_the_toc() {
    let markdown = "<!-- toc -->\n\n# Intro\n\nText[^a] and [inside](#inside-note).\n\n# Last\n\n[^a]: Note.\n\n    # Inside note\n";
    let (html, _) = page(markdown);
    assert!(
        html.contains("<h1 id=\"inside-note\">Inside note</h1>"),
        "{html}"
    );
    assert!(html.contains("<a href=\"#inside-note\">inside</a>"));
    // The TOC lists it where it shows: after the body's headings.
    let toc = &html[html.find("<nav").unwrap()..html.find("</nav>").unwrap()];
    let order: Vec<usize> = ["#intro", "#last", "#inside-note"]
        .iter()
        .map(|slug| toc.find(slug).unwrap_or_else(|| panic!("{slug} in {toc}")))
        .collect();
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "{toc}");
}

#[test]
fn lst_06_a_task_item_of_several_blocks_keeps_its_box_on_its_first_line() {
    let (html, _) = page("- [ ] Ship it\n  1. nested step\n");
    assert!(
        html.contains(
            "<li class=\"task\">\n<p><input type=\"checkbox\" disabled> Ship it</p>\n<ol>"
        ),
        "{html}"
    );
}

#[test]
fn a_repeated_picture_is_loaded_once_and_written_the_same() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("dot.png"), PNG).unwrap();
    let markdown = "![one](dot.png) ![two](dot.png)\n\n![a](gone.png) ![b](gone.png)\n";
    let (html, warnings) = page_with(markdown, &paper("en"), dir.path());
    let uris: Vec<&str> = html
        .split("<img src=\"")
        .skip(1)
        .map(|rest| rest.split('"').next().unwrap())
        .collect();
    assert_eq!(uris.len(), 2);
    assert_eq!(uris[0], uris[1]);
    // The missing picture keeps its alt text and warns once (IMG-01).
    assert!(html.contains("a b"), "{html}");
    assert_eq!(
        warnings
            .iter()
            .filter(|id| id.starts_with("IMG-01"))
            .count(),
        1,
        "{warnings:?}"
    );
}

#[test]
fn a_link_holds_no_other_link() {
    let markdown = "[text[^1]](https://example.com) and [**b[^2]** c](#x)\n\n\
        [![alt](https://example.com/a.png)](https://example.com/x)\n\n# X\n\n\
        <table><tr><td><a href=\"https://a.example\">a <a href=\"https://b.example\">b</a></a></td></tr></table>\n\n\
        [^1]: One [inner](https://example.com/in).\n[^2]: Two.\n";
    let (html, warnings) = page(markdown);
    super::assert_valid_nesting(&html);
    // A footnote reference follows the link it sits in.
    assert!(
        html.contains(concat!(
            "<a href=\"https://example.com\">text</a><sup class=\"fn-ref\">",
            "<a href=\"#fn:1\" id=\"fnref:1\" role=\"doc-noteref\">1</a></sup>"
        )),
        "{html}"
    );
    assert!(html.contains(
        "<a href=\"#x\"><strong>b</strong> c</a><sup class=\"fn-ref\"><a href=\"#fn:2\""
    ));
    // The note's own link is kept.
    assert!(html.contains("<a href=\"https://example.com/in\">inner</a>"));
    // A remote picture in a link shows its alt text there (SMP-02).
    assert!(
        html.contains("<a href=\"https://example.com/x\">alt</a>"),
        "{html}"
    );
    assert!(warnings.iter().any(|w| w.starts_with("SMP-02")));
    assert!(!html.contains("remote-image"));
}

#[test]
fn a_toc_in_a_quote_shows_there() {
    let (html, _) = page("# A\n\n> <!-- toc -->\n\n## B\n");
    assert!(
        html.contains("<blockquote>\n<nav class=\"fw-toc\""),
        "{html}"
    );
    assert_eq!(html.matches("<nav").count(), 1);
}

#[test]
fn lst_06_only_a_list_of_tasks_loses_its_bullets() {
    let (html, _) = page("- [ ] a\n- [x] b\n\n<!-- -->\n\n- c\n- [ ] d\n");
    assert!(
        html.contains("<ul class=\"task-list\">\n<li class=\"task\">"),
        "{html}"
    );
    assert!(
        html.contains("<ul>\n<li>c</li>\n<li class=\"task\">"),
        "{html}"
    );
}

#[test]
fn a_picture_alone_in_a_list_item_is_a_figure() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("dot.png"), PNG).unwrap();
    let (html, _) = page_with(
        "- ![one](dot.png)\n- ![two](dot.png)\n\n  More.\n",
        &paper("en"),
        dir.path(),
    );
    super::assert_valid_nesting(&html);
    assert_eq!(
        html.matches("<li>\n<figure class=\"picture\">").count(),
        2,
        "{html}"
    );
}

#[test]
fn inl_10_a_link_in_a_link_closes_and_reopens_the_outer_one() {
    let markdown = "<table><tr><td><a href=\"https://a.example\"><b>a <a href=\"https://b.example\">b</a> c</b></a></td></tr></table>\n";
    let (html, _) = page(markdown);
    super::assert_valid_nesting(&html);
    assert!(
        html.contains(concat!(
            "<a href=\"https://a.example\"><strong>a</strong> </a>",
            "<a href=\"https://b.example\"><strong>b</strong></a>",
            "<a href=\"https://a.example\"> <strong>c</strong></a>"
        )),
        "{html}"
    );
}
