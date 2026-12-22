//! Each ops function on real files in a temporary home with synthetic profiles.

mod check;
mod convert;
mod edits;
mod profile_folder;
mod profiles;
mod templates;
mod values;

use crate::common;

use std::path::Path;

use common::{Home, template};
use formwork_core::FamilyPackage;
use formwork_ops::{ConvertRequest, Converted, Error, Output, convert};

/// A French document of [`CORP`].
const SPEC_FR: &str =
    "---\ntitle: Spec\nversion: \"1.0\"\nprofile: corp\nlang: fr-FR\n---\n\nBody\n";

/// Installs `duo`, a profile of ACME of kind Report with a `fr` (default) and an `en`
/// variant.
fn install_bilingual(home: &Home) {
    let mut profile = common::default_profile();
    profile.id = "duo".into();
    profile.name = "Duo".into();
    let mut package = FamilyPackage::single(profile.clone(), "fr".into(), template());
    package.family.organization = Some("ACME".into());
    package.family.kind = Some("Report".into());
    package.family.set_profile("en", profile);
    home.store().save(&package).unwrap();
}

fn request(input: &Path) -> ConvertRequest {
    ConvertRequest {
        input: input.to_path_buf(),
        allow_missing: true,
        ..ConvertRequest::default()
    }
}

fn converted(home: &Home, request: &ConvertRequest) -> Output<Converted> {
    convert(&home.store(), request).expect("conversion")
}

fn ids(output: &Output<Converted>) -> Vec<&str> {
    output.warnings.iter().map(|w| w.id).collect()
}

fn already_exists(result: Result<impl std::fmt::Debug, Error>, path: &Path) {
    match result {
        Err(Error::OutputExists(existing)) => assert_eq!(existing, path),
        other => panic!("expected OutputExists, got {other:?}"),
    }
}

fn usage(result: Result<impl std::fmt::Debug, Error>, needle: &str) {
    match result {
        Err(error @ Error::Usage(_)) => assert!(error.to_string().contains(needle), "{error}"),
        other => panic!("expected Usage, got {other:?}"),
    }
}
