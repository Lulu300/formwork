//! Tests of the TOC page numbers of the ONLYOFFICE engine (PDF-15, PDF-17), on synthetic
//! documents and on PDFs that stand in for `x2t`'s.

use std::cell::Cell;
use std::path::PathBuf;

use lopdf::{Object, dictionary};

use super::*;
use crate::Engine;
use crate::onlyoffice::document::tests::docx;

/// The usual name of the main document part.
const DOCUMENT: &str = "word/document.xml";

/// The package relationships that name `target` as the main document part.
fn rels(target: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="{target}" Id="r1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument"/></Relationships>"#
    )
}

/// A table of contents as Formwork writes it, one entry per bookmark in `bookmarks`, with
/// the instruction `instruction`; each entry is a link when `links` is true.
fn toc(bookmarks: &[&str], instruction: &str, links: bool) -> String {
    let mut xml = String::from("<w:p><w:r><w:t>Table of Contents</w:t></w:r></w:p>");
    for (index, bookmark) in bookmarks.iter().enumerate() {
        let begin = if index == 0 {
            format!(
                r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> {instruction} </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>"#
            )
        } else {
            String::new()
        };
        let end = if index + 1 == bookmarks.len() {
            r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#
        } else {
            ""
        };
        let entry = format!(
            r#"<w:r><w:t>{bookmark}</w:t></w:r><w:r><w:tab/></w:r>{}"#,
            page_ref(bookmark, "<w:rPr><w:b/></w:rPr>")
        );
        let entry = if links {
            format!(r#"<w:hyperlink w:anchor="{bookmark}" w:history="1">{entry}</w:hyperlink>"#)
        } else {
            entry
        };
        xml += &format!("<w:p>{begin}{entry}{end}</w:p>");
    }
    xml
}

/// A `PAGEREF` field to `bookmark` with an empty result, its runs with the properties `rpr`.
fn page_ref(bookmark: &str, rpr: &str) -> String {
    format!(
        r#"<w:r>{rpr}<w:fldChar w:fldCharType="begin"/></w:r><w:r>{rpr}<w:instrText xml:space="preserve"> PAGEREF {bookmark} \h </w:instrText></w:r><w:r>{rpr}<w:fldChar w:fldCharType="separate"/></w:r><w:r>{rpr}<w:fldChar w:fldCharType="end"/></w:r>"#
    )
}

/// A heading paragraph with the bookmark `bookmark`; all have the same text.
fn heading(bookmark: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:bookmarkStart w:id="1" w:name="{bookmark}"/><w:r><w:t>Overview</w:t></w:r><w:bookmarkEnd w:id="1"/></w:p>"#
    )
}

/// A paragraph of text.
fn text(content: &str) -> String {
    format!("<w:p><w:r><w:t>{content}</w:t></w:r></w:p>")
}

