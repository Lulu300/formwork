//! Tests of the source text kept for the blocks Word did not change.

use super::matching::{group_hash, is_subsequence};
use super::*;
use crate::markdown::parse;

use std::cell::Cell;
use std::path::PathBuf;

use formwork_core::diagram::{DiagramRenderer, DiagramRequest, DiagramResult};
use formwork_core::profile::{FirstH1, ProfileStore, ThematicBreak};
use formwork_core::typography::Typography;
use formwork_core::{FamilyPackage, ProfilePackage};

thread_local! {
    /// Makes [`block_hashes`] read the whole body back, as it did before it read only
    /// the blocks that may read back otherwise.
    pub(super) static FULL_READ_BACK: Cell<bool> = const { Cell::new(false) };
}

/// A document with a block of every kind, and inlines of every kind, at the top level
/// and nested, with what the selective read-back must read: an empty list item
/// before a block, text Word cannot hold, a refused formula and a diagram.
const EVERY_KIND: &str = "# Every kind

Text with *emphasis*, **strong *both***, ~~strike~~, <u>under</u>, H<sub>2</sub>O,
x<sup>2</sup>, `code`, a [link](https://example.com \"Title\"), a [heading
link](#lists), a line\\
break, an <!-- inline comment --> and $x^2$ inline.

A note[^1] and a picture ![Pixel](pixel.png \"A pixel\").

## Lists

- one
- two
  - nested
- three

3. three
4. four

- [ ] task
- [x] done

- ☐ glyph

1. ☑ x

- <!-- only a comment -->

# <!-- only a comment -->

A <!-- one --><!-- two --> b

| Comments | Text |
|---|---|
| <!-- a --><!-- b --> | c |

- first
-

Paragraph after the open item.

- item

  with a second paragraph

  ```
  code in item
  ```

> A quote
>
> - with a list
>
> > nested

> [!NOTE]
> An alert.

| Left | Center | Right | None |
|:---|:---:|---:|---|
| a | **b** | `c` | [d](https://e.org) |
| <br> | e<br>f | | g |

<table><tr><td colspan=\"2\">merged</td></tr></table>

<div>raw html</div>

---

<!-- pagebreak -->

<!-- toc -->

<!-- a comment -->

$$
\\frac{a}{b}
$$

$$
\\begin{unknown}x
$$

```rust
fn main() {}
```

```mermaid
graph TD; A-->B
```

```

  indented line
```

Text Word cannot hold: \u{1}.

[^1]: The note, with `code`.
";

/// Draws every diagram as a box.
struct Boxes;

impl DiagramRenderer for Boxes {
    fn render(&self, requests: &[DiagramRequest]) -> Vec<DiagramResult> {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="320" height="120"><rect width="320" height="120"/></svg>"#;
        (requests.iter())
            .map(|_| DiagramResult::Svg {
                svg: svg.into(),
                notes: Vec::new(),
            })
            .collect()
    }
}

/// The built-in default profile in `lang`, as `change` sets it.
fn default_package(lang: &str, change: impl FnOnce(&mut Profile)) -> ProfilePackage {
    package_with_template(lang, change, |_| {})
}

/// As [`default_package`], with the built-in Word template changed by `edit`, as a
/// company template differs from it.
fn package_with_template(
    lang: &str,
    change: impl FnOnce(&mut Profile),
    edit: impl FnOnce(&mut Package),
) -> ProfilePackage {
    let none = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/no-profiles");
    let built_in = ProfileStore::new(none)
        .load("default")
        .expect("built-in default")
        .resolve(None)
        .expect("default variant")
        .value;
    let mut profile = built_in.profile;
    change(&mut profile);
    let mut template = Package::open(&built_in.template.expect("built-in template"))
        .expect("built-in template opens");
    edit(&mut template);
    let template = template.save().expect("edited template");
    FamilyPackage::single(profile, lang.into(), template)
        .resolve(None)
        .expect("variant")
        .value
}

/// Replaces `from` with `to` in the part `name` of the template, which must hold it.
fn replace_in(template: &mut Package, name: &str, from: &str, to: &str) {
    let xml = template.part_str(name).expect("part");
    assert!(xml.contains(from), "{name} lacks {from}");
    let edited = xml.replacen(from, to, 1);
    template.set_part(name, edited.into_bytes());
}

/// The `block_hashes` the conversion of `markdown` with `package` stores, with the
/// whole body read back when `full`.
fn stored_hashes(markdown: &str, dir: &Path, package: &ProfilePackage, full: bool) -> Vec<String> {
    FULL_READ_BACK.set(full);
    let docx = crate::markdown_to_docx(markdown, dir, package, &[], true, None, &Boxes);
    FULL_READ_BACK.set(false);
    let docx = docx.expect("MD → DOCX").value;
    crate::read_metadata(&docx)
        .expect("metadata")
        .expect("Formwork metadata")
        .block_hashes
}

/// The Markdown files of every fixture but the front matter ones, which test the front
/// matter, not the body, and of the torture corpus.
fn fixture_documents() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    let entries = |dir: &Path| -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .collect();
        found.sort();
        found
    };
    let torture = entries(&root.join("torture")).into_iter().filter(|path| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        name.strip_suffix(".md")
            .is_some_and(|name| !name.contains('.') && name != "README")
    });
    (entries(&root).into_iter())
        .filter(|category| !category.ends_with("fmt") && !category.ends_with("torture"))
        .flat_map(|category| entries(&category))
        .map(|dir| dir.join("input.md"))
        .filter(|input| input.is_file())
        .chain(torture)
        .collect()
}

