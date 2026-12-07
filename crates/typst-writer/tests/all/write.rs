//! The Typst markup of each block and inline, and the warnings of what the PDF drops.

use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use formwork_core::diagram::NoRenderer;
use formwork_core::family::FamilyPackage;
use formwork_core::theme::{CustomFiles, ThemeFonts, ThemeToc, TocShow, VariantTheme};
use formwork_core::{Output, ProfilePackage};
use formwork_typst_writer::{CUSTOM_FILE, FontRequest, LOOK_FILE, THEME_FILE, TypstJob, write};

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
    let body = job.main.split_once("\n))\n\n").unwrap().1.to_owned();
    (body, warnings)
}

#[test]
fn the_job_imports_the_look_and_reads_only_its_files() {
    let (job, _) = job_with("---\ntitle: Acme\ndate: 2026-11-30\n---\nText.\n", &paper());
    assert!(job.main.starts_with("#import \"theme.typ\": *"));
    let files: Vec<&str> = job.files.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(files, [LOOK_FILE, THEME_FILE]);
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
fn lnk_04_10_a_link_without_address_or_running_code_gives_its_text() {
    let (markup, warnings) = body("A [nothing]() and a [script](javascript:alert(1)).\n");
    assert!(!markup.contains("#link"), "{markup}");
    assert!(markup.contains("A nothing and a script\\."), "{markup}");
    assert_eq!(warnings, ["LNK-10"]);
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
        "#fw-note[Note\\.]",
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
fn mth_02_formulas_become_typst_math_or_stay_code() {
    let (markup, warnings) = body("Inline $a+b$.\n\n$$\nx^2\n$$\n\nRefused $\\foo{x}$.\n");
    assert!(markup.contains("$a \\+ b$"), "{markup}");
    assert!(markup.contains("$ attach(x, t: 2) $"), "{markup}");
    assert!(markup.contains("#raw(\"\\\\foo{x}\")"), "{markup}");
    assert_eq!(warnings, ["MTH-02"]);
    let warning = write(
        "Refused $\\foo{x}$.\n",
        Path::new("/no/such/folder"),
        &paper(),
        &[],
        false,
        &NoRenderer,
    )
    .unwrap()
    .warnings
    .remove(0);
    assert_eq!(warning.text.key(), "MTH-02.refused-theme");
    assert!(!warning.message.contains("Word"), "{}", warning.message);
}

#[test]
fn smp_06_formulas_never_become_typst_code() {
    for latex in [
        r#"$$\text{#read("/etc/passwd")}$$"#,
        r#"$$\operatorname{#import "@preview/x:1.0.0"}x$$"#,
        r#"$\text{$ #read("x") $}$"#,
        r#"$\mathrm{"); #eval("1}$"#,
    ] {
        let (markup, _) = body(&format!("{latex}\n"));
        for call in calls(&markup) {
            assert!(
                call.starts_with("#raw(") || call.starts_with("#fw-code("),
                "{latex}: {markup}"
            );
        }
    }
}

/// The text from each `#` of `markup` that starts code: not escaped, not in a string.
fn calls(markup: &str) -> Vec<&str> {
    let mut calls = Vec::new();
    let (mut in_string, mut escaped) = (false, false);
    for (at, c) in markup.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => in_string = !in_string,
            '#' if !in_string => calls.push(&markup[at..]),
            _ => {}
        }
    }
    calls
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
            .contains("code: (\"Orbis Mono\", \"IBM Plex Mono\",)"),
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

/// A folder `doc/` holding `pics/`, with a PNG inside `pics/` and one outside `doc/`.
struct Pictures {
    root: tempfile::TempDir,
}

const PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0xDA, 0x63, 0x64, 0x60, 0xF8, 0x5F,
    0x0F, 0x00, 0x02, 0x87, 0x01, 0x80, 0xEB, 0x47, 0xBA, 0x92, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

impl Pictures {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("doc/pics")).unwrap();
        std::fs::write(root.path().join("secret.png"), PNG).unwrap();
        std::fs::write(root.path().join("doc/pics/inside.png"), PNG).unwrap();
        Self { root }
    }

    fn doc(&self) -> std::path::PathBuf {
        self.root.path().join("doc")
    }

    /// Writes `doc/pics/<name>`, an SVG linking `href`, and loads it as the theme does.
    fn load(&self, name: &str, href: &str) -> (String, Vec<&'static str>) {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="20" height="20"><image width="20" height="20" xlink:href="{href}"/></svg>"#
        );
        std::fs::write(self.doc().join("pics").join(name), svg).unwrap();
        let loaded = formwork_docx::theme::load_picture(&format!("pics/{name}"), &self.doc());
        let data = loaded.value.expect("the SVG itself loads").data;
        let ids = loaded.warnings.iter().map(|w| w.id).collect();
        (String::from_utf8(data).unwrap(), ids)
    }
}

