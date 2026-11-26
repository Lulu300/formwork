//! `formwork` binary: CLI commands and the MCP server (`formwork mcp`).
//! See SPEC.md §12 and §13.
//!
//! Every command calls `formwork-ops`. Exit codes: `0` ok, `1` error, `2` ok with warnings.

mod mcp;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand, ValueEnum};
use formwork_ops::{
    BUNDLE_EXTENSION, BumpRequest, BundleStatus, ConvertRequest, Converted, DocumentSummary, Error,
    FamilyInfo, FolderMode, Format, ImportChoice, ImportedProfile, LanguageSource, Location,
    OnConflict, OnExisting, Output, PdfEngine, ProfileFamily, ProfileFilter, ProfilePlace,
    ProfileStore, Warning, message, profile_store,
};
use serde::Serialize;

/// Markdown to Word documents that follow your templates, and back.
#[derive(Parser)]
#[command(name = "formwork", version)]
struct Cli {
    /// Print the result and the warnings as JSON on stdout.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Convert Markdown to DOCX, or DOCX to Markdown.
    Convert(ConvertArgs),
    /// Lint a Markdown file against the known pitfalls, without writing anything.
    Check {
        /// Markdown file.
        file: PathBuf,
    },
    /// Print what a Markdown or Word file says about itself: title, author, date, version,
    /// profile, language and filled fields, without converting it.
    Info {
        /// Markdown or Word file.
        file: PathBuf,
    },
    /// Detect the fields of a template and print the proposed profile.yaml.
    Inspect {
        /// Word template (.docx or .dotx).
        template: PathBuf,
    },
    /// Document version history.
    Version {
        #[command(subcommand)]
        command: VersionCommand,
    },
    /// Run the MCP server on stdio, for AI agents.
    Mcp,
    /// Installed profiles.
    Profile {
        #[command(subcommand)]
        command: ProfileCommand,
    },
}

#[derive(Args)]
struct ConvertArgs {
    /// Input file: .md gives DOCX, .docx gives Markdown.
    file: PathBuf,
    /// Output file. It names the document when one is asked for, else the PDF; a PDF next to a
    /// document takes its name. With a PDF the extension must match (.docx, .md or .pdf).
    /// Default: next to the input, named by the profile.
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Output formats, comma separated: docx, md, pdf. Default: from the input type.
    #[arg(long, value_enum, value_delimiter = ',')]
    to: Vec<To>,
    /// PDF engine. Default: the document's `pdf_engine`, else the profile's, else auto.
    #[arg(long, value_enum)]
    pdf_engine: Option<Engine>,
    /// Profile id. Default: the document's profile, else `default`.
    #[arg(long)]
    profile: Option<String>,
    /// Language of the profile variant, e.g. fr or fr-FR. Default: the document's
    /// language, else the profile's default language.
    #[arg(long)]
    lang: Option<String>,
    /// Field value that wins over the front matter.
    #[arg(long = "set", value_name = "KEY=VALUE", value_parser = key_value)]
    values: Vec<(String, String)>,
    /// Convert even when required fields are empty.
    #[arg(long)]
    allow_missing: bool,
    /// Overwrite existing output files; the same as --on-existing replace.
    #[arg(long, conflicts_with = "on_existing")]
    force: bool,
    /// What to do when an output file exists: fail (default), replace, or keep-both,
    /// which adds the first free _2, _3… to every output.
    #[arg(long, value_enum)]
    on_existing: Option<Existing>,
    /// Write the --set values into the Markdown front matter.
    #[arg(long)]
    write_back: bool,
    /// Typography rules of the profile variant: off skips them all for this conversion.
    #[arg(long, value_enum, default_value = "on")]
    typography: Switch,
}

/// `--on-existing` values.
#[derive(Clone, Copy, ValueEnum)]
enum Existing {
    Fail,
    Replace,
    KeepBoth,
}

