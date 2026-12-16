//! `formwork` binary: CLI commands and the MCP server (`formwork mcp`).
//! See SPEC §12 and §13 (`docs/spec/cli.md`, `docs/spec/mcp.md`).
//!
//! Every command calls `formwork-ops`. Exit codes: `0` ok, `1` error, `2` ok with warnings.

mod bake;
mod diagrams;
mod mcp;
mod theme_pdf;
mod web_page;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{ArgGroup, Args, Parser, Subcommand, ValueEnum};
use formwork_ops::{
    BUNDLE_EXTENSION, BumpRequest, BundleStatus, ConvertRequest, Converted, DocumentSummary, Error,
    FamilyInfo, FamilyPackage, FolderMode, Format, ImportChoice, ImportedProfile, LanguageSource,
    LayoutReport, Location, OnConflict, OnExisting, Output, Part, PdfEngine, ProfileFamily,
    ProfileFilter, ProfilePlace, ProfileStore, ProfileSummary, RuleReport, RuleSource,
    TemplateState, TemplateStyle, ThemeId, Warning, message, profile_store,
};
use indexmap::IndexMap;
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
    /// Run a conversion or a preview render for the app: JSON on stdin and stdout.
    #[command(name = APP_JOB_COMMAND, hide = true)]
    AppJob,
}

#[derive(Args)]
struct ConvertArgs {
    /// Input file: .md gives DOCX, PDF or a web page, .docx gives Markdown or PDF.
    file: PathBuf,
    /// Output file. It names the document when one is asked for, else the PDF, else the web
    /// page; the other outputs take its name. With a PDF or a web page the extension must
    /// match (.docx, .md, .pdf or .html). Default: next to the input, named by the profile.
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Output formats, comma separated: docx, md, pdf, html (a web page, from a theme).
    /// Default: md for a Word file; for Markdown, docx, or pdf for a language without a Word
    /// template.
    #[arg(long, value_enum, value_delimiter = ',')]
    to: Vec<To>,
    /// PDF engine; theme makes the PDF from the theme. Default: the document's choice
    /// (`formwork: pdf: theme`, else its `pdf_engine`), else the language's theme default,
    /// else the profile's, else auto.
    #[arg(long, value_enum)]
    pdf_engine: Option<Engine>,
    /// Profile id. Default: the document's profile, else `default`.
    #[arg(long, conflicts_with = "theme")]
    profile: Option<String>,
    /// Convert with this built-in theme instead of a profile, with the field values of the
    /// front matter: paper, article, report, memo, spec, docs or handout.
    #[arg(long, value_parser = theme_id)]
    theme: Option<ThemeId>,
    /// Language of the profile variant, e.g. fr or fr-FR. Default: the document's
    /// language, else the profile's default language.
    #[arg(long)]
    lang: Option<String>,
    /// Field value that wins over the front matter. Repeat it for a field with several
    /// values, once per value.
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
    /// Layout rules of the profile variant: off skips them all for this conversion, table
    /// width included, so tables span the page as in Formwork 3.
    #[arg(long, value_enum, default_value = "on")]
    layout: Switch,
    /// Formulas for this conversion: on reads `$…$` and math blocks as equations, off
    /// keeps `$` as text. Default: the document's `formwork: math`, else the profile's,
    /// else on. The DOCX records it, so converting it back shows that `formwork:` key.
    #[arg(long, value_enum)]
    math: Option<Switch>,
    /// Mermaid diagrams for this conversion: on draws ```mermaid fences as pictures, off
    /// keeps them as code blocks. Default: the document's `formwork: mermaid`, else the
    /// profile's, else on. The DOCX records it like --math.
    #[arg(long, value_enum)]
    mermaid: Option<Switch>,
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
    Html,
}

/// `--typography`, `--layout`, `--math` and `--mermaid` values.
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
    Onlyoffice,
    Theme,
}

impl From<Engine> for PdfEngine {
    fn from(engine: Engine) -> PdfEngine {
        match engine {
            Engine::Auto => PdfEngine::Auto,
            Engine::Word => PdfEngine::Word,
            Engine::Libreoffice => PdfEngine::Libreoffice,
            Engine::Onlyoffice => PdfEngine::Onlyoffice,
            Engine::Theme => PdfEngine::Theme,
        }
    }
}

/// `--part` values.
#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum PartArg {
    Word,
    Theme,
}

/// `--on-conflict` values of `profile dir`.
#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum ConflictArg {
    Replace,
    Keep,
}

impl From<ConflictArg> for OnConflict {
    fn from(choice: ConflictArg) -> OnConflict {
        match choice {
            ConflictArg::Replace => OnConflict::Replace,
            ConflictArg::Keep => OnConflict::Keep,
        }
    }
}

/// Parses a `--conflict ID=replace|keep` value.
fn conflict_choice(text: &str) -> Result<(String, ConflictArg), String> {
    let (id, choice) = text
        .split_once('=')
        .ok_or("expected ID=replace or ID=keep")?;
    let choice =
        ConflictArg::from_str(choice, true).map_err(|_| "the choice is replace or keep")?;
    Ok((id.to_owned(), choice))
}

impl From<PartArg> for Part {
    fn from(part: PartArg) -> Part {
        match part {
            PartArg::Word => Part::Word,
            PartArg::Theme => Part::Theme,
        }
    }
}

