//! Operations on one Markdown document: metadata form, lint, version bump, write-back.

use std::path::Path;

use formwork_core::front_matter::{self, FrontMatter, HistoryEntry};
use formwork_core::message;
use formwork_core::profile::{DefaultDates, Field, Join};
use formwork_core::profile::{ProfilePackage, ProfileStore};
use formwork_core::version::{self, Bump};
use formwork_core::{Error, Output, Profile, Warning};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::files::{Source, format_of, read_text, replaced_warnings};
use crate::{Cancel, Format, chosen_profile, chosen_variant};

/// What the app's metadata form shows for a Markdown file (SPEC §6.2, §14).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Form {
    /// Id of the profile whose fields are listed.
    pub profile: String,
    /// The enabled fields of the profile, in profile order: those with a `target`, and
    /// with a theme the others too, which only theme outputs use.
    pub fields: Vec<FormField>,
    /// The authors the front matter names, one per item, whether it writes one name or a
    /// list (FMT-06).
    pub author: Vec<String>,
    /// The front matter `toc`; `None` when the key is absent.
    pub toc: Option<bool>,
    /// The front matter `lang`, as written; `None` when the key is absent.
    pub lang: Option<String>,
    /// The `history` entries, in the order written. The version table shows the highest
    /// version when it is above `version` (FMT-10).
    pub history: Vec<HistoryEntry>,
    /// The SHA-256 of the file's text as read here, hex: [`DocumentEdit::expected`] takes
    /// it, so that an edit made from this form never undoes a later save (ENC-06).
    pub hash: String,
}

/// One field of the metadata form.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FormField {
    /// Field key in the profile, used as the key of an explicit value.
    pub key: String,
    /// The conversion fails when the field has no value (unless `allow_missing`).
    pub required: bool,
    /// Current value in the front matter, as written (dates stay ISO). Lists are joined,
    /// one value per line for a `multiple` field, as an explicit value gives them, and a
    /// choice of another language is the option it checks (TPL-22).
    pub value: Option<String>,
    /// Date format (`dd/MM/yyyy`) or version format (`x.yz`).
    pub format: Option<String>,
    /// Profile default, used when the field has no value; it also satisfies `required`.
    /// A date default (`{date: conversion}`, `{date: file}`) gives its day, ISO.
    pub default: Option<String>,
    /// The values the form offers, in template order: the options of a checkbox group or a
    /// drop-down list, or a list for another place; empty for free text.
    pub options: Vec<String>,
    /// The field holds several values (TPL-41): its value has one per line. Never for a
    /// field that reads a key holding one value, such as `date`.
    pub multiple: bool,
    /// How the document shows the values of a `multiple` field: one per line, or on one
    /// line separated by commas.
    pub join: Join,
    /// The field fills a place of the Word document (it has a `target`). One without
    /// reaches only the theme PDF and the web page, so a form for Word outputs leaves it out.
    pub word: bool,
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

/// What [`edit_document`] sets in the front matter of a Markdown file; `None` leaves a key
/// as it is.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DocumentEdit {
    /// The whole `history`, in the order to write it; an empty one removes the key.
    pub history: Option<Vec<HistoryEntry>>,
    /// The authors, one per item: one is written as a text, several as a list (FMT-06).
    /// Empty items are left out, and no author removes the key.
    pub author: Option<Vec<String>>,
    /// Whether a table of contents is inserted (`toc`).
    pub toc: Option<bool>,
    /// The [`Form::hash`] of the text the edit was made from: when the file no longer
    /// holds that text, nothing is written and the edit fails with ENC-06. `None` edits
    /// the file as it is.
    pub expected: Option<String>,
}

/// Version format used when the profile has no `version` field format.
const DEFAULT_VERSION_FORMAT: &str = "x.yz";

