//! `convert`: Markdown → DOCX and DOCX → Markdown, from file to file (SPEC §7, §8, §12).

use std::path::{Path, PathBuf};

use formwork_core::front_matter::{self, FrontMatter};
use formwork_core::message;
use formwork_core::{Error, Output, Profile, ProfilePackage, Warning, profile::ProfileStore};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::files::{ensure_absent, folder_of, format_of, read, read_text, write, write_new};
use crate::{DEFAULT_PROFILE_ID, Format, chosen_profile};

/// What to convert and how. Only `input` is required.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConvertRequest {
    /// The `.md` or `.docx` file to convert.
    pub input: PathBuf,
    /// Output file. By default it sits next to the input; see [`output_path`] for its name.
    pub output: Option<PathBuf>,
    /// Output format. It defaults from the input and must be the other format.
    pub to: Option<Format>,
    /// Profile id. By default it comes from the document, else [`DEFAULT_PROFILE_ID`].
    pub profile: Option<String>,
    /// Explicit field values (`--set`, app form, MCP argument). They win over the
    /// front matter (SPEC §6.2). Markdown input only.
    pub values: IndexMap<String, String>,
    /// Convert even when required fields are empty. Markdown input only.
    pub allow_missing: bool,
    /// Overwrite existing output files.
    pub force: bool,
    /// Write `values` into the input front matter after converting (SPEC §6.2).
    /// Markdown input only.
    pub write_back: bool,
}

/// What a conversion wrote.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Converted {
    /// The converted document.
    pub output: PathBuf,
    /// Images written next to the Markdown output (DOCX → MD), in document order.
    /// Images already on disk with the same content are not rewritten and not listed.
    pub images: Vec<PathBuf>,
    /// The review file with the comments and tracked changes of the DOCX (DOCX → MD, SPEC §6.4).
    /// `None` when the DOCX has neither.
    pub review: Option<PathBuf>,
    /// Id of the profile used.
    pub profile: String,
    /// The input front matter was rewritten with the explicit values (`write_back`).
    pub input_updated: bool,
}

/// Converts a file and writes the result.
///
/// - **Direction.** `.md` gives DOCX and `.docx` gives Markdown. Any other input is
///   [`Error::Unsupported`]; a `to` equal to the input format is [`Error::Usage`].
/// - **Profile.** `profile`, else the front matter `profile` or the profile id embedded
///   in the DOCX, else [`DEFAULT_PROFILE_ID`]. A DOCX whose profile is not installed is
///   read with the default profile and a WRD-09 warning.
/// - **Output.** See [`output_path`].
/// - **Overwrite.** An existing output file fails with [`Error::OutputExists`] unless
///   `force` is set. An output that is the input file fails with [`Error::Usage`], even
///   with `force`. Images are never replaced (SPEC §9): an image whose name is taken by a
///   different file gets a new name. Nothing is written when a conversion fails.
/// - **Review file.** A DOCX with comments or tracked changes also gives
///   `<markdown stem>.review.md` next to the Markdown (SPEC §6.4). It follows the same
///   overwrite rule, checked before anything is written. Without comments or changes no
///   review file is made and an older one is left alone.
pub fn convert(store: &ProfileStore, request: &ConvertRequest) -> Result<Output<Converted>, Error> {
    match target_format(request)? {
        Format::Docx => markdown_to_docx(store, request),
        Format::Md => docx_to_markdown(store, request),
    }
}

/// The path [`convert`] writes for `request`, e.g. for a save dialog.
///
/// `output` when given. Otherwise the file sits next to the input: a DOCX is named by the
/// profile `output_name` pattern, filled from the front matter and the explicit values,
/// else after the input; Markdown is named after the input.
pub fn output_path(store: &ProfileStore, request: &ConvertRequest) -> Result<PathBuf, Error> {
    match target_format(request)? {
        Format::Docx => Ok(docx_job(store, request, &read_text(&request.input)?)?.output),
        Format::Md => Ok(markdown_output(request)),
    }
}

