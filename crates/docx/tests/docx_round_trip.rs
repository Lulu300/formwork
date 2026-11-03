//! End to end: every Markdown fixture goes Markdown → DOCX → Markdown and keeps its model.

mod common;

use std::io::{Cursor, Read, Write};
use std::path::Path;

use common::{Fixture, check_fixtures};
use formwork_core::ProfilePackage;
use formwork_core::profile::{Body, BodyStart, Profile};
use formwork_docx::{docx_to_markdown, markdown_to_docx, parse_markdown};

/// Fixtures whose model is expected to change, each with the pitfall rule that says so.
const LOSSY: &[(&str, &str)] = &[
    // Word has no nested quotes: they are flattened with a warning.
    ("QUO-01-nested-quotes", "QUO-01"),
    // Remote images are not fetched: their alt text stays.
    ("IMG-08-remote-url", "IMG-08"),
];

/// Front matter fixtures test the front matter, not the body conversion.
const SKIPPED_CATEGORIES: &[&str] = &["fmt"];

#[test]
fn markdown_fixtures_survive_a_docx_round_trip() {
    let package = profile_package();
    check_fixtures(|fixture| {
        if SKIPPED_CATEGORIES.contains(&fixture.category.as_str()) || is_lossy(fixture) {
            return Ok(());
        }
        round_trip(fixture, &package)
    });
}

/// The lossy fixtures still convert both ways, and warn with their rule on the way
/// the loss happens: there (IMG-08) or back (QUO-01).
#[test]
fn lossy_fixtures_warn_with_their_rule() {
    let package = profile_package();
    check_fixtures(|fixture| {
        let Some((_, id)) = LOSSY
            .iter()
            .find(|(name, _)| fixture.name.starts_with(name))
        else {
            return Ok(());
        };
        let source = std::fs::read_to_string(fixture.input()).map_err(|e| e.to_string())?;
        let docx = markdown_to_docx(&source, &fixture.dir, &package, &[], true)
            .map_err(|e| e.to_string())?;
        let back = docx_to_markdown(&docx.value, &package.profile, &fixture.dir.join("back.md"))
            .map_err(|e| e.to_string())?;
        let warnings: Vec<_> = docx.warnings.iter().chain(&back.warnings).collect();
        if warnings.iter().any(|warning| warning.id == *id) {
            Ok(())
        } else {
            Err(format!("expected a {id} warning, got {warnings:?}"))
        }
    });
}

