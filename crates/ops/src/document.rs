//! Operations on one Markdown document: metadata form, lint, version bump, write-back.

use std::path::Path;

use formwork_core::front_matter::{self, FrontMatter};
use formwork_core::message;
use formwork_core::profile::DefaultDates;
use formwork_core::version::{self, Bump};
use formwork_core::warning::Location;
use formwork_core::{Error, Output, Profile, Warning, profile::ProfileStore};
use serde::{Deserialize, Serialize};

use crate::files::{format_of, read_text, write};
use crate::{Format, chosen_profile, chosen_variant};

/// What the app's metadata form shows for a Markdown file (SPEC §6.2, §14).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Form {
    /// Id of the profile whose fields are listed.
    pub profile: String,
    /// The enabled fields of the profile, in profile order.
    pub fields: Vec<FormField>,
}

/// One field of the metadata form.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FormField {
    /// Field key in the profile, used as the key of an explicit value.
    pub key: String,
    /// The conversion fails when the field has no value (unless `allow_missing`).
    pub required: bool,
    /// Current value in the front matter, as written (dates stay ISO). Lists are joined.
    pub value: Option<String>,
    /// Date format (`dd/MM/yyyy`) or version format (`x.yz`).
    pub format: Option<String>,
    /// Profile default, used when the field has no value; it also satisfies `required`.
    /// A date default (`{date: conversion}`, `{date: file}`) gives its day, ISO.
    pub default: Option<String>,
    /// Allowed values of a checkbox group, in template order; empty for free text.
    pub options: Vec<String>,
}

/// What one version bump records (SPEC §10, `formwork version bump`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BumpRequest {
    /// Change note for the history entry (`-m`).
    pub changes: String,
    /// Increment the major part: `1.04` → `2.00`.
    pub major: bool,
    /// Author of the change; the first front matter author when `None`.
    pub author: Option<String>,
}

/// Version format used when the profile has no `version` field format.
const DEFAULT_VERSION_FORMAT: &str = "x.yz";

/// Lists the fields of a Markdown file's profile with their current values.
///
/// The profile is `profile`, else the front matter `profile`, else the default one; its
/// variant is `lang`, else the front matter `lang`, else the profile's default.
/// Disabled fields are left out. A non-Markdown input is [`Error::Unsupported`].
pub fn form(
    store: &ProfileStore,
    input: &Path,
    profile: Option<&str>,
    lang: Option<&str>,
) -> Result<Form, Error> {
    if format_of(input)? != Format::Md {
        return Err(Error::Unsupported(message::unsupported_form(
            input.display(),
        )));
    }
    let markdown = read_text(input)?;
    let (front_matter, _) = front_matter::parse(&markdown)?.value;
    let profile = document_variant(store, profile, lang, &front_matter)?;
    let dates = default_dates(input);
    let fields = profile
        .fields
        .iter()
        .filter(|(_, field)| !field.disabled && field.target.is_some())
        .map(|(key, field)| FormField {
            key: key.clone(),
            required: field.required,
            value: front_matter.text(field.source.as_deref().unwrap_or(key), &profile),
            format: field.format.clone(),
            default: field.default.as_ref().and_then(|d| d.value(&dates)),
            options: field.options.clone(),
        })
        .collect();
    Ok(Form {
        profile: profile.id,
        fields,
    })
}

/// Lints a Markdown file against the pitfalls, without writing anything (`formwork check`).
///
/// Formulas are read as the conversion reads them: see [`check_markdown`].
pub fn check_file(store: &ProfileStore, path: &Path) -> Result<Vec<Warning>, Error> {
    check_markdown(store, &read_text(path)?)
}

/// A front matter that turns formulas off, put before a body to lint it with math off.
const MATH_OFF: &str = "---\nformwork:\n  math: false\n---\n";

