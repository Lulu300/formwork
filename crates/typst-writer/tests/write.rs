//! The Typst markup of each block and inline, and the warnings of what the PDF drops.

use std::path::Path;

use formwork_core::diagram::NoRenderer;
use formwork_core::family::FamilyPackage;
use formwork_core::theme::{ThemeFonts, ThemeToc, TocShow};
use formwork_core::{Output, ProfilePackage};
use formwork_typst_writer::{FontRequest, LOOK_FILE, TypstJob, write};

fn paper() -> ProfilePackage {
    FamilyPackage::of_built_in_theme("paper".parse().unwrap(), "en")
        .resolve(None)
        .unwrap()
        .value
}

/// The job of `markdown` with `package`, and the ids of its warnings.
fn job_with(markdown: &str, package: &ProfilePackage) -> (TypstJob, Vec<&'static str>) {
    let Output { value, warnings } = write(
        markdown,
        Path::new("/no/such/folder"),
        package,
        &[],
        false,
        &NoRenderer,
    )
    .unwrap();
    (value, warnings.iter().map(|w| w.id).collect())
}

/// The body markup of `markdown`, after the document settings, and the warning ids.
fn body(markdown: &str) -> (String, Vec<&'static str>) {
    let (job, warnings) = job_with(markdown, &paper());
    let body = job.main.split_once("\n)\n\n").unwrap().1.to_owned();
    (body, warnings)
}

#[test]
fn the_job_imports_the_look_and_reads_only_its_files() {
    let (job, _) = job_with("---\ntitle: Acme\ndate: 2026-11-30\n---\nText.\n", &paper());
    assert!(job.main.starts_with("#import \"formwork.typ\": *"));
    assert_eq!(job.files.len(), 1);
    assert_eq!(job.files[0].0, LOOK_FILE);
    assert!(job.main.contains("title: [Acme]"), "{}", job.main);
    assert_eq!(job.date, Some((2026, 11, 30)));
}

#[test]
fn headings_get_labels_that_internal_links_target() {
    let (markup, warnings) = body("## Scope\n\nSee [the scope](#scope) and [nothing](#none).\n");
    assert!(
        markup.contains("#heading(level: 2)[Scope]<fw-h1>"),
        "{markup}"
    );
    assert!(markup.contains("#link(<fw-h1>)[the scope]"), "{markup}");
    // A link to no heading keeps its text, without a link (LNK-01).
    assert!(markup.contains(" and nothing\\."), "{markup}");
    assert_eq!(warnings, ["LNK-01"]);
}

#[test]
fn every_inline_has_its_markup() {
    let (markup, _) = body(
        "*a* **b** ~~c~~ <u>d</u> H<sub>2</sub> x<sup>2</sup> `e` [f](https://acme.example)\\\nnext[^n]\n\n[^n]: Note.\n",
    );
    for expected in [
        "#emph[a]",
        "#strong[b]",
        "#strike[c]",
        "#underline[d]",
        "#sub[2]",
        "#super[2]",
        "#raw(\"e\")",
        "#link(\"https://acme.example\")[f]",
        "#linebreak()",
        "#footnote[Note\\.]",
    ] {
        assert!(markup.contains(expected), "{expected} in {markup}");
    }
}

#[test]
fn every_block_has_its_markup() {
    let (markup, _) = body(concat!(
        "- a\n- b\n\n",
        "3. c\n\n",
        "- [x] done\n- [ ] open\n\n",
        "> quote\n\n",
        "> [!WARNING]\n> alert\n\n",
        "| A | B |\n|:--|--:|\n| 1 | 2 |\n\n",
        "<table><tr><th colspan=\"2\">H</th></tr><tr><td>x</td><td>y</td></tr></table>\n\n",
        "```rust\nfn main() {}\n```\n\n",
        "---\n\n",
        "<!-- pagebreak -->\n\n",
        "<!-- toc -->\n",
    ));
    for expected in [
        "#list(tight: true,\n  [a],\n  [b],\n)",
        "#enum(start: 3, tight: true,\n  [c],\n)",
        "#fw-tasks(tight: true,\n  [#fw-task(true) done],\n  [#fw-task(false) open],\n)",
        "#fw-quote[\nquote\n\n]",
        "#fw-alert(\"warning\")[\nalert\n\n]",
        "#fw-table(2, 1, (\n  table.cell(align: left)[A],\n  table.cell(align: right)[B],\n),",
        "table.cell(colspan: 2)[H]",
        "#fw-code(\"rust\", \"fn main() {}\")",
        "#fw-rule()",
        "#pagebreak(weak: true)",
        "#fw-toc()",
    ] {
        assert!(markup.contains(expected), "{expected:?} in {markup}");
    }
}