/// Code and quote bookmarks in footnotes never share an id with the body ones,
/// `_FormworkBody` included: Word wants bookmark ids unique across parts.
#[test]
fn bookmark_ids_are_unique_across_the_document_and_its_footnotes() {
    let markdown = "Text[^1].\n\n[^1]: Note.\n\n    ```\n    code\n    ```\n\n    > quoted\n";
    let docx = markdown_to_docx(markdown, Path::new("."), &profile_package(), &[], true)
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

/// A quote inside a list item is not restored yet; the warning names that loss (QUO-02),
/// not nested quotes (QUO-01). A top-level quote after a list is told apart from it.
#[test]
fn a_quote_inside_a_list_item_warns_with_quo_02() {
    let package = profile_package();
    let warnings = |markdown: &str| {
        let docx =
            markdown_to_docx(markdown, Path::new("."), &package, &[], true).expect("MD → DOCX");
        let back = docx_to_markdown(&docx.value, &package.profile, Path::new("back.md"))
            .expect("DOCX → MD");
        back.warnings.iter().map(|w| w.id).collect::<Vec<_>>()
    };
    assert_eq!(warnings("- a\n\n  > q\n- b\n"), ["QUO-02"]);
    assert_eq!(warnings("- x\n\n  > - y\n"), ["QUO-02"]);
    assert!(warnings("- x\n\n> a\n").is_empty());
    assert_eq!(warnings("- x\n\n> > b\n>\n> c\n"), ["QUO-01"]);
    assert_eq!(warnings("- x\n\n> a\n>\n> > b\n"), ["QUO-01"]);
}

/// Task boxes are clickable controls that read back as tasks (LST-06), a list in a quote
/// reads back as part of the quote (QUO-02), and a hidden thematic break is still `---` (BRK-01).
#[test]
fn task_boxes_quoted_lists_and_hidden_breaks_round_trip() {
    let mut package = profile_package();
    package.profile.options.thematic_break = Some(formwork_core::profile::ThematicBreak::Hidden);
    let markdown = "- [x] done\n- [ ] todo\n\n> text\n>\n> - a\n> - b\n\n---\n\nend\n";
    let docx = markdown_to_docx(markdown, Path::new("."), &package, &[], true).expect("MD → DOCX");
    let mut zip = zip::ZipArchive::new(Cursor::new(docx.value.clone())).expect("zip");
    let mut xml = String::new();
    zip.by_name("word/document.xml")
        .expect("document")
        .read_to_string(&mut xml)
        .expect("UTF-8 part");
    assert_eq!(xml.matches("<w14:checkbox>").count(), 2);
    assert!(xml.contains("xmlns:w14=") && xml.contains(r#"mc:Ignorable="w14""#));
    assert!(xml.contains(r#"<w:pStyle w:val="Quote"/><w:numPr>"#));
    assert!(xml.contains("<w:rPr><w:vanish/></w:rPr></w:pPr></w:p>"));
    let back =
        docx_to_markdown(&docx.value, &package.profile, Path::new("back.md")).expect("DOCX → MD");
    assert!(back.warnings.is_empty(), "{:?}", back.warnings);
    assert_eq!(
        parse_markdown(&back.value.markdown).value,
        parse_markdown(markdown).value,
        "{}",
        back.value.markdown
    );
}

/// A quote nested in a quote still warns with QUO-01 when the quote holds lists (QUO-02).
#[test]
fn nested_quotes_around_lists_warn_with_quo_01() {
    let package = profile_package();
    for markdown in [
        "> - a\n>   > q\n",
        "> - a\n>\n>   > q\n>\n> c\n",
        "> > - a\n",
        "> - a\n>\n> > q\n",
    ] {
        let docx =
            markdown_to_docx(markdown, Path::new("."), &package, &[], true).expect("MD → DOCX");
        let back = docx_to_markdown(&docx.value, &package.profile, Path::new("back.md"))
            .expect("DOCX → MD");
        let ids: Vec<_> = back.warnings.iter().map(|w| w.id).collect();
        assert_eq!(ids, ["QUO-01"], "{markdown:?}");
    }
    // A plain continuation paragraph of a quoted item is not a nested quote.
    let docx = markdown_to_docx("> - a\n>\n>   more\n", Path::new("."), &package, &[], true)
        .expect("MD → DOCX");
    let back =
        docx_to_markdown(&docx.value, &package.profile, Path::new("back.md")).expect("DOCX → MD");
    assert!(back.warnings.is_empty(), "{:?}", back.warnings);
}

fn is_lossy(fixture: &Fixture) -> bool {
    LOSSY.iter().any(|(name, _)| fixture.name.starts_with(name))
}

fn round_trip(fixture: &Fixture, package: &ProfilePackage) -> Result<(), String> {
    let source = std::fs::read_to_string(fixture.input()).map_err(|e| e.to_string())?;
    let docx = markdown_to_docx(&source, &fixture.dir, package, &[], true)
        .map_err(|e| format!("MD → DOCX failed: {e}"))?;
    let back = docx_to_markdown(&docx.value, &package.profile, &fixture.dir.join("back.md"))
        .map_err(|e| format!("DOCX → MD failed: {e}"))?;
    let before = parse_markdown(&source).value;
    let after = parse_markdown(&back.value.markdown).value;
    // Every image is still next to the Markdown: none needs writing (SPEC §9).
    let written: Vec<_> = back.value.images.iter().map(|i| &i.path).collect();
    if !written.is_empty() {
        return Err(format!("images to write again: {written:?}"));
    }
    if before == after {
        Ok(())
    } else {
        Err(format!(
            "model changed\nback:\n{}\nbefore: {before:#?}\nafter: {after:#?}",
            back.value.markdown
        ))
    }
}

/// A profile whose generated body replaces the whole body of a minimal template.
fn profile_package() -> ProfilePackage {
    ProfilePackage {
        profile: Profile {
            id: "round-trip".into(),
            name: "Round trip".into(),
            template: "template.docx".into(),
            output_name: None,
            body: Body {
                start: BodyStart::ReplaceAll,
            },
            fields: Default::default(),
            version_table: None,
            styles: Default::default(),
            options: Default::default(),
        },
        template: minimal_template(),
    }
}

/// The smallest DOCX Word opens: content types, relationships, styles, one empty paragraph.
fn minimal_template() -> Vec<u8> {
    const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    let parts = [
        (
            "[Content_Types].xml",
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/></Types>"#.to_string(),
        ),
        (
            "_rels/.rels",
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#.to_string(),
        ),
        (
            "word/_rels/document.xml.rels",
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#.to_string(),
        ),
        (
            "word/styles.xml",
            format!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles xmlns:w="{W}"><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style></w:styles>"#
            ),
        ),
        (
            "word/document.xml",
            format!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="{W}"><w:body><w:p/><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr></w:body></w:document>"#
            ),
        ),
    ];
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in parts {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .expect("zip entry");
        zip.write_all(content.as_bytes()).expect("zip write");
    }
    zip.finish().expect("zip finish").into_inner()
}
