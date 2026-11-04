//! Writes the two synthetic templates of the ops and CLI tests, so that
//! `scripts/libreoffice-check.sh` can open them in LibreOffice.
//!
//! Usage: `cargo run -p formwork-ops --example templates -- <folder>`. It writes
//! `corp.docx` (placeholders and a body marker) and `plain.docx` (a plain Word file).

use std::path::PathBuf;
use std::{env, fs};

#[path = "../tests/common/mod.rs"]
mod common;

fn main() {
    let folder = PathBuf::from(env::args_os().nth(1).expect("usage: templates <folder>"));
    fs::create_dir_all(&folder).expect("create the output folder");
    for (name, bytes) in [
        ("corp.docx", common::template()),
        ("plain.docx", common::plain_docx()),
    ] {
        fs::write(folder.join(name), bytes).expect("write the template");
    }
}