/// Lints Markdown text, front matter included, against the pitfalls (MCP `check_markdown`).
///
/// Formulas are read unless the front matter or, when it does not say, the profile variant
/// the document converts with turns them off (MTH-01), so that a formula written as text
/// gives no MTH-02. A profile that cannot be loaded leaves the choice to the front matter:
/// the conversion reports it.
pub fn check_markdown(store: &ProfileStore, markdown: &str) -> Result<Vec<Warning>, Error> {
    let Output {
        value: (front_matter, body),
        mut warnings,
    } = front_matter::parse(markdown)?;
    let off_by_profile = front_matter.formwork.math.is_none()
        && document_variant(store, None, None, &front_matter)
            .is_ok_and(|profile| profile.options.math == Some(false));
    if !off_by_profile {
        return formwork_docx::check(markdown);
    }
    // `formwork_docx::check` reads the switch from the front matter alone: lint the body
    // under one that turns math off, then give its warnings the lines of the real file.
    let first_line = markdown[..markdown.len() - body.len()]
        .matches('\n')
        .count();
    let mut body_warnings = formwork_docx::check(&format!("{MATH_OFF}{body}"))?;
    for warning in &mut body_warnings {
        if let Some(Location::Line(line)) = &mut warning.location {
            *line = *line + first_line - MATH_OFF.matches('\n').count();
        }
    }
    warnings.extend(body_warnings);
    Ok(warnings)
}

/// Bumps the version of a Markdown file and returns the new version (SPEC §10).
///
/// Without a current version, the first one takes the format of the profile `version`
/// field (the front matter profile, else the default one), `x.yz` when it has none; the
/// profile is loaded only then. The author is
/// `request.author`, else the first front matter author. The date is today's local
/// date. Only the `version`, `date` and `history` lines change: the rest of the front
/// matter and the body are kept byte for byte, unless the front matter layout cannot be
/// patched (FMT-09, see [`front_matter::update`]).
pub fn bump_version(
    store: &ProfileStore,
    path: &Path,
    request: &BumpRequest,
) -> Result<Output<String>, Error> {
    let markdown = read_text(path)?;
    let (mut front_matter, _) = front_matter::parse(&markdown)?.value;
    // The format only shapes the first version: a document that has one needs no profile.
    let format = match front_matter.version.as_deref() {
        Some(version) if !version.is_empty() => String::new(),
        _ => version_format(store, &front_matter)?,
    };
    let author = request
        .author
        .clone()
        .or_else(|| front_matter.author.first().cloned());
    version::bump(
        &mut front_matter,
        &Bump {
            format,
            major: request.major,
            changes: request.changes.clone(),
            author,
            date: today(),
        },
    )?;
    let updated = front_matter::update(&markdown, &front_matter)?;
    write(path, updated.value.as_bytes())?;
    Ok(Output {
        value: front_matter.version.unwrap_or_default(),
        warnings: updated.warnings,
    })
}

/// Today's local date, ISO `YYYY-MM-DD`.
fn today() -> String {
    // chrono reads the local offset safely on macOS, Linux and Windows; `time` refuses it
    // once other threads run (as in the app and the MCP server).
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// The days the date defaults of a conversion of `input` stand for (D8): today, and the
/// local day `input` was last modified.
pub(crate) fn default_dates(input: &Path) -> DefaultDates {
    let modified = std::fs::metadata(input)
        .and_then(|meta| meta.modified())
        .ok();
    DefaultDates {
        conversion: today(),
        file: modified.map(|time| {
            chrono::DateTime::<chrono::Local>::from(time)
                .format("%Y-%m-%d")
                .to_string()
        }),
    }
}

/// The format of the version field of the document's profile, `x.yz` when it has none.
fn version_format(store: &ProfileStore, front_matter: &FrontMatter) -> Result<String, Error> {
    let profile = document_variant(store, None, None, front_matter)?;
    Ok(profile
        .fields
        .iter()
        .find(|(key, field)| field.source.as_deref().unwrap_or(key) == "version")
        .and_then(|(_, field)| field.format.clone())
        .unwrap_or_else(|| DEFAULT_VERSION_FORMAT.to_string()))
}

/// The profile variant a Markdown document converts with: `explicit`, else its front
/// matter `profile`, else the default profile; the variant is `lang`, else its front
/// matter `lang`. A PRF-03 fallback is not reported here: the conversion reports it.
fn document_variant(
    store: &ProfileStore,
    explicit: Option<&str>,
    lang: Option<&str>,
    front_matter: &FrontMatter,
) -> Result<Profile, Error> {
    let package = store.load(chosen_profile(explicit, front_matter.profile.as_deref()))?;
    Ok(
        chosen_variant(&package, lang, front_matter.lang.as_deref())?
            .value
            .profile,
    )
}