/// `--to` values.
#[derive(Clone, Copy, ValueEnum)]
enum To {
    Docx,
    Md,
    Pdf,
}

/// `--typography` values.
#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Switch {
    On,
    Off,
}

/// `--pdf-engine` values.
#[derive(Clone, Copy, ValueEnum)]
enum Engine {
    Auto,
    Word,
    Libreoffice,
}

impl From<Engine> for PdfEngine {
    fn from(engine: Engine) -> PdfEngine {
        match engine {
            Engine::Auto => PdfEngine::Auto,
            Engine::Word => PdfEngine::Word,
            Engine::Libreoffice => PdfEngine::Libreoffice,
        }
    }
}

#[derive(Subcommand)]
enum VersionCommand {
    /// Increment the version, add a history entry and update the date.
    Bump {
        /// Markdown file.
        file: PathBuf,
        /// Description of the change.
        #[arg(short = 'm', long = "message")]
        changes: String,
        /// Increment the major part: 1.04 gives 2.00.
        #[arg(long)]
        major: bool,
        /// Author of the change. Default: the first front matter author.
        #[arg(long)]
        author: Option<String>,
    },
}

#[derive(Subcommand)]
enum ProfileCommand {
    /// List the installed profiles: id, name, organization, kind and languages.
    List {
        /// Only the profiles of this organization.
        #[arg(long)]
        organization: Option<String>,
        /// Only the profiles of this kind of document.
        #[arg(long)]
        kind: Option<String>,
        /// Only the profiles with a variant in this language.
        #[arg(long)]
        lang: Option<String>,
    },
    /// Print a profile: the family and its variants, as in profile.yaml.
    Show {
        /// Profile id.
        id: String,
        /// Also print, for each variant, the fields its template suggests that no field
        /// uses yet.
        #[arg(long)]
        suggestions: bool,
    },
    /// List the places of a variant's template that a field can target, with the fields
    /// using each one.
    Places {
        /// Profile id.
        id: String,
        /// Language of the variant. Default: the profile's default language.
        #[arg(long)]
        lang: Option<String>,
    },
    /// Save an edited profile.yaml over an installed profile, keeping its templates.
    Save {
        /// Profile id.
        id: String,
        /// The edited profile.yaml: a whole profile, as `profile show` prints it, or the
        /// settings of one variant (body, fields, typography…), which change only that
        /// variant; the parts they leave out keep their installed values.
        #[arg(long, value_name = "FILE")]
        mapping: PathBuf,
        /// Variant that receives the settings of one variant. Default: the default one.
        #[arg(long)]
        lang: Option<String>,
    },
    /// Add or remove a language variant, or choose the default one.
    Variant {
        #[command(subcommand)]
        command: VariantCommand,
    },
    /// Change the Word template of a variant.
    Template {
        #[command(subcommand)]
        command: TemplateCommand,
    },
    /// Create a profile from a template, with the fields `inspect` detects.
    New {
        /// Word template (.docx or .dotx).
        #[arg(long)]
        from: PathBuf,
        /// Profile id. Default: from the template file name.
        #[arg(long)]
        id: Option<String>,
        /// Display name. Default: the template file name.
        #[arg(long)]
        name: Option<String>,
        /// Organization the profile belongs to.
        #[arg(long)]
        organization: Option<String>,
        /// Kind of document, e.g. Report.
        #[arg(long)]
        kind: Option<String>,
        /// Language of the template, e.g. fr. Default: the template's proofing language.
        #[arg(long)]
        lang: Option<String>,
        /// Replace an installed profile with the same id.
        #[arg(long)]
        force: bool,
    },
    /// Print the profile folder in use, or change it.
    Dir {
        /// Use this folder from now on, as it is; it is created when missing.
        #[arg(long, value_name = "PATH", conflicts_with = "reset")]
        set: Option<PathBuf>,
        /// Go back to the default folder.
        #[arg(long)]
        reset: bool,
    },
    /// Install the profiles of a .formwork-profile or .formwork-profiles file. An installed
    /// profile with the same id stops the import, unless a flag says what to do.
    Import {
        /// Profile package or bundle.
        file: PathBuf,
        /// Replace installed profiles with the same id.
        #[arg(long, group = "existing")]
        force: bool,
        /// Keep installed profiles and import the others under a new id (`<id>-2`).
        #[arg(long, group = "existing")]
        keep_both: bool,
        /// Keep installed profiles and skip the ones with the same id.
        #[arg(long, group = "existing")]
        skip_existing: bool,
    },
    /// Delete an installed profile. Removing `default` brings back the built-in one.
    Remove {
        /// Profile id.
        #[arg(required_unless_present = "all")]
        id: Option<String>,
        /// Delete every installed profile; the built-in `default` stays.
        #[arg(long, conflicts_with = "id", requires = "yes")]
        all: bool,
        /// Confirm --all.
        #[arg(long)]
        yes: bool,
    },
    /// Render the preview images of a profile variant through Word or LibreOffice and
    /// store them in the profile. Prints the image files.
    Preview {
        /// Profile id.
        id: String,
        /// Language of the variant, e.g. fr. Default: the profile's default language.
        #[arg(long)]
        lang: Option<String>,
        /// PDF engine. Default: the profile's, else auto.
        #[arg(long, value_enum)]
        pdf_engine: Option<Engine>,
        /// Also write the images to this folder, as `<id>-<lang>-<n>.png`.
        #[arg(short, long, value_name = "FOLDER")]
        output: Option<PathBuf>,
        /// Overwrite existing images in the folder.
        #[arg(long, requires = "output")]
        force: bool,
    },
    /// Write installed profiles to a file: one profile to a .formwork-profile package,
    /// several to a .formwork-profiles bundle.
    Export {
        /// Profile ids.
        #[arg(required_unless_present = "all")]
        ids: Vec<String>,
        /// Export every installed profile.
        #[arg(long, conflicts_with = "ids")]
        all: bool,
        /// Output file. Default: `<id>.formwork-profile` for one profile, else
        /// `profiles.formwork-profiles`, in the current folder.
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Overwrite an existing file.
        #[arg(long)]
        force: bool,
    },
}

