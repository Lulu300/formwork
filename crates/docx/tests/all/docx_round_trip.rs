//! End to end: every Markdown fixture goes Markdown → DOCX → Markdown and keeps its
//! body byte for byte (source reuse, SPEC §8), also once the DOCX is edited.

mod caption;
mod container;
mod formula;
mod table;

use crate::common;
use common::Sketch;
use common::{Fixture, check_fixtures, edit_parts, plain};
use formwork_core::profile::{BodyStart, FirstH1};
use formwork_core::warning::Location;
use formwork_core::{Output, ProfilePackage};
use formwork_docx::{MarkdownFiles, check, docx_to_markdown, markdown_to_docx, parse_markdown};
use std::fs;
use std::io::{Cursor, Read};
use std::ops::Range;
use std::path::Path;

/// Front matter fixtures test the front matter, not the body conversion.
const SKIPPED_CATEGORIES: &[&str] = &["fmt"];

#[test]
fn markdown_fixtures_survive_a_docx_round_trip() {
    let package = profile_package();
    check_fixtures(|fixture| {
        let category = fixture.category.as_str();
        if SKIPPED_CATEGORIES.contains(&category) {
            return Ok(());
        }
        round_trip(fixture, &package)
    });
}

/// The layout rules change the Word output only: every fixture reads back as with the
/// layout turned off, with and without the metadata (V4-D3, LAY-01, LAY-12), and none of
/// the sizes they write is taken for one set in Word (TBL-06, IMG-02, MER-01).
#[test]
fn layout_rules_leave_the_round_trip_as_it_is() {
    let off = layout_package(serde_json::json!({ "enabled": false }));
    let layouts = [
        serde_json::json!({
            "tables": { "width": "content", "split_rows": false },
            "headings": { "page_break_before": [1, 2], "page_break_after": [3], "keep_with_next": true },
            "widow_control": true,
            "toc_levels": 5
        }),
        serde_json::json!({
            "tables": { "width": "page", "split_rows": true },
            "headings": {
                "page_break_before": [],
                "page_break_after": [1, 2, 3, 4, 5, 6],
                "keep_with_next": false
            },
            "widow_control": false,
            "toc_levels": 1
        }),
        // The 4.7 picture and table rules are dropped on the way back (LAY-13 to LAY-16).
        serde_json::json!({
            "tables": {
                "cell_padding": { "horizontal": "0.4cm", "vertical": "0.1cm" },
                "borders": "horizontal"
            },
            "images": { "max_width": 40, "align": "center" }
        }),
        // Captions are dropped on the way back, their text giving the titles (LAY-19).
        serde_json::json!({ "images": { "captions": true } }),
        // A list kept with its introduction reads back as any list (LAY-21).
        serde_json::json!({ "lists": { "keep_with_intro": true } }),
    ]
    .map(layout_package);
    check_fixtures(|fixture| {
        if SKIPPED_CATEGORIES.contains(&fixture.category.as_str()) {
            return Ok(());
        }
        let source = std::fs::read_to_string(fixture.input()).map_err(|e| e.to_string())?;
        let expected = read_back(fixture, &source, &off)?;
        for package in &layouts {
            let back = read_back(fixture, &source, package)?;
            if back != expected {
                return Err(format!(
                    "{:?} changes the Markdown\nback:\n{back:?}\nwithout:\n{expected:?}",
                    package.profile.layout
                ));
            }
        }
        Ok(())
    });
}

/// The round-trip profile with the `layout` record.
fn layout_package(layout: serde_json::Value) -> ProfilePackage {
    let mut package = profile_package();
    package.profile.layout = serde_json::from_value(layout).expect("layout record");
    package
}

