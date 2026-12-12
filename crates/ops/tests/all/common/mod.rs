//! A throwaway Formwork home with synthetic profiles, shared by the ops and CLI tests.
//! All content is made up.

#![allow(dead_code, reason = "each test binary uses a different part")]

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use formwork_core::profile::{BodyStart, Field, ProfileStore, Target};
use formwork_core::{FamilyPackage, Profile, ProfilePackage};
use formwork_ops::{ConvertRequest, convert};
use tempfile::TempDir;

/// The docx test helpers: minimal templates and profiles.
#[path = "../../../../docx/tests/all/common/mod.rs"]
mod docx;

/// The synthetic Acme pair of templates, French and English (TPL-22).
#[allow(unused_imports, reason = "each test binary uses a different part")]
pub use docx::{ACME_EN, ACME_FR, Acme, acme, acme_body, minimal_docx};

/// Profile id with fields, a version format and an output name pattern.
pub const CORP: &str = "corp";

/// A temporary `FORMWORK_HOME` holding `default` and [`CORP`], plus a `work/` folder.
pub struct Home {
    dir: TempDir,
}

impl Home {
    /// Creates the home and installs both profiles.
    pub fn new() -> Self {
        let home = Self {
            dir: tempfile::tempdir().expect("temp dir"),
        };
        fs::create_dir_all(home.work()).expect("work folder");
        for profile in [default_profile(), corp_profile()] {
            home.store()
                .save(&package(profile))
                .expect("install profile");
        }
        home
    }

    /// The `FORMWORK_HOME` folder.
    pub fn root(&self) -> &Path {
        self.dir.path()
    }

    /// The profile store inside the home.
    pub fn store(&self) -> ProfileStore {
        ProfileStore::new(self.root().join("profiles"))
    }

    /// The folder for input and output documents.
    pub fn work(&self) -> PathBuf {
        self.root().join("work")
    }

    /// Writes a file in `work/`, creating its folder, and returns its path.
    pub fn write(&self, name: &str, content: impl AsRef<[u8]>) -> PathBuf {
        let path = self.work().join(name);
        fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        fs::write(&path, content).expect("write file");
        path
    }
}

/// `profile` with [`template`], as a family of one `en` variant.
pub fn package(profile: Profile) -> FamilyPackage {
    FamilyPackage::single(profile, "en".into(), template())
}

/// The default variant of the installed profile `id`, with its template.
pub fn installed(store: &ProfileStore, id: &str) -> ProfilePackage {
    store
        .load(id)
        .expect("installed profile")
        .resolve(None)
        .expect("default variant")
        .value
}

/// [`CORP`] as Formwork 2.0.0 exported it: a format 1 `profile.yaml` and `template.docx`.
pub fn corp_format_1() -> Vec<u8> {
    let yaml = "id: corp\nname: Corporate\ntemplate: template.docx\n\
        output_name: '{title}-V{version}'\nbody:\n  start: marker\nfields:\n  \
        title:\n    target: text:TITRE\n    required: true\n  \
        version:\n    target: text:x.yz\n    format: x.yz\n";
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, data) in [
        ("profile.yaml", yaml.as_bytes()),
        ("template.docx", &template()),
    ] {
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .expect("zip entry");
        std::io::Write::write_all(&mut out, data).expect("zip write");
    }
    out.finish().expect("zip finish").into_inner()
}

/// The fallback profile: no fields, body replaces the whole template.
pub fn default_profile() -> Profile {
    docx::profile("default", "Default", BodyStart::ReplaceAll)
}

/// A profile that fills `TITRE` (required) and `x.yz`, names its output
/// `{title}-V{version}`, and puts the body at the `{{body}}` marker.
pub fn corp_profile() -> Profile {
    let mut profile = docx::profile(CORP, "Corporate", BodyStart::Marker);
    profile.output_name = Some("{title}-V{version}".into());
    profile.fields.insert(
        "title".into(),
        Field {
            target: Some(text("TITRE")),
            required: true,
            ..Field::default()
        },
    );
    profile.fields.insert(
        "version".into(),
        Field {
            target: Some(text("x.yz")),
            format: Some("x.yz".into()),
            ..Field::default()
        },
    );
    profile.fields.insert(
        "access".into(),
        Field {
            target: Some(text("ACCESS")),
            default: Some("Internal".into()),
            options: vec!["Internal".into(), "Public".into()],
            ..Field::default()
        },
    );
    profile.fields.insert(
        "status".into(),
        Field {
            disabled: true,
            ..Field::default()
        },
    );
    profile
}