/// The output format of `request`: `to`, else the other format than the input's.
fn target_format(request: &ConvertRequest) -> Result<Format, Error> {
    let from = format_of(&request.input)?;
    let other = match from {
        Format::Md => Format::Docx,
        Format::Docx => Format::Md,
    };
    match request.to {
        Some(to) if to == from => Err(Error::Usage(match from {
            Format::Md => message::usage_already_markdown(request.input.display()),
            Format::Docx => message::usage_already_docx(request.input.display()),
        })),
        _ => Ok(other),
    }
}

/// An MD → DOCX conversion before it runs: what [`output_path`] and [`convert`] share.
struct DocxJob {
    package: ProfilePackage,
    /// The front matter with the explicit values applied.
    front_matter: FrontMatter,
    /// The explicit values changed the front matter.
    changed: bool,
    output: PathBuf,
    warnings: Vec<Warning>,
}

/// Picks the profile of `markdown`, applies the explicit values and names the output.
fn docx_job(
    store: &ProfileStore,
    request: &ConvertRequest,
    markdown: &str,
) -> Result<DocxJob, Error> {
    // Parse warnings are left out: the conversion parses again and reports them.
    let (mut front_matter, _) = front_matter::parse(markdown)?.value;
    let package = store.load(chosen_profile(
        request.profile.as_deref(),
        front_matter.profile.as_deref(),
    ))?;
    let changed = front_matter.apply_values(&package.profile, &explicit_values(request))?;
    let mut warnings = Vec::new();
    let output = match &request.output {
        Some(output) => output.clone(),
        None => {
            let name = docx_name(
                &package.profile,
                &front_matter,
                &request.input,
                &mut warnings,
            );
            folder_of(&request.input).join(format!("{name}.docx"))
        }
    };
    Ok(DocxJob {
        package,
        front_matter,
        changed,
        output,
        warnings,
    })
}

/// The explicit values of `request`, in order.
fn explicit_values(request: &ConvertRequest) -> Vec<(String, String)> {
    request.values.clone().into_iter().collect()
}

/// The Markdown output of a DOCX → MD conversion: `output`, else the input renamed `.md`.
fn markdown_output(request: &ConvertRequest) -> PathBuf {
    request
        .output
        .clone()
        .unwrap_or_else(|| request.input.with_extension("md"))
}

fn markdown_to_docx(
    store: &ProfileStore,
    request: &ConvertRequest,
) -> Result<Output<Converted>, Error> {
    let markdown = read_text(&request.input)?;
    let job = docx_job(store, request, &markdown)?;
    ensure_output(&request.input, &job.output, request.force)?;

    let docx = formwork_docx::markdown_to_docx(
        &markdown,
        folder_of(&request.input),
        &job.package,
        &explicit_values(request),
        request.allow_missing,
    )?;
    let mut warnings = docx.warnings;
    warnings.extend(job.warnings);
    write(&job.output, &docx.value)?;

    let input_updated = request.write_back && job.changed;
    if input_updated {
        let rewritten = front_matter::update(&markdown, &job.front_matter)?;
        warnings.extend(rewritten.warnings);
        write(&request.input, rewritten.value.as_bytes())?;
    }
    Ok(Output {
        value: Converted {
            output: job.output,
            images: Vec::new(),
            review: None,
            profile: job.package.profile.id,
            input_updated,
        },
        warnings,
    })
}