/// The Markdown `source` reads back as after a conversion with `package`, with and without
/// the metadata.
fn read_back(
    fixture: &Fixture,
    source: &str,
    package: &ProfilePackage,
) -> Result<[String; 2], String> {
    let docx = markdown_to_docx(source, &fixture.dir, package, &[], true, None, &Sketch)
        .map_err(|e| format!("MD → DOCX failed: {e}"))?
        .value;
    let markdown = |bytes: &[u8]| {
        let output = docx_to_markdown(bytes, &package.profile, &fixture.dir.join("back.md"))
            .map_err(|e| format!("DOCX → MD failed: {e}"))?;
        let size = |key: &str| {
            matches!(
                key,
                "TBL-06.widths"
                    | "IMG-02.size"
                    | "IMG-02.crop"
                    | "MER-01.resized"
                    | "MER-01.cropped"
            )
        };
        match output.warnings.iter().find(|w| size(w.text.key())) {
            Some(warning) => Err(format!("a size Formwork wrote warns: {warning:?}")),
            None => Ok(output.value.markdown),
        }
    };
    Ok([markdown(&docx)?, markdown(&plain(&docx))?])
}

/// An edited paragraph comes back canonical, and its neighbours keep their source text
/// byte for byte: hard wraps (TXT-05), `*` bullets, a nested quote (QUO-01) and a
/// remote image (IMG-08).
#[test]
fn an_edited_block_comes_back_canonical_and_its_neighbours_as_written() {
    let markdown = "Text wrapped\nby hand.\n\n* one\n* two\n\nChange __this__.\n\n\
                    > outer\n>\n> > inner\n\n![Remote](https://example.com/a.png)\n";
    let back = edited(markdown, |xml| xml.replace(">Change <", ">Changed <"));
    assert_eq!(
        back.value.markdown,
        "Text wrapped\nby hand.\n\n* one\n* two\n\nChanged **this**.\n\n\
         > outer\n>\n> > inner\n\n![Remote](https://example.com/a.png)\n"
    );
    assert!(back.warnings.is_empty(), "{:?}", back.warnings);
}

/// Inserted, deleted and moved blocks do not shift the others, which keep their source.
#[test]
fn inserted_deleted_and_moved_blocks_leave_the_others_as_written() {
    let markdown = "First\nblock.\n\nSecond\nblock.\n\nThird\nblock.\n\nFourth\nblock.\n";
    let inserted = edited(markdown, |xml| {
        let at = paragraph(&xml, "Third block.").start;
        let new = "<w:p><w:r><w:t>New block.</w:t></w:r></w:p>";
        format!("{}{new}{}", &xml[..at], &xml[at..])
    });
    assert_eq!(
        inserted.value.markdown,
        "First\nblock.\n\nSecond\nblock.\n\nNew block.\n\nThird\nblock.\n\nFourth\nblock.\n"
    );
    let deleted = edited(markdown, |xml| {
        let second = paragraph(&xml, "Second block.");
        format!("{}{}", &xml[..second.start], &xml[second.end..])
    });
    assert_eq!(
        deleted.value.markdown,
        "First\nblock.\n\nThird\nblock.\n\nFourth\nblock.\n"
    );
    let moved = edited(markdown, |xml| {
        let fourth = paragraph(&xml, "Fourth block.");
        let rest = format!("{}{}", &xml[..fourth.start], &xml[fourth.end..]);
        let at = paragraph(&rest, "First block.").start;
        format!("{}{}{}", &rest[..at], &xml[fourth], &rest[at..])
    });
    assert_eq!(
        moved.value.markdown,
        "Fourth\nblock.\n\nFirst\nblock.\n\nSecond\nblock.\n\nThird\nblock.\n"
    );
}

/// A definition before the first block stays where it was.
#[test]
fn a_leading_definition_comes_back_in_place() {
    let package = profile_package();
    let markdown = "[top]: https://example.com\n\nSee [it][top]\nwrapped.\n\nOther\npara.\n";
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    let back =
        docx_to_markdown(&docx.value, &package.profile, Path::new("back.md")).expect("DOCX → MD");
    assert_eq!(back.value.markdown, markdown);
}

