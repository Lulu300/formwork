//! Output file names: the profile `output_name` pattern, clean names (D16), and the
//! `_2`, `_3`… suffix that keeps existing files (D17).

use std::path::{Path, PathBuf};

use formwork_core::front_matter::FrontMatter;
use formwork_core::message::{self, Text};
use formwork_core::slug::without_accents;
use formwork_core::{Profile, Warning};
use indexmap::IndexMap;

/// The name, without extension, that a Markdown document with these field `values` gets
/// from the profile `output_name` pattern, cleaned unless the profile turns
/// `clean_file_names` off: what the app shows as a live example (D16).
///
/// `values` are keyed like explicit values: a profile field key, or any front matter key.
/// `None` when the profile has no pattern, a key of the pattern has no value, or the name
/// comes out empty: the output is then named after the input file.
pub fn output_name_preview(profile: &Profile, values: &IndexMap<String, String>) -> Option<String> {
    let mut front_matter = FrontMatter::default();
    let explicit: Vec<(String, String)> = values.clone().into_iter().collect();
    front_matter.apply_values(profile, &explicit).ok()?;
    pattern_name(profile, &front_matter).ok().flatten()
}

/// The DOCX file name, without extension: the profile `output_name` pattern with each
/// `{key}` filled from the front matter, else the input name. A name built from the
/// pattern is cleaned unless `clean_file_names` is off ([`clean_file_name`]); the input
/// name is never changed. A pattern key without a value, or a name that comes out empty,
/// falls back to the input name with a PRF-02 warning; so does a cleaned name with a value
/// or a whole name left without any letter or digit (`-V`).
pub(crate) fn docx_name(
    profile: &Profile,
    front_matter: &FrontMatter,
    input: &Path,
    warnings: &mut Vec<Warning>,
) -> String {
    let input_name = input.file_stem().map_or_else(
        || "output".into(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    match pattern_name(profile, front_matter) {
        Ok(Some(name)) => name,
        Ok(None) => input_name,
        Err(text) => {
            warnings.push(Warning::new(text));
            input_name
        }
    }
}

/// The name the profile pattern gives the document: `Ok(None)` without a pattern, else
/// the PRF-02 message when a pattern key has no value or the name comes out empty; once
/// cleaned, a value or a name without a letter or digit counts as empty.
fn pattern_name(profile: &Profile, front_matter: &FrontMatter) -> Result<Option<String>, Text> {
    let Some(pattern) = &profile.output_name else {
        return Ok(None);
    };
    let quoted = format!("{pattern:?}");
    let options = profile.options.with_overrides(&front_matter.formwork);
    let clean = options.clean_file_names != Some(false);
    let has_word = |text: &str| text.chars().any(char::is_alphanumeric);
    let mut name = String::new();
    let mut rest = pattern.as_str();
    while let Some((before, after)) = rest.split_once('{') {
        let Some((key, after)) = after.split_once('}') else {
            break;
        };
        let value = front_matter
            .text(key, profile)
            .ok_or_else(|| message::prf_02_missing_key(&quoted, key))?;
        if clean && !has_word(&clean_file_name(&value)) {
            return Err(message::prf_02_empty_value(&quoted, key));
        }
        name.push_str(before);
        name.push_str(&value);
        rest = after;
    }
    name.push_str(rest);
    let name = if clean {
        clean_file_name(&name)
    } else {
        file_name_safe(&name)
    };
    if name.is_empty() || (clean && !has_word(&name)) {
        return Err(message::prf_02_empty_name(&quoted));
    }
    Ok(Some(name))
}

/// A clean file name (D16): accents removed, spaces (runs of them) become `_`, and only
/// letters, digits, `-`, `_` and `.` stay. Dots at the ends go.
fn clean_file_name(name: &str) -> String {
    let kept: String = without_accents(name)
        .chars()
        .filter(|c| c.is_whitespace() || c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .collect();
    kept.split_whitespace()
        .collect::<Vec<_>>()
        .join("_")
        .trim_matches('.')
        .to_string()
}

/// Replaces the characters that Windows, macOS or Linux refuse in a file name with `_`,
/// and trims the spaces and dots Windows drops at the ends: the rule when
/// `clean_file_names` is off.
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

/// `path` with `_<n>` added to its name, before the extension: `report.docx` →
/// `report_2.docx`. A review file keeps its double extension: `a.review.md` →
/// `a_2.review.md`.
pub(crate) fn with_suffix(path: &Path, n: usize) -> PathBuf {
    let name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let (stem, extension) = match name.strip_suffix(".review.md") {
        Some(stem) => (stem.to_owned(), ".review.md".to_owned()),
        None => match name.rsplit_once('.') {
            Some((stem, extension)) if !stem.is_empty() => {
                (stem.to_owned(), format!(".{extension}"))
            }
            _ => (name.clone(), String::new()),
        },
    };
    path.with_file_name(format!("{stem}_{n}{extension}"))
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

    #[test]
    fn d16_clean_names_drop_accents_spaces_and_symbols() {
        for (name, clean) in [
            (
                "Spécifications fonctionnelles-V1.2",
                "Specifications_fonctionnelles-V1.2",
            ),
            ("Rapport : migration  (été) !", "Rapport_migration_ete"),
            ("A/B\\C?*<>|\"", "ABC"),
            ("Ölçüm raporu_v2", "Olcum_raporu_v2"),
            (".hidden.", "hidden"),
            ("报告 2026", "报告_2026"),
            ("?!", ""),
        ] {
            assert_eq!(clean_file_name(name), clean, "{name}");
        }
    }

    #[test]
    fn suffixes_go_before_the_extension() {
        let suffixed = |path: &str, n| with_suffix(Path::new(path), n);
        assert_eq!(suffixed("/w/report.docx", 2), Path::new("/w/report_2.docx"));
        assert_eq!(suffixed("/w/a.review.md", 3), Path::new("/w/a_3.review.md"));
        assert_eq!(
            suffixed("/w/Spec-V1.2.pdf", 2),
            Path::new("/w/Spec-V1.2_2.pdf")
        );
        assert_eq!(suffixed("/w/README", 2), Path::new("/w/README_2"));
    }
}
