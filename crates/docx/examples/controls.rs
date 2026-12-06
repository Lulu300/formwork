//! Writes the synthetic template with one of each Word content control
//! (`tests/common/controls.rs`) and a document made from it, so that
//! `scripts/libreoffice-check.sh` and `scripts/schema-check.sh` open them. The profile
//! also targets the repeating section, which filling must leave valid (TPL-24).
//!
//! Usage: `cargo run -p formwork-docx --example controls -- <folder>`. It writes
//! `controls.docx` and `controls-output.docx`.

use std::path::{Path, PathBuf};
use std::{env, fs};

use formwork_core::ProfilePackage;
use formwork_core::diagram::NoRenderer;
use formwork_core::profile::{Field, Target};
use formwork_docx::{inspect, markdown_to_docx};

#[allow(dead_code, reason = "the example uses a few of the test helpers")]
#[path = "../tests/all/common/mod.rs"]
mod common;

const MARKDOWN: &str = "---
title: Acme plan
issued: 2026-03-04
due: 2026-03-04
day: 2026-03-04
status: Final
access: Restricted
item: First line
items: Several lines
---

# Scope

Text.
";

fn main() {
    let folder = PathBuf::from(env::args_os().nth(1).expect("usage: controls <folder>"));
    fs::create_dir_all(&folder).expect("create the output folder");
    let template = common::controls::controls_template();
    let mut profile = inspect(&template).expect("inspect").value;
    profile.fields.insert(
        "items".into(),
        Field {
            target: Some(Target::ContentControl("items".into())),
            ..Field::default()
        },
    );
    let package = ProfilePackage::new(profile, template.clone()).expect("profile package");
    let output = markdown_to_docx(
        MARKDOWN,
        Path::new("."),
        &package,
        &[],
        true,
        None,
        &NoRenderer,
    )
    .expect("convert");
    fs::write(folder.join("controls.docx"), template).expect("write the template");
    fs::write(folder.join("controls-output.docx"), output.value).expect("write the document");
}