/// Next to an edited block, a block that uses a footnote or a link reference keeps its
/// text, and the definitions it uses come with it: in place when the text around them
/// is kept, else after the body.
#[test]
fn blocks_with_references_keep_their_text_next_to_an_edit() {
    let footnote = edited(
        "Para with a note[^n] and\na wrap.\n\nChange me.\n\n[^n]: The note.\n",
        |xml| xml.replace(">Change me.<", ">Changed me.<"),
    );
    assert_eq!(
        footnote.value.markdown,
        "Para with a note[^n] and\na wrap.\n\nChanged me.\n\n[^n]: The note.\n"
    );
    let link = edited(
        "See [the site][s]\nhere.\n\nChange me.\n\n[s]: https://example.com\n",
        |xml| xml.replace(">Change me.<", ">Changed me.<"),
    );
    assert_eq!(
        link.value.markdown,
        "See [the site][s]\nhere.\n\nChanged me.\n\n[s]: https://example.com\n"
    );
    let in_place = edited(
        "See [it][s]\nhere.\n\n[s]: https://example.com\n\nAlso\nkept.\n\nChange me.\n",
        |xml| xml.replace(">Change me.<", ">Changed me.<"),
    );
    assert_eq!(
        in_place.value.markdown,
        "See [it][s]\nhere.\n\n[s]: https://example.com\n\nAlso\nkept.\n\nChanged me.\n"
    );
}

/// Link titles read back from the tooltip: unchanged blocks keep their text, inline or
/// reference form, and an edited block keeps its title in canonical form.
#[test]
fn link_titles_come_back() {
    let package = profile_package();
    for markdown in [
        "See [the site](https://example.com \"T\")\nhere.\n",
        "See [the site][s]\nhere.\n\n[s]: https://example.com \"T\"\n",
    ] {
        let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
            .expect("MD → DOCX");
        let back = docx_to_markdown(&docx.value, &package.profile, Path::new("back.md"))
            .expect("DOCX → MD");
        assert_eq!(back.value.markdown, markdown);
    }
    let changed = edited(
        "Change [the site](https://example.com \"T\") here.\n",
        |xml| xml.replace(">Change <", ">Changed <"),
    );
    assert_eq!(
        changed.value.markdown,
        "Changed [the site](https://example.com \"T\") here.\n"
    );
}

/// A link in a footnote uses the relationships of the footnotes part: it stays a link,
/// even without source reuse.
#[test]
fn a_link_in_a_footnote_reads_back_as_a_link() {
    let package = profile_package();
    let markdown = "Text[^1].\n\n[^1]: Note with [f](https://example.com/f \"F\").\n";
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    let back = docx_to_markdown(&plain(&docx.value), &package.profile, Path::new("back.md"))
        .expect("DOCX → MD");
    assert_eq!(
        parse_markdown(&back.value.markdown).value,
        parse_markdown(markdown).value,
        "{}",
        back.value.markdown
    );
}

/// A first heading moved to the title leaves the body, and comes back in place with the
/// rest as written, footnote and link definitions included (HDG-05).
#[test]
fn a_heading_moved_to_the_title_comes_back_with_the_rest_as_written() {
    let mut package = profile_package();
    package.profile.options.first_h1 = None;
    let markdown = "# Title\n\nText\nwrapped.[^1] See [it][ref].\n\n[^1]: Note.\n\n[ref]: https://example.com\n";
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    let back =
        docx_to_markdown(&docx.value, &package.profile, Path::new("back.md")).expect("DOCX → MD");
    assert_eq!(back.value.markdown, markdown);
}

/// A file written by 1.0.0 has no block hashes: blocks Word holds as they are still
/// reuse their source, and a nested quote comes back flattened (QUO-01).
#[test]
fn a_1_0_0_metadata_part_still_converts() {
    let package = profile_package();
    let markdown = "Text wrapped\nby hand.\n\n> outer\n>\n> > inner\n";
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    let hashes = regex::Regex::new(r"&quot;block_hashes&quot;:\[[^\]]*\]").expect("regex");
    let old = edit_parts(&docx.value, |_, xml| {
        hashes
            .replace(&xml, "&quot;block_hashes&quot;:[]")
            .into_owned()
    });
    assert_ne!(old, docx.value, "no block hashes to remove");
    let back = docx_to_markdown(&old, &package.profile, Path::new("back.md")).expect("DOCX → MD");
    assert_eq!(
        back.value.markdown,
        "Text wrapped\nby hand.\n\n> outer\n>\n> inner\n"
    );
    let ids: Vec<_> = back.warnings.iter().map(|w| w.id).collect();
    assert_eq!(ids, ["QUO-01"]);
}

