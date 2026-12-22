//! Fixture harness shared by integration tests. Layout: `tests/fixtures/README.md`.

use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

use formwork_core::diagram::{DiagramRenderer, DiagramRequest, DiagramResult};
use formwork_core::profile::{Body, BodyStart, Profile, ProfileStore};
use formwork_core::{ProfilePackage, Warning};
use formwork_docx::{docx_to_markdown, emit_markdown, markdown_to_docx, parse_markdown};

pub mod controls;
pub mod libreoffice;
pub mod marks;

/// One fixture folder: `tests/fixtures/<category>/<ID>-<slug>/`.
#[allow(dead_code, reason = "unused by some test binaries")]
pub struct Fixture {
    /// Category folder name, e.g. `inl`.
    pub category: String,
    /// Fixture folder name, e.g. `INL-02-run-edge-spaces`.
    pub name: String,
    /// Path of the fixture folder.
    pub dir: PathBuf,
}

impl Fixture {
    /// The Markdown input of the fixture.
    pub fn input(&self) -> PathBuf {
        self.dir.join("input.md")
    }
}

/// Lists every fixture, sorted by path. An empty corpus gives an empty list.
#[allow(dead_code, reason = "unused by some test binaries")]
pub fn fixtures() -> Vec<Fixture> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    let mut fixtures = Vec::new();
    for category in subdirectories(&root) {
        for dir in subdirectories(&category) {
            fixtures.push(Fixture {
                category: file_name(&category),
                name: file_name(&dir),
                dir,
            });
        }
    }
    fixtures
}

/// Runs `check` on every fixture and panics with the list of failures.
#[allow(dead_code, reason = "unused by some test binaries")]
pub fn check_fixtures(check: impl Fn(&Fixture) -> Result<(), String>) {
    let failures: Vec<String> = fixtures()
        .iter()
        .filter_map(|fixture| {
            check(fixture)
                .err()
                .map(|error| format!("{}/{}: {error}", fixture.category, fixture.name))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Markdown body → model → Markdown body → model: both models must be equal, and
/// the emitted Markdown must match `expected.md` when the fixture has one.
/// Bodies only: fixtures checked here have no front matter.
// `expect` would fail in `fixtures.rs`, the test binary that uses it.
#[allow(dead_code, reason = "unused by the docx_round_trip test binary")]
pub fn markdown_round_trip(fixture: &Fixture) -> Result<(), String> {
    let source = fs::read_to_string(fixture.input()).map_err(|error| error.to_string())?;
    let first = parse_markdown(&source).value;
    let emitted = emit_markdown(&first).value;
    let second = parse_markdown(&emitted).value;
    if first != second {
        return Err(format!(
            "model changed after the round trip\nemitted:\n{emitted}\nbefore: {first:#?}\nafter: {second:#?}"
        ));
    }
    let expected_path = fixture.dir.join("expected.md");
    if expected_path.exists() {
        let expected = fs::read_to_string(&expected_path).map_err(|error| error.to_string())?;
        if emitted != expected {
            return Err(format!(
                "emitted Markdown differs from expected.md\nemitted:\n{emitted}\nexpected:\n{expected}"
            ));
        }
    }
    Ok(())
}

/// A profile without fields or options, whose template is `template.docx`.
#[allow(dead_code, reason = "unused by some test binaries")]
pub fn profile(id: &str, name: &str, start: BodyStart) -> Profile {
    Profile {
        id: id.into(),
        name: name.into(),
        template: Some("template.docx".into()),
        output_name: None,
        body: Body { start },
        fields: Default::default(),
        version_table: None,
        styles: Default::default(),
        options: Default::default(),
        typography: Default::default(),
        layout: Default::default(),
        page_numbers: Default::default(),
        align_proofing: false,
        option_aliases: Default::default(),
        linked_properties: Default::default(),
    }
}

/// The built-in default profile: its template numbers headings and has a TOC.
#[allow(dead_code, reason = "unused by some test binaries")]
pub fn default_package() -> ProfilePackage {
    let none = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/no-profiles");
    ProfileStore::new(none)
        .load("default")
        .expect("built-in default")
        .resolve(None)
        .expect("default variant")
        .value
}

/// The smallest DOCX Word opens, with `body_xml` (WordprocessingML paragraphs) as its
/// body: content types, relationships, a `Normal` style and an A4 section.
#[allow(dead_code, reason = "unused by some test binaries")]
pub fn minimal_docx(body_xml: &str) -> Vec<u8> {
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
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="{W}"><w:body>{body_xml}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr></w:body></w:document>"#
            ),
        ),
    ];
    zip_parts(&parts)
}