/// How many generated documents each option set converts.
const GENERATED: u64 = 150;

/// A small deterministic random source (xorshift64), so that a seed always gives the
/// same document.
struct Random(u64);

impl Random {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    /// A number below `n`.
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % n as u64).expect("below usize")
    }

    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }

    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len())]
    }
}

/// Inline Markdown pieces: text, formatting (adjacent, nested, with edge spaces),
/// links, code, comments, formulas, pictures, task glyphs, tabs and characters Word
/// cannot hold or typography changes.
const INLINES: &[&str] = &[
    "plain words",
    "more text",
    "**bold**",
    "*em*",
    "***both***",
    "**a** **b**",
    "**a****b**",
    "*a*_b_",
    "**bold *nested* end**",
    "~~strike~~",
    "<u>under</u>",
    "<u> spaced </u>",
    "H<sub>2</sub>O",
    "x<sup>2</sup>",
    "`code`",
    "`` a `tick` ``",
    "**`bold code`**",
    "[link](https://example.com)",
    "[titled](https://example.com \"A title\")",
    "[odd title](https://example.com \"  two  spaces \")",
    "[*em link*](https://example.com/a#b)",
    "[to a heading](#section-1)",
    "[to nothing](#missing)",
    "<!-- note -->",
    "<!-- a --><!-- b -->",
    "$x^2$",
    "$\\begin{bad}$",
    "![pixel](pixel.png)",
    "![titled pixel](pixel.png \"Pixel\")",
    "☐ open",
    "☑ done",
    "☒",
    "tab\there",
    "bad\u{1}char",
    "line\\\nbreak",
    "&amp; &lt;tag&gt;",
    "\"quoted\" it's",
    "wait...",
    "dash -- and --- more",
    "1 234,50 €",
    "12 %",
    "a : b ; c ! d ?",
    "«guillemets»",
    "\u{a0}nbsp\u{202f}narrow",
    "https://bare.example.org",
    "*not em *",
    "\\*escaped\\*",
];

/// One line of inline Markdown: one to four pieces, joined by a space or not, and a
/// footnote now and then, whose definition goes to `notes`.
fn inline_line(random: &mut Random, notes: &mut Vec<String>) -> String {
    let mut parts: Vec<String> = (0..1 + random.below(4))
        .map(|_| random.pick(INLINES).to_owned())
        .collect();
    if random.one_in(8) {
        notes.push(format!("Note {} with *text*.", notes.len() + 1));
        parts.push(format!("[^{}]", notes.len()));
    }
    let glue = if random.one_in(5) { "" } else { " " };
    parts.join(glue)
}