/// Lists the fields of a Markdown file's profile with their current values. A title field
/// shows the title the conversion will use: the front matter `title`, else the leading
/// `# Heading` by the `first_h1` option (HDG-05). A version field shows the version the
/// cover will show: the higher of `version` and the highest `history` version (FMT-10).
///
/// The profile is `profile`, else the front matter `profile`, else the default one; its
/// variant is `lang`, else the front matter `lang`, else the profile's default.
/// Disabled fields are left out, and so are the fields without a `target` unless the
/// variant has a theme, whose outputs use them. A non-Markdown input is
/// [`Error::Unsupported`].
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
    let hash = text_hash(&markdown);
    let (mut front_matter, _) = front_matter::parse(&markdown)?.value;
    let package = document_package(store, profile, lang, &front_matter)?;
    let themed = package.theme.is_some();
    let profile = package.profile;
    // The title and the version the conversion will use (HDG-05, FMT-10).
    front_matter.title = formwork_docx::document_title(&markdown, &profile.options)?;
    front_matter.version = version::shown_version(&front_matter).0;
    Ok(Form {
        fields: form_fields(&profile, &front_matter, &default_dates(input), themed),
        profile: profile.id,
        author: front_matter.author,
        toc: front_matter.toc,
        lang: front_matter.lang,
        history: front_matter.history,
        hash,
    })
}

/// The enabled fields of `profile`, in profile order, with their values in `front_matter`
/// and their defaults on the days of `dates`: what [`form`] lists, and what a Markdown
/// starter fills ([`new_document`](crate::new_document)). The fields without a `target`
/// count only when `themed`: theme outputs use them. A choice written in
/// another language shows as the option it checks (`Limitée` → `Restricted`, TPL-22).
pub(crate) fn form_fields(
    profile: &Profile,
    front_matter: &FrontMatter,
    dates: &DefaultDates,
    themed: bool,
) -> Vec<FormField> {
    profile
        .fields
        .iter()
        .filter(|(_, field)| !field.disabled && (themed || field.target.is_some()))
        .map(|(key, field)| FormField {
            key: key.clone(),
            required: field.required,
            value: form_value(profile, front_matter, key, field),
            format: field.format.clone(),
            default: field.default.as_ref().and_then(|d| d.value(dates)),
            options: field.options.clone(),
            multiple: field.holds_several(key),
            join: field.join.unwrap_or_default(),
            word: field.target.is_some(),
        })
        .collect()
}

