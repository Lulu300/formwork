//! A throwaway Formwork home with synthetic profiles, shared by the ops and CLI tests.
//! All content is made up.

#![allow(dead_code, reason = "each test binary uses a different part")]

use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

use formwork_core::profile::{Body, BodyStart, Field, ProfileStore, Target};
use formwork_core::{Profile, ProfilePackage};
use tempfile::TempDir;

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
                .save(&ProfilePackage {
                    profile,
                    template: template(),
                })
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

/// The fallback profile: no fields, body replaces the whole template.
pub fn default_profile() -> Profile {
    profile("default", "Default", BodyStart::ReplaceAll)
}

/// A profile that fills `TITRE` (required) and `x.yz`, names its output
/// `{title}-V{version}`, and puts the body at the `{{body}}` marker.
pub fn corp_profile() -> Profile {
    let mut profile = profile(CORP, "Corporate", BodyStart::Marker);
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

fn profile(id: &str, name: &str, start: BodyStart) -> Profile {
    Profile {
        id: id.into(),
        name: name.into(),
        template: "template.docx".into(),
        output_name: None,
        body: Body { start },
        fields: Default::default(),
        version_table: None,
        styles: Default::default(),
        options: Default::default(),
    }
}

fn text(placeholder: &str) -> Target {
    Target::Text {
        placeholder: placeholder.into(),
        occurrence: None,
    }
}

/// A small DOCX with the `TITRE`, `x.yz` and `ACCESS` placeholders and a `{{body}}` marker.
pub fn template() -> Vec<u8> {
    const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    let paragraph = |text: &str| format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>");
    let body = ["TITRE", "Version x.yz", "Access: ACCESS", "{{body}}"]
        .map(paragraph)
        .concat();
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
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="{W}"><w:body>{body}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr></w:body></w:document>"#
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

/// The synthetic 1×1 PNG of the `IMG-02` fixture.
pub fn pixel_png() -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/img/IMG-02-native-size/pixel.png");
    fs::read(path).expect("fixture image")
}