fn docx_to_markdown(
    store: &ProfileStore,
    request: &ConvertRequest,
) -> Result<Output<Converted>, Error> {
    let docx = read(&request.input)?;
    let Output {
        value: package,
        mut warnings,
    } = docx_profile(store, request.profile.as_deref(), &docx)?;
    let output = markdown_output(request);
    ensure_output(&request.input, &output, request.force)?;

    let files = formwork_docx::docx_to_markdown(&docx, &package.profile, &output)?;
    warnings.extend(files.warnings);
    let review = files.value.review.as_ref().map(|review| {
        let source = request
            .input
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        (
            output.with_extension("review.md"),
            review.render(&source, &local_time()),
        )
    });
    if let Some((path, _)) = &review {
        ensure_absent(path, request.force)?;
    }
    let folder = folder_of(&output);
    // The placer already reused identical files and renamed taken names (SPEC §9).
    let mut images = Vec::new();
    for image in &files.value.images {
        let path = folder.join(&image.path);
        write_new(&path, &image.data)?;
        images.push(path);
    }
    write(&output, files.value.markdown.as_bytes())?;
    if let Some((path, text)) = &review {
        write(path, text.as_bytes())?;
    }
    Ok(Output {
        value: Converted {
            output,
            images,
            review: review.map(|(path, _)| path),
            profile: package.profile.id,
            input_updated: false,
        },
        warnings,
    })
}

/// The local time to the second, without offset, as the review file states it.
fn local_time() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

/// Checks that `output` may be written: never the input file, whatever `force` says
/// ([`Error::Usage`]), and not an existing file unless `force` is set.
fn ensure_output(input: &Path, output: &Path, force: bool) -> Result<(), Error> {
    // Fails when either file is missing, and then they cannot be the same file.
    if same_file::is_same_file(input, output).unwrap_or(false) {
        return Err(Error::Usage(message::usage_output_is_input(
            output.display(),
        )));
    }
    ensure_absent(output, force)
}

/// The profile to read a DOCX with: `explicit`, else the embedded profile id, else the
/// default. An embedded id that is not installed falls back to the default (WRD-09).
fn docx_profile(
    store: &ProfileStore,
    explicit: Option<&str>,
    docx: &[u8],
) -> Result<Output<ProfilePackage>, Error> {
    let mut warnings = Vec::new();
    let embedded = formwork_docx::read_metadata(docx)?
        .and_then(|metadata| metadata.profile)
        .map(|profile| profile.id);
    let package = match (explicit, embedded) {
        (Some(id), _) => store.load(id)?,
        (None, Some(id)) => match store.load(&id) {
            Err(Error::ProfileNotFound(_)) => {
                warnings.push(Warning::new(message::wrd_09_profile_missing(
                    &id,
                    DEFAULT_PROFILE_ID,
                )));
                store.load(DEFAULT_PROFILE_ID)?
            }
            loaded => loaded?,
        },
        (None, None) => store.load(DEFAULT_PROFILE_ID)?,
    };
    Ok(Output {
        value: package,
        warnings,
    })
}

/// The DOCX file name, without extension: the profile `output_name` pattern with each
/// `{key}` filled from the front matter, else the input name. A pattern key without a
/// value falls back to the input name with a PRF-02 warning.
fn docx_name(
    profile: &Profile,
    front_matter: &FrontMatter,
    input: &Path,
    warnings: &mut Vec<Warning>,
) -> String {
    let input_name = input.file_stem().map_or_else(
        || "output".into(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    let Some(pattern) = &profile.output_name else {
        return input_name;
    };
    let mut name = String::new();
    let mut rest = pattern.as_str();
    while let Some((before, after)) = rest.split_once('{') {
        let Some((key, after)) = after.split_once('}') else {
            break;
        };
        let Some(value) = front_matter.text(key, profile) else {
            warnings.push(Warning::new(message::prf_02_missing_key(
                format!("{pattern:?}"),
                key,
            )));
            return input_name;
        };
        name.push_str(before);
        name.push_str(&value);
        rest = after;
    }
    name.push_str(rest);
    let name = file_name_safe(&name);
    if name.is_empty() { input_name } else { name }
}

/// Replaces the characters that Windows, macOS or Linux refuse in a file name with `_`,
/// and trims the spaces and dots Windows drops at the ends.
fn file_name_safe(name: &str) -> String {
    let replaced: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    replaced.trim().trim_end_matches(['.', ' ']).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_file_name_characters_are_replaced() {
        assert_eq!(file_name_safe("A/B: C?*"), "A_B_ C__");
        assert_eq!(file_name_safe(" Report v1. "), "Report v1");
        assert_eq!(file_name_safe("tab\there"), "tab_here");
    }
}