/// Code and quote bookmarks in footnotes never share an id with the body ones,
/// `_FormworkBody` included: Word wants bookmark ids unique across parts.
#[test]
fn bookmark_ids_are_unique_across_the_document_and_its_footnotes() {
    let markdown = "Text[^1].\n\n[^1]: Note.\n\n    ```\n    code\n    ```\n\n    > quoted\n";
    let docx = markdown_to_docx(
        markdown,
        Path::new("."),
        &profile_package(),
        &[],
        true,
        None,
        &Sketch,
    )
    .expect("MD → DOCX");
    let mut zip = zip::ZipArchive::new(Cursor::new(docx.value)).expect("zip");
    let mut names = Vec::new();
    let mut ids = Vec::new();
    for part in ["word/document.xml", "word/footnotes.xml"] {
        let mut xml = String::new();
        zip.by_name(part)
            .expect(part)
            .read_to_string(&mut xml)
            .expect("UTF-8 part");
        for (at, _) in xml.match_indices("<w:bookmarkStart ") {
            let tag = &xml[at..at + xml[at..].find("/>").expect("empty element")];
            let attr = |name: &str| {
                let start = tag.find(&format!(r#"{name}=""#)).expect(name) + name.len() + 2;
                tag[start..start + tag[start..].find('"').expect("quoted")].to_owned()
            };
            ids.push(attr("w:id"));
            names.push(attr("w:name"));
        }
    }
    for name in ["_FormworkBody", "_FormworkCode0", "_FormworkQuote1"] {
        assert!(names.iter().any(|n| n == name), "no {name} in {names:?}");
    }
    let mut unique = ids.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), ids.len(), "{names:?} have ids {ids:?}");
}

/// TXT-12: every character a Word document cannot hold is listed once, also when a
/// character reference gives it, and a later conversion does not list it again.
#[test]
fn txt_12_lists_the_characters_character_references_give() {
    let package = profile_package();
    let warnings = |markdown: &str| {
        markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
            .expect("MD → DOCX")
            .warnings
            .into_iter()
            .filter(|w| w.id == "TXT-12")
            .map(|w| w.message)
            .collect::<Vec<_>>()
    };
    let listed = warnings("a\u{2}b &#1; c &#7; and &#x7;\n");
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert!(listed[0].ends_with("U+0001, U+0002, U+0007"), "{listed:?}");
    assert!(warnings("plain\n").is_empty());
}

/// ENC-02: every fixture with CRLF line endings reads as with LF, code blocks included,
/// and its body comes back byte for byte, CRLF kept.
#[test]
fn enc_02_crlf_fixtures_read_as_lf_and_come_back_as_written() {
    let package = profile_package();
    check_fixtures(|fixture| {
        if SKIPPED_CATEGORIES.contains(&fixture.category.as_str()) {
            return Ok(());
        }
        let source = std::fs::read_to_string(fixture.input()).map_err(|e| e.to_string())?;
        let crlf = source.replace('\n', "\r\n");
        if parse_markdown(&crlf).value != parse_markdown(&source).value {
            return Err("CRLF line endings change the model".into());
        }
        round_trip_of(fixture, &crlf, &package)
    });
}

/// ENC-02: a CRLF document comes back in CRLF, front matter and edited blocks included.
#[test]
fn enc_02_a_crlf_document_comes_back_in_crlf() {
    let markdown =
        "---\r\ntitle: T\r\n---\r\n\r\nChange this.\r\n\r\n```\r\ncode\r\nlines\r\n```\r\n";
    let back = edited(markdown, |xml| {
        xml.replace(">Change this.<", ">Changed this.<")
    });
    assert_eq!(
        back.value.markdown,
        markdown.replace("Change this", "Changed this")
    );
}