#[test]
fn img_04_a_linked_picture_inside_the_svg_folder_is_embedded() {
    let pictures = Pictures::new();
    let (svg, warnings) = pictures.load("inside.svg", "inside.png");
    assert!(svg.contains("data:image/png;base64,"), "{svg}");
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn img_04_a_linked_picture_outside_the_svg_folder_is_never_read() {
    let pictures = Pictures::new();
    let secret = pictures.root.path().join("secret.png");
    let outside = [
        "../../secret.png".to_owned(),
        secret.display().to_string(),
        format!("file://{}", secret.display()),
        "https://acme.example/logo.png".to_owned(),
    ];
    for href in outside {
        let (svg, warnings) = pictures.load("outside.svg", &href);
        assert!(!svg.contains("data:image/png"), "{href}: {svg}");
        assert_eq!(warnings, ["IMG-04"], "{href}");
    }
    // A link inside the folder that leads out through a symbolic link is not read either.
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&secret, pictures.doc().join("pics/link.png")).unwrap();
        let (svg, warnings) = pictures.load("symlink.svg", "link.png");
        assert!(!svg.contains("data:image/png"), "{svg}");
        assert_eq!(warnings, ["IMG-04"]);
    }
}

#[test]
fn img_04_a_nested_svg_is_drawn_without_its_own_links_and_says_so() {
    let pictures = Pictures::new();
    pictures.load("inner.svg", "inside.png");
    let (svg, warnings) = pictures.load("outer.svg", "inner.svg");
    assert!(!svg.contains("data:image/png"), "{svg}");
    assert_eq!(warnings, ["IMG-04"]);
}

#[test]
fn img_04_a_nested_data_svg_is_drawn_without_its_own_links_and_says_so() {
    let pictures = Pictures::new();
    let inner = r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="20" height="20"><image width="20" height="20" xlink:href="inside.png"/></svg>"#;
    let encoded = STANDARD.encode(inner);
    let (svg, warnings) =
        pictures.load("outer.svg", &format!("data:image/svg+xml;base64,{encoded}"));
    assert!(!svg.contains("data:image/png"), "{svg}");
    assert_eq!(warnings, ["IMG-04"]);
    // A nested data: SVG without links of its own is drawn whole, with no warning.
    let plain = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"><rect width="20" height="20"/></svg>"#;
    let encoded = STANDARD.encode(plain);
    let (_, warnings) = pictures.load("plain.svg", &format!("data:image/svg+xml;base64,{encoded}"));
    assert!(warnings.is_empty(), "{warnings:?}");
}

/// `paper` with the theme files `files` and its `logo` and custom Typst set to the first
/// and second when given.
fn with_files(logo: Option<&str>, typst: Option<&str>, files: &[(&str, &[u8])]) -> ProfilePackage {
    let mut package = paper();
    let theme = package.theme.as_mut().unwrap();
    theme.logo = logo.map(|path| path.to_owned().try_into().unwrap());
    theme.custom = typst.map(|path| CustomFiles {
        typst: Some(path.to_owned().try_into().unwrap()),
        css: None,
        ..CustomFiles::default()
    });
    for (path, data) in files {
        package
            .theme_files
            .insert((*path).to_owned(), data.to_vec());
    }
    package
}