/// A list at `depth`: bullet, ordered or task items, some empty, some with a second
/// paragraph, code or a nested list.
fn list(random: &mut Random, depth: usize, notes: &mut Vec<String>) -> String {
    let indent = "  ".repeat(depth);
    let start = 1 + random.below(3);
    let kind = random.below(3);
    let mut out = String::new();
    for n in 0..1 + random.below(4) {
        let marker = match kind {
            0 => "-".to_owned(),
            1 => format!("{}.", start + n),
            _ => if random.one_in(2) { "- [ ]" } else { "- [x]" }.to_owned(),
        };
        let pad = " ".repeat(marker.len() + 1);
        if random.one_in(8) {
            out += &format!("{indent}{marker}\n");
            continue;
        }
        out += &format!("{indent}{marker} {}\n", inline_line(random, notes));
        match random.below(10) {
            0 => out += &format!("\n{indent}{pad}{}\n\n", inline_line(random, notes)),
            1 => out += &format!("\n{indent}{pad}```\n{indent}{pad}code\n{indent}{pad}```\n\n"),
            2 if depth < 2 => out += &list(random, depth + 1, notes),
            _ => {}
        }
    }
    out
}

/// A table, with aligned columns or numbers now and then.
fn table(random: &mut Random, notes: &mut Vec<String>) -> String {
    let columns = 2 + random.below(3);
    let aligns = [":---", ":---:", "---:", "---"];
    let row = |random: &mut Random, notes: &mut Vec<String>| -> String {
        let cells: Vec<String> = (0..columns)
            .map(|_| match random.below(4) {
                0 => random
                    .pick(&["1 234,50", "12", "3,5 %", "-", ""])
                    .to_owned(),
                _ => inline_line(random, notes)
                    .replace('|', "\\|")
                    .replace('\n', " "),
            })
            .collect();
        format!("| {} |\n", cells.join(" | "))
    };
    let mut out = row(random, notes);
    let rule: Vec<&str> = (0..columns)
        .map(|_| {
            if random.one_in(3) {
                random.pick(&aligns)
            } else {
                "---"
            }
        })
        .collect();
    out += &format!("| {} |\n", rule.join(" | "));
    for _ in 0..1 + random.below(3) {
        out += &row(random, notes);
    }
    out
}

/// One block of any kind the writer supports.
fn block(random: &mut Random, notes: &mut Vec<String>) -> String {
    match random.below(20) {
        0 => format!(
            "{} Section {}\n",
            "#".repeat(1 + random.below(6)),
            random.below(3)
        ),
        1 => format!("## {}\n", inline_line(random, notes)),
        2..=5 => format!("{}\n", inline_line(random, notes)),
        6 | 7 => list(random, 0, notes),
        8 => table(random, notes),
        9 => {
            let language = random.pick(&["", "rust", "mermaid", "latex", "math"]);
            format!("```{language}\nlet a = 1;\n\tindented\n\n  spaced\n```\n")
        }
        10 => format!(
            "> {}\n>\n> - item\n>\n> > nested\n",
            inline_line(random, notes)
        ),
        11 => {
            let kind = random.pick(&["NOTE", "TIP", "WARNING"]);
            format!("> [!{kind}]\n> {}\n", inline_line(random, notes))
        }
        12 => random
            .pick(&[
                "<div>raw html</div>\n",
                "<table><tr><td colspan=\"2\">m</td></tr></table>\n",
            ])
            .to_owned(),
        13 => random
            .pick(&["***\n", "<!-- pagebreak -->\n", "<!-- toc -->\n"])
            .to_owned(),
        14 => "<!-- a comment block -->\n".to_owned(),
        15 => random
            .pick(&["$$\n\\frac{a}{b}\n$$\n", "$$\n\\begin{bad}x\n$$\n"])
            .to_owned(),
        16 => "![pixel](pixel.png \"A pixel\")\n".to_owned(),
        _ => format!("{}\n", inline_line(random, notes)),
    }
}

/// The generated document of `seed`: a run of random blocks, with the definitions of
/// its footnotes.
fn generated(seed: u64) -> String {
    let mut random = Random::new(seed);
    let mut notes = Vec::new();
    let mut out = String::new();
    for _ in 0..4 + random.below(12) {
        out += &block(&mut random, &mut notes);
        out.push('\n');
    }
    for (n, note) in notes.iter().enumerate() {
        out += &format!("[^{}]: {note}\n\n", n + 1);
    }
    out
}