fn round_trip(fixture: &Fixture, package: &ProfilePackage) -> Result<(), String> {
    let source = std::fs::read_to_string(fixture.input()).map_err(|e| e.to_string())?;
    round_trip_of(fixture, &source, package)
}

/// Converts `source`, the Markdown of `fixture`, to DOCX and back, and compares bodies.
fn round_trip_of(fixture: &Fixture, source: &str, package: &ProfilePackage) -> Result<(), String> {
    let docx = markdown_to_docx(source, &fixture.dir, package, &[], true, None, &Sketch)
        .map_err(|e| format!("MD → DOCX failed: {e}"))?;
    let back = docx_to_markdown(&docx.value, &package.profile, &fixture.dir.join("back.md"))
        .map_err(|e| format!("DOCX → MD failed: {e}"))?;
    // Every image is still next to the Markdown: none needs writing (SPEC §9).
    let written: Vec<_> = back.value.images.iter().map(|i| &i.path).collect();
    if !written.is_empty() {
        return Err(format!("images to write again: {written:?}"));
    }
    // No equation placeholder (U+0000) is ever left in the Markdown (MTH-02).
    if back.value.markdown.contains('\u{0}') {
        return Err("an equation placeholder is left in the Markdown".into());
    }
    let before = body(source)?;
    let after = body(&back.value.markdown)?;
    if before == after {
        Ok(())
    } else {
        Err(format!(
            "body changed\nback:\n{after:?}\nbefore:\n{before:?}"
        ))
    }
}

/// The body of a Markdown document, after its front matter.
fn body(markdown: &str) -> Result<String, String> {
    let parsed = formwork_core::front_matter::parse(markdown).map_err(|e| e.to_string())?;
    Ok(parsed.value.1.to_owned())
}

/// A profile whose generated body replaces the whole body of a minimal template.
fn profile_package() -> ProfilePackage {
    let mut profile = common::profile("round-trip", "Round trip", BodyStart::ReplaceAll);
    // A leading `# Title` would move to the front matter title (HDG-05): keep bodies whole.
    profile.options.first_h1 = Some(FirstH1::Keep);
    ProfilePackage::new(profile, common::minimal_docx("<w:p/>")).expect("profile package")
}

/// Converts `markdown` to DOCX, edits the main document XML with `edit`, as Word would
/// save a change, and converts the result back.
fn edited(markdown: &str, edit: impl Fn(String) -> String) -> Output<MarkdownFiles> {
    let package = profile_package();
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
        .expect("MD → DOCX");
    let changed = edit_parts(&docx.value, |name, xml| {
        if name == "word/document.xml" {
            edit(xml)
        } else {
            xml
        }
    });
    assert_ne!(changed, docx.value, "the edit changed nothing");
    docx_to_markdown(&changed, &package.profile, Path::new("back.md")).expect("DOCX → MD")
}

/// The range of the `<w:p>` element of `xml` that holds `text`.
fn paragraph(xml: &str, text: &str) -> Range<usize> {
    let at = xml.find(text).expect("text in the document");
    let start = xml[..at].rfind("<w:p>").expect("paragraph start");
    let end = at + xml[at..].find("</w:p>").expect("paragraph end") + "</w:p>".len();
    start..end
}

/// HTM-01: a tag that crosses Markdown formatting comes back as written: matching the
/// blocks Word gives back counts their text, not the names of their tags.
#[test]
fn htm_01_a_tag_across_formatting_comes_back_as_written() {
    let package = profile_package();
    for markdown in [
        "<u>a *b</u> c*\n",
        "Before\n\n- <u>a *b</u> c*\n- d\n\nAfter\n",
    ] {
        let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true, None, &Sketch)
            .expect("MD → DOCX");
        let back = docx_to_markdown(&docx.value, &package.profile, Path::new("back.md"))
            .expect("DOCX → MD");
        assert_eq!(back.value.markdown, markdown);
    }
}

/// The fixture named `name`.
fn fixture_named(name: &str) -> Fixture {
    common::fixtures()
        .into_iter()
        .find(|fixture| fixture.name == name)
        .unwrap_or_else(|| panic!("{name} fixture"))
}
