//! `formwork` binary: CLI commands and the MCP server (`formwork mcp`).
//! See SPEC.md §12 and §13.
//!
//! Every command calls `formwork-ops`. Exit codes: `0` ok, `1` error, `2` ok with warnings.

mod mcp;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand, ValueEnum};
use formwork_ops::{
    BumpRequest, ConvertRequest, Converted, Error, FamilyInfo, FolderMode, Format, Location,
    OnConflict, Output, PdfEngine, PreviewInfo, ProfileFamily, ProfileFilter, Warning,
    profile_store,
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
    /// Overwrite existing output files.
    #[arg(long)]
    force: bool,
    /// Write the --set values into the Markdown front matter.
    #[arg(long)]
    write_back: bool,
}

/// `--to` values.
#[derive(Clone, Copy, ValueEnum)]
enum To {
    Docx,
    Md,
    Pdf,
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

/// The result of `profile preview`: what was rendered, and the image files.
#[derive(Serialize)]
struct Rendered {
    #[serde(flatten)]
    preview: PreviewInfo,
    /// The PNG files, in page order.
    files: Vec<PathBuf>,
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
    /// Install a .formwork-profile file.
    Import {
        /// Profile package.
        file: PathBuf,
        /// Replace an installed profile with the same id.
        #[arg(long)]
        force: bool,
    },
    /// Delete an installed profile. Removing `default` brings back the built-in one.
    Remove {
        /// Profile id.
        id: String,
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
    /// Write an installed profile to a .formwork-profile file.
    Export {
        /// Profile id.
        id: String,
        /// Output file. Default: `<id>.formwork-profile` in the current folder.
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Overwrite an existing file.
        #[arg(long)]
        force: bool,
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
    run(cli.command, cli.json).unwrap_or_else(|e| fail(&e, cli.json))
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
            report(json, output, written)
        }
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
            ProfileCommand::Show { id } => report(json, plain(store.load(&id)?.family), yaml),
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
            ProfileCommand::Remove { id } => {
                formwork_ops::remove_profile(&store, &id)?;
                report(json, plain(id), |id| format!("{id}\n"))
            }
            ProfileCommand::Import { file, force } => {
                let profile = formwork_ops::import_profile(&store, &file, force)?;
                report(json, plain(profile), |p| format!("{}\n", p.id))
            }
            ProfileCommand::Preview {
                id,
                lang,
                pdf_engine,
                output,
                force,
            } => {
                let engine = pdf_engine.map(PdfEngine::from);
                let Output { value, warnings } =
                    formwork_ops::render_preview(&store, &id, lang.as_deref(), engine)?;
                let lang = Some(value.lang.as_str());
                let files = match output {
                    Some(folder) => {
                        formwork_ops::export_previews(&store, &id, lang, &folder, force)?
                    }
                    None => formwork_ops::preview_files(
                        &store,
                        &formwork_ops::formwork_home(),
                        &id,
                        lang,
                    )?,
                };
                let rendered = Rendered {
                    preview: value,
                    files,
                };
                report(
                    json,
                    Output {
                        value: rendered,
                        warnings,
                    },
                    |r| {
                        r.files
                            .iter()
                            .map(|file| format!("{}\n", file.display()))
                            .collect()
                    },
                )
            }
            ProfileCommand::Export { id, output, force } => {
                let out = output.unwrap_or_else(|| PathBuf::from(format!("{id}.formwork-profile")));
                formwork_ops::export_profile(&store, &id, &out, force)?;
                report(json, plain(out), |out| format!("{}\n", out.display()))
            }
        },
    };
    Ok(code)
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
            force: self.force,
            write_back: self.write_back,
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
/// A file or profile that exists gets a hint.
fn fail(error: &Error, json: bool) -> ExitCode {
    let mut message = error.to_string();
    match error {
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