/// Converts every fixture, [`EVERY_KIND`] and the [`GENERATED`] documents with
/// `package`, reading the body back selectively and whole, and panics with those whose
/// stored hashes differ: the fixture, or the seed and the generated document.
fn assert_selective_hashes_are_full_ones(package: &ProfilePackage) {
    let pixel =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/img/IMG-02-native-size");
    let mut documents: Vec<(String, String, PathBuf)> = (fixture_documents().into_iter())
        .map(|path| {
            let markdown = std::fs::read_to_string(&path).expect("fixture");
            let dir = path.parent().expect("folder").to_owned();
            (path.display().to_string(), markdown, dir)
        })
        .collect();
    assert!(documents.len() > 100, "the fixtures are missing");
    documents.push(("EVERY_KIND".into(), EVERY_KIND.into(), pixel.clone()));
    documents.extend(
        (0..GENERATED).map(|seed| (format!("seed {seed}"), generated(seed), pixel.clone())),
    );
    let differ: Vec<String> = (documents.iter())
        .filter(|(_, markdown, dir)| {
            stored_hashes(markdown, dir, package, false)
                != stored_hashes(markdown, dir, package, true)
        })
        .map(|(name, markdown, _)| match name.starts_with("seed") {
            true => format!("{name}:\n{markdown}"),
            false => name.clone(),
        })
        .collect();
    assert!(differ.is_empty(), "hashes differ:\n{}", differ.join("\n"));
}

/// The layout `rules`, as a profile writes them.
fn layout(rules: serde_json::Value) -> formwork_core::layout::Layout {
    serde_json::from_value(rules).expect("layout")
}

#[test]
fn the_selective_read_back_stores_the_hashes_of_the_full_one() {
    // The leading heading stays in the body, as in the round trip.
    assert_selective_hashes_are_full_ones(&default_package("en", |profile| {
        profile.options.first_h1 = Some(FirstH1::Keep);
    }));
}

#[test]
fn the_selective_read_back_agrees_with_typography_and_layout_rules() {
    // French typography, the leading heading taken as the title, and the layout rules
    // that change the Word output (TYP-04, HDG-05, LAY-19 to LAY-21).
    assert_selective_hashes_are_full_ones(&default_package("fr", |profile| {
        profile.typography = Typography::default();
        profile.layout = layout(serde_json::json!({
            "tables": {
                "width": "content",
                "split_rows": false,
                "align_numbers": true,
                "cell_padding": { "horizontal": "0.4cm", "vertical": "0.1cm" },
                "borders": "horizontal"
            },
            "images": { "captions": true, "max_width": 40, "align": "center" },
            "lists": { "keep_with_intro": true },
            "headings": { "page_break_before": [1, 2], "keep_with_next": true }
        }));
    }));
}

#[test]
fn the_selective_read_back_agrees_with_other_options() {
    assert_selective_hashes_are_full_ones(&default_package("en", |profile| {
        profile.options.first_h1 = Some(FirstH1::Keep);
        profile.options.thematic_break = Some(ThematicBreak::Hidden);
        profile.options.mermaid = Some(false);
        profile.options.page_break_after_toc = Some(false);
        profile.layout = layout(serde_json::json!({
            "tables": { "width": "page", "split_rows": true },
            "headings": {
                "page_break_before": [],
                "page_break_after": [1, 2, 3, 4, 5, 6],
                "keep_with_next": false
            },
            "widow_control": false,
            "toc_levels": 1
        }));
    }));
}

#[test]
fn the_selective_read_back_agrees_with_a_numbered_normal_style() {
    // A template whose Normal style carries a list: every plain paragraph is numbered.
    assert_selective_hashes_are_full_ones(&package_with_template(
        "en",
        |profile| profile.options.first_h1 = Some(FirstH1::Keep),
        |template| {
            let normal = r#"<w:name w:val="Normal"/><w:qFormat/></w:style>"#;
            let numbered = r#"<w:name w:val="Normal"/><w:qFormat/><w:pPr><w:numPr><w:numId w:val="2"/></w:numPr></w:pPr></w:style>"#;
            replace_in(template, "word/styles.xml", normal, numbered);
        },
    ));
}