fn text(placeholder: &str) -> Target {
    Target::Text {
        placeholder: placeholder.into(),
        occurrence: None,
    }
}

/// A small DOCX with the `TITRE`, `x.yz` and `ACCESS` placeholders and a `{{body}}` marker.
pub fn template() -> Vec<u8> {
    docx_of(&["TITRE", "Version x.yz", "Access: ACCESS", "{{body}}"])
}

/// A small DOCX with one paragraph per text.
pub fn docx_of(paragraphs: &[&str]) -> Vec<u8> {
    let body: String = paragraphs
        .iter()
        .map(|text| format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>"))
        .collect();
    docx::minimal_docx(&body)
}

/// A copy of the DOCX `bytes` where `edit` changes the text of each part, or drops it
/// when it gives `None`.
pub fn rewrite_parts(bytes: Vec<u8>, edit: impl Fn(&str, String) -> Option<String>) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("DOCX");
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).expect("entry");
        let name = file.name().expect("name").into_owned();
        let mut data = String::new();
        std::io::Read::read_to_string(&mut file, &mut data).expect("text part");
        if let Some(data) = edit(&name, data) {
            out.start_file(name, zip::write::SimpleFileOptions::default())
                .expect("zip entry");
            std::io::Write::write_all(&mut out, data.as_bytes()).expect("zip write");
        }
    }
    out.finish().expect("zip finish").into_inner()
}

/// A copy of the DOCX `bytes` with one more part.
pub fn with_part(bytes: Vec<u8>, name: &str, data: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("DOCX");
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        out.raw_copy_file(archive.by_index(index).expect("entry"))
            .expect("copy entry");
    }
    out.start_file(name, zip::write::SimpleFileOptions::default())
        .expect("zip entry");
    std::io::Write::write_all(&mut out, data.as_bytes()).expect("zip write");
    out.finish().expect("zip finish").into_inner()
}

/// [`template`] without its styles part, as a hand-made file would be (TPL-15).
pub fn template_without_styles() -> Vec<u8> {
    rewrite_parts(template(), |name, data| {
        match name {
        "word/styles.xml" => None,
        "word/_rels/document.xml.rels" => Some(data.replace(
            r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>"#,
            "",
        )),
        "[Content_Types].xml" => Some(data.replace(
            r#"<Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>"#,
            "",
        )),
        _ => Some(data),
    }
    })
}

/// Content type of the main part of a Word document.
pub const DOCUMENT_MAIN: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";
/// Content type of the main part of a Word template.
pub const TEMPLATE_MAIN: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.template.main+xml";

/// [`template`] as a real `.dotx`: its main part declared a template (WRD-10).
pub fn dotx_template() -> Vec<u8> {
    rewrite_parts(template(), |name, data| {
        Some(match name {
            "[Content_Types].xml" => data.replace(DOCUMENT_MAIN, TEMPLATE_MAIN),
            _ => data,
        })
    })
}

