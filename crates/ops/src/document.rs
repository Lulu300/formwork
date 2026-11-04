//! Operations on one Markdown document: metadata form, lint, version bump, write-back.

use std::path::Path;

use formwork_core::front_matter::{self, FrontMatter};
use formwork_core::version::{self, Bump};
use formwork_core::{Error, Profile, Warning, profile::ProfileStore};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::files::{format_of, read_text, write};
use crate::{Format, chosen_profile};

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
/// The profile is `profile`, else the front matter `profile`, else the default one.
/// Disabled fields are left out. A non-Markdown input is [`Error::Unsupported`].
pub fn form(store: &ProfileStore, input: &Path, profile: Option<&str>) -> Result<Form, Error> {
    if format_of(input)? != Format::Md {
        return Err(Error::Unsupported(format!(
            "{}: the metadata form needs a Markdown file",
            input.display()
        )));
    }
    let markdown = read_text(input)?;
    let (front_matter, _) = front_matter::parse(&markdown)?.value;
    let profile = store
        .load(chosen_profile(profile, front_matter.profile.as_deref()))?
        .profile;
    let fields = profile
        .fields
        .iter()
        .filter(|(_, field)| !field.disabled && field.target.is_some())
        .map(|(key, field)| FormField {
            key: key.clone(),
            required: field.required,
            value: front_matter.text(field.source.as_deref().unwrap_or(key), &profile),
            format: field.format.clone(),
            default: field.default.clone(),
            options: field.options.clone(),
        })
        .collect();
    Ok(Form {
        profile: profile.id,
        fields,
    })
}

/// Lints a Markdown file against the pitfalls, without writing anything (`formwork check`).
pub fn check_file(path: &Path) -> Result<Vec<Warning>, Error> {
    formwork_docx::check(&read_text(path)?)
}

/// Bumps the version of a Markdown file and returns the new version (SPEC §10).
///
/// Without a current version, the first one takes the format of the profile `version`
/// field (the front matter profile, else the default one), `x.yz` when it has none; the
/// profile is loaded only then. The author is
/// `request.author`, else the first front matter author. The date is today's local
/// date. Only the front matter is rewritten: the body is kept byte for byte.
pub fn bump_version(
    store: &ProfileStore,
    path: &Path,
    request: &BumpRequest,
) -> Result<String, Error> {
    let markdown = read_text(path)?;
    let (mut front_matter, body) = front_matter::parse(&markdown)?.value;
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
            date: chrono::Local::now().format("%Y-%m-%d").to_string(),
        },
    )?;
    write(
        path,
        with_front_matter(&front_matter, body, &markdown).as_bytes(),
    )?;
    Ok(front_matter.version.unwrap_or_default())
}

/// The format of the version field of the document's profile, `x.yz` when it has none.
fn version_format(store: &ProfileStore, front_matter: &FrontMatter) -> Result<String, Error> {
    let profile = store
        .load(chosen_profile(None, front_matter.profile.as_deref()))?
        .profile;
    Ok(profile
        .fields
        .iter()
        .find(|(key, field)| field.source.as_deref().unwrap_or(key) == "version")
        .and_then(|(_, field)| field.format.clone())
        .unwrap_or_else(|| DEFAULT_VERSION_FORMAT.to_string()))
}

/// Sets each explicit value on the front matter key its profile field reads.
///
/// Empty values and values equal to the current text are skipped, so an unchanged
/// author list stays a list. Returns whether anything changed.
pub(crate) fn apply_values(
    front_matter: &mut FrontMatter,
    profile: &Profile,
    values: &IndexMap<String, String>,
) -> Result<bool, Error> {
    let mut changed = false;
    for (key, value) in values {
        let key = profile
            .fields
            .get(key)
            .and_then(|field| field.source.as_deref())
            .unwrap_or(key);
        if value.trim().is_empty() || front_matter.text(key, profile).as_deref() == Some(value) {
            continue;
        }
        front_matter.set(key, value)?;
        changed = true;
    }
    Ok(changed)
}

/// `front_matter` rendered above `body`, which is kept byte for byte. The front matter
/// takes CRLF line endings when the original document has them (ENC-02).
pub(crate) fn with_front_matter(front_matter: &FrontMatter, body: &str, original: &str) -> String {
    let rendered = front_matter.render();
    let rendered = if original.contains("\r\n") {
        rendered.replace('\n', "\r\n")
    } else {
        rendered
    };
    rendered + body
}