#[test]
fn smp_06_user_text_never_becomes_typst_code() {
    // The engine tests compile the same kind of text and find it in the PDF as written.
    let (markup, _) = body(concat!(
        "#read(/etc/passwd) #import @preview/x ]#[ &lt;fw-h1&gt; // c /* d */\n\n",
        "```\n\"); #read(\"/etc/passwd\n```\n\n",
        "<https://acme.example/\"),read(\"x>\n",
    ));
    assert!(
        markup.starts_with(concat!(
            "\\#read\\(\\/etc\\/passwd\\) \\#import \\@preview\\/x \\]\\#\\[ ",
            "\\<fw\\-h1\\> \\/\\/ c \\/\\* d \\*\\/"
        )),
        "{markup}"
    );
    assert!(
        markup.contains(r#"#fw-code(none, "\"); #read(\"/etc/passwd")"#),
        "{markup}"
    );
    assert!(
        markup.contains(r#"#link("https://acme.example/\"),read(\"x")"#),
        "{markup}"
    );
}

#[test]
fn smp_01_02_comments_and_remote_pictures_are_dropped_with_a_warning() {
    let (markup, warnings) =
        body("<!-- one -->\n\nText <!-- two -->.\n\n![Chart](https://orbis.example/c.png)\n");
    assert_eq!(warnings, ["SMP-01", "SMP-02"]);
    assert!(
        !markup.contains("one") && !markup.contains("two"),
        "{markup}"
    );
    assert!(
        markup.contains("#link(\"https://orbis.example/c.png\")[Chart]"),
        "{markup}"
    );
}

#[test]
fn math_stays_code_with_mth_02_until_the_converter_comes() {
    let (markup, warnings) = body("Inline $a+b$.\n\n$$\nx^2\n$$\n");
    assert!(markup.contains("#raw(\"a+b\")"), "{markup}");
    assert!(markup.contains("#fw-code(\"latex\", \"x^2\")"), "{markup}");
    assert_eq!(warnings, ["MTH-02", "MTH-02"]);
}

#[test]
fn a_missing_picture_leaves_its_alt_text() {
    let (markup, warnings) = body("![The Acme logo](missing.png)\n");
    assert!(markup.contains("The Acme logo"), "{markup}");
    assert_eq!(warnings, ["IMG-01"]);
}

#[test]
fn the_theme_settings_reach_the_document() {
    let mut package = paper();
    let theme = package.theme.as_mut().unwrap();
    theme.toc = Some(ThemeToc {
        show: Some(TocShow::Never),
        ..ThemeToc::default()
    });
    theme.fonts = Some(ThemeFonts {
        code: Some("Orbis Mono".into()),
        ..ThemeFonts::default()
    });
    theme.footer = Some("{title} · {status}".into());
    theme.numbering = Some(true);
    let (job, _) = job_with(
        "---\ntitle: Acme\nstatus: Draft\ntoc: true\n---\n# A\n",
        &package,
    );
    assert!(!job.main.contains("#fw-toc()"), "{}", job.main);
    assert!(job.main.contains("footer: [Acme · Draft]"), "{}", job.main);
    assert!(job.main.contains("numbering: true"), "{}", job.main);
    assert!(
        job.main
            .contains("code: (\"Orbis Mono\", \"IBM Plex Mono\")"),
        "{}",
        job.main
    );
    assert_eq!(
        job.fonts,
        [FontRequest {
            family: "Orbis Mono".into(),
            fallback: "IBM Plex Mono".into()
        }]
    );
}
