//! `formwork profile template bake`: the layout rules of a variant baked into its template
//! (L5, SPEC §12), and the report as text.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Args;
use formwork_ops::{
    BakeChange, BakeOutcome, BakeRequest, Error, KeptReason, LayoutKey, ProfileStore,
    StyleProperty, TableWidth,
};

use crate::output::report;

/// The arguments of `profile template bake`.
#[derive(Args)]
pub(crate) struct BakeArgs {
    /// Profile id.
    id: String,
    /// Language of the variant. Default: the profile's default language.
    #[arg(long)]
    lang: Option<String>,
    /// Print the changes without making them.
    #[arg(long)]
    dry_run: bool,
    /// Write the fixed template to this file and install nothing, e.g. for the template's
    /// owner.
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,
    /// Overwrite the --output file.
    #[arg(long, requires = "output")]
    force: bool,
    /// A style whose proofing language differs from the variant's, to align with it; the
    /// dry run lists them. Repeat for each style.
    #[arg(long, value_name = "STYLE")]
    align_language: Vec<String>,
}

/// Runs `profile template bake` and prints its report.
pub(crate) fn run(store: &ProfileStore, args: BakeArgs, json: bool) -> Result<ExitCode, Error> {
    let dry_run = args.dry_run;
    let request = BakeRequest {
        lang: args.lang,
        dry_run,
        output: args.output,
        force: args.force,
        align_language: args.align_language,
        layout: None,
        page_numbers: None,
    };
    let baked = formwork_ops::bake_template(store, &args.id, &request)?;
    Ok(report(json, baked, |outcome| text(outcome, dry_run)))
}

/// The report of a bake: the template changes, the rules that leave or stay in the
/// profile, the styles in another language, then what was saved.
fn text(outcome: &BakeOutcome, dry_run: bool) -> String {
    let bake = &outcome.bake;
    let mut lines = Vec::new();
    if bake.changes.is_empty() {
        lines.push("The template needs no change.".to_owned());
    } else {
        lines.push("Template changes:".to_owned());
        lines.extend(
            bake.changes
                .iter()
                .map(|change| format!("  {}", change_text(change))),
        );
    }
    if !bake.removed.is_empty() {
        let keys: Vec<&str> = bake.removed.iter().map(|rule| key(*rule)).collect();
        lines.push(format!("Leave the profile: {}", keys.join(", ")));
    }
    if !bake.kept.is_empty() {
        lines.push("Stay in the profile:".to_owned());
        lines.extend(
            bake.kept
                .iter()
                .map(|kept| format!("  {}: {}", key(kept.rule), reason(kept.reason))),
        );
    }
    let other: Vec<String> = bake
        .languages
        .iter()
        .filter(|style| !style.aligned)
        .map(|style| {
            let mut line = format!(
                "  {:?}: {} (would become {})",
                style.style, style.lang, style.to
            );
            if !style.inherited.is_empty() {
                line.push_str(&format!("; also aligns {}", style.inherited.join(", ")));
            }
            if !style.kept.is_empty() {
                line.push_str(&format!("; {} keep their language", style.kept.join(", ")));
            }
            line
        })
        .collect();
    if !other.is_empty() {
        lines.push("Styles in another language (align one with --align-language <style>):".into());
        lines.extend(other);
    }
    if dry_run {
        lines.push("Dry run: nothing was changed.".to_owned());
    } else if let Some(path) = &outcome.output {
        lines.push(format!("Fixed template written to {}", path.display()));
    } else if let Some(fields) = &outcome.fields {
        lines.push(format!(
            "Installed. Fields: {} found, {} lost, {} new.",
            fields.found.len(),
            fields.lost.len(),
            fields.new.len()
        ));
    } else {
        lines.push("Nothing to install.".to_owned());
    }
    lines.push(String::new());
    lines.join("\n")
}