/// The content type `[Content_Types].xml` gives the main part `/word/document.xml`.
pub fn main_content_type(docx: &[u8]) -> String {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(docx)).expect("DOCX");
    let mut types = String::new();
    std::io::Read::read_to_string(
        &mut archive
            .by_name("[Content_Types].xml")
            .expect("content types"),
        &mut types,
    )
    .expect("text part");
    let at = types
        .find(r#"PartName="/word/document.xml""#)
        .expect("main part override");
    let rest = &types[at..];
    let start = rest.find(r#"ContentType=""#).expect("content type") + r#"ContentType=""#.len();
    rest[start..start + rest[start..].find('"').expect("closing quote")].to_owned()
}

/// A template with a cover line, then sample content that starts at a `Heading 1`
/// paragraph: no marker, no table of contents (TPL-09).
pub fn template_with_first_heading() -> Vec<u8> {
    let body = r#"<w:p><w:r><w:t>Cover line</w:t></w:r></w:p><w:p><w:pPr><w:pStyle w:val="Titre1"/></w:pPr><w:r><w:t>Sample heading</w:t></w:r></w:p><w:p><w:r><w:t>Sample text</w:t></w:r></w:p>"#;
    let heading = r#"<w:style w:type="paragraph" w:styleId="Titre1"><w:name w:val="heading 1"/></w:style></w:styles>"#;
    rewrite_parts(docx::minimal_docx(body), |name, data| {
        Some(match name {
            "word/styles.xml" => data.replace("</w:styles>", heading),
            _ => data,
        })
    })
}

/// A plain Word file: no Formwork metadata, bookmark or body marker (WRD-09).
pub fn plain_docx() -> Vec<u8> {
    docx::minimal_docx("<w:p><w:r><w:t>Plain text.</w:t></w:r></w:p>")
}

/// A plain Word file with one paragraph per text.
pub fn docx_with_text(paragraphs: &[&str]) -> Vec<u8> {
    let body: String = paragraphs
        .iter()
        .map(|text| format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>"))
        .collect();
    docx::minimal_docx(&body)
}

/// A Word file with one tracked insertion, so that its conversion gives a review file.
pub fn reviewed_docx() -> Vec<u8> {
    docx::minimal_docx(
        r#"<w:p><w:r><w:t xml:space="preserve">Plain </w:t></w:r><w:ins w:id="1" w:author="Marie Martin" w:date="2026-10-20T08:00:00Z"><w:r><w:t>added</w:t></w:r></w:ins></w:p>"#,
    )
}

/// Whether LibreOffice is installed, which the PDF tests need. Tests that export always
/// name LibreOffice: `auto` would pick Word on a computer that has it.
pub fn libreoffice_available() -> bool {
    let found = formwork_pdf::available().contains(&formwork_pdf::Engine::LibreOffice);
    if !found {
        eprintln!("skipped: LibreOffice not found (set SOFFICE or install it)");
    }
    found
}

/// The synthetic 1×1 PNG of the `IMG-02` fixture.
pub fn pixel_png() -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/img/IMG-02-native-size/pixel.png");
    fs::read(path).expect("fixture image")
}

/// `docx` with SharePoint's properties part as an ONLYOFFICE save leaves it (TPL-39),
/// linked from its main document as a data store, which LibreOffice then refuses to open.
pub fn with_broken_properties(docx: Vec<u8>) -> Vec<u8> {
    let linked = rewrite_parts(docx, |name, data| {
        Some(match name {
            "word/_rels/document.xml.rels" => data.replace(
                "</Relationships>",
                r#"<Relationship Id="rId90" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXml" Target="../customXml/item1.xml"/></Relationships>"#,
            ),
            "[Content_Types].xml" => data.replace(
                "</Types>",
                r#"<Override PartName="/customXml/itemProps1.xml" ContentType="application/vnd.openxmlformats-officedocument.customXmlProperties+xml"/></Types>"#,
            ),
            _ => data,
        })
    });
    let props = r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><ds:datastoreItem ds:itemID="{6C1B0A51-7A0B-4C2E-9E43-3B0D7A1C5E11}" xmlns:ds="http://schemas.openxmlformats.org/officeDocument/2006/customXml"><ds:schemaRefs><ds:schemaRef ds:uri="http://schemas.microsoft.com/office/2006/metadata/properties"/></ds:schemaRefs></ds:datastoreItem>"#;
    let props_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXmlProps" Target="itemProps1.xml"/></Relationships>"#;
    let linked = with_part(linked, "customXml/itemProps1.xml", props);
    let linked = with_part(linked, "customXml/_rels/item1.xml.rels", props_rels);
    with_part(linked, "customXml/item1.xml", docx::BROKEN_PROPERTIES)
}

/// A small DOCX with `body_xml` (WordprocessingML paragraphs and tables) as its body.
pub fn docx_with_body(body_xml: &str) -> Vec<u8> {
    docx::minimal_docx(body_xml)
}

/// The text of the main document of the DOCX at `path`, one line per paragraph.
pub fn docx_text(path: &Path) -> String {
    let mut zip = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    let mut xml = String::new();
    zip.by_name("word/document.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    // Without the tags: each paragraph is a line.
    let mut text = String::new();
    let mut in_tag = false;
    for c in xml.replace("</w:p>", "\n").chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => text.push(c),
            _ => {}
        }
    }
    text
}

/// Converts a Markdown file of the Acme profile with `access` in the language `lang`:
/// the text of the document and the warning ids.
pub fn convert_acme(
    home: &Home,
    store: &ProfileStore,
    access: &str,
    lang: &str,
) -> (String, Vec<&'static str>) {
    let markdown = format!(
        "---\nprofile: acme\ntitle: Annual plan\nversion: \"1.00\"\nnom-et-role: Ada Martin, editor\ndate: 2026-12-03\naccessibilite: {access}\nhistory:\n  - {{ version: \"1.00\", date: 2026-11-15, author: Ada Martin, changes: First issue }}\n---\n\nBody.\n"
    );
    let input = home.write(&format!("{lang}-{access}.md"), markdown);
    let request = ConvertRequest {
        input,
        lang: Some(lang.into()),
        ..ConvertRequest::default()
    };
    let done = convert(store, &request).unwrap();
    let ids = done.warnings.iter().map(|w| w.id).collect();
    (docx_text(&done.value.output), ids)
}