/// SharePoint's properties part as an ONLYOFFICE save leaves it (V4.10 point 9, TPL-39):
/// the `p:properties` root and its namespace declarations are gone, and `xsi:nil` on an
/// empty column has an unbound prefix. Made-up columns.
#[allow(dead_code, reason = "unused by some test binaries")]
pub const BROKEN_PROPERTIES: &str = include_str!("broken-properties.xml");

/// A zip package of these parts, by name, in order.
#[allow(dead_code, reason = "unused by some test binaries")]
pub fn zip_parts<N: AsRef<str>, S: AsRef<str>>(parts: &[(N, S)]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in parts {
        zip.start_file(name.as_ref(), zip::write::SimpleFileOptions::default())
            .expect("zip entry");
        zip.write_all(content.as_ref().as_bytes())
            .expect("zip write");
    }
    zip.finish().expect("zip finish").into_inner()
}

/// The texts of the synthetic Acme template in one language (TPL-22): the same document
/// in French and English, paragraph for paragraph, with a title, a version line, a name
/// and a date in a table, a checkbox group with its label, and a version table with a
/// sample row. All content is made up.
#[allow(dead_code, reason = "unused by some test binaries")]
pub struct Acme {
    pub title: &'static str,
    pub version: &'static str,
    pub name_label: &'static str,
    pub name: &'static str,
    pub date: &'static str,
    pub access: &'static str,
    pub options: [&'static str; 4],
    pub history: [&'static str; 3],
    pub sample: [&'static str; 3],
}

/// The French Acme template.
#[allow(dead_code, reason = "unused by some test binaries")]
pub const ACME_FR: Acme = Acme {
    title: "TITRE",
    version: "Version : x.yz",
    name_label: "Nom et rôle",
    name: "Prénom NOM et rôle",
    date: "JJ/MM/AAAA",
    access: "Accessibilité :",
    options: ["Libre", "Groupe", "Limitée", "Confidentielle"],
    history: ["Version", "Date", "Description des modifications"],
    sample: ["1.00", "01/2026", "Création"],
};

/// The English Acme template: [`ACME_FR`] translated.
#[allow(dead_code, reason = "unused by some test binaries")]
pub const ACME_EN: Acme = Acme {
    title: "TITLE",
    version: "Version: x.yz",
    name_label: "Name and title",
    name: "First Name LAST NAME and Title",
    date: "YYYY-MM-DD",
    access: "Access level:",
    options: ["Public", "Internal", "Restricted", "Confidential"],
    history: ["Version", "Date", "Description of changes"],
    sample: ["1.00", "2026-01", "Creation"],
};

/// The body of the Acme template with `texts`, `before` (paragraphs) at its start: the
/// title in the `Title` style, the version line, a table of a name and a date under
/// their labels, the checkbox group (the first box checked), the version table, then the
/// `{{body}}` marker.
#[allow(dead_code, reason = "unused by some test binaries")]
pub fn acme_body(texts: &Acme, before: &str) -> String {
    let p = |text: &str| format!(r#"<w:p><w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#);
    let cell = |text: &str| format!("<w:tc>{}</w:tc>", p(text));
    let boxes: String = texts
        .options
        .iter()
        .enumerate()
        .map(|(i, option)| {
            let mark = if i == 0 { "[X]" } else { "[ ]" };
            format!(r#"<w:r><w:t xml:space="preserve"> {mark} {option}</w:t></w:r>"#)
        })
        .collect();
    let row = |cells: &[&str]| {
        format!(
            "<w:tr>{}</w:tr>",
            cells.iter().map(|c| cell(c)).collect::<String>()
        )
    };
    format!(
        r#"{before}<w:p><w:pPr><w:pStyle w:val="Title"/></w:pPr><w:r><w:t>{title}</w:t></w:r></w:p>{version}<w:tbl><w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid><w:tr>{label}{date_label}</w:tr><w:tr>{name}{date}</w:tr></w:tbl><w:p><w:r><w:t xml:space="preserve">{access}</w:t></w:r>{boxes}</w:p><w:tbl>{history}{sample}</w:tbl>{marker}"#,
        title = texts.title,
        version = p(texts.version),
        label = cell(texts.name_label),
        date_label = cell("Date"),
        name = cell(texts.name),
        date = cell(texts.date),
        access = texts.access,
        history = row(&texts.history),
        sample = row(&texts.sample),
        marker = p("{{body}}"),
    )
}

/// The Acme template with `texts` ([`acme_body`]).
#[allow(dead_code, reason = "unused by some test binaries")]
pub fn acme(texts: &Acme) -> Vec<u8> {
    minimal_docx(&acme_body(texts, ""))
}

/// Sorted subfolders of `dir`; none when `dir` does not exist.
fn subdirectories(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .map(|entry| entry.expect("readable fixture folder").path())
        .filter(|path| path.is_dir())
        .collect();
    dirs.sort();
    dirs
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .expect("folder name")
        .to_string_lossy()
        .into_owned()
}

/// Draws each Mermaid diagram as a small SVG that holds its source, and refuses a source
/// that starts with `fail:`, the rest of its first line being the reason. Tests never run
/// the real renderer, which only the CLI links.
#[allow(dead_code, reason = "unused by some test binaries")]
pub struct Sketch;

impl DiagramRenderer for Sketch {
    fn render(&self, requests: &[DiagramRequest]) -> Vec<DiagramResult> {
        requests.iter().map(|r| sketch(&r.source)).collect()
    }
}

/// What [`Sketch`] draws for `source`: a 320 × 120 px box.
#[allow(dead_code, reason = "unused by some test binaries")]
pub fn sketch(source: &str) -> DiagramResult {
    if let Some(reason) = source.strip_prefix("fail:") {
        let reason = reason.lines().next().unwrap_or_default().trim();
        return DiagramResult::Refused(reason.to_owned());
    }
    let label = source
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('\n', " ");
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="320" height="120" viewBox="0 0 320 120"><rect x="1" y="1" width="318" height="118" fill="#eeeeff" stroke="#333366"/><desc>{label}</desc></svg>"##
    );
    DiagramResult::Svg {
        svg: svg.into_bytes(),
        notes: Vec::new(),
    }
}

/// The DOCX without its Formwork metadata, as a plain Word file (WRD-09).
#[allow(dead_code, reason = "unused by some test binaries")]
pub fn plain(docx: &[u8]) -> Vec<u8> {
    edit_parts(docx, |_, xml| {
        xml.replace("urn:formwork:v1", "urn:example:other")
    })
}

/// The DOCX with each UTF-8 part replaced by what `edit` gives for its name and text.
#[allow(dead_code, reason = "unused by some test binaries")]
pub fn edit_parts(docx: &[u8], edit: impl Fn(&str, String) -> String) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(docx)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).expect("zip entry");
        let name = file.name().expect("entry name").into_owned();
        let mut data = Vec::new();
        file.read_to_end(&mut data).expect("zip read");
        let data = match String::from_utf8(data) {
            Ok(text) => edit(&name, text).into_bytes(),
            Err(binary) => binary.into_bytes(),
        };
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .expect("zip entry");
        out.write_all(&data).expect("zip write");
    }
    out.finish().expect("zip finish").into_inner()
}

/// The text of the part `name` of `docx`.
#[allow(dead_code, reason = "unused by some test binaries")]
pub fn part(docx: &[u8], name: &str) -> String {
    let mut archive = zip::ZipArchive::new(Cursor::new(docx)).unwrap();
    let mut text = String::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text
}

/// The pitfall IDs of `warnings`, sorted.
#[allow(dead_code, reason = "unused by some test binaries")]
pub fn ids(warnings: &[Warning]) -> Vec<&str> {
    let mut ids: Vec<&str> = warnings.iter().map(|w| w.id).collect();
    ids.sort_unstable();
    ids
}

/// Converts `markdown` with `profile` and `template`.
#[allow(dead_code, reason = "unused by some test binaries")]
pub fn convert(profile: Profile, template: Vec<u8>, markdown: &str) -> (Vec<u8>, Vec<Warning>) {
    let package = ProfilePackage::new(profile, template).unwrap();
    let output = markdown_to_docx(
        markdown,
        Path::new("."),
        &package,
        &[],
        false,
        None,
        &Sketch,
    )
    .unwrap();
    (output.value, output.warnings)
}

/// The Markdown back from `docx` with `profile`, and its warnings.
#[allow(dead_code, reason = "unused by some test binaries")]
pub fn back(docx: &[u8], profile: &Profile) -> (String, Vec<Warning>) {
    let output = docx_to_markdown(docx, profile, Path::new("back.md")).unwrap();
    (output.value.markdown, output.warnings)
}