/// The properties of a section, with `number_type` as its `w:pgNumType` attributes.
fn section(number_type: Option<&str>) -> String {
    let number_type = number_type.map_or(String::new(), |a| format!("<w:pgNumType {a}/>"));
    format!(r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>{number_type}<w:titlePg/></w:sectPr>"#)
}

/// A paragraph that ends a section with the given `w:pgNumType` attributes.
fn section_break(number_type: Option<&str>) -> String {
    format!("<w:p><w:pPr>{}</w:pPr></w:p>", section(number_type))
}

/// A main document part with `body`.
fn document(body: &str) -> String {
    format!(r#"<w:document xmlns:w="w"><w:body>{body}</w:body></w:document>"#)
}

/// The table of contents `xml` holds; panics without a usable one.
fn usable(xml: &str) -> Toc {
    Scan::new(xml).toc.expect("a TOC").expect("a usable TOC")
}

/// The numbers the TOC of `xml` shows for headings on the physical pages `pages`.
fn labels(xml: &str, pages: &[u32]) -> Vec<String> {
    usable(xml)
        .entries
        .iter()
        .zip(pages)
        .map(|(entry, &page)| {
            let numbering = entry.numbering;
            let from = numbering.from.map_or(1, |first| pages[first]);
            label(
                numbering.start + i64::from(page) - i64::from(from),
                numbering.format,
            )
        })
        .collect()
}

/// A PDF of `pages` pages whose links, in the order of each page's annotation array, are
/// `(page it is on, top of its rectangle, left, destination page)`; the destination's top
/// is 700 for every page.
fn pdf(path: &Path, pages: u32, links: &[(u32, i64, i64, u32)]) {
    let mut document = lopdf::Document::with_version("1.7");
    let tree = document.new_object_id();
    let ids: Vec<_> = (0..pages).map(|_| document.new_object_id()).collect();
    for (number, &id) in (1..=pages).zip(&ids) {
        let annotations: Vec<Object> = links
            .iter()
            .filter(|link| link.0 == number)
            .map(|&(_, top, left, target)| {
                let target = ids[usize::try_from(target - 1).unwrap()];
                Object::Dictionary(dictionary! {
                    "Type" => Object::Name(b"Annot".to_vec()),
                    "Subtype" => Object::Name(b"Link".to_vec()),
                    "Rect" => vec![left.into(), (top - 14).into(), (left + 400).into(), top.into()],
                    "Dest" => vec![Object::Reference(target), Object::Name(b"XYZ".to_vec()), 72.into(), 700.into(), 0.into()],
                })
            })
            .collect();
        document.objects.insert(
            id,
            Object::Dictionary(dictionary! {
                "Type" => Object::Name(b"Page".to_vec()),
                "Parent" => tree,
                "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
                "Annots" => annotations,
            }),
        );
    }
    document.objects.insert(
        tree,
        Object::Dictionary(dictionary! {
            "Type" => Object::Name(b"Pages".to_vec()),
            "Kids" => ids.iter().map(|&id| Object::Reference(id)).collect::<Vec<_>>(),
            "Count" => i64::from(pages),
        }),
    );
    let catalog = document.add_object(dictionary! {
        "Type" => Object::Name(b"Catalog".to_vec()),
        "Pages" => tree,
    });
    document.trailer.set("Root", catalog);
    document.save(path).unwrap();
}

/// A PDF whose TOC links, all on page 2, point to `targets`.
fn toc_pdf(path: &Path, targets: &[u32]) {
    let links: Vec<_> = (0..)
        .zip(targets)
        .map(|(index, &target)| (2, 700 - 20 * index, 72, target))
        .collect();
    pdf(path, 30, &links);
}

/// The results the TOC entries of the DOCX `docx` store, in order.
fn stored(docx: &Path, main: &str) -> Vec<String> {
    let xml = read_part(docx, main).unwrap();
    let pattern = Regex::new(r#"PAGEREF[^<]*</w:instrText></w:r><w:r>(?:<w:rPr><w:b/></w:rPr>)?<w:fldChar w:fldCharType="separate"/></w:r>(.*?)<w:r>(?:<w:rPr><w:b/></w:rPr>)?<w:fldChar w:fldCharType="end"/>"#).unwrap();
    let text = Regex::new(r"<w:t>([^<]*)</w:t>").unwrap();
    pattern
        .captures_iter(&xml)
        .map(|result| {
            text.captures_iter(&result[1])
                .map(|t| t[1].to_owned())
                .collect()
        })
        .collect()
}

/// Exports the DOCX made of the main document part `xml` with a stand-in for `x2t` that
/// writes, at each pass, a PDF whose TOC links point to the next pages of `passes`.
/// Returns the warning IDs, the number of passes and the results of the last copy.
fn export_with(xml: &str, passes: &[&[u32]]) -> (Vec<&'static str>, usize, Vec<String>) {
    export_named(DOCUMENT, xml, passes)
}

/// [`export_with`] for a DOCX whose main document part is named `main`.
fn export_named(
    main: &str,
    xml: &str,
    passes: &[&[u32]],
) -> (Vec<&'static str>, usize, Vec<String>) {
    let dir = tempfile::tempdir().unwrap();
    let docx = docx(
        dir.path(),
        &[
            ("_rels/.rels", &rels(&format!("/{main}"))),
            (main, xml),
            ("word/styles.xml", "<w:styles/>"),
        ],
    );
    let workspace = Workspace::new(dir.path(), Engine::OnlyOffice).unwrap();
    let pass = Cell::new(0);
    let output: PathBuf = workspace.output();
    let warnings = export(&docx, &workspace, || {
        let targets = passes[pass.get().min(passes.len() - 1)];
        pass.set(pass.get() + 1);
        toc_pdf(&output, targets);
        Ok(())
    })
    .unwrap();
    // The copy keeps the document's other parts.
    assert_eq!(
        read_part(&workspace.input(), "word/styles.xml").as_deref(),
        Some("<w:styles/>")
    );
    let ids = warnings.iter().map(|warning| warning.id).collect();
    (ids, pass.get(), stored(&workspace.input(), main))
}

/// Three headings after a table of contents, in one section.
fn three_headings() -> String {
    document(&format!(
        "{}{}{}{}{}",
        toc(&["a", "b", "c"], r#"TOC \o "1-3" \h \z \u"#, true),
        heading("a"),
        heading("b"),
        heading("c"),
        section(None)
    ))
}

#[test]
fn the_placeholder_has_as_many_digits_as_the_page_count() {
    assert_eq!(placeholder(0), "8");
    assert_eq!(placeholder(9), "8");
    assert_eq!(placeholder(10), "88");
    assert_eq!(placeholder(74), "88");
    assert_eq!(placeholder(120), "888");
    let words = "<w:t>x</w:t>".repeat(CHARACTERS_PER_PAGE * 12);
    assert_eq!(estimated_pages(&words), 13);
    assert_eq!(
        estimated_pages(r#"<w:t xml:space="preserve">short</w:t>"#),
        1
    );
}

/// The i-th TOC link gives the page of the i-th entry: links before the TOC are skipped,
/// the lines of a wrapped entry count once, and pages that go back are refused.
#[test]
fn links_map_to_entries_in_reading_order() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("links.pdf");
    // Page 1 links to page 9 (before the TOC). Page 2 lists its annotations bottom up; its
    // second entry wraps on two lines, the third goes on to page 3.
    pdf(
        &path,
        12,
        &[
            (1, 500, 72, 9),
            (2, 640, 72, 7),
            (2, 660, 90, 5),
            (2, 680, 72, 5),
            (2, 700, 72, 4),
            (3, 780, 72, 8),
        ],
    );
    let links = links(&path).unwrap();
    let pages: Vec<u32> = links.iter().map(|link| link.0).collect();
    assert_eq!(pages, [9, 4, 5, 7, 8]);
    assert_eq!(entry_pages(&links, 1, 4), Some(vec![4, 5, 7, 8]));
    assert_eq!(entry_pages(&links, 1, 5), None, "too few links");
    assert_eq!(entry_pages(&links, 0, 4), None, "pages go back");
    assert_eq!(super::links(&dir.path().join("missing.pdf")), None);
}

/// Page labels: a cover without a number, roman front matter, arabic restarting at 1 and a
/// section that goes on counting.
#[test]
fn numbers_follow_the_numbering_of_each_section() {
    let headings = ["foreword", "intro", "again", "details", "annex"];
    let xml = document(
        &[
            text("Cover"),
            toc(&headings, r#"TOC \o "1-3" \h \z \u"#, true),
            section_break(None),
            heading("foreword"),
            text("Front matter"),
            section_break(Some(r#"w:fmt="lowerRoman" w:start="1""#)),
            // An empty paragraph shows nothing before the first heading.
            "<w:p/>".to_owned(),
            heading("intro"),
            heading("again"),
            heading("details"),
            section_break(Some(r#"w:start="1""#)),
            heading("annex"),
            section(Some(r#"w:fmt="upperLetter""#)),
        ]
        .concat(),
    );
    assert_eq!(labels(&xml, &[3, 5, 6, 6, 9]), ["i", "1", "2", "2", "E"]);

    // One section: the cover is page 1 even when it shows no number.
    assert_eq!(labels(&three_headings(), &[2, 4, 11]), ["2", "4", "11"]);
    // A cover numbered 0, so that the next page shows 1.
    let zero = three_headings().replace(&section(None), &section(Some(r#"w:start="0""#)));
    assert_eq!(labels(&zero, &[2, 4, 11]), ["1", "3", "10"]);

    // A restarting section whose first heading has text before it: its start is unknown.
    let late = xml.replace(r#"<w:p/>"#, &text("Introduction"));
    assert!(Scan::new(&late).toc.unwrap().is_none());
    // A number format Formwork does not write.
    let dashes = xml.replace("upperLetter", "numberInDash");
    assert!(Scan::new(&dashes).toc.unwrap().is_none());

    assert_eq!(label(4, Format::UpperRoman), "IV");
    assert_eq!(label(1994, Format::LowerRoman), "mcmxciv");
    assert_eq!(label(28, Format::LowerLetter), "bb");
    assert_eq!(label(0, Format::LowerRoman), "0");
}

/// Two passes when the numbers keep the pages: the placeholders, then the numbers, which
/// the check of the second PDF confirms. The results keep the field's run properties.
#[test]
fn the_numbers_of_the_first_pass_are_written_and_checked() {
    let (ids, passes, results) = export_with(&three_headings(), &[&[3, 5, 12]]);
    assert_eq!((ids, passes), (vec![], 2));
    assert_eq!(results, ["3", "5", "12"]);
    let filled = usable(&three_headings()).fill(&three_headings(), &vec!["8".to_owned(); 3]);
    assert!(filled.contains(r#"<w:r><w:rPr><w:b/></w:rPr><w:t>8</w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:fldChar w:fldCharType="end"/>"#));
}

/// PDF-17: numbers that move the pages get one more pass; when that pass still moves them,
/// its PDF is kept with a warning.
#[test]
fn pdf_17_a_third_pass_then_a_warning() {
    let (ids, passes, results) = export_with(&three_headings(), &[&[3, 5, 12], &[4, 6, 13]]);
    assert_eq!((ids, passes), (vec![], 3));
    assert_eq!(results, ["4", "6", "13"]);

    let moving: [&[u32]; 3] = [&[3, 5, 12], &[4, 6, 13], &[5, 7, 14]];
    let (ids, passes, results) = export_with(&three_headings(), &moving);
    assert_eq!((ids, passes), (vec!["PDF-17"], 3));
    assert_eq!(results, ["4", "6", "13"]);
}

/// PDF-15: a TOC whose entries are not links, or a PDF whose links do not match them,
/// keeps the stored numbers with a warning; page references outside the TOC and tables of
/// figures warn too. A document without a TOC is exported once.
#[test]
fn pdf_15_fallbacks_keep_the_stored_numbers() {
    let unlinked = document(&format!(
        "{}{}{}",
        toc(&["a", "b"], r#"TOC \o "1-3" \z \u"#, false),
        heading("a"),
        heading("b")
    ));
    let (ids, passes, results) = export_with(&unlinked, &[&[3, 4]]);
    assert_eq!((ids, passes), (vec!["PDF-15"], 1));
    assert_eq!(results, ["", ""]);

    let (ids, passes, results) = export_with(&three_headings(), &[&[3, 5]]);
    assert_eq!((ids, passes), (vec!["PDF-15"], 2), "too few links");
    assert_eq!(results, ["", "", ""]);

    let missing = three_headings().replace(r#"w:name="c""#, r#"w:name="other""#);
    assert_eq!(export_with(&missing, &[&[3, 5, 12]]).0, ["PDF-15"]);

    let body_ref = format!("<w:p>{}</w:p>", page_ref("b", ""));
    assert!(Scan::new(&document(&body_ref)).other_page_refs);
    let figures = three_headings().replace(
        "</w:body>",
        &format!(
            "{}{}</w:body>",
            toc(&["a"], r#"TOC \h \z \c "Figure""#, true),
            body_ref
        ),
    );
    let (ids, passes, results) = export_with(&figures, &[&[3, 5, 12, 3]]);
    assert_eq!((ids, passes), (vec!["PDF-15"], 2));
    assert_eq!(results[..3], ["3", "5", "12"]);

    let plain = document(&(heading("a") + &text("No table of contents")));
    assert_eq!(export_with(&plain, &[&[3]]), (vec![], 1, vec![]));
}

/// PDF-15: the main part is read from the package relationships, whatever its name; a
/// package that names none keeps its stored numbers with a warning.
#[test]
fn the_main_part_is_the_one_the_relationships_name() {
    let (ids, passes, results) = export_named("word/main.xml", &three_headings(), &[&[3, 5, 12]]);
    assert_eq!((ids, passes), (vec![], 2));
    assert_eq!(results, ["3", "5", "12"]);

    let dir = tempfile::tempdir().unwrap();
    let no_rels = docx(dir.path(), &[(DOCUMENT, &three_headings())]);
    let workspace = Workspace::new(dir.path(), Engine::OnlyOffice).unwrap();
    let warnings = export(&no_rels, &workspace, || Ok(())).unwrap();
    assert_eq!(
        warnings.iter().map(|w| w.id).collect::<Vec<_>>(),
        ["PDF-15"]
    );
}