#[derive(Subcommand)]
enum VariantCommand {
    /// Add a language variant: a copy of another variant, with its own template.
    Add {
        /// Profile id.
        id: String,
        /// Language of the new variant, e.g. de.
        #[arg(long)]
        lang: String,
        /// Variant to copy. Default: the default variant.
        #[arg(long, value_name = "LANG")]
        copy: Option<String>,
        /// Word template of the new variant. Default: a copy of the copied variant's.
        #[arg(long, value_name = "FILE")]
        template: Option<PathBuf>,
    },
    /// Remove a language variant; the last one cannot be removed.
    Remove {
        /// Profile id.
        id: String,
        /// Language of the variant.
        #[arg(long)]
        lang: String,
    },
    /// Make a variant the default one, used when no language is asked for.
    Default {
        /// Profile id.
        id: String,
        /// Language of the variant.
        #[arg(long)]
        lang: String,
    },
}

#[derive(Subcommand)]
enum TemplateCommand {
    /// Give a variant a new template, and report the fields found, lost (now disabled)
    /// and new (suggested).
    Replace {
        /// Profile id.
        id: String,
        /// The new Word template (.docx or .dotx).
        file: PathBuf,
        /// Language of the variant. Default: the profile's default language.
        #[arg(long)]
        lang: Option<String>,
        /// Report without saving.
        #[arg(long)]
        dry_run: bool,
    },
}

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) => {
            // Help and version go to stdout and succeed; usage errors exit with 1, not clap's 2.
            let _ = e.print();
            return if e.use_stderr() {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            };
        }
    };
    let on_existing = matches!(cli.command, Command::Convert(_));
    run(cli.command, cli.json).unwrap_or_else(|e| fail(&e, cli.json, on_existing))
}

