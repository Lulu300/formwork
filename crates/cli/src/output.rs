//! How every command prints its result, warnings and errors, and the texts several of them share.

use std::process::ExitCode;

use formwork_ops::{Converted, DocumentSummary, Error, LanguageSource, Location, Output, Warning};
use serde::Serialize;

/// Prints `output`: as JSON, or as `text` on stdout and warnings on stderr.
/// Returns `0`, or `2` when there are warnings.
pub(crate) fn report<T: Serialize>(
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
pub(crate) fn fail(error: &Error, json: bool, on_existing: bool) -> ExitCode {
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
pub(crate) fn plain<T>(value: T) -> Output<T> {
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
pub(crate) fn written(converted: &Converted) -> String {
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
pub(crate) fn summary_text(summary: &DocumentSummary) -> String {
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
pub(crate) fn yaml(profile: &impl Serialize) -> String {
    serde_saphyr::to_string(profile).expect("profiles serialize to YAML")
}

/// The name of a unit enum value as it serializes (`kept_both`).
pub(crate) fn snake_case(value: &impl Serialize) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}
