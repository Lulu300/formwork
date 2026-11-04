//! A throwaway Formwork home with synthetic profiles, shared by the ops and CLI tests.
//! All content is made up.

#![allow(dead_code, reason = "each test binary uses a different part")]

use std::fs;
use std::path::{Path, PathBuf};

use formwork_core::profile::{BodyStart, Field, ProfileStore, Target};
use formwork_core::{Profile, ProfilePackage};
use tempfile::TempDir;

/// The docx test helpers: minimal templates and profiles.
#[path = "../../../docx/tests/common/mod.rs"]
mod docx;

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
    let paragraph = |text: &str| format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>");
    let body = ["TITRE", "Version x.yz", "Access: ACCESS", "{{body}}"]
        .map(paragraph)
        .concat();
    docx::minimal_docx(&body)
}

/// A plain Word file: no Formwork metadata, bookmark or body marker (WRD-09).
pub fn plain_docx() -> Vec<u8> {
    docx::minimal_docx("<w:p><w:r><w:t>Plain text.</w:t></w:r></w:p>")
}

/// The synthetic 1×1 PNG of the `IMG-02` fixture.
pub fn pixel_png() -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/img/IMG-02-native-size/pixel.png");
    fs::read(path).expect("fixture image")
}