/// One template change.
fn change_text(change: &BakeChange) -> String {
    let state = |on: bool| if on { "on" } else { "off" };
    match change {
        BakeChange::Style {
            style,
            property,
            on,
        } => {
            let property = match property {
                StyleProperty::PageBreakBefore => "page break before",
                StyleProperty::KeepWithNext => "keep with next",
                StyleProperty::KeepLines => "keep lines together",
                StyleProperty::WidowControl => "widow control",
            };
            format!("style {style:?}: {property} {}", state(*on))
        }
        BakeChange::DocDefaults { on } => {
            format!("document defaults: widow control {}", state(*on))
        }
        BakeChange::TocLevels { levels } => format!("TOC: lists {levels} heading levels"),
        BakeChange::TocStyle { style } => format!("style {style:?} added for the TOC"),
        BakeChange::PageNumbers => "footer: page numbers".to_owned(),
        BakeChange::BodyStyle => "style \"Formwork Body\": body paragraph rules".to_owned(),
        BakeChange::HeadingNumbering { on } => format!("heading styles: numbering {}", state(*on)),
        BakeChange::TableBorders { style } => format!("style {style:?}: default table borders"),
        BakeChange::TableWidth { style, width } => {
            let width = match width {
                TableWidth::Page => "full width",
                TableWidth::Content => "fits its content",
            };
            format!("style {style:?}: table width {width}")
        }
        BakeChange::SplitRows { style, split } => {
            let rows = if *split {
                "may split"
            } else {
                "stay on one page"
            };
            format!("style {style:?}: rows {rows}")
        }
        BakeChange::CellPadding { style } => format!("style {style:?}: cell padding"),
        BakeChange::Language { style, from, to } => {
            format!("style {style:?}: language {from} → {to}")
        }
        BakeChange::LanguageKept { style, lang } => {
            format!("style {style:?}: keeps its language {lang}")
        }
    }
}

/// The key of a rule in `profile.yaml`.
fn key(rule: LayoutKey) -> &'static str {
    match rule {
        LayoutKey::TableWidth => "tables.width",
        LayoutKey::SplitRows => "tables.split_rows",
        LayoutKey::PageBreakBefore => "headings.page_break_before",
        LayoutKey::PageBreakAfter => "headings.page_break_after",
        LayoutKey::KeepWithNext => "headings.keep_with_next",
        LayoutKey::WidowControl => "widow_control",
        LayoutKey::TocLevels => "toc_levels",
        LayoutKey::PageNumbers => "page_numbers",
        LayoutKey::FirstLineIndent => "body.first_line_indent",
        LayoutKey::Justify => "body.justify",
        LayoutKey::LineSpacing => "body.line_spacing",
        LayoutKey::HeadingNumbering => "headings.numbering",
        LayoutKey::CellPadding => "tables.cell_padding",
        LayoutKey::TableBorders => "tables.borders",
        LayoutKey::ImageMaxWidth => "images.max_width",
        LayoutKey::ImageAlign => "images.align",
        LayoutKey::Captions => "images.captions",
        LayoutKey::AlignNumbers => "tables.align_numbers",
        LayoutKey::KeepWithIntro => "lists.keep_with_intro",
    }
}

/// Why a rule stays in the profile.
fn reason(reason: KeptReason) -> &'static str {
    match reason {
        KeptReason::Tables => {
            "Formwork applies it by the content of each table; no table style carries it \
             (LAY-20)"
        }
        KeptReason::NoTableStyle => {
            "the template lacks the profile's table style; Formwork adds its own to each \
             document (LAY-09)"
        }
        KeptReason::Images => {
            "a template has no pictures in its body, so no part of it carries a picture rule \
             (LAY-13, LAY-14, LAY-19)"
        }
        KeptReason::Lists => {
            "Formwork writes it on each list it makes, by its length; no style carries it \
             (LAY-21)"
        }
        KeptReason::BreakAfter => {
            "Formwork writes a page break after each such heading; no style carries it (LAY-12)"
        }
        KeptReason::NoTemplateToc => "the template has no TOC; it shapes the one Formwork writes",
        KeptReason::TurnedOff => "the layout rules are turned off (layout.enabled: false)",
        KeptReason::DependsOnDocument => {
            "whether the first page is a cover depends on the document (LAY-07)"
        }
        KeptReason::NotApplied => {
            "the template's page number cannot be changed; the warning says why"
        }
        KeptReason::StillNeeded => {
            "the template, as a conversion reads it, still differs from what the rule asks \
             (formatting learned from its samples, styles it lacks or copies), so a \
             conversion without the rule would change"
        }
    }
}
