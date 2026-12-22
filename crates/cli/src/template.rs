//! `formwork profile template`: the commands on the Word template of a variant, except `bake`
//! (`bake.rs`), and their results as text.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Subcommand};
use formwork_ops::{Error, Output, ProfileStore, TemplateStyle};
use indexmap::IndexMap;
use serde::Serialize;

use crate::bake;
use crate::output::{plain, report, snake_case, yaml};

#[derive(Subcommand)]
pub(crate) enum TemplateCommand {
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
    Export(TemplateExportArgs),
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
    Texts(TextsArgs),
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
pub(crate) struct VariantArgs {
    /// Profile id.
    id: String,
    /// Language of the variant. Default: the profile's default language.
    #[arg(long)]
    lang: Option<String>,
}

/// The template `profile template export` writes.
#[derive(Args)]
pub(crate) struct TemplateExportArgs {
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
}

/// The texts `profile template texts` lists or writes.
#[derive(Args)]
pub(crate) struct TextsArgs {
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
}

/// Runs a `profile template` command.
pub(crate) fn run_template(
    store: &ProfileStore,
    command: TemplateCommand,
    json: bool,
) -> Result<ExitCode, Error> {
    let code = match command {
        TemplateCommand::Replace {
            id,
            file,
            lang,
            dry_run,
        } => {
            let replaced =
                formwork_ops::replace_template(store, &id, lang.as_deref(), &file, dry_run)?;
            let variant = VariantArgs { id, lang };
            report(json, replaced, |replaced| {
                yaml(&replaced.report) + &check_text(&replaced.check, &variant)
            })
        }
        TemplateCommand::Copy {
            id,
            from,
            lang,
            dry_run,
        } => {
            let copied = formwork_ops::copy_template(store, &id, &from, lang.as_deref(), dry_run)?;
            let variant = VariantArgs { id, lang };
            report(json, copied, |copied| {
                yaml(&copied.report) + &check_text(&copied.check, &variant)
            })
        }
        TemplateCommand::Texts(args) => run_texts(store, args, json)?,
        TemplateCommand::Mark { id, lang, dry_run } => {
            let marked = formwork_ops::mark_template(store, &id, lang.as_deref(), dry_run)?;
            report(json, marked, |marked| mark_text(marked, dry_run))
        }
        TemplateCommand::Export(args) => export_template(store, args, json)?,
        TemplateCommand::Styles(variant) => {
            let styles =
                formwork_ops::template_styles(store, &variant.id, variant.lang.as_deref())?;
            report(json, plain(styles), |styles| {
                styles.iter().map(style_row).collect()
            })
        }
        TemplateCommand::Check(variant) => {
            let check = formwork_ops::check_template(store, &variant.id, variant.lang.as_deref())?;
            report(json, plain(check), |check| check_text(check, &variant))
        }
        TemplateCommand::Accept(variant) => {
            formwork_ops::accept_template(store, &variant.id, variant.lang.as_deref())?;
            report(json, plain(()), |_| "the new template is kept\n".into())
        }
        TemplateCommand::Restore(variant) => {
            let restored =
                formwork_ops::restore_template(store, &variant.id, variant.lang.as_deref())?;
            report(json, restored, |_| "the previous template is back\n".into())
        }
        TemplateCommand::Bake(args) => bake::run(store, args, json)?,
    };
    Ok(code)
}

/// `profile template export`: writes the template and prints its path.
fn export_template(
    store: &ProfileStore,
    args: TemplateExportArgs,
    json: bool,
) -> Result<ExitCode, Error> {
    let TemplateExportArgs {
        id,
        lang,
        original,
        output,
        force,
        ..
    } = args;
    let version = match original {
        true => formwork_ops::TemplateVersion::Original,
        false => formwork_ops::TemplateVersion::Marked,
    };
    let written =
        formwork_ops::export_template_as(store, &id, lang.as_deref(), version, &output, force)?;
    Ok(report(json, written, |()| {
        format!("{}\n", output.display())
    }))
}

/// `profile template texts`: lists the texts, or writes those of `--apply`.
fn run_texts(store: &ProfileStore, args: TextsArgs, json: bool) -> Result<ExitCode, Error> {
    let TextsArgs {
        id,
        lang,
        apply,
        dry_run,
    } = args;
    let Some(file) = apply else {
        let texts = formwork_ops::template_texts(store, &id, lang.as_deref())?;
        let list = TextList {
            changed: None,
            texts,
        };
        return Ok(report(json, plain(list), |list| texts_yaml(&list.texts)));
    };
    let edits = text_edits(&file)?;
    let edited = formwork_ops::edit_template_texts(store, &id, lang.as_deref(), &edits, dry_run)?;
    let list = TextList {
        changed: Some(edited.value.changed),
        texts: edited.value.texts,
    };
    let output = Output {
        value: list,
        warnings: edited.warnings,
    };
    Ok(report(json, output, |list| written_text(list, dry_run)))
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
