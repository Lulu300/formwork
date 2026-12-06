//! Writes the synthetic template of the marking cases (`tests/common/marks.rs`): plain,
//! marked, and marked then unmarked, with a document made from the marked one, so that
//! `scripts/libreoffice-check.sh` and `scripts/schema-check.sh` open them (TPL-28, TPL-29).
//!
//! Usage: `cargo run -p formwork-docx --example marks -- <folder>`. It writes
//! `marks-plain.docx`, `marks-marked.docx`, `marks-unmarked.docx` and `marks-output.docx`.

use std::path::{Path, PathBuf};
use std::{env, fs};

use formwork_core::ProfilePackage;
use formwork_core::diagram::NoRenderer;
use formwork_docx::{mark, markdown_to_docx, unmark};

#[allow(dead_code, reason = "the example uses a few of the test helpers")]
#[path = "../tests/all/common/mod.rs"]
mod common;

use common::marks::{MARKDOWN, marks_profile, template};

fn main() {
    let folder = PathBuf::from(env::args_os().nth(1).expect("usage: marks <folder>"));
    fs::create_dir_all(&folder).expect("create the output folder");
    let plain = template();
    let marked = mark(&plain, &marks_profile(), "fr").expect("mark").value;
    let mut profile = marks_profile();
    for (key, target) in &marked.targets {
        profile.fields[key].target = Some(target.clone());
    }
    let package = ProfilePackage::new(profile, marked.template.clone()).expect("profile package");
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
    let unmarked = unmark(&marked.template).expect("unmark");
    fs::write(folder.join("marks-plain.docx"), plain).expect("write the plain template");
    fs::write(folder.join("marks-marked.docx"), marked.template)
        .expect("write the marked template");
    fs::write(folder.join("marks-unmarked.docx"), unmarked).expect("write the unmarked template");
    fs::write(folder.join("marks-output.docx"), output.value).expect("write the document");
}
