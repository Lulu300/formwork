//! What a template already does for each layout rule: the report of each variant of a profile, and
//! its text (`inspect`, `profile show --layout-report`).

use formwork_ops::{FamilyPackage, LayoutReport, RuleReport, RuleSource, TemplateState};
use indexmap::IndexMap;
use serde::Serialize;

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

/// A layout report as YAML comments, one line per rule of the `layout` record, named by
/// its key, and one for `page_numbers`: what the template already does, and where it says
/// so. The paragraphs outside the body that a heading rule reaches too come last (LAY-02).
pub(crate) fn layout_text(report: &LayoutReport, lang: Option<&str>) -> String {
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

#[cfg(test)]
mod tests;