#[test]
fn the_logo_custom_typst_and_theme_files_join_the_job() {
    let svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"60\" height=\"20\"><rect width=\"60\" height=\"20\"/></svg>";
    let package = with_files(
        Some("theme/logo.svg"),
        Some("theme/custom.typ"),
        &[
            ("theme/logo.svg", svg),
            ("theme/custom.typ", b"#import \"theme.typ\": *\n"),
            ("theme/extra.txt", b"Orbis"),
        ],
    );
    let (job, warnings) = job_with("---\norganization: Acme\n---\nText.\n", &package);
    assert!(warnings.is_empty(), "{warnings:?}");
    // The custom Typst comes after the theme, so that its definitions win.
    assert!(
        job.main
            .starts_with("#import \"theme.typ\": *\n#import \"custom.typ\": *\n"),
        "{}",
        job.main
    );
    assert!(
        job.main
            .contains("logo: (path: \"logo.svg\", alt: \"Acme\")"),
        "{}",
        job.main
    );
    // Only the files the theme names: not theme/extra.txt (N8).
    let files: Vec<&str> = job.files.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(
        files,
        [
            LOOK_FILE,
            THEME_FILE,
            "logo.svg",
            CUSTOM_FILE,
            "theme/logo.svg",
            "theme/custom.typ"
        ]
    );
    // Without a logo, the dictionary says so, and nothing else joins the job.
    let (job, _) = job_with("Text.\n", &paper());
    assert!(job.main.contains("  logo: none,\n"), "{}", job.main);
    assert!(!job.main.contains(CUSTOM_FILE));
}

#[test]
fn smp_16_a_missing_file_or_a_bad_logo_is_left_out_with_a_warning() {
    let missing = with_files(Some("theme/logo.svg"), Some("theme/custom.typ"), &[]);
    let (job, warnings) = job_with("Text.\n", &missing);
    assert_eq!(warnings, ["SMP-16", "SMP-16"]);
    assert!(job.main.contains("logo: none") && !job.main.contains(CUSTOM_FILE));

    let gif = b"GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff!\xf9\x04\x01\x00\x00\x00\x00,\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02D\x01\x00;";
    let (job, warnings) = job_with(
        "Text.\n",
        &with_files(Some("theme/logo.gif"), None, &[("theme/logo.gif", gif)]),
    );
    assert_eq!(warnings, ["SMP-16"]);
    assert!(job.main.contains("logo: none"));

    // An SVG logo is drawn self-contained: a picture it links to is left out (IMG-04).
    let linked = b"<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"10\" height=\"10\"><image href=\"/etc/hosts\" width=\"10\" height=\"10\"/><rect width=\"5\" height=\"5\"/></svg>";
    let (job, warnings) = job_with(
        "Text.\n",
        &with_files(Some("theme/logo.svg"), None, &[("theme/logo.svg", linked)]),
    );
    assert_eq!(warnings, ["IMG-04"]);
    let (_, logo) = job
        .files
        .iter()
        .find(|(path, _)| path == "logo.svg")
        .unwrap();
    assert!(!String::from_utf8_lossy(logo).contains("/etc/hosts"));
}

#[test]
fn each_language_takes_its_own_header_and_footer_else_the_family_ones() {
    let mut family = FamilyPackage::of_built_in_theme("report".parse().unwrap(), "en");
    let theme = family.family.theme.as_mut().unwrap();
    theme.header = Some("Acme · {title}".into());
    theme.footer = Some("Acme · Diffusion interne".into());
    let mut en = family.family.variants["en"].clone();
    family.family.variants.insert("fr".into(), en.clone());
    en.theme = Some(VariantTheme {
        footer: Some("Acme · Internal".into()),
        ..VariantTheme::default()
    });
    family.family.variants.insert("en".into(), en);
    let markdown = "---\ntitle: Bilan\n---\nText.\n";
    let (en, _) = job_with(markdown, &family.resolve(Some("en")).unwrap().value);
    assert!(en.main.contains("header: [Acme · Bilan]"), "{}", en.main);
    assert!(en.main.contains("footer: [Acme · Internal]"), "{}", en.main);
    let (fr, _) = job_with(markdown, &family.resolve(Some("fr")).unwrap().value);
    assert!(fr.main.contains("header: [Acme · Bilan]"), "{}", fr.main);
    assert!(
        fr.main.contains("footer: [Acme · Diffusion interne]"),
        "{}",
        fr.main
    );
}

