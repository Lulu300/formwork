//! `formwork` binary: CLI commands and the MCP server (`formwork mcp`).
//! See SPEC §12 and §13 (`docs/spec/cli.md`, `docs/spec/mcp.md`).
//!
//! This file holds the top commands; each group of commands has its own. Every command calls
//! `formwork-ops`. Exit codes: `0` ok, `1` error, `2` ok with warnings.

mod bake;
mod bundles;
mod convert;
mod diagrams;
mod layout_report;
mod mcp;
mod output;
mod profile;
mod profile_folder;
mod template;
mod theme_pdf;
mod web_page;

use std::path::PathBuf;
use std::process::ExitCode;
use std::{io, thread};

use clap::{Parser, Subcommand};
use formwork_ops::{BumpRequest, Cancel, Error, Output, ProfileStore, profile_store};

use crate::convert::ConvertArgs;
use crate::layout_report::layout_text;
use crate::output::{fail, plain, report, summary_text, written, yaml};
use crate::profile::{ProfileCommand, run_profile};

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
    /// Convert Markdown to DOCX, PDF or a web page, or DOCX to Markdown or PDF.
    Convert(ConvertArgs),
    /// Write a Markdown file ready to fill for a profile: its front matter lists every field
    /// of the profile variant with a sample value and a comment saying how to fill it.
    New {
        /// Markdown file to write.
        file: PathBuf,
        /// Profile id.
        #[arg(long)]
        profile: String,
        /// Language of the profile variant, e.g. fr. Default: the profile's default language.
        #[arg(long)]
        lang: Option<String>,
        /// Overwrite an existing file.
        #[arg(long)]
        force: bool,
    },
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
    /// Detect the fields of a template and print the proposed profile.yaml, followed by what
    /// the template already does for each layout rule, as comments.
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
    /// The built-in themes, which make a PDF and a web page without a Word template.
    Theme {
        #[command(subcommand)]
        command: ThemeCommand,
    },
    /// Draw diagrams for another Formwork process: JSON on stdin and stdout.
    #[command(name = formwork_ops::diagram::HELPER_COMMAND, hide = true)]
    RenderDiagrams,
    /// Compile a theme PDF for another Formwork process: JSON on stdin and stdout.
    #[command(name = formwork_ops::theme_pdf::HELPER_COMMAND, hide = true)]
    RenderTheme,
    /// Embed the fonts of a web page for another Formwork process: JSON on stdin and stdout.
    #[command(name = formwork_ops::web_page::HELPER_COMMAND, hide = true)]
    RenderPage,
    /// Run a job of the app or the MCP server, e.g. a conversion: JSON on stdin and stdout.
    #[command(name = formwork_ops::job::HELPER_COMMAND, hide = true)]
    RunJob,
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
enum ThemeCommand {
    /// List the built-in themes: id, name and what each is for.
    List,
    /// List the 26 words a theme writes on its own, each with its source: built-in, profile
    /// or english (a language without built-in words).
    Words {
        /// The document's language, a primary subtag such as fr. Default: the profile's
        /// default language, else en.
        #[arg(long)]
        lang: Option<String>,
        /// Take the words the profile sets for that language.
        #[arg(long)]
        profile: Option<String>,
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

/// The stack of a helper that reads documents: nested ones recurse deeply, Typst's compiler
/// first, which overflows the 1 MiB main-thread stack on Windows and kills the helper before
/// it can report an error (SMP-10).
const STACK_SIZE: usize = 64 * 1024 * 1024;

/// Runs `work`, a helper's job, on a thread with a [`STACK_SIZE`] stack.
fn on_large_stack(work: impl FnOnce() -> io::Result<()> + Send) -> io::Result<()> {
    thread::scope(|scope| {
        thread::Builder::new()
            .stack_size(STACK_SIZE)
            .spawn_scoped(scope, work)?
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}

/// Runs one command and prints its result.
fn run(command: Command, json: bool) -> Result<ExitCode, Error> {
    let store = profile_store();
    formwork_ops::apply_font_watch();
    let code = match command {
        Command::Mcp => {
            mcp::serve()?;
            ExitCode::SUCCESS
        }
        Command::RenderDiagrams => {
            diagrams::serve()?;
            ExitCode::SUCCESS
        }
        Command::RenderTheme => {
            theme_pdf::serve()?;
            ExitCode::SUCCESS
        }
        Command::RenderPage => {
            web_page::serve()?;
            ExitCode::SUCCESS
        }
        Command::RunJob => {
            on_large_stack(|| formwork_ops::job::serve(&store, mcp::helper::serve_call))?;
            ExitCode::SUCCESS
        }
        Command::Convert(args) => {
            let request = args.request(&store)?;
            let mut output = formwork_ops::convert(&store, &request)?;
            formwork_ops::warn_unused_pdf_engine(&request, &mut output);
            // A failed PDF next to a written document still fails the command.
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
        Command::New {
            file,
            profile,
            lang,
            force,
        } => {
            let written =
                formwork_ops::new_document(&store, &file, &profile, lang.as_deref(), force)?;
            report(json, written, |path| format!("{}\n", path.display()))
        }
        Command::Info { file } => report(
            json,
            plain(formwork_ops::document_summary(&file)?),
            summary_text,
        ),
        Command::Check { file } => {
            let cli = diagrams::helper();
            let warnings =
                formwork_ops::check_file(&store, &file, cli.as_deref(), &Cancel::default())?;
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
            let inspected = formwork_ops::inspect_template_file(&template)?;
            report(json, inspected, |inspected| {
                yaml(&inspected.profile) + &layout_text(&inspected.layout_report, None)
            })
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
        Command::Theme { command } => run_theme(&store, command, json)?,
        Command::Profile { command } => run_profile(&store, command, json)?,
    };
    Ok(code)
}

/// Runs a `theme` command.
fn run_theme(store: &ProfileStore, command: ThemeCommand, json: bool) -> Result<ExitCode, Error> {
    let code = match command {
        ThemeCommand::List => {
            let themes = formwork_ops::list_themes();
            report(json, plain(themes), |themes| {
                themes
                    .iter()
                    .map(|theme| format!("{}\t{}\t{}\n", theme.id, theme.name, theme.purpose))
                    .collect()
            })
        }
        ThemeCommand::Words { lang, profile } => {
            let family = profile
                .map(|id| store.load(&id).map(|package| package.family))
                .transpose()?;
            let rows = formwork_ops::theme_words(family.as_ref(), lang.as_deref());
            report(json, plain(rows), |rows| {
                rows.iter()
                    .map(|row| format!("{}\t{}\t{}\n", row.key, row.text, row.source))
                    .collect()
            })
        }
    };
    Ok(code)
}