/// Runs one command and prints its result.
fn run(command: Command, json: bool) -> Result<ExitCode, Error> {
    let store = profile_store();
    let code = match command {
        Command::Mcp => {
            mcp::serve()?;
            ExitCode::SUCCESS
        }
        Command::Convert(args) => {
            let output = formwork_ops::convert(&store, &args.request())?;
            // A failed PDF next to a written document still fails the command (D18).
            let pdf_error = output.value.pdf_error.clone();
            let code = report(json, output, written);
            match pdf_error {
                Some(error) => {
                    if !json {
                        eprintln!("error: {}", error.message);
                    }
                    ExitCode::FAILURE
                }
                None => code,
            }
        }
        Command::Info { file } => report(
            json,
            plain(formwork_ops::document_summary(&file)?),
            summary_text,
        ),
        Command::Check { file } => {
            let warnings = formwork_ops::check_file(&file)?;
            report(
                json,
                Output {
                    value: (),
                    warnings,
                },
                |()| String::new(),
            )
        }
        Command::Inspect { template } => {
            report(json, formwork_ops::inspect_template(&template)?, yaml)
        }
        Command::Version {
            command:
                VersionCommand::Bump {
                    file,
                    changes,
                    major,
                    author,
                },
        } => {
            let request = BumpRequest {
                changes,
                major,
                author,
            };
            let version = formwork_ops::bump_version(&store, &file, &request)?;
            report(json, version, |v| format!("{v}\n"))
        }
        Command::Profile { command } => match command {
            ProfileCommand::List {
                organization,
                kind,
                lang,
            } => {
                let filter = ProfileFilter {
                    organization,
                    kind,
                    lang,
                };
                let listed = formwork_ops::list_profiles(&store, &filter)?;
                report(json, listed, |families| families.iter().map(row).collect())
            }
            ProfileCommand::Show { id, suggestions } => {
                let shown = Shown {
                    profile: store.load(&id)?.family,
                    suggestions: suggestions
                        .then(|| formwork_ops::profile_suggestions(&store, &id))
                        .transpose()?,
                };
                report(json, plain(shown), yaml)
            }
            ProfileCommand::Places { id, lang } => {
                let places = formwork_ops::profile_places(&store, &id, lang.as_deref())?;
                report(json, plain(places), |places| {
                    places.iter().map(place_row).collect()
                })
            }
            ProfileCommand::Save { id, mapping, lang } => {
                let mapping = formwork_ops::read_mapping(&mapping)?;
                let saved = formwork_ops::save_mapping(&store, &id, mapping, lang.as_deref())?;
                report(json, saved, |p| format!("{}\n", p.id))
            }
            ProfileCommand::Variant { command } => run_variant(&store, command, json)?,
            ProfileCommand::Template {
                command:
                    TemplateCommand::Replace {
                        id,
                        file,
                        lang,
                        dry_run,
                    },
            } => {
                let replaced =
                    formwork_ops::replace_template(&store, &id, lang.as_deref(), &file, dry_run)?;
                report(json, replaced, yaml)
            }
            ProfileCommand::New {
                from,
                id,
                name,
                organization,
                kind,
                lang,
                force,
            } => {
                let stem = file_stem(&from);
                let id = id.unwrap_or_else(|| formwork_ops::slug(&stem));
                let name = formwork_ops::profile_name(&id, name, &stem);
                let info = FamilyInfo {
                    organization,
                    kind,
                    lang,
                };
                let created = formwork_ops::new_profile(&store, &from, &id, &name, &info, force)?;
                report(json, created, |p| format!("{}\n", p.id))
            }
            ProfileCommand::Dir { set, reset } => {
                if set.is_some() || reset {
                    formwork_ops::set_profiles_dir(
                        &formwork_ops::formwork_home(),
                        set.as_deref(),
                        FolderMode::UseAsIs,
                        OnConflict::Ask,
                    )?;
                }
                report(json, plain(store.dir()?), |dir| {
                    format!("{}\n", dir.display())
                })
            }
            ProfileCommand::Remove { id, all, .. } => {
                let removed = match id {
                    Some(id) if !all => {
                        formwork_ops::remove_profile(&store, &id)?;
                        vec![id]
                    }
                    _ => formwork_ops::remove_all_profiles(&store)?,
                };
                report(json, plain(removed), |ids| {
                    ids.iter().map(|id| format!("{id}\n")).collect()
                })
            }
            ProfileCommand::Import {
                file,
                force,
                keep_both,
                skip_existing,
            } => {
                let imported = import(&store, &file, force, keep_both, skip_existing)?;
                report(json, imported, |imported| {
                    imported
                        .iter()
                        .filter_map(|i| i.installed_as.as_ref())
                        .map(|id| format!("{id}\n"))
                        .collect()
                })
            }
            ProfileCommand::Preview {
                id,
                lang,
                pdf_engine,
                output,
                force,
            } => {
                // Nothing is rendered when the images cannot be written (SPEC §12).
                if let Some(folder) = &output {
                    formwork_ops::check_preview_outputs(
                        &store,
                        &id,
                        lang.as_deref(),
                        folder,
                        force,
                    )?;
                }
                let home = formwork_ops::formwork_home();
                let engine = pdf_engine.map(PdfEngine::from);
                let mut rendered =
                    formwork_ops::render_preview(&store, &home, &id, lang.as_deref(), engine)?;
                if let Some(folder) = output {
                    let lang = Some(rendered.value.lang.as_str());
                    // Its warnings are those of the render, already in `rendered`.
                    rendered.value.files =
                        formwork_ops::export_previews(&store, &home, &id, lang, &folder, force)?
                            .value;
                }
                report(json, rendered, |preview| {
                    preview
                        .files
                        .iter()
                        .map(|file| format!("{}\n", file.display()))
                        .collect()
                })
            }
            ProfileCommand::Export {
                ids,
                all,
                output,
                force,
            } => {
                let out = output.unwrap_or_else(|| match ids.as_slice() {
                    [id] if !all => PathBuf::from(format!("{id}.formwork-profile")),
                    _ => PathBuf::from(format!("profiles.{BUNDLE_EXTENSION}")),
                });
                let chosen = (!all).then_some(ids.as_slice());
                let exported = formwork_ops::export_profiles(&store, chosen, &out, force)?;
                let written = Output {
                    value: out,
                    warnings: exported.warnings,
                };
                report(json, written, |out| format!("{}\n", out.display()))
            }
        },
    };
    Ok(code)
}