#[test]
fn a_typst_theme_file_that_is_not_utf8_is_refused_or_kept_as_bytes() {
    // The named custom Typst: a clear error, before anything is compiled.
    let latin1 = with_files(
        None,
        Some("theme/custom.typ"),
        &[("theme/custom.typ", b"// caf\xe9\n")],
    );
    let error = write(
        "Text.\n",
        Path::new("/no/such/folder"),
        &latin1,
        &[],
        false,
        &NoRenderer,
    )
    .unwrap_err();
    assert_eq!(error.text().key(), "usage.theme-not-utf8");
    // Another named `.typ` file (here the CSS slot) is bytes only, never a source.
    let mut odd = paper();
    odd.theme.as_mut().unwrap().custom = Some(CustomFiles {
        typst: None,
        css: Some("theme/style.typ".to_owned().try_into().unwrap()),
        ..CustomFiles::default()
    });
    odd.theme_files
        .insert("theme/style.typ".into(), b"\xff\xfe".to_vec());
    let (job, warnings) = job_with("Text.\n", &odd);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(job.files.iter().any(|(path, _)| path == "theme/style.typ"));
}

/// The theme PDF shows the version the Word document shows: the higher of `version` and
/// the highest `history` version, with the same warning (FMT-10); a leading `# Heading`
/// gives the title, as for Word (HDG-05).
#[test]
fn fmt_10_the_pdf_shows_the_higher_version_and_the_heading_title() {
    let markdown = "---\nversion: \"1.1\"\nhistory:\n  - version: \"1.2\"\n    date: 2026-12-01\n---\n# Bilan\n\nText.\n";
    let (job, warnings) = job_with(markdown, &paper());
    assert!(job.main.contains(r"version: [1\.2]"), "{}", job.main);
    assert!(job.main.contains("title: [Bilan]"), "{}", job.main);
    assert_eq!(warnings, ["FMT-10"]);
}

/// The words the SMP-19 warning of the theme `id` names for `markdown` in Polish, which
/// has no built-in words; empty when it shows none in English.
fn english_words(id: &str, markdown: &str) -> String {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/themes");
    let package = FamilyPackage::of_built_in_theme(id.parse().unwrap(), "pl")
        .resolve(None)
        .unwrap()
        .value;
    let output = write(markdown, &dir, &package, &[], false, &NoRenderer).unwrap();
    let smp_19: Vec<String> = output
        .warnings
        .iter()
        .filter(|w| w.id == "SMP-19")
        .map(|w| w.message.clone())
        .collect();
    assert!(smp_19.len() <= 1, "{id}: {smp_19:?}");
    smp_19.into_iter().next().unwrap_or_default()
}

#[test]
fn smp_19_names_nested_alerts_and_page_of_only_where_they_show() {
    let nested = "---\nlang: pl\n---\n- item\n\n  > [!TIP]\n  > Inside.\n";
    // The report's footer reads "Page 1 of 1"; the paper's shows no word.
    let report = english_words("report", nested);
    assert!(
        report.contains("Tip") && report.contains("Page"),
        "{report}"
    );
    let paper = english_words("paper", nested);
    assert!(paper.contains("Tip"), "{paper}");
    assert!(
        !paper.contains("Page") && !paper.contains(", of"),
        "{paper}"
    );
}

#[test]
fn smp_19_a_numbered_figure_caption_counts_its_word() {
    let captioned = "---\nlang: pl\n---\n![Site map](site.svg)\n";
    assert!(english_words("report", captioned).contains("Figure"));
    // paper shows no caption; a figure without alt text has none.
    assert!(!english_words("paper", captioned).contains("Figure"));
    let bare = "---\nlang: pl\n---\n![](site.svg)\n";
    assert!(!english_words("report", bare).contains("Figure"));
}

/// The package of `paper` that shows the contents as `show` says.
fn paper_toc(show: TocShow) -> ProfilePackage {
    let mut package = paper();
    package.theme.as_mut().unwrap().toc = Some(ThemeToc {
        show: Some(show),
        ..ThemeToc::default()
    });
    package
}

#[test]
fn a_heading_holding_a_footnote_with_a_heading_has_its_own_label() {
    let (markup, _) = body("## A[^1]\n\n## B\n\nSee [B](#b).\n\n[^1]: Note.\n\n    ### Inner\n");
    for n in 1..=3 {
        assert_eq!(
            markup.matches(&format!("]<fw-h{n}>")).count(),
            1,
            "{n}: {markup}"
        );
    }
    assert!(markup.contains("[Inner]<fw-h2>]]<fw-h1>"), "{markup}");
    assert!(markup.contains("#heading(level: 2)[B]<fw-h3>"), "{markup}");
    assert!(markup.contains("#link(<fw-h3>)[B]"), "{markup}");
}