/// Parses a built-in theme id.
fn theme_id(id: &str) -> Result<ThemeId, String> {
    id.parse().map_err(|e: Error| e.to_string())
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
        /// Only the profiles that hold this part: word (Word templates) or theme.
        #[arg(long, value_enum)]
        part: Option<PartArg>,
    },
    /// Print a profile: the family and its variants, as in profile.yaml.
    Show {
        /// Profile id.
        id: String,
        /// Also print, for each variant, the fields its template suggests that no field
        /// uses yet.
        #[arg(long)]
        suggestions: bool,
        /// Also print, for each variant, what its template already does for each layout
        /// rule.
        #[arg(long)]
        layout_report: bool,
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
        /// settings of one variant (body, fields, typography, layout…), which change only that
        /// variant; the parts they leave out keep their installed values.
        #[arg(long, value_name = "FILE")]
        mapping: PathBuf,
        /// Variant that receives the settings of one variant. Default: the default one.
        #[arg(long)]
        lang: Option<String>,
    },
    /// Change the name, organization, kind or output file name of an installed profile; the
    /// rest of the profile stays as it is. An empty value clears an optional one.
    #[command(group(ArgGroup::new("changes").required(true).multiple(true)
        .args(["name", "organization", "kind", "output_name"])))]
    Set {
        /// Profile id.
        id: String,
        /// Display name. Empty: the id.
        #[arg(long)]
        name: Option<String>,
        /// Organization the profile belongs to.
        #[arg(long)]
        organization: Option<String>,
        /// Kind of document, e.g. Report.
        #[arg(long)]
        kind: Option<String>,
        /// Output file name pattern, e.g. `{title}-V{version}`.
        #[arg(long)]
        output_name: Option<String>,
    },
    /// Link or unlink the typography of a language's theme outputs (PDF and web page) from
    /// the variant's typography.
    Typography {
        #[command(subcommand)]
        command: TypographyLinkCommand,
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
    /// Add, change, remove or export the theme part of a profile.
    Theme {
        #[command(subcommand)]
        command: ProfileThemeCommand,
    },
    /// Create a profile from a Word template, with the fields `inspect` detects, or from a
    /// built-in theme, without a Word template.
    #[command(group(ArgGroup::new("source").required(true).args(["from", "theme"])))]
    New {
        /// Word template (.docx or .dotx).
        #[arg(long)]
        from: Option<PathBuf>,
        /// Built-in theme the profile's theme starts from: the profile has no Word template.
        #[arg(long, value_parser = theme_id)]
        theme: Option<ThemeId>,
        /// Profile id. Default: from the template file name, else the theme id.
        #[arg(long)]
        id: Option<String>,
        /// Display name. Default: the template file name, else the id.
        #[arg(long)]
        name: Option<String>,
        /// Organization the profile belongs to.
        #[arg(long)]
        organization: Option<String>,
        /// Kind of document, e.g. Report.
        #[arg(long)]
        kind: Option<String>,
        /// Language of the template, e.g. fr. Default: the template's proofing language.
        /// With --theme, the languages, comma separated (default en).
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
        /// Copy the profiles of the current folder into the new one first.
        #[arg(long, conflicts_with = "move_profiles")]
        copy: bool,
        /// Copy them, check each copy, then delete the originals.
        #[arg(long = "move", id = "move_profiles")]
        move_profiles: bool,
        /// With --copy or --move, for every id both folders hold: replace (the current
        /// profile wins) or keep (the new folder's stays). Default: change nothing and
        /// list the ids.
        #[arg(long, value_enum)]
        on_conflict: Option<ConflictArg>,
        /// With --copy or --move, the choice for one id both folders hold, `ID=replace` or
        /// `ID=keep`; it wins over --on-conflict. Repeat it for several ids.
        #[arg(long = "conflict", value_name = "ID=CHOICE", value_parser = conflict_choice)]
        conflicts: Vec<(String, ConflictArg)>,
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
        /// List what would be installed, replaced, kept or skipped, with the same flags,
        /// and write nothing.
        #[arg(long)]
        dry_run: bool,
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
        /// The part to preview: word (default), or theme, rendered at once and kept in
        /// the cache, not in the profile.
        #[arg(long, value_enum, conflicts_with = "pdf_engine")]
        part: Option<PartArg>,
        /// Also write the images to this folder, as `<id>-<lang>-<n>.png`
        /// (`<id>-<lang>-theme-<n>.png` for the theme).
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
    /// Add a language variant: a copy of another variant, with its own template. With
    /// --template, the fields follow it: matched at the same position (TPL-22) or disabled
    /// (TPL-20).
    Add {
        /// Profile id.
        id: String,
        /// Language of the new variant, e.g. de.
        #[arg(long)]
        lang: String,
        /// Variant to copy, but for its theme texts and words. Default: the default variant.
        #[arg(long, value_name = "LANG")]
        copy: Option<String>,
        /// Word template of the new variant. Default: a copy of the copied variant's.
        #[arg(long, value_name = "FILE")]
        template: Option<PathBuf>,
        /// Add the language without a Word template: the profile's theme alone serves it.
        #[arg(long, conflicts_with = "template")]
        no_template: bool,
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
    /// Give a variant a new template, report the fields found, matched at the same
    /// position (TPL-22), lost (now disabled) and new (suggested), and check the new
    /// template (TPL-23). The previous template is kept until `accept` or `restore`.
    Replace {
        /// Profile id.
        id: String,
        /// The new Word template (.docx or .dotx).
        file: PathBuf,
        /// Language of the variant. Default: the profile's default language.
        #[arg(long)]
        lang: Option<String>,
        /// Report and check without saving.
        #[arg(long)]
        dry_run: bool,
    },
    /// Check the template of a variant: a test conversion read back, the body start, the
    /// field places and the version table (TPL-23). Never opens Word or LibreOffice.
    Check(VariantArgs),
    /// Keep the new template of a variant: its previous template is deleted.
    Accept(VariantArgs),
    /// Go back to the template, fields and settings a variant had before its last replace.
    Restore(VariantArgs),
    /// Mark the fields of a variant in its template: each place a field fills gets an
    /// invisible content control tagged `formwork:<key>` (TPL-28). The profile keeps the
    /// template as it is as the variant's original. New profiles, languages and replaced
    /// templates are marked by themselves; this marks one made before.
    Mark {
        /// Profile id.
        id: String,
        /// Language of the variant. Default: the profile's default language.
        #[arg(long)]
        lang: Option<String>,
        /// Report without saving.
        #[arg(long)]
        dry_run: bool,
    },
    /// Write the template of a variant to a file: the marked copy the profile works with
    /// (default), or the original, as the user gave it.
    Export {
        /// Profile id.
        id: String,
        /// Language of the variant. Default: the profile's default language.
        #[arg(long)]
        lang: Option<String>,
        /// The marked copy, as the profile works with it (default).
        #[arg(long, conflicts_with = "original")]
        marked: bool,
        /// The file as the user gave it.
        #[arg(long)]
        original: bool,
        /// The file to write.
        #[arg(short, long, value_name = "FILE")]
        output: PathBuf,
        /// Overwrite the --output file.
        #[arg(long)]
        force: bool,
    },
    /// Write the variant's layout rules that a template can carry into its template (heading
    /// page breaks, keep with next, widow control, TOC depth, page numbers, and the table
    /// width, split rows, cell padding and borders into its table style); they then leave
    /// the profile. The others stay. Lists the styles in another proofing language.
    Bake(bake::BakeArgs),
    /// List the paragraph, character and table styles of a variant's template, as the
    /// profile's `styles` mapping can name them: id, name, kind and built-in or custom.
    Styles(VariantArgs),
    /// List the fixed texts of a variant's template (cover, TOC title, version table
    /// header, headers and footers) as YAML that `--apply` reads back, each field, Word
    /// field, checkbox or picture as a `{…}` token; or write edited texts (TPL-31 to TPL-35).
    Texts {
        /// Profile id.
        id: String,
        /// Language of the variant. Default: the profile's default language.
        #[arg(long)]
        lang: Option<String>,
        /// A YAML map of text ids to texts, as this command prints it, whole or the lines
        /// to change: the texts that differ are written into the template.
        #[arg(long, value_name = "FILE")]
        apply: Option<PathBuf>,
        /// With --apply: check the texts without saving.
        #[arg(long, requires = "apply")]
        dry_run: bool,
    },
    /// Give a variant the Word template of another language of the profile: its fields
    /// are matched as by a replace, its other settings stay (TPL-36). The previous
    /// template is kept until `accept` or `restore`.
    Copy {
        /// Profile id.
        id: String,
        /// Language whose template is copied.
        #[arg(long)]
        from: String,
        /// Language of the variant that takes it. Default: the profile's default language.
        #[arg(long)]
        lang: Option<String>,
        /// Report and check without saving.
        #[arg(long)]
        dry_run: bool,
    },
}

/// A variant of an installed profile.
#[derive(clap::Args)]
struct VariantArgs {
    /// Profile id.
    id: String,
    /// Language of the variant. Default: the profile's default language.
    #[arg(long)]
    lang: Option<String>,
}

#[derive(Subcommand)]
enum TypographyLinkCommand {
    /// Give the theme outputs of a language their own typography: a copy of the variant's,
    /// stored in the language's theme override (`theme.typography`).
    Unlink {
        /// Profile id.
        id: String,
        /// Language. Default: the profile's default language.
        #[arg(long)]
        lang: Option<String>,
    },
    /// Make the theme outputs of a language follow the variant's typography again: drops
    /// `theme.typography`, without asking.
    Link {
        /// Profile id.
        id: String,
        /// Language. Default: the profile's default language.
        #[arg(long)]
        lang: Option<String>,
    },
}

#[derive(Subcommand)]
enum ProfileThemeCommand {
    /// Add the theme part, or change it: start it from a built-in theme, or take a whole
    /// theme record from a YAML file, as `profile show` prints the value of `theme:` and
    /// `profile theme export` writes it.
    Set {
        /// Profile id.
        id: String,
        /// Built-in theme the theme part starts from.
        #[arg(value_parser = theme_id)]
        base: Option<ThemeId>,
        /// The theme record, which replaces the installed one. The files it names (logo,
        /// custom Typst and CSS, as theme/logo.svg) are read from beside it; one not there
        /// stays as installed. The texts/<lang>.yaml files beside it, when there are
        /// some, replace the texts and words of their languages (a language the profile
        /// lacks is an error).
        #[arg(long, value_name = "FILE")]
        look: Option<PathBuf>,
    },
    /// Remove the theme part; refused while a language has no Word template.
    Remove {
        /// Profile id.
        id: String,
    },
    /// Write the theme to a folder, to edit it: theme.yaml, the profile's theme/ files,
    /// and commented starters theme/custom.typ and theme/custom.css (theme API 1) when
    /// the profile has none, and texts/<lang>.yaml for each language (texts and words).
    /// `profile theme set <id> --look <folder>/theme.yaml` reads
    /// it back.
    Export {
        /// Profile id.
        id: String,
        /// Folder of the files. Default: the current folder.
        #[arg(short, long, value_name = "FOLDER")]
        output: Option<PathBuf>,
        /// Overwrite existing files.
        #[arg(long)]
        force: bool,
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
        Command::AppJob => {
            serve_app_job(&store)?;
            ExitCode::SUCCESS
        }
        Command::Convert(args) => {
            let request = args.request(&store)?;
            let mut output = formwork_ops::convert(&store, &request)?;
            formwork_ops::warn_unused_pdf_engine(&request, &mut output);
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
            let warnings = formwork_ops::check_file(&store, &file, diagrams::helper().as_deref())?;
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
        Command::Theme {
            command: ThemeCommand::List,
        } => {
            let themes = formwork_ops::list_themes();
            report(json, plain(themes), |themes| {
                themes
                    .iter()
                    .map(|theme| format!("{}\t{}\t{}\n", theme.id, theme.name, theme.purpose))
                    .collect()
            })
        }
        Command::Theme {
            command: ThemeCommand::Words { lang, profile },
        } => {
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
        Command::Profile { command } => match command {
            ProfileCommand::List {
                organization,
                kind,
                lang,
                part,
            } => {
                let filter = ProfileFilter {
                    organization,
                    kind,
                    lang,
                    part: part.map(Part::from),
                };
                let Output { value, warnings } = formwork_ops::list_profiles(&store, &filter)?;
                let listed = Output {
                    value: formwork_ops::profile_summaries(value),
                    warnings,
                };
                report(json, listed, |profiles| profiles.iter().map(row).collect())
            }
            ProfileCommand::Show {
                id,
                suggestions,
                layout_report,
            } => {
                let package = store.load(&id)?;
                let suggested = suggestions
                    .then(|| formwork_ops::package_suggestions(&package))
                    .transpose()?;
                let layouts = layout_report.then(|| layout_reports(&package));
                let shown = Shown {
                    profile: &package.family,
                    suggestions: suggested.as_ref(),
                    layouts: layouts.as_ref(),
                };
                report(json, plain(shown), shown_text)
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
            ProfileCommand::Set {
                id,
                name,
                organization,
                kind,
                output_name,
            } => {
                let edit = formwork_ops::ProfileInfoEdit {
                    name,
                    organization,
                    kind,
                    output_name,
                };
                let saved = formwork_ops::set_profile_info(&store, &id, &edit)?;
                report(json, summary(saved), row)
            }
            ProfileCommand::Typography { command } => {
                let (id, lang, unlink) = match command {
                    TypographyLinkCommand::Unlink { id, lang } => (id, lang, true),
                    TypographyLinkCommand::Link { id, lang } => (id, lang, false),
                };
                let saved =
                    formwork_ops::set_typography_link(&store, &id, lang.as_deref(), unlink)?;
                report(json, summary(saved), row)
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
                let variant = VariantArgs { id, lang };
                report(json, replaced, |replaced| {
                    yaml(&replaced.report) + &check_text(&replaced.check, &variant)
                })
            }
            ProfileCommand::Template {
                command:
                    TemplateCommand::Copy {
                        id,
                        from,
                        lang,
                        dry_run,
                    },
            } => {
                let copied =
                    formwork_ops::copy_template(&store, &id, &from, lang.as_deref(), dry_run)?;
                let variant = VariantArgs { id, lang };
                report(json, copied, |copied| {
                    yaml(&copied.report) + &check_text(&copied.check, &variant)
                })
            }
            ProfileCommand::Template {
                command:
                    TemplateCommand::Texts {
                        id,
                        lang,
                        apply: None,
                        ..
                    },
            } => {
                let texts = formwork_ops::template_texts(&store, &id, lang.as_deref())?;
                let list = TextList {
                    changed: None,
                    texts,
                };
                report(json, plain(list), |list| texts_yaml(&list.texts))
            }
            ProfileCommand::Template {
                command:
                    TemplateCommand::Texts {
                        id,
                        lang,
                        apply: Some(file),
                        dry_run,
                    },
            } => {
                let edits = text_edits(&file)?;
                let edited = formwork_ops::edit_template_texts(
                    &store,
                    &id,
                    lang.as_deref(),
                    &edits,
                    dry_run,
                )?;
                let list = TextList {
                    changed: Some(edited.value.changed),
                    texts: edited.value.texts,
                };
                let output = Output {
                    value: list,
                    warnings: edited.warnings,
                };
                report(json, output, |list| written_text(list, dry_run))
            }
            ProfileCommand::Template {
                command: TemplateCommand::Mark { id, lang, dry_run },
            } => {
                let marked = formwork_ops::mark_template(&store, &id, lang.as_deref(), dry_run)?;
                report(json, marked, |marked| mark_text(marked, dry_run))
            }
            ProfileCommand::Template {
                command:
                    TemplateCommand::Export {
                        id,
                        lang,
                        original,
                        output,
                        force,
                        ..
                    },
            } => {
                let version = match original {
                    true => formwork_ops::TemplateVersion::Original,
                    false => formwork_ops::TemplateVersion::Marked,
                };
                let written = formwork_ops::export_template_as(
                    &store,
                    &id,
                    lang.as_deref(),
                    version,
                    &output,
                    force,
                )?;
                report(json, written, |()| format!("{}\n", output.display()))
            }
            ProfileCommand::Template {
                command: TemplateCommand::Styles(variant),
            } => {
                let styles =
                    formwork_ops::template_styles(&store, &variant.id, variant.lang.as_deref())?;
                report(json, plain(styles), |styles| {
                    styles.iter().map(style_row).collect()
                })
            }
            ProfileCommand::Template {
                command: TemplateCommand::Check(variant),
            } => {
                let check =
                    formwork_ops::check_template(&store, &variant.id, variant.lang.as_deref())?;
                report(json, plain(check), |check| check_text(check, &variant))
            }
            ProfileCommand::Template {
                command: TemplateCommand::Accept(variant),
            } => {
                formwork_ops::accept_template(&store, &variant.id, variant.lang.as_deref())?;
                report(json, plain(()), |_| "the new template is kept\n".into())
            }
            ProfileCommand::Template {
                command: TemplateCommand::Restore(variant),
            } => {
                let restored =
                    formwork_ops::restore_template(&store, &variant.id, variant.lang.as_deref())?;
                report(json, restored, |_| "the previous template is back\n".into())
            }
            ProfileCommand::Template {
                command: TemplateCommand::Bake(args),
            } => bake::run(&store, args, json)?,
            ProfileCommand::New {
                from,
                theme,
                id,
                name,
                organization,
                kind,
                lang,
                force,
            } => {
                let stem = match (&from, &theme) {
                    (Some(from), _) => file_stem(from),
                    (None, theme) => theme.as_ref().map(ToString::to_string).unwrap_or_default(),
                };
                let id = id.unwrap_or_else(|| formwork_ops::slug(&stem));
                let name = formwork_ops::profile_name(&id, name, &stem);
                let info = FamilyInfo {
                    organization,
                    kind,
                    lang,
                };
                let created = match (from, theme) {
                    (Some(from), _) => {
                        formwork_ops::new_profile(&store, &from, &id, &name, &info, force)?
                    }
                    (None, Some(theme)) => {
                        let langs: Vec<String> = (info.lang.iter())
                            .flat_map(|langs| formwork_ops::split_langs(langs))
                            .collect();
                        let theme = formwork_ops::Theme::from_base(theme);
                        formwork_ops::new_theme_profile(
                            &store,
                            &id,
                            &name,
                            theme.into(),
                            &info,
                            &langs,
                            force,
                        )?
                    }
                    (None, None) => unreachable!("clap requires --from or --theme"),
                };
                report(json, created, |p| format!("{}\n", p.id))
            }
            ProfileCommand::Theme { command } => run_profile_theme(&store, command, json)?,
            ProfileCommand::Dir {
                set,
                reset,
                copy,
                move_profiles,
                on_conflict,
                conflicts,
            } => {
                let mode = match (copy, move_profiles) {
                    (true, _) => FolderMode::Copy,
                    (_, true) => FolderMode::Move,
                    _ => FolderMode::UseAsIs,
                };
                let changing = set.is_some() || reset;
                let choosing = on_conflict.is_some() || !conflicts.is_empty();
                if (mode != FolderMode::UseAsIs || choosing) && !changing {
                    return Err(Error::Profile(
                        "--copy, --move and the conflict choices need --set or --reset".into(),
                    ));
                }
                if choosing && mode == FolderMode::UseAsIs {
                    return Err(Error::Profile(
                        "the conflict choices need --copy or --move".into(),
                    ));
                }
                if changing {
                    let all = on_conflict.map_or(OnConflict::Ask, OnConflict::from);
                    let choices = conflicts
                        .into_iter()
                        .map(|(id, choice)| (id, choice.into()))
                        .collect();
                    let changed = formwork_ops::change_profiles_dir(
                        &formwork_ops::formwork_home(),
                        &store,
                        set.as_deref(),
                        mode,
                        &choices,
                        all,
                    )?;
                    if let formwork_ops::FolderChange::Conflicts { ids } = changed.value {
                        return Err(Error::Profile(format!(
                            "both folders hold {}: nothing was changed; choose each with --conflict ID=replace (the current profile wins) or ID=keep (the new folder's stays), or all with --on-conflict",
                            ids.join(", ")
                        )));
                    }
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
                formwork_ops::prune_stale_previews(&store, &formwork_ops::formwork_home())?;
                report(json, plain(removed), |ids| {
                    ids.iter().map(|id| format!("{id}\n")).collect()
                })
            }
            ProfileCommand::Import {
                file,
                force,
                keep_both,
                skip_existing,
                dry_run: true,
            } => {
                let choice = import_choice(force, keep_both, skip_existing);
                let planned = import_planned(&store, &file, choice)?;
                report(json, planned, |planned| {
                    planned.iter().map(planned_row).collect()
                })
            }
            ProfileCommand::Import {
                file,
                force,
                keep_both,
                skip_existing,
                dry_run: false,
            } => {
                let imported = import(&store, &file, force, keep_both, skip_existing)?;
                // A custom theme can change what a document shows: say which profiles have one.
                report(json, imported, |imported| {
                    imported
                        .iter()
                        .filter_map(|i| Some((i.installed_as.as_ref()?, i.custom_theme)))
                        .map(|(id, custom)| match custom {
                            true => format!("{id}\tcustom-theme\n"),
                            false => format!("{id}\n"),
                        })
                        .collect()
                })
            }
            ProfileCommand::Preview {
                id,
                lang,
                pdf_engine,
                part,
                output,
                force,
            } => {
                if part == Some(PartArg::Theme) {
                    let home = formwork_ops::formwork_home();
                    let helper = diagrams::helper();
                    let mut rendered = formwork_ops::render_theme_preview(
                        &store,
                        &home,
                        &id,
                        lang.as_deref(),
                        helper.as_deref(),
                    )?;
                    if let Some(folder) = output {
                        rendered.value.files = formwork_ops::export_theme_previews(
                            &rendered.value,
                            &id,
                            &folder,
                            force,
                        )?;
                    }
                    return Ok(report(json, rendered, |preview| {
                        preview
                            .files
                            .iter()
                            .map(|file| format!("{}\n", file.display()))
                            .collect()
                    }));
                }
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
                    rendered.value.files =
                        formwork_ops::export_previews(&rendered.value, &id, &folder, force)?;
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
            no_template: true,
            ..
        } => formwork_ops::add_theme_variant(store, &id, &lang, copy.as_deref())?,
        VariantCommand::Add {
            id,
            lang,
            copy,
            template,
            ..
        } => {
            let added =
                formwork_ops::add_variant(store, &id, &lang, copy.as_deref(), template.as_deref())?;
            Output {
                value: added.value.family,
                warnings: added.warnings,
            }
        }
        VariantCommand::Remove { id, lang } => formwork_ops::remove_variant(store, &id, &lang)?,
        VariantCommand::Default { id, lang } => formwork_ops::set_default_lang(store, &id, &lang)?,
    };
    Ok(report(json, summary(saved), row))
}

/// Runs a `profile theme` command: `set` and `remove` print the saved profile as `profile
/// list` does, `export` the files written.
fn run_profile_theme(
    store: &ProfileStore,
    command: ProfileThemeCommand,
    json: bool,
) -> Result<ExitCode, Error> {
    let saved = match command {
        ProfileThemeCommand::Set { id, base, look } => {
            let look = look.as_deref().map(formwork_ops::read_theme).transpose()?;
            formwork_ops::set_theme(store, &id, base, look)?
        }
        ProfileThemeCommand::Remove { id } => formwork_ops::remove_theme(store, &id)?,
        ProfileThemeCommand::Export { id, output, force } => {
            let folder = output.unwrap_or_else(|| PathBuf::from("."));
            let files = formwork_ops::export_theme(store, &id, &folder, force)?;
            return Ok(report(json, plain(files), |files| {
                files
                    .iter()
                    .map(|file| format!("{}\n", file.display()))
                    .collect()
            }));
        }
    };
    Ok(report(json, summary(saved), row))
}

/// A saved family with what it can produce, as `profile list` prints it.
fn summary(saved: Output<ProfileFamily>) -> Output<ProfileSummary> {
    Output {
        value: formwork_ops::profile_summaries(vec![saved.value])
            .pop()
            .expect("one family"),
        warnings: saved.warnings,
    }
}

/// What the `profile import` flags choose for each installed profile of the file.
fn import_choice(force: bool, keep_both: bool, skip_existing: bool) -> Option<ImportChoice> {
    match (force, keep_both, skip_existing) {
        (true, _, _) => Some(ImportChoice::Replace),
        (_, true, _) => Some(ImportChoice::KeepBoth),
        (_, _, true) => Some(ImportChoice::Skip),
        _ => None,
    }
}

/// `profile import --dry-run`: what the import would do with the same flags, nothing
/// written. Without a flag an installed profile is a conflict, as the real import stops.
fn import_planned(
    store: &ProfileStore,
    file: &Path,
    choice: Option<ImportChoice>,
) -> Result<Output<Vec<ImportedProfile>>, Error> {
    let choices = match choice {
        Some(choice) => formwork_ops::read_bundle(store, file)?
            .value
            .into_iter()
            .filter(|entry| entry.status == BundleStatus::Installed)
            .map(|entry| (entry.id, choice))
            .collect(),
        None => BTreeMap::new(),
    };
    formwork_ops::plan_import(store, file, &choices)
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
    let choice = import_choice(force, keep_both, skip_existing);
    let installed: Vec<String> = formwork_ops::read_bundle(store, file)?
        .value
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

/// A profile as `profile show` prints it, with the suggested fields and the layout report
/// of each variant when they are asked for.
#[derive(Serialize)]
struct Shown<'a, S> {
    #[serde(flatten)]
    profile: &'a ProfileFamily,
    #[serde(skip_serializing_if = "Option::is_none")]
    suggestions: Option<&'a S>,
    #[serde(flatten)]
    layouts: Option<&'a LayoutReports>,
}

/// The layout report of each variant of a profile (`profile show --layout-report`, MCP
/// `get_profile`). A variant whose template cannot be prepared has no report but an
/// error, so that the profile can still be read and repaired.
#[derive(Serialize)]
pub(crate) struct LayoutReports {
    /// The report of each variant, by language in the variant order; `null` for a variant
    /// with an error.
    pub(crate) layout_report: IndexMap<String, Option<LayoutReport>>,
    /// Why a variant has no report, by language.
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub(crate) layout_errors: IndexMap<String, String>,
}

/// The [`LayoutReports`] of the variants of `package`.
pub(crate) fn layout_reports(package: &FamilyPackage) -> LayoutReports {
    let mut reports = LayoutReports {
        layout_report: IndexMap::new(),
        layout_errors: IndexMap::new(),
    };
    for lang in package.family.variants.keys() {
        let report = match formwork_ops::variant_layout(package, Some(lang)) {
            Ok(report) => Some(report),
            Err(error) => {
                reports
                    .layout_errors
                    .insert(lang.clone(), error.to_string());
                None
            }
        };
        reports.layout_report.insert(lang.clone(), report);
    }
    reports
}

impl ConvertArgs {
    /// The ops request. A `--set` key given more than once must name a field with several
    /// values (TPL-41).
    fn request(self, store: &ProfileStore) -> Result<ConvertRequest, Error> {
        let mut request = ConvertRequest {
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
                    To::Html => Format::Html,
                })
                .collect(),
            profile: self.profile,
            theme: self.theme,
            lang: self.lang,
            pdf_engine: self.pdf_engine.map(PdfEngine::from),
            values: IndexMap::new(),
            allow_missing: self.allow_missing,
            on_existing: match self.on_existing {
                None | Some(Existing::Fail) => OnExisting::Fail,
                Some(Existing::Replace) => OnExisting::Replace,
                Some(Existing::KeepBoth) => OnExisting::KeepBoth,
            },
            force: self.force,
            write_back: self.write_back,
            skip_typography: self.typography == Switch::Off,
            skip_layout: self.layout == Switch::Off,
            math: self.math.map(|math| math == Switch::On),
            mermaid: self.mermaid.map(|mermaid| mermaid == Switch::On),
            diagram_cli: diagrams::helper(),
            cancel: Default::default(),
        };
        set_values(store, &mut request, self.values)?;
        Ok(request)
    }
}

/// The keys of the fields that take several values when `request` converts, as the form
/// lists them (never on a key holding one value, such as `date`). Looked up only when a
/// key of `pairs` is given more than once; a built-in theme and a Word file have none.
fn several_values(
    store: &ProfileStore,
    request: &ConvertRequest,
    pairs: &[(String, String)],
) -> Result<Vec<String>, Error> {
    let keys: Vec<&str> = pairs.iter().map(|(key, _)| key.as_str()).collect();
    let repeated = (1..keys.len()).any(|i| keys[..i].contains(&keys[i]));
    if !repeated
        || request.theme.is_some()
        || formwork_ops::format_of(&request.input)? != Format::Md
        || formwork_ops::document_choice(&request.input)?
            .theme
            .is_some()
    {
        return Ok(Vec::new());
    }
    let form = formwork_ops::form(
        store,
        &request.input,
        request.profile.as_deref(),
        request.lang.as_deref(),
    )?;
    Ok(form
        .fields
        .into_iter()
        .filter(|field| field.multiple)
        .map(|field| field.key)
        .collect())
}

/// Sets the explicit values of `request` from `pairs`, as [`explicit_values`] gathers
/// them: a key given more than once must name a field with several values (TPL-41).
fn set_values(
    store: &ProfileStore,
    request: &mut ConvertRequest,
    pairs: Vec<(String, String)>,
) -> Result<(), Error> {
    let several = several_values(store, request, &pairs)?;
    request.values = explicit_values(pairs, &several)?;
    Ok(())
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

/// The hidden subcommand that runs the app's conversions and preview renders, so that the
/// long-lived app process never loads the conversion engines (V4.13 point 6). The app
/// (`app/src-tauri/src/commands.rs`) names the same command, protocol and version.
///
/// The protocol: one [`AppJobRequest`] on stdin, of at most [`MAX_APP_JOB_BYTES`]; on
/// stdout an [`AppJobHeader`] line, which says why the helper read no job if so, then one
/// [`AppJobAnswer`] line. The Formwork folder is the `FORMWORK_HOME` the app sets, so the
/// profiles, the previews and the font watch are the app's.
const APP_JOB_COMMAND: &str = "app-job";

/// The version of the [`APP_JOB_COMMAND`] protocol.
const APP_JOB_PROTOCOL: u32 = 1;

/// The most the [`APP_JOB_COMMAND`] helper reads: a request is a few kilobytes.
const MAX_APP_JOB_BYTES: u64 = 16 * 1024 * 1024;

/// What the app writes on the helper's stdin.
#[derive(serde::Deserialize)]
struct AppJobRequest {
    protocol: u32,
    version: String,
    job: AppJob,
}

/// The work of one [`AppJobRequest`]: what the app's `convert` and `render_preview` commands
/// ran in process before.
#[derive(serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum AppJob {
    /// `formwork_ops::convert` of `request`, whose Mermaid diagrams, theme PDF and web
    /// page fonts go to the helpers of the CLI `diagram_cli`, the app's: this executable
    /// in the app.
    Convert {
        request: Box<ConvertRequest>,
        diagram_cli: Option<PathBuf>,
    },
    /// `formwork_ops::render_preview` of the variant `lang` of the profile `id`.
    RenderPreview {
        id: String,
        lang: String,
        engine: Option<PdfEngine>,
    },
}

/// The first line the helper writes: who answers, and why it read no job if so.
#[derive(Serialize)]
struct AppJobHeader {
    protocol: u32,
    version: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

/// The second line: the job's result with its warnings, or its error as kind, subject and
/// catalog text, which the app shows as it showed the error of `formwork_ops`.
#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum AppJobAnswer<T> {
    Done(Output<T>),
    Failed {
        kind: AppJobFailure,
        /// The existing output file (`output_exists`) or profile id (`profile_exists`).
        subject: Option<String>,
        text: message::Text,
    },
}

/// The failures the app's window handles itself, as the app's `ErrorKind` names them.
#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum AppJobFailure {
    OutputExists,
    ProfileExists,
    Cancelled,
    Other,
}

impl<T> From<Result<Output<T>, Error>> for AppJobAnswer<T> {
    fn from(result: Result<Output<T>, Error>) -> Self {
        let error = match result {
            Ok(output) => return Self::Done(output),
            Err(error) => error,
        };
        let (kind, subject) = match &error {
            Error::OutputExists(path) => (
                AppJobFailure::OutputExists,
                Some(path.display().to_string()),
            ),
            Error::ProfileExists(id) => (AppJobFailure::ProfileExists, Some(id.clone())),
            _ if formwork_ops::Cancel::caused(&error) => (AppJobFailure::Cancelled, None),
            _ => (AppJobFailure::Other, None),
        };
        Self::Failed {
            kind,
            subject,
            text: error.text(),
        }
    }
}

/// Answers the app's job on stdin with the profiles of `store`. Only an I/O failure is an
/// error: a request the helper cannot read still gets a header that says why.
fn serve_app_job(store: &ProfileStore) -> std::io::Result<()> {
    use std::io::Read;

    const VERSION: &str = env!("CARGO_PKG_VERSION");
    let mut input = Vec::new();
    std::io::stdin()
        .lock()
        .take(MAX_APP_JOB_BYTES + 1)
        .read_to_end(&mut input)?;
    let job = if input.len() as u64 > MAX_APP_JOB_BYTES {
        Err(format!("the request is over {MAX_APP_JOB_BYTES} bytes"))
    } else {
        serde_json::from_slice::<AppJobRequest>(&input)
            .map_err(|e| format!("unreadable request: {e}"))
            .and_then(|request| {
                if request.protocol == APP_JOB_PROTOCOL && request.version == VERSION {
                    Ok(request.job)
                } else {
                    Err(format!(
                        "Formwork {} (protocol {}) asked, this helper is {VERSION} (protocol {APP_JOB_PROTOCOL})",
                        request.version, request.protocol
                    ))
                }
            })
    };
    let mut stdout = std::io::stdout().lock();
    let header = AppJobHeader {
        protocol: APP_JOB_PROTOCOL,
        version: VERSION,
        error: job.as_ref().err().cloned(),
    };
    json_line(&mut stdout, &header)?;
    match job {
        Err(_) => Ok(()),
        Ok(AppJob::Convert {
            mut request,
            diagram_cli,
        }) => {
            request.diagram_cli = diagram_cli;
            let converted = formwork_ops::convert(store, &request);
            json_line(&mut stdout, &AppJobAnswer::from(converted))
        }
        Ok(AppJob::RenderPreview { id, lang, engine }) => {
            let home = formwork_ops::formwork_home();
            let rendered = formwork_ops::render_preview(store, &home, &id, Some(&lang), engine);
            json_line(&mut stdout, &AppJobAnswer::from(rendered))
        }
    }
}

/// Writes `value` as one JSON line and sends it at once.
fn json_line(output: &mut impl std::io::Write, value: &impl Serialize) -> std::io::Result<()> {
    serde_json::to_writer(&mut *output, value)?;
    output.write_all(b"\n")?;
    output.flush()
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
    let html = converted
        .html
        .iter()
        .filter(|html| **html != converted.output);
    std::iter::once(&converted.output)
        .chain(pdf)
        .chain(html)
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

/// `profile show`: the family as YAML, then the layout report of each variant asked for,
/// as comments, so the output stays a profile.yaml that `profile save` takes.
fn shown_text<S: Serialize>(shown: &Shown<S>) -> String {
    let mut text = yaml(&Shown {
        profile: shown.profile,
        suggestions: shown.suggestions,
        layouts: None,
    });
    let Some(layouts) = shown.layouts else {
        return text;
    };
    for (lang, report) in &layouts.layout_report {
        match report {
            Some(report) => text.push_str(&layout_text(report, Some(lang))),
            None => text.push_str(&format!(
                "\n# Layout of the {lang} variant: {}\n",
                layouts.layout_errors[lang.as_str()]
            )),
        }
    }
    text
}

/// A layout report as YAML comments, one line per rule of the `layout` record, named by
/// its key, and one for `page_numbers`: what the template already does, and where it says
/// so. The paragraphs outside the body that a heading rule reaches too come last (LAY-02).
fn layout_text(report: &LayoutReport, lang: Option<&str>) -> String {
    let whose = lang.map_or_else(String::new, |lang| format!(" of the {lang} variant"));
    let mut lines = vec![
        String::new(),
        format!("# Layout: what the template{whose} already does (unset: it does not say)"),
    ];
    let mut line = |key: &str, text: String| lines.push(format!("#   {key}: {text}"));
    // The sample tables never reach the tables Formwork writes.
    let table = |rule: &RuleReport, on: &str, off: &str| match rule.state {
        TemplateState::Unset => rule_text(rule, on, off),
        _ => format!("{}, a hint only", rule_text(rule, on, off)),
    };
    line(
        "tables.width",
        table(&report.table_width, "content", "page"),
    );
    line("tables.split_rows", table(&report.split_rows, "on", "off"));
    line(
        "tables.align_numbers",
        "never: only the Markdown aligns the columns of the tables Formwork writes (LAY-20)"
            .to_owned(),
    );
    let levels: Vec<String> = (1..)
        .zip(&report.page_break_before)
        .filter(|(_, rule)| rule.state != TemplateState::Unset)
        .map(|(level, rule)| format!("level {level} {}", rule_text(rule, "on", "off")))
        .collect();
    let breaks = match levels.len() {
        0 => "unset".to_owned(),
        n if n == report.page_break_before.len() => levels.join("; "),
        _ => format!("{}; other levels unset", levels.join("; ")),
    };
    line("headings.page_break_before", breaks);
    line(
        "headings.page_break_after",
        "never: no style can break after a paragraph (LAY-12)".to_owned(),
    );
    line(
        "headings.keep_with_next",
        rule_text(&report.keep_with_next, "on", "off"),
    );
    line(
        "lists.keep_with_intro",
        "never: no style can tell the paragraph that introduces a list (LAY-21)".to_owned(),
    );
    line(
        "widow_control",
        rule_text(&report.widow_control, "on", "off"),
    );
    let toc = report
        .toc_levels
        .map_or_else(|| "no TOC in the template".to_owned(), |n| n.to_string());
    line("toc_levels", toc);
    line(
        "options.page_break_after_toc",
        rule_text(&report.page_break_after_toc, "on", "off"),
    );
    let numbers = report.page_numbers.as_ref().map_or_else(
        || "none on the body's pages".to_owned(),
        |number| {
            let word = |value: serde_json::Value| value.as_str().unwrap_or_default().to_owned();
            let text = format!(
                "{} in the {}, {}: {:?}",
                word(serde_json::json!(number.format)),
                word(serde_json::json!(number.part)),
                word(serde_json::json!(number.position)),
                number.text
            );
            if number.alone {
                text
            } else {
                format!("{text}; it shares its line, so Formwork never changes it")
            }
        },
    );
    line("page_numbers", numbers);
    line(
        "images.caption_style",
        if report.caption_style {
            "the template has the caption style".to_owned()
        } else {
            "no caption style in the template: Formwork adds its own (LAY-19)".to_owned()
        },
    );
    for outside in &report.outside_body {
        lines.push(format!(
            "#   outside the body, a level {} heading rule also reaches {:?} (style {:?})",
            outside.level, outside.text, outside.style
        ));
    }
    lines.push(String::new());
    lines.join("\n")
}

/// One rule of a layout report: its state, named `on` and `off` as the rule reads, and
/// where the template sets it.
fn rule_text(rule: &RuleReport, on: &str, off: &str) -> String {
    let state = match rule.state {
        TemplateState::Unset => return "unset".into(),
        TemplateState::On => on,
        TemplateState::Off => off,
        TemplateState::Mixed => "mixed",
    };
    let sources: Vec<String> = rule
        .sources
        .iter()
        .map(|source| match source {
            RuleSource::Style { name } => format!("style {name:?}"),
            RuleSource::DocDefaults => "document defaults".into(),
            RuleSource::TocField => "TOC field".into(),
            RuleSource::PageBreak => "page break".into(),
        })
        .collect();
    match sources.as_slice() {
        [] => state.to_owned(),
        _ => format!("{state} ({})", sources.join(", ")),
    }
}

/// A profile, or a profile family, as YAML.
fn yaml(profile: &impl Serialize) -> String {
    serde_saphyr::to_string(profile).expect("profiles serialize to YAML")
}

/// The fixed texts of a template, and with `--apply` the ids written.
#[derive(Serialize)]
struct TextList {
    #[serde(skip_serializing_if = "Option::is_none")]
    changed: Option<Vec<String>>,
    texts: Vec<formwork_ops::TemplateText>,
}

/// The fixed texts as YAML that `--apply` reads back: one `<id>: <text>` per line, under
/// a comment per part, each after a comment with its original when it differs.
fn texts_yaml(texts: &[formwork_ops::TemplateText]) -> String {
    let mut text = String::new();
    let mut part = None;
    for fixed in texts {
        let heading = part_heading(fixed);
        if part.as_ref() != Some(&heading) {
            text += &format!("# {heading}\n");
            part = Some(heading);
        }
        if let Some(original) = fixed.original.as_ref().filter(|o| **o != fixed.text) {
            text += &format!("# original: {original}\n");
        }
        text += &yaml(&IndexMap::from([(&fixed.id, &fixed.text)]));
    }
    text
}

/// The comment over the texts of `fixed`'s part: `Cover`, `Header 1`…
fn part_heading(fixed: &formwork_ops::TemplateText) -> String {
    let number = || {
        fixed
            .id
            .split(':')
            .next()
            .unwrap_or_default()
            .trim_start_matches(char::is_alphabetic)
            .to_owned()
    };
    match fixed.part {
        formwork_ops::TextPart::Cover => "Cover".into(),
        formwork_ops::TextPart::Toc => "Table of contents".into(),
        formwork_ops::TextPart::VersionTable => "Version table".into(),
        formwork_ops::TextPart::Header => format!("Header {}", number()),
        formwork_ops::TextPart::Footer => format!("Footer {}", number()),
    }
}

/// The text edits of a YAML map of text ids to texts.
fn text_edits(file: &Path) -> Result<Vec<formwork_ops::TextEdit>, Error> {
    let yaml = std::fs::read_to_string(file)?;
    let texts: IndexMap<String, String> = serde_saphyr::from_str(&yaml)
        .map_err(|e| Error::Profile(format!("{}: {e}", file.display())))?;
    let edits = texts.into_iter();
    Ok(edits
        .map(|(id, text)| formwork_ops::TextEdit { id, text })
        .collect())
}

/// The ids of the texts an `--apply` wrote, or would write with `dry_run`.
fn written_text(list: &TextList, dry_run: bool) -> String {
    let changed = list.changed.as_deref().unwrap_or_default();
    match (changed.is_empty(), dry_run) {
        (true, _) => "no text changed\n".into(),
        (false, false) => format!("written: {}\n", changed.join(", ")),
        (false, true) => format!("would write: {}\n", changed.join(", ")),
    }
}

/// What marking a variant did, or would do with `dry_run`.
fn mark_text(marked: &formwork_ops::MarkReport, dry_run: bool) -> String {
    let mut text = match (marked.changed, dry_run) {
        (false, _) => "the template is marked already\n".to_owned(),
        (true, false) => format!("marked: {}\n", marked.marked.join(", ")),
        (true, true) => format!("would mark: {}\n", marked.marked.join(", ")),
    };
    if marked.original_stored {
        text += "the template as it was is kept as the variant's original\n";
    }
    text += match marked.previews {
        formwork_ops::PreviewsAfterMark::None => "",
        formwork_ops::PreviewsAfterMark::Kept => "the previews stay current: marks are invisible\n",
        formwork_ops::PreviewsAfterMark::Stale => "the previews were out of date already\n",
    };
    text
}

/// What checking a template found, one problem per line with its fix, then, while the
/// previous template is kept, how to keep the new one or go back (TPL-23).
fn check_text(check: &formwork_ops::TemplateCheck, variant: &VariantArgs) -> String {
    let mut text = String::from("check:\n");
    for field in &check.matched {
        let old = field.moved_from.as_ref().unwrap_or(&field.target);
        text += &format!(
            "  TPL-22: field {} now writes at {}, not {old}\n",
            field.key, field.target
        );
    }
    for problem in &check.problems {
        let fix = match &problem.fix {
            Some(formwork_ops::CheckFix::Field { key }) => {
                format!(" (fix: place field {key} again with `profile save`)")
            }
            Some(formwork_ops::CheckFix::BodyStart) => {
                " (fix: change body.start with `profile save`)".into()
            }
            // The app repairs a broken SharePoint part; the CLI only lists it.
            Some(formwork_ops::CheckFix::RepairProperties) | None => String::new(),
        };
        text += &format!(
            "  {}: {}{fix}\n",
            problem.warning.id, problem.warning.message
        );
    }
    if check.problems.is_empty() {
        text += "  no problem found\n";
    }
    if check.pending {
        let lang = variant
            .lang
            .as_ref()
            .map(|lang| format!(" --lang {lang}"))
            .unwrap_or_default();
        let id = &variant.id;
        text += &format!(
            "The previous template is kept.\n  Keep the new one: formwork profile template accept {id}{lang}\n  Go back: formwork profile template restore {id}{lang}\n"
        );
    }
    text
}

/// One line of `profile list`: id, name, organization, kind, languages and parts (`word`,
/// `theme` or `word+theme`), tab separated, with `-` for a missing organization or kind.
fn row(profile: &ProfileSummary) -> String {
    let family = &profile.family;
    let or_dash = |text: &Option<String>| text.clone().unwrap_or_else(|| "-".into());
    let languages: Vec<&str> = family.variants.keys().map(String::as_str).collect();
    format!(
        "{}\t{}\t{}\t{}\t{}\t{}\n",
        family.id,
        family.name,
        or_dash(&family.organization),
        or_dash(&family.kind),
        languages.join(","),
        profile.parts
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

/// One line of `profile import --dry-run`: id, outcome, the id it would be installed as
/// (`-` when it is not imported) and `custom-theme` when its theme has custom files.
fn planned_row(planned: &ImportedProfile) -> String {
    format!(
        "{}\t{}\t{}\t{}\n",
        planned.id,
        snake_case(&planned.outcome),
        planned.installed_as.as_deref().unwrap_or("-"),
        if planned.custom_theme {
            "custom-theme"
        } else {
            "-"
        }
    )
}

/// One line of `profile template styles`: id, name, kind and `built-in` or `custom`, tab
/// separated.
fn style_row(style: &TemplateStyle) -> String {
    format!(
        "{}\t{}\t{}\t{}\n",
        style.id,
        style.name,
        snake_case(&style.kind),
        if style.built_in { "built-in" } else { "custom" }
    )
}

/// The name of a unit enum value as it serializes (`kept_both`).
fn snake_case(value: &impl Serialize) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn file_stem(path: &Path) -> String {
    path.file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned())
}

/// The `--set` values by key, in order. A key of `several` given more than once holds one
/// value per line, as a field with several values takes them; any other key given more
/// than once is refused, as a key holding one value refuses several (TPL-41).
fn explicit_values(
    pairs: Vec<(String, String)>,
    several: &[String],
) -> Result<IndexMap<String, String>, Error> {
    let mut values: IndexMap<String, String> = IndexMap::new();
    for (key, value) in pairs {
        match values.get_mut(&key) {
            Some(lines) if several.contains(&key) => {
                lines.push('\n');
                lines.push_str(&value);
            }
            Some(_) => return Err(Error::Usage(message::usage_single_value(&key))),
            None => {
                values.insert(key, value);
            }
        }
    }
    Ok(values)
}

/// Parses `--set key=value`.
fn key_value(arg: &str) -> Result<(String, String), String> {
    arg.split_once('=')
        .filter(|(key, _)| !key.trim().is_empty())
        .map(|(key, value)| (key.trim().to_string(), value.to_string()))
        .ok_or_else(|| format!("expected KEY=VALUE, got {arg:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(state: TemplateState, sources: Vec<RuleSource>) -> RuleReport {
        RuleReport { state, sources }
    }

    #[test]
    fn tpl_41_a_repeated_set_gives_one_value_per_line_only_for_several_values() {
        let pair = |key: &str, value: &str| (key.to_owned(), value.to_owned());
        let several = ["related".to_owned()];
        let values = explicit_values(
            vec![
                pair("related", "Plan"),
                pair("title", "Spec"),
                pair("related", "Budget"),
            ],
            &several,
        )
        .unwrap();
        assert_eq!(values["related"], "Plan\nBudget");
        assert_eq!(values["title"], "Spec");
        // A key holding one value given twice is refused, not joined or replaced.
        let refused = explicit_values(vec![pair("date", "A"), pair("date", "B")], &several);
        let error = refused.unwrap_err();
        assert!(matches!(error, Error::Usage(_)), "{error}");
        assert_eq!(error.text().arg("key"), Some("date"));
    }

    #[test]
    fn the_layout_text_names_each_state_and_source() {
        let mut report = LayoutReport {
            table_width: rule(
                TemplateState::Off,
                vec![RuleSource::Style {
                    name: "Table Grid".into(),
                }],
            ),
            widow_control: rule(TemplateState::Mixed, vec![RuleSource::DocDefaults]),
            page_break_after_toc: rule(TemplateState::On, vec![RuleSource::PageBreak]),
            toc_levels: Some(2),
            ..LayoutReport::default()
        };
        report.page_break_before = std::array::from_fn(|_| rule(TemplateState::Off, Vec::new()));
        let text = layout_text(&report, Some("fr"));
        for line in [
            "\n# Layout: what the template of the fr variant already does",
            "\n#   tables.width: page (style \"Table Grid\"), a hint only\n",
            "\n#   tables.split_rows: unset\n",
            "\n#   tables.align_numbers: never: only the Markdown aligns the columns of the \
             tables Formwork writes (LAY-20)\n",
            "\n#   lists.keep_with_intro: never: no style can tell the paragraph that \
             introduces a list (LAY-21)\n",
            "\n#   headings.page_break_before: level 1 off; level 2 off; level 3 off; \
             level 4 off; level 5 off; level 6 off\n",
            "\n#   headings.page_break_after: never: no style can break after a paragraph \
             (LAY-12)\n",
            "\n#   widow_control: mixed (document defaults)\n",
            "\n#   toc_levels: 2\n",
            "\n#   options.page_break_after_toc: on (page break)\n",
            "\n#   page_numbers: none on the body's pages\n",
            "\n#   images.caption_style: no caption style in the template: Formwork adds its own (LAY-19)\n",
        ] {
            assert!(text.contains(line), "{line}\n{text}");
        }
        assert!(
            text.lines()
                .skip(1)
                .all(|line| line.starts_with('#') || line.is_empty())
        );
    }

    #[test]
    fn the_layout_text_names_the_page_numbers_and_a_shared_line() {
        let mut report = LayoutReport {
            page_numbers: Some(formwork_core::layout::TemplatePageNumber {
                part: formwork_core::layout::PageNumberPart::Footer,
                format: formwork_core::layout::TemplatePageFormat::OfTotal,
                position: formwork_core::layout::PageNumberPosition::Right,
                text: "3 / 12".into(),
                alone: true,
            }),
            ..LayoutReport::default()
        };
        let line = "\n#   page_numbers: of_total in the footer, right: \"3 / 12\"\n";
        assert!(layout_text(&report, None).contains(line));
        report.page_numbers.as_mut().unwrap().alone = false;
        assert!(
            layout_text(&report, None)
                .contains("; it shares its line, so Formwork never changes it\n")
        );
    }
}