/// Runs a `profile variant` command and prints the saved profile as `profile list` does.
fn run_variant(
    store: &ProfileStore,
    command: VariantCommand,
    json: bool,
) -> Result<ExitCode, Error> {
    let saved = match command {
        VariantCommand::Add {
            id,
            lang,
            copy,
            template,
        } => formwork_ops::add_variant(store, &id, &lang, copy.as_deref(), template.as_deref())?,
        VariantCommand::Remove { id, lang } => formwork_ops::remove_variant(store, &id, &lang)?,
        VariantCommand::Default { id, lang } => formwork_ops::set_default_lang(store, &id, &lang)?,
    };
    Ok(report(json, saved, row))
}

/// `profile import`: an installed profile with the same id stops the import before
/// anything is written, unless a flag gives the choice for every such profile.
fn import(
    store: &ProfileStore,
    file: &Path,
    force: bool,
    keep_both: bool,
    skip_existing: bool,
) -> Result<Output<Vec<ImportedProfile>>, Error> {
    let choice = match (force, keep_both, skip_existing) {
        (true, _, _) => Some(ImportChoice::Replace),
        (_, true, _) => Some(ImportChoice::KeepBoth),
        (_, _, true) => Some(ImportChoice::Skip),
        _ => None,
    };
    let installed: Vec<String> = formwork_ops::read_bundle(store, file)?
        .into_iter()
        .filter(|entry| entry.status == BundleStatus::Installed)
        .map(|entry| entry.id)
        .collect();
    let Some(choice) = choice else {
        if installed.is_empty() {
            return formwork_ops::import_profiles(store, file, &BTreeMap::new());
        }
        return Err(Error::Usage(message::usage_import_installed(
            installed.join(", "),
        )));
    };
    // New profiles of the bundle are always imported: the flag only decides for the
    // installed ones.
    let choices = installed.into_iter().map(|id| (id, choice)).collect();
    formwork_ops::import_profiles(store, file, &choices)
}

