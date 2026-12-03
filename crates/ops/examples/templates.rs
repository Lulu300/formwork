//! Writes the synthetic templates of the ops and CLI tests, and documents made from the
//! ones that need a conversion, so that `scripts/libreoffice-check.sh` can open them in
//! LibreOffice.
//!
//! Usage: `cargo run -p formwork-ops --example templates -- <folder>`. It writes
//! `corp.docx` (placeholders and a body marker), `plain.docx` (a plain Word file),
//! `no-styles.docx` (no styles part), `first-heading.docx` (the body starts at the
//! first heading) and `dotx.dotx` (a `.dotx` template, WRD-10), then
//! `no-styles-output.docx`, `first-heading-output.docx` and `dotx-output.docx`, a
//! document converted with a profile made from each of the last three.

use std::path::{Path, PathBuf};
use std::{env, fs};

use formwork_ops::{ConvertRequest, FamilyInfo, ProfileStore, convert, new_profile};

#[path = "../tests/common/mod.rs"]
mod common;

fn main() {
    let folder = PathBuf::from(env::args_os().nth(1).expect("usage: templates <folder>"));
    fs::create_dir_all(&folder).expect("create the output folder");
    for (name, bytes) in [
        ("corp.docx", common::template()),
        ("plain.docx", common::plain_docx()),
        ("no-styles.docx", common::template_without_styles()),
        ("first-heading.docx", common::template_with_first_heading()),
        ("dotx.dotx", common::dotx_template()),
    ] {
        fs::write(folder.join(name), bytes).expect("write the template");
    }
    let store = ProfileStore::new(folder.join("profiles"));
    for template in ["no-styles.docx", "first-heading.docx", "dotx.dotx"] {
        convert_with(&store, &folder, template);
    }
}

/// Converts a short document with a profile made from `<folder>/<template>`, into
/// `<folder>/<name>-output.docx`, `<name>` being the template name without extension.
fn convert_with(store: &ProfileStore, folder: &Path, template: &str) {
    let template = folder.join(template);
    let name = template
        .file_stem()
        .and_then(|stem| stem.to_str())
        .expect("template name");
    new_profile(store, &template, name, name, &FamilyInfo::default(), false)
        .expect("make the profile");
    let input = folder.join(format!("{name}.md"));
    fs::write(
        &input,
        "---\ntitle: Example\n---\n\n## Generated\n\nText.\n",
    )
    .expect("write the Markdown");
    let request = ConvertRequest {
        input,
        output: Some(folder.join(format!("{name}-output.docx"))),
        profile: Some(name.to_owned()),
        allow_missing: true,
        ..ConvertRequest::default()
    };
    convert(store, &request).expect("convert");
}
