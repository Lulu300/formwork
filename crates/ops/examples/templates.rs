//! Writes the synthetic templates of the ops and CLI tests, and documents made from the
//! ones that need a conversion, so that `scripts/libreoffice-check.sh` can open them in
//! LibreOffice.
//!
//! Usage: `cargo run -p formwork-ops --example templates -- <folder>`. It writes
//! `corp.docx` (placeholders and a body marker), `plain.docx` (a plain Word file),
//! `no-styles.docx` (no styles part), `first-heading.docx` (the body starts at the
//! first heading) and `dotx.dotx` (a `.dotx` template, WRD-10), then
//! `no-styles-output.docx`, `first-heading-output.docx` and `dotx-output.docx`, a
//! document converted with a profile made from each of the last three. Last,
//! `baked.docx`, the built-in template with layout rules baked in (L5), and
//! `baked-output.docx`, a document converted once the bake is installed, with a page
//! break after each `Heading 2` (LAY-12).

use std::path::{Path, PathBuf};
use std::{env, fs};

use formwork_ops::{
    BakeRequest, ConvertRequest, DEFAULT_PROFILE_ID, FamilyInfo, ProfileStore, bake_template,
    convert, new_profile,
};

#[path = "../tests/all/common/mod.rs"]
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
    bake(&store, &folder);
}

/// Bakes layout rules into the built-in template: `<folder>/baked.docx`, then installs the
/// bake and converts a short document into `<folder>/baked-output.docx`.
fn bake(store: &ProfileStore, folder: &Path) {
    let mut package = store
        .load(DEFAULT_PROFILE_ID)
        .expect("the built-in profile");
    let rules = serde_json::json!({
        "headings": { "page_break_before": [1], "page_break_after": [2], "keep_with_next": true },
        "widow_control": true,
        "toc_levels": 4
    });
    for variant in package.family.variants.values_mut() {
        variant.layout = serde_json::from_value(rules.clone()).expect("layout rules");
        variant.page_numbers =
            serde_json::from_value(serde_json::json!({ "enabled": true })).expect("numbers");
    }
    store.save(&package).expect("install the rules");
    let output = Some(folder.join("baked.docx"));
    let fixed = BakeRequest {
        output,
        ..BakeRequest::default()
    };
    bake_template(store, DEFAULT_PROFILE_ID, &fixed).expect("bake to a file");
    bake_template(store, DEFAULT_PROFILE_ID, &BakeRequest::default()).expect("bake");
    let input = folder.join("baked.md");
    fs::write(
        &input,
        "---\ntitle: Baked\ntoc: true\n---\n\n# One\n\nText.\n\n## Two\n\n#### Four\n\n# Five\n\nEnd.\n",
    )
    .expect("write the Markdown");
    let request = ConvertRequest {
        input,
        output: Some(folder.join("baked-output.docx")),
        profile: Some(DEFAULT_PROFILE_ID.to_owned()),
        allow_missing: true,
        ..ConvertRequest::default()
    };
    convert(store, &request).expect("convert with the baked template");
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