#[test]
fn the_selective_read_back_agrees_with_a_numbered_default_style_of_another_id() {
    // The default paragraph style is named Normal but has the id Standard.
    assert_selective_hashes_are_full_ones(&package_with_template(
        "en",
        |profile| profile.options.first_h1 = Some(FirstH1::Keep),
        |template| {
            let styles = template.part_str("word/styles.xml").expect("styles");
            let renamed = styles
                .replace(r#"w:styleId="Normal""#, r#"w:styleId="Standard""#)
                .replace(
                    r#"<w:basedOn w:val="Normal"/>"#,
                    r#"<w:basedOn w:val="Standard"/>"#,
                )
                .replace(
                    r#"<w:next w:val="Normal"/>"#,
                    r#"<w:next w:val="Standard"/>"#,
                );
            template.set_part("word/styles.xml", renamed.into_bytes());
            let normal = r#"<w:name w:val="Normal"/><w:qFormat/></w:style>"#;
            let numbered = r#"<w:name w:val="Normal"/><w:qFormat/><w:pPr><w:numPr><w:numId w:val="2"/></w:numPr></w:pPr></w:style>"#;
            replace_in(template, "word/styles.xml", normal, numbered);
        },
    ));
}

#[test]
fn the_selective_read_back_agrees_with_lists_of_the_wrong_kind() {
    // List Bullet is numbered with a decimal list and List Number with a bullet one.
    assert_selective_hashes_are_full_ones(&package_with_template(
        "en",
        |profile| profile.options.first_h1 = Some(FirstH1::Keep),
        |template| {
            let (bullet, number) = (r#"<w:numId w:val="2"/>"#, r#"<w:numId w:val="3"/>"#);
            replace_in(
                template,
                "word/styles.xml",
                bullet,
                "<w:numId w:val=\"9\"/>",
            );
            replace_in(template, "word/styles.xml", number, bullet);
            replace_in(
                template,
                "word/styles.xml",
                "<w:numId w:val=\"9\"/>",
                number,
            );
        },
    ));
}

/// The body emitted for the blocks `read` gives, against a source without block
/// hashes, as a 1.0.0 file has.
fn reused(source: &str, read: &str) -> Output<String> {
    let metadata = EmbeddedMetadata {
        source: source.into(),
        ..EmbeddedMetadata::default()
    };
    emit_body(parse(read), Some(&metadata), true)
}

/// The body emitted for the blocks `read` gives, against a source whose block hashes
/// pair it with `generated`, the body as the DOCX was generated.
fn reused_after(source: &str, generated: &str, read: &str) -> Output<String> {
    let metadata = EmbeddedMetadata {
        source: source.into(),
        block_hashes: read_back_hashes(&parse(source).value, &parse(generated).value),
        ..EmbeddedMetadata::default()
    };
    emit_body(parse(read), Some(&metadata), true)
}

/// A source block written as it is takes its typeset copy; one written otherwise, or
/// past the lookahead, is typeset alone, to the same result.
#[test]
fn typeset_source_blocks_match_the_rules_applied_to_them() {
    let rules = formwork_core::typography::TypographyRules::defaults("fr");
    let typographer = crate::typography::Typographer::new(rules, "fr").value;
    let source = parse("# Titre : un\n\nIl dit « oui » !\n\nLe 1er mai 2024 ; fin ?\n\nRien").value;
    let mut written = source.clone();
    written.remove(0);
    written.insert(1, parse("Ajout : ici").value.remove(0));
    let mut typeset = written.clone();
    typographer.apply(&mut typeset);
    let mut expected = source.clone();
    typographer.apply(&mut expected);
    assert_ne!(expected, source);
    let made = Typeset {
        typographer: &typographer,
        typeset,
    };
    assert_eq!(made.of(&written, &source), expected);
}

fn ids(out: &Output<String>) -> Vec<&str> {
    out.warnings.iter().map(|w| w.id).collect()
}

#[test]
fn lst_04_a_table_or_heading_of_a_list_item_is_restored_when_unchanged() {
    let source = "- a\n\n  | k |\n  |---|\n  | v |\n- # H\n";
    let generated = "- a\n\n| k |\n| --- |\n| v |\n\n# H\n";
    let out = reused_after(source, generated, generated);
    assert_eq!(out.value, source);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    // Edited in Word: the blocks stay where Word has them, with a warning.
    let edited = "- a\n\n| k |\n| --- |\n| w |\n\n# H\n";
    let out = reused_after(source, generated, edited);
    assert_eq!(out.value, edited);
    assert_eq!(ids(&out), ["LST-04"]);
}

#[test]
fn lst_04_a_table_or_quote_of_a_middle_list_item_is_restored_when_unchanged() {
    let source = "- a\n\n  | k |\n  |---|\n  | v |\n- b\n\n  > q\n- c\n";
    let generated = "- a\n\n| k |\n| --- |\n| v |\n\n- b\n\n> q\n\n- c\n";
    let out = reused_after(source, generated, generated);
    assert_eq!(out.value, source);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    // Edited in Word: the blocks stay where Word has them, with a warning.
    let edited = "- a\n\n| k |\n| --- |\n| w |\n\n- b\n\n> q\n\n- c\n";
    let out = reused_after(source, generated, edited);
    assert_eq!(out.value, edited);
    assert_eq!(ids(&out), ["LST-04"]);
}

#[test]
fn lst_04_an_item_that_starts_with_a_heading_comes_back_once_from_an_older_file() {
    // Before 4.4, the empty paragraph of such an item was dropped: its heading read
    // back before the list, and the stored hash pairs the list with its later items.
    let source = "- # H\n\n  t\n- b\n";
    let generated = "# H\n\nt\n\n- b\n";
    let read = "-\n\n# H\n\nt\n\n- b\n";
    let out = reused_after(source, generated, read);
    assert_eq!(out.value, read);
    assert_eq!(ids(&out), ["LST-04"]);
}

#[test]
fn edited_blocks_after_many_lists_are_joined_in_linear_time() {
    // A global edit ("Replace all") leaves no block unchanged after the lists.
    let source = |lists: usize| -> String {
        (0..lists)
            .map(|i| {
                format!(
                    "- item{i} wordy\n- second{i} wordy\n\n{}",
                    "Some wordy text.\n\n".repeat(4)
                )
            })
            .collect()
    };
    let edit = |source: &str| source.replace("wordy", "wordz");
    let short = source(20);
    let edited = edit(&short);
    let out = reused_after(&short, &short, &edited);
    assert_eq!(out.value, edited.trim_end().to_owned() + "\n");
    crate::linear_time::assert_linear(200, |lists| {
        let source = source(lists);
        let stored = hashes(&parse(&source).value);
        let read = parse(&edit(&source)).value;
        let expected = hashes(&read);
        let (_, joined) = join_groups(&Source::new(&source, true), &stored, read);
        assert_eq!(joined, expected);
    });
}

#[test]
fn quo_02_a_quote_of_a_list_item_is_restored_when_unchanged() {
    let source = "- a\n- b\n\n  > q\n";
    let generated = "- a\n- b\n\n> q\n";
    let out = reused_after(source, generated, generated);
    assert_eq!(out.value, source);
}

#[test]
fn htm_01_units_word_does_not_hold_stay_between_reused_ones() {
    let source = "a\n\n<iframe src=\"x\"></iframe>\n\nb\n";
    let out = reused_after(source, "a\n\nb\n", "a\n\nb\n");
    assert_eq!(out.value, source);
}

#[test]
fn tbl_09_an_html_table_is_restored_without_a_header_warning() {
    let source = "<table><tr><td>a</td><td>b</td></tr></table>\n";
    let generated = "| a | b |\n| --- | --- |\n";
    let mut read = parse(generated);
    read.warnings
        .push(Warning::new(message::tbl_04_no_header()));
    let metadata = EmbeddedMetadata {
        source: source.into(),
        block_hashes: read_back_hashes(&parse(source).value, &read.value),
        ..EmbeddedMetadata::default()
    };
    let out = emit_body(read, Some(&metadata), true);
    assert_eq!(out.value, source);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
}

#[test]
fn an_edited_block_brings_its_footnote_once() {
    let source = "Text[^1] here.\n\nOther\nline.\n\n[^1]: Note.\n";
    let out = reused(source, "Edited[^1] here.\n\nOther line.\n\n[^1]: Note.\n");
    assert_eq!(
        out.value,
        "Edited[^1] here.\n\nOther\nline.\n\n[^1]: Note.\n"
    );
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
}

#[test]
fn lst_10_a_reused_list_stays_apart_from_an_edited_one() {
    let out = reused(
        "* a\n* b\n\n<!-- -->\n\n* c\n",
        "- a\n- b\n\n<!-- -->\n\n- d\n",
    );
    assert_eq!(out.value, "* a\n* b\n\n<!-- -->\n\n- d\n");
}

#[test]
fn txt_05_text_that_would_change_meaning_falls_back_to_canonical() {
    // Next to the edited list, the indented code would become part of the item.
    let source = "- a\n\n<!-- -->\n\n    code\n";
    let out = reused(source, "- b\n\n<!-- -->\n\n    code\n");
    assert_eq!(out.value, "- b\n\n```\ncode\n```\n");
    let ids: Vec<_> = out.warnings.iter().map(|w| w.id).collect();
    assert_eq!(ids, ["TXT-05"]);
}

#[test]
fn txt_05_a_footnote_label_taken_by_an_edited_block_falls_back_to_canonical() {
    // The kept `[^1]` definition and the edited block's own `[^1]` would clash.
    let source = "Kept[^1]\nwrapped.\n\nOther[^2] here.\n\n[^1]: A.\n\n[^2]: B.\n";
    let read = "Kept[^1] wrapped.\n\nEdited[^2] here.\n\n[^1]: A.\n\n[^2]: B.\n";
    let out = reused(source, read);
    assert_eq!(out.value, read);
    let ids: Vec<_> = out.warnings.iter().map(|w| w.id).collect();
    assert_eq!(ids, ["TXT-05"]);
}

#[test]
fn plain_mode_and_unmatched_blocks_give_canonical_markdown() {
    let read = parse("* a\n\nText\nwrapped.\n");
    assert_eq!(emit_body(read, None, true).value, "- a\n\nText wrapped.\n");
    assert_eq!(reused("Other.\n", "* a\n").value, "- a\n");
}

#[test]
fn a_block_word_cannot_hold_pairs_with_the_block_it_reads_back_as() {
    let source = parse("Text.\n\n> a\n>\n> > b\n\n# Title\n").value;
    let read = parse("Text.\n\n> a\n>\n> b\n").value;
    let paired = read_back_hashes(&source, &read);
    assert_eq!(paired[..2], hashes(&read));
    assert_eq!(paired[2], "");
    // Text lost from the middle of a block still pairs.
    assert!(is_subsequence("seeitherenote", "seeitttherenote"));
    assert!(!is_subsequence("ab", "ba"));
    // Two quotes read back as one: neither is that block.
    let source = parse("> a\n\n> b\n").value;
    let read = parse("> a\n>\n> b\n").value;
    assert_eq!(read_back_hashes(&source, &read), ["", ""]);
    // A list split by the quote of a middle item (QUO-02) pairs with the whole run.
    let source = parse("- a\n\n  > q\n- b\n").value;
    let read = parse("- a\n\n> q\n\n- b\n").value;
    assert_eq!(
        read_back_hashes(&source, &read),
        [group_hash(&hashes(&read))]
    );
    // Blocks of a kind pair in order when each side has as many (QUO-01, INL-01, IMG-08).
    let source = parse("> > a\n\n> > b\n\n*x **y** z* ![i](u.png)\n").value;
    let read = parse("> a\n\n> b\n\n*x y z* i\n").value;
    assert_eq!(read_back_hashes(&source, &read), hashes(&read));
    // An HTML table pairs with the pipe table Word gives back (TBL-09).
    let source = parse("<table><tr><td><a href=\"u\">a</a></td></tr></table>\n").value;
    let read = parse("| [a](u) |\n| --- |\n").value;
    assert_eq!(read_back_hashes(&source, &read), hashes(&read));
}