/// A profile as `profile show` prints it, with the suggested fields of each variant when
/// they are asked for.
#[derive(Serialize)]
struct Shown<S> {
    #[serde(flatten)]
    profile: ProfileFamily,
    #[serde(skip_serializing_if = "Option::is_none")]
    suggestions: Option<S>,
}

impl ConvertArgs {
    /// The ops request.
    fn request(self) -> ConvertRequest {
        ConvertRequest {
            input: self.file,
            output: self.output,
            output_dir: None,
            to: self
                .to
                .into_iter()
                .map(|to| match to {
                    To::Docx => Format::Docx,
                    To::Md => Format::Md,
                    To::Pdf => Format::Pdf,
                })
                .collect(),
            profile: self.profile,
            lang: self.lang,
            pdf_engine: self.pdf_engine.map(PdfEngine::from),
            values: self.values.into_iter().collect(),
            allow_missing: self.allow_missing,
            on_existing: match self.on_existing {
                None | Some(Existing::Fail) => OnExisting::Fail,
                Some(Existing::Replace) => OnExisting::Replace,
                Some(Existing::KeepBoth) => OnExisting::KeepBoth,
            },
            force: self.force,
            write_back: self.write_back,
            skip_typography: self.typography == Switch::Off,
            ..ConvertRequest::default()
        }
    }
}

/// Prints `output`: as JSON, or as `text` on stdout and warnings on stderr.
/// Returns `0`, or `2` when there are warnings.
fn report<T: Serialize>(
    json: bool,
    output: Output<T>,
    text: impl FnOnce(&T) -> String,
) -> ExitCode {
    if json {
        let json = serde_json::to_string_pretty(&output).expect("results serialize to JSON");
        println!("{json}");
    } else {
        print!("{}", text(&output.value));
        for warning in &output.warnings {
            eprintln!("{}", warning_line(warning));
        }
    }
    if output.warnings.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(2)
    }
}

/// Prints an error, as `{"error": …}` with `--json`, and returns exit code `1`.
/// A file or profile that exists gets a hint, which names `--on-existing` only for a
/// command that has it (`on_existing`).
fn fail(error: &Error, json: bool, on_existing: bool) -> ExitCode {
    let mut message = error.to_string();
    match error {
        Error::OutputExists(_) if on_existing => {
            message.push_str(" (use --force to overwrite, or --on-existing keep-both)");
        }
        Error::OutputExists(_) => message.push_str(" (use --force to overwrite)"),
        Error::ProfileExists(_) => message.push_str(" (use --force to replace it)"),
        _ => {}
    }
    if json {
        println!("{}", serde_json::json!({ "error": message }));
    } else {
        eprintln!("error: {message}");
    }
    ExitCode::FAILURE
}

/// A result without warnings.
fn plain<T>(value: T) -> Output<T> {
    Output {
        value,
        warnings: Vec::new(),
    }
}