/// The keys of `fields` that do not target a document property: what a replace finds of
/// a profile's own fields, without the property fields every new profile gets (SPEC §6.1).
pub fn place_keys(fields: &[formwork_ops::ReplacedField]) -> Vec<&str> {
    (fields.iter())
        .filter(|field| !matches!(field.target, Target::Property(_)))
        .map(|field| field.key.as_str())
        .collect()
}

/// A template whose title is a control bound to the core title: tagged `title` in the
/// body, untagged in the header, both showing "Sample title". Without a binding, as in
/// ONLYOFFICE, the header keeps that text unless Formwork syncs it (TPL-38).
pub fn bound_title_template() -> Vec<u8> {
    use docx::controls::{BODY_MARKER, docx as with_header, p, r, sdt_run};

    let binding = r#"<w:dataBinding w:prefixMappings="xmlns:ns0='http://purl.org/dc/elements/1.1/' xmlns:ns1='http://schemas.openxmlformats.org/package/2006/metadata/core-properties' " w:xpath="/ns1:coreProperties[1]/ns0:title[1]" w:storeItemID="{6C3C8BC8-F283-45AE-878A-BAB7291924A1}"/><w:text/>"#;
    let title = |tag| sdt_run(tag, None, binding, "Sample title");
    let body = p(&title(Some("title"))) + BODY_MARKER;
    let template = with_header(&body, &p(&title(None)), &p(&r("Footer")));
    let core = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Sample title</dc:title></cp:coreProperties>"#;
    let template = rewrite_parts(template, |name, data| {
        Some(match name {
            "[Content_Types].xml" => data.replace(
                "</Types>",
                r#"<Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/></Types>"#,
            ),
            "_rels/.rels" => data.replace(
                "</Relationships>",
                r#"<Relationship Id="rId9" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/></Relationships>"#,
            ),
            _ => data,
        })
    });
    with_part(template, "docProps/core.xml", core)
}

/// The profile `bound` of [`bound_title_template`]: its `title` field fills the tagged
/// control.
pub fn bound_title_profile() -> Profile {
    let mut profile = docx::profile("bound", "Bound", BodyStart::Marker);
    profile.fields.insert(
        "title".into(),
        Field {
            target: Some(Target::ContentControl("title".into())),
            ..Field::default()
        },
    );
    profile
}

/// A template whose header shows `Label B` through a nested `IF` field (FLD-04), or as
/// plain text when `nested` is false: LibreOffice shows both labels of the nested one.
pub fn header_label_template(nested: bool) -> Vec<u8> {
    use docx::controls::{BODY_MARKER, docx as with_header, p, r};

    let begin = r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r>"#;
    let separate = r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>"#;
    let end = r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#;
    let code = |text: &str| {
        format!(r#"<w:r><w:instrText xml:space="preserve">{text}</w:instrText></w:r>"#)
    };
    let header = match nested {
        // IF { TITLE } <> "none" "Label B" "Label A": the nested result is the title.
        true => p(&format!(
            "{begin}{}{begin}{}{separate}{end}{}{separate}{}{end}",
            code(" IF "),
            code(" TITLE "),
            code(r#" &lt;&gt; "none" "Label B" "Label A" "#),
            r("Label B"),
        )),
        false => p(&r("Label B")),
    };
    with_header(BODY_MARKER, &header, &p(&r("Footer")))
}

/// A DOCX edited outside Formwork: its header's `IF "a" = "a" "Right label" "Stale label"`
/// field stores the stale result `Stale label` (FLD-04).
pub fn stale_field_docx() -> Vec<u8> {
    use docx::controls::{docx as with_header, p, r};

    let field = format!(
        r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> IF "a" = "a" "Right label" "Stale label" </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{}<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
        r("Stale label")
    );
    with_header(&p(&r("Body")), &p(&field), &p(&r("Footer")))
}

/// The profile `labels`, with no field, for [`header_label_template`].
pub fn header_label_profile() -> Profile {
    docx::profile("labels", "Labels", BodyStart::Marker)
}
