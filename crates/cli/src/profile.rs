//! `formwork profile`: its subcommands, except those on a template (`template.rs`), on bundles
//! (`bundles.rs`) and on the profile folder (`profile_folder.rs`).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{ArgGroup, Args, Subcommand, ValueEnum};
use formwork_ops::{
    Cancel, Error, FamilyInfo, Output, Part, PdfEngine, ProfileFamily, ProfileFilter, ProfilePlace,
    ProfileStore, ProfileSummary, ThemeId,
};
use serde::Serialize;

use crate::bundles::{ExportArgs, ImportArgs, export_profiles, run_import};
use crate::convert::{Engine, theme_id};
use crate::diagrams;
use crate::layout_report::{LayoutReports, layout_reports, layout_text};
use crate::output::{plain, report, yaml};
use crate::profile_folder::{DirArgs, run_dir};
use crate::template::{TemplateCommand, run_template};

/// `--part` values.
#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum PartArg {
    Word,
    Theme,
}

impl From<PartArg> for Part {
    fn from(part: PartArg) -> Part {
        match part {
            PartArg::Word => Part::Word,
            PartArg::Theme => Part::Theme,
        }
    }
}

#[derive(Subcommand)]
pub(crate) enum ProfileCommand {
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
    New(NewProfileArgs),
    /// Print the profile folder in use, or change it.
    Dir(DirArgs),
    /// Install the profiles of a .formwork-profile or .formwork-profiles file. An installed
    /// profile with the same id stops the import, unless a flag says what to do.
    Import(ImportArgs),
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
    Preview(PreviewArgs),
    /// Write installed profiles to a file: one profile to a .formwork-profile package,
    /// several to a .formwork-profiles bundle.
    Export(ExportArgs),
}

/// What `profile new` creates.
#[derive(Args)]
#[command(group(ArgGroup::new("source").required(true).args(["from", "theme"])))]
pub(crate) struct NewProfileArgs {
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
}

/// The preview `profile preview` renders.
#[derive(Args)]
pub(crate) struct PreviewArgs {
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
}

#[derive(Subcommand)]
pub(crate) enum VariantCommand {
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
pub(crate) enum TypographyLinkCommand {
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
pub(crate) enum ProfileThemeCommand {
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

/// Runs a `profile` command.
pub(crate) fn run_profile(
    store: &ProfileStore,
    command: ProfileCommand,
    json: bool,
) -> Result<ExitCode, Error> {
    let code = match command {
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
            let Output { value, warnings } = formwork_ops::list_profiles(store, &filter)?;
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
            let places = formwork_ops::profile_places(store, &id, lang.as_deref())?;
            report(json, plain(places), |places| {
                places.iter().map(place_row).collect()
            })
        }
        ProfileCommand::Save { id, mapping, lang } => {
            let mapping = formwork_ops::read_mapping(&mapping)?;
            let saved = formwork_ops::save_mapping(store, &id, mapping, lang.as_deref())?;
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
            let saved = formwork_ops::set_profile_info(store, &id, &edit)?;
            report(json, summary(saved), row)
        }
        ProfileCommand::Typography { command } => {
            let (id, lang, unlink) = match command {
                TypographyLinkCommand::Unlink { id, lang } => (id, lang, true),
                TypographyLinkCommand::Link { id, lang } => (id, lang, false),
            };
            let saved = formwork_ops::set_typography_link(store, &id, lang.as_deref(), unlink)?;
            report(json, summary(saved), row)
        }
        ProfileCommand::Variant { command } => run_variant(store, command, json)?,
        ProfileCommand::Template { command } => run_template(store, command, json)?,
        ProfileCommand::New(args) => new_profile(store, args, json)?,
        ProfileCommand::Theme { command } => run_profile_theme(store, command, json)?,
        ProfileCommand::Dir(args) => run_dir(store, args, json)?,
        ProfileCommand::Remove { id, all, .. } => {
            let removed = match id {
                Some(id) if !all => {
                    formwork_ops::remove_profile(store, &id)?;
                    vec![id]
                }
                _ => formwork_ops::remove_all_profiles(store)?,
            };
            formwork_ops::prune_stale_previews(store, &formwork_ops::formwork_home())?;
            report(json, plain(removed), |ids| {
                ids.iter().map(|id| format!("{id}\n")).collect()
            })
        }
        ProfileCommand::Import(args) => run_import(store, args, json)?,
        ProfileCommand::Preview(args) => run_preview(store, args, json)?,
        ProfileCommand::Export(args) => export_profiles(store, args, json)?,
    };
    Ok(code)
}

/// `profile new`: creates the profile from the template or the theme and prints its id.
fn new_profile(store: &ProfileStore, args: NewProfileArgs, json: bool) -> Result<ExitCode, Error> {
    let NewProfileArgs {
        from,
        theme,
        id,
        name,
        organization,
        kind,
        lang,
        force,
    } = args;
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
        (Some(from), _) => formwork_ops::new_profile(store, &from, &id, &name, &info, force)?,
        (None, Some(theme)) => {
            let langs: Vec<String> = (info.lang.iter())
                .flat_map(|langs| formwork_ops::split_langs(langs))
                .collect();
            let theme = formwork_ops::Theme::from_base(theme);
            formwork_ops::new_theme_profile(store, &id, &name, theme.into(), &info, &langs, force)?
        }
        (None, None) => unreachable!("clap requires --from or --theme"),
    };
    Ok(report(json, created, |p| format!("{}\n", p.id)))
}

/// `profile preview`: renders the images and prints their files.
fn run_preview(store: &ProfileStore, args: PreviewArgs, json: bool) -> Result<ExitCode, Error> {
    let PreviewArgs {
        id,
        lang,
        pdf_engine,
        part,
        output,
        force,
    } = args;
    if part == Some(PartArg::Theme) {
        let home = formwork_ops::formwork_home();
        let helper = diagrams::helper();
        let mut rendered = formwork_ops::render_theme_preview(
            store,
            &home,
            &id,
            lang.as_deref(),
            helper.as_deref(),
        )?;
        if let Some(folder) = output {
            rendered.value.files =
                formwork_ops::export_theme_previews(&rendered.value, &id, &folder, force)?;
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
        formwork_ops::check_preview_outputs(store, &id, lang.as_deref(), folder, force)?;
    }
    let home = formwork_ops::formwork_home();
    let engine = pdf_engine.map(PdfEngine::from);
    let mut rendered = formwork_ops::render_preview(
        store,
        &home,
        &id,
        lang.as_deref(),
        engine,
        &Cancel::default(),
    )?;
    if let Some(folder) = output {
        rendered.value.files = formwork_ops::export_previews(&rendered.value, &id, &folder, force)?;
    }
    Ok(report(json, rendered, |preview| {
        preview
            .files
            .iter()
            .map(|file| format!("{}\n", file.display()))
            .collect()
    }))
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

fn file_stem(path: &Path) -> String {
    path.file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned())
}