/// The value the form shows for the field `key` ([`FormField::value`]), each value as the
/// option it names (TPL-22).
fn form_value(
    profile: &Profile,
    front_matter: &FrontMatter,
    key: &str,
    field: &Field,
) -> Option<String> {
    let source = field.source_or(key);
    if !field.holds_several(key) {
        let value = front_matter.text(source, profile)?;
        return Some(profile.option_for(key, &value).to_owned());
    }
    let items = front_matter.items(source);
    let lines: Vec<&str> = items.iter().map(|v| profile.option_for(key, v)).collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// Lints a Markdown file against the pitfalls, without writing anything (`formwork check`).
///
/// It reports what the conversion would warn, and what only a check sees, such as a
/// table of contents typed by hand (FLD-02). Formulas are read and diagrams drawn as the
/// conversion does (MTH-01, MER-01), the options those of the profile variant the
/// document converts with, the front matter's `formwork:` options over them: a formula
/// written as text gives no MTH-02. Images are looked for next to the file. A profile that
/// cannot be loaded leaves the choice to the front matter, and the conversion's own
/// warnings out: the conversion reports it. The diagrams are drawn by the `formwork` CLI
/// at `diagram_cli`, as in [`ConvertRequest::diagram_cli`](crate::ConvertRequest::diagram_cli),
/// and each one it refuses is reported (MER-02); nothing is written. `cancel` stops the
/// drawing: the check then fails with the error [`Cancel::caused`] tells apart.
pub fn check_file(
    store: &ProfileStore,
    path: &Path,
    diagram_cli: Option<&Path>,
    cancel: &Cancel,
) -> Result<Vec<Warning>, Error> {
    crate::convert::check(store, &read_text(path)?, Some(path), diagram_cli, cancel)
}

/// Lints Markdown text, front matter included, against the pitfalls (MCP
/// `check_markdown`), as [`check_file`] does a file, except that the text has no folder:
/// its local images give no warning (IMG-01, IMG-04, IMG-10). Remote images still give
/// IMG-08.
pub fn check_markdown(
    store: &ProfileStore,
    markdown: &str,
    diagram_cli: Option<&Path>,
    cancel: &Cancel,
) -> Result<Vec<Warning>, Error> {
    let markdown = front_matter::lone_cr_as_lf(markdown.to_owned());
    crate::convert::check(store, &markdown, None, diagram_cli, cancel)
}

/// Bumps the version of a Markdown file and returns the new version (SPEC §10).
///
/// Without a current version, the first one takes the format of the profile `version`
/// field (the front matter profile, else the default one), `x.yz` when it has none; the
/// profile is loaded only then. The author is
/// `request.author`, else the first front matter author. The date is today's local
/// date. Only the `version`, `date` and `history` lines change: the rest of the front
/// matter and the body are kept byte for byte, unless the front matter layout cannot be
/// patched (FMT-09, see [`front_matter::update`]); a file with lone CR line endings is
/// written back with LF ones (ENC-02). The file is replaced atomically; when it changes
/// meanwhile, the bump starts again from its new content.
pub fn bump_version(
    store: &ProfileStore,
    path: &Path,
    request: &BumpRequest,
) -> Result<Output<String>, Error> {
    let written = rewrite_front_matter(path, None, |front_matter| {
        // The format only shapes the first version: a document that has one needs no
        // profile.
        let format = match front_matter.version.as_deref() {
            Some(version) if !version.is_empty() => String::new(),
            _ => version_format(store, front_matter)?,
        };
        let author = request
            .author
            .clone()
            .or_else(|| front_matter.author.first().cloned());
        version::bump(
            front_matter,
            &Bump {
                format,
                major: request.major,
                changes: request.changes.clone(),
                author,
                date: today(),
            },
        )
    })?;
    Ok(Output {
        value: written.value.version.unwrap_or_default(),
        warnings: written.warnings,
    })
}

/// Sets the `history`, the authors and `toc` of a Markdown file as `edit` says (the app's
/// version history editor), written as [`bump_version`] writes: only the lines of the keys
/// that change are rewritten, an unchanged `history` entry keeps its lines and an edited
/// one its other keys (FMT-09), and the file is replaced atomically, again from its new
/// content when it changes meanwhile (ENC-06). With [`DocumentEdit::expected`], a file
/// that no longer holds the text the edit was made from is left as it is and the edit
/// fails with ENC-06, so that a history edited from an older reading never drops an entry
/// saved since. The version the document shows stays the higher of `version` and the
/// history (FMT-10). A non-Markdown file is [`Error::Unsupported`].
pub fn edit_document(path: &Path, edit: &DocumentEdit) -> Result<Output<()>, Error> {
    if format_of(path)? != Format::Md {
        return Err(Error::Unsupported(message::unsupported_form(
            path.display(),
        )));
    }
    let written = rewrite_front_matter(path, edit.expected.as_deref(), |front_matter| {
        if let Some(history) = &edit.history {
            front_matter.history = history.clone();
        }
        if let Some(author) = &edit.author {
            front_matter.author = author
                .iter()
                .map(|name| name.trim())
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
                .collect();
        }
        if let Some(toc) = edit.toc {
            front_matter.toc = Some(toc);
        }
        Ok(())
    })?;
    Ok(Output {
        value: (),
        warnings: written.warnings,
    })
}

/// Reads the front matter of the Markdown file `path`, lets `change` edit it and writes it
/// back with only the changed lines rewritten ([`front_matter::update`]), replacing the
/// file only when it still holds what was read; when it changed meanwhile, starts again
/// from its new content (ENC-06). With `expected`, a text whose [`text_hash`] differs fails
/// with ENC-06 instead, nothing written. Returns the front matter written.
fn rewrite_front_matter(
    path: &Path,
    expected: Option<&str>,
    mut change: impl FnMut(&mut FrontMatter) -> Result<(), Error>,
) -> Result<Output<FrontMatter>, Error> {
    loop {
        let source = Source::read(path)?;
        if expected.is_some_and(|hash| hash != text_hash(&source.text)) {
            return Err(Error::Usage(message::enc_06_edit_refused(path.display())));
        }
        let (mut front_matter, _) = front_matter::parse(&source.text)?.value;
        change(&mut front_matter)?;
        let updated = front_matter::update(&source.text, &front_matter)?;
        if let Some(lost) = source.replace(updated.value.as_bytes())? {
            let mut warnings = updated.warnings;
            warnings.extend(replaced_warnings(path.display(), &lost));
            return Ok(Output {
                value: front_matter,
                warnings,
            });
        }
    }
}

/// The SHA-256 of a Markdown text as read ([`read_text`]), hex ([`Form::hash`]).
fn text_hash(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

/// Today's local date, ISO `YYYY-MM-DD`.
pub(crate) fn today() -> String {
    // chrono reads the local offset safely on macOS, Linux and Windows; `time` refuses it
    // once other threads run (as in the app and the MCP server).
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// The days the date defaults of a conversion of `input` stand for: today, and the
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
        .find(|(key, field)| field.source_or(key) == "version")
        .and_then(|(_, field)| field.format.clone())
        .unwrap_or_else(|| DEFAULT_VERSION_FORMAT.to_string()))
}

/// The profile settings of the variant a Markdown document converts with
/// ([`document_package`]).
fn document_variant(
    store: &ProfileStore,
    explicit: Option<&str>,
    lang: Option<&str>,
    front_matter: &FrontMatter,
) -> Result<Profile, Error> {
    Ok(document_package(store, explicit, lang, front_matter)?.profile)
}

/// The profile variant a Markdown document converts with: `explicit`, else its front
/// matter `profile`, else the default profile; the variant is `lang`, else its front
/// matter `lang`. A PRF-03 fallback is not reported here: the conversion reports it.
fn document_package(
    store: &ProfileStore,
    explicit: Option<&str>,
    lang: Option<&str>,
    front_matter: &FrontMatter,
) -> Result<ProfilePackage, Error> {
    let package = store.load(chosen_profile(explicit, front_matter.profile.as_deref()))?;
    Ok(chosen_variant(&package, lang, front_matter.lang.as_deref())?.value)
}

#[cfg(test)]
mod tests {
    use formwork_core::family::built_in_default;

    use super::*;

    #[test]
    fn tpl_41_a_field_of_several_values_shows_one_per_line() {
        let mut profile = built_in_default()
            .unwrap()
            .resolve(None)
            .unwrap()
            .value
            .profile;
        profile.fields.clear();
        let related = Field {
            target: Some(formwork_core::profile::Target::Property("Related".into())),
            options: vec!["Plan".into(), "Budget".into()],
            multiple: true,
            join: Some(Join::Comma),
            ..Field::default()
        };
        profile.fields.insert("related".into(), related);
        let markdown = "---\nrelated: [Plan, Budget]\n---\n";
        let front_matter = front_matter::parse(markdown).unwrap().value.0;
        let fields = form_fields(&profile, &front_matter, &DefaultDates::default(), false);
        let field = &fields[0];
        assert_eq!(field.value.as_deref(), Some("Plan\nBudget"));
        assert_eq!((field.multiple, field.join), (true, Join::Comma));
        assert_eq!(field.options, ["Plan", "Budget"]);

        // A key that holds one value offers one.
        profile.fields.get_mut("related").unwrap().source = Some("date".into());
        let fields = form_fields(&profile, &front_matter, &DefaultDates::default(), false);
        assert!(!fields[0].multiple);
    }
}