/// `ID: message`, followed by the location when known.
fn warning_line(warning: &Warning) -> String {
    let location = match &warning.location {
        None => String::new(),
        Some(Location::Line(line)) => format!(" (line {line})"),
        Some(Location::Paragraph { part, index }) => format!(" ({part}, paragraph {index})"),
    };
    format!("{}: {}{location}", warning.id, warning.message)
}

/// The written paths, one per line. The PDF line names its engine.
fn written(converted: &Converted) -> String {
    let pdf = converted.pdf.iter().filter(|pdf| **pdf != converted.output);
    std::iter::once(&converted.output)
        .chain(pdf)
        .chain(&converted.review)
        .chain(&converted.images)
        .map(|path| {
            let engine = match (&converted.pdf, &converted.pdf_engine) {
                (Some(pdf), Some(engine)) if pdf == path => format!(" ({engine})"),
                _ => String::new(),
            };
            format!("{}{engine}\n", path.display())
        })
        .collect()
}

/// A document summary, one `key: value` line per value it has, the filled fields last.
/// A guessed language says so.
fn summary_text(summary: &DocumentSummary) -> String {
    let mut lines = Vec::new();
    let mut line = |key: &str, value: Option<&str>| {
        if let Some(value) = value.filter(|value| !value.is_empty()) {
            lines.push(format!("{key}: {value}\n"));
        }
    };
    line("title", summary.title.as_deref());
    line("author", Some(&summary.author.join(", ")));
    line("date", summary.date.as_deref());
    line("version", summary.version.as_deref());
    line("profile", summary.profile.as_deref());
    let lang = summary.lang.as_ref().map(|lang| {
        let source = match lang.source {
            LanguageSource::FrontMatter => "front matter",
            LanguageSource::Variant => "profile variant",
            LanguageSource::Proofing => "proofing language",
            LanguageSource::Guess => "guess from the text",
        };
        format!("{} ({source})", lang.lang)
    });
    line("lang", lang.as_deref());
    if !summary.fields.is_empty() {
        lines.push("fields:\n".into());
        for (key, value) in &summary.fields {
            lines.push(format!("  {key}: {value}\n"));
        }
    }
    lines.concat()
}

/// A profile, or a profile family, as YAML.
fn yaml(profile: &impl Serialize) -> String {
    serde_saphyr::to_string(profile).expect("profiles serialize to YAML")
}

/// One line of `profile list`: id, name, organization, kind and languages, tab separated,
/// with `-` for a missing organization or kind.
fn row(family: &ProfileFamily) -> String {
    let or_dash = |text: &Option<String>| text.clone().unwrap_or_else(|| "-".into());
    let languages: Vec<&str> = family.variants.keys().map(String::as_str).collect();
    format!(
        "{}\t{}\t{}\t{}\t{}\n",
        family.id,
        family.name,
        or_dash(&family.organization),
        or_dash(&family.kind),
        languages.join(",")
    )
}

/// One line of `profile places`: target, kind, part, label and the fields using it, tab
/// separated, with `-` for no label or no field.
fn place_row(place: &ProfilePlace) -> String {
    let or_dash = |text: String| if text.is_empty() { "-".into() } else { text };
    let name = |value: serde_json::Value| value.as_str().unwrap_or_default().to_owned();
    format!(
        "{}\t{}\t{}\t{}\t{}\n",
        place.place.target,
        name(serde_json::json!(place.place.kind)),
        name(serde_json::json!(place.place.part)),
        or_dash(place.place.label.clone()),
        or_dash(place.used_by.join(","))
    )
}

fn file_stem(path: &Path) -> String {
    path.file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned())
}

/// Parses `--set key=value`.
fn key_value(arg: &str) -> Result<(String, String), String> {
    arg.split_once('=')
        .filter(|(key, _)| !key.trim().is_empty())
        .map(|(key, value)| (key.trim().to_string(), value.to_string()))
        .ok_or_else(|| format!("expected KEY=VALUE, got {arg:?}"))
}