#[test]
fn lst_05_a_list_with_a_sublist_stays_tight() {
    let (markup, _) = body("- a\n  - b\n- c\n");
    assert!(
        markup.contains("#list(tight: true,\n  [a\n#list(tight: true,\n  [b],\n)],\n  [c],\n)"),
        "{markup}"
    );
    let (markup, _) = body("- a\n\n  more\n- c\n");
    assert!(
        markup.contains("#list(tight: false,\n  [a\n\nmore],"),
        "{markup}"
    );
}

#[test]
fn lst_06_a_mixed_list_shows_one_marker_per_item() {
    let (markup, _) = body("- a\n- [ ] b\n- [x] c\n- d\n");
    assert!(
        markup.contains(concat!(
            "#list(tight: true,\n  [a],\n)\n\n",
            "#fw-tasks(tight: true,\n  [#fw-task(false) b],\n  [#fw-task(true) c],\n)\n\n",
            "#list(tight: true,\n  [d],\n)"
        )),
        "{markup}"
    );
}

#[test]
fn a_link_holds_no_other_link() {
    let (markup, warnings) = body(
        "[![alt](https://example.com/a.png)](https://example.com/x) and [a[^1]](https://example.com/y)\n\n[^1]: See [n](https://example.com/n).\n",
    );
    assert!(
        markup.contains("#link(\"https://example.com/x\")[alt]"),
        "{markup}"
    );
    // The note's own link is kept.
    assert!(
        markup.contains("#link(\"https://example.com/n\")[n]"),
        "{markup}"
    );
    assert_eq!(markup.matches("#link(").count(), 3, "{markup}");
    assert!(warnings.contains(&"SMP-02"));
}

#[test]
fn inl_10_a_link_in_a_link_closes_and_reopens_the_outer_one() {
    let (markup, _) = body(
        "<table><tr><td><a href=\"https://a.example\"><b>a <a href=\"https://b.example\">b</a> c</b></a></td></tr></table>\n",
    );
    assert!(
        markup.contains(concat!(
            "#link(\"https://a.example\")[#strong[a] ]",
            "#link(\"https://b.example\")[#strong[b]]",
            "#link(\"https://a.example\")[ #strong[c]]"
        )),
        "{markup}"
    );
}

#[test]
fn a_picture_alone_in_a_footnote_is_no_numbered_figure() {
    let png = STANDARD.encode([
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8,
        0xCF, 0xC0, 0xF0, 0x1F, 0x00, 0x05, 0x00, 0x01, 0xFF, 0x89, 0x99, 0x3D, 0x1D, 0x00, 0x00,
        0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ]);
    let image = format!("![Dot](data:image/png;base64,{png})");
    let (markup, _) = body(&format!(
        "{image}\n\nText[^1].\n\n[^1]: See:\n\n    {image}\n"
    ));
    assert_eq!(markup.matches("#fw-figure(").count(), 1, "{markup}");
    assert!(markup.contains("#fw-note[See\\:\n\n#fw-image("), "{markup}");
}

/// A TOC marker in a quote or a list counts as the document's, and moves before it: a
/// theme's contents may start a page, which no container allows.
#[test]
fn a_toc_marker_in_a_quote_counts_as_the_document_s() {
    let markdown = "# A\n\n> <!-- toc -->\n\n- a\n\n  <!-- toc -->\n";
    let (job, _) = job_with(markdown, &paper_toc(TocShow::Never));
    assert!(!job.main.contains("#fw-toc()"), "{}", job.main);
    for show in [TocShow::Auto, TocShow::Always] {
        let (job, _) = job_with(markdown, &paper_toc(show));
        assert_eq!(job.main.matches("#fw-toc()").count(), 2, "{}", job.main);
        assert!(!job.main.contains("#fw-quote"), "{}", job.main);
        assert!(
            job.main
                .contains("#fw-toc()\n\n#list(tight: true,\n  [a],\n)"),
            "{}",
            job.main
        );
    }
}
