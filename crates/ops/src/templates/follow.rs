//! How the fields of a variant follow a new template: found by mark or text, matched at the same
//! position (TPL-22), else lost (TPL-20).

use std::collections::BTreeMap;

use formwork_core::profile::{FieldDefault, OptionAliases, Target};
use formwork_core::{Error, Profile};
use formwork_docx::{MatchedTarget, RenamedPlace};

use crate::marking::{has_marks, marks_as_text};
use crate::templates::TemplateReport;
use crate::templates::replace::ReplacedField;

/// Makes `profile` follow the places of its template that new fixed texts renamed
/// (TPL-35): the version table header, a group label, an option and its aliases.
pub(super) fn follow_renamed(profile: &mut Profile, renamed: &[RenamedPlace]) {
    for place in renamed {
        match place {
            RenamedPlace::VersionHeader(cells) => {
                if let Some(table) = &mut profile.version_table {
                    table.header = cells.clone();
                }
            }
            RenamedPlace::GroupLabel { key, label } => {
                profile.fields[key].target = Some(Target::Choice(label.clone()));
            }
            RenamedPlace::Option { key, old, new } => {
                let mut options = profile.fields[key].options.clone();
                if let Some(at) = options.iter().position(|option| option == old) {
                    options[at] = new.clone();
                    rename_options(profile, key, options);
                }
            }
        }
    }
}

/// Makes the fields of `profile`, made for the template `old`, follow the template `new`,
/// whose inspection is `proposal`, and reports what became of them; the report lists no
/// new field.
///
/// A field whose target `new` has is found, at its new occurrence for a moved `text:…#n`.
/// A field whose place `new` has at the same position is matched (TPL-22): it takes that
/// place, the date format its new text shows, and the options of a checkbox group in
/// order; the default follows its position, and the old options become aliases of the
/// new ones ([`OptionAliases`]), so a value in either language checks the same box. Any
/// other field with a target is lost: it becomes disabled and keeps its target (TPL-20).
/// The version table follows too ([`follow_version_table`]).
///
/// When `old` is marked and `new` has no marks of its own, the marks of `old` count as the
/// sample texts they show, which are paired with `new` as above; a `new` with marks is
/// paired by tag.
pub(crate) fn follow_template(
    profile: &mut Profile,
    old: &[u8],
    new: &[u8],
    proposal: &Profile,
) -> Result<TemplateReport, Error> {
    follow_version_table(profile, proposal);
    // A new template with no marks of its own is paired with the old one without its
    // marks, whose places are sample texts (STUDY-74 §1.4); a marked one is found by tag.
    let (unmarked, marks) = if has_marks(new)? {
        (old.to_vec(), BTreeMap::new())
    } else {
        marks_as_text(profile, old)?
    };
    let old = unmarked.as_slice();
    let targeted: Vec<(String, Target)> = profile
        .fields
        .iter()
        .filter_map(|(key, field)| Some((key.clone(), field.target.clone()?)))
        .collect();
    let targets: Vec<Target> = targeted.iter().map(|(_, target)| target.clone()).collect();
    // Only enabled fields are filled, so only their texts take overlapping ones.
    let filled: Vec<Target> = profile
        .fields
        .values()
        .filter(|field| !field.disabled)
        .filter_map(|field| field.target.clone())
        .collect();
    let matched = formwork_docx::match_targets(old, new, &targets, &filled)?;
    let mut report = TemplateReport::default();
    for ((key, target), found) in targeted.into_iter().zip(matched) {
        let Some(found) = found else {
            // A lost field keeps the target it had, a mark included (TPL-20).
            let target = marks.get(&key).cloned().unwrap_or(target);
            profile.fields[&key].disabled = true;
            profile.fields[&key].target = Some(target.clone());
            report.lost.push(ReplacedField {
                key,
                target,
                moved_from: None,
            });
            continue;
        };
        let replaced = ReplacedField {
            key: key.clone(),
            target: found.target.clone(),
            moved_from: (found.target != target).then_some(target),
        };
        if found.by_position {
            retarget(profile, &key, found);
            report.matched.push(replaced);
        } else {
            profile.fields[&key].target = Some(found.target);
            report.found.push(replaced);
        }
    }
    Ok(report)
}

/// Makes the version table of `profile` follow a new template whose inspection,
/// `proposal`, finds one with another header, as a translated template has: it takes
/// that header, its columns and, when its sample rows show one, its date format, so that
/// the history is still written (TPL-07). The row order stays.
fn follow_version_table(profile: &mut Profile, proposal: &Profile) {
    let (Some(table), Some(found)) = (&mut profile.version_table, &proposal.version_table) else {
        return;
    };
    let same = |a: &String, b: &String| a.trim().to_lowercase() == b.trim().to_lowercase();
    if table.header.len() == found.header.len()
        && table
            .header
            .iter()
            .zip(&found.header)
            .all(|(a, b)| same(a, b))
    {
        return;
    }
    table.header = found.header.clone();
    table.columns = found.columns.clone();
    if found.date_format.is_some() {
        table.date_format = found.date_format.clone();
    }
}

/// Moves the field `key` of `profile` to the place `found` at the same position in a new
/// template (TPL-22): its target, the date format of the new text, and the options of a
/// checkbox group mapped by position, with its default and its aliases. A date shown as
/// free text (an empty format) stays so.
fn retarget(profile: &mut Profile, key: &str, found: MatchedTarget) {
    let field = &mut profile.fields[key];
    field.target = Some(found.target);
    if found.format.is_some() && field.format.as_deref() != Some("") {
        field.format = found.format;
    }
    if !found.options.is_empty() {
        rename_options(profile, key, found.options);
    }
}

/// Gives the field `key` of `profile` the options `options`, which name the same boxes in
/// the same order (TPL-22, TPL-35): its default follows its position, and the old options
/// become aliases of the new ones.
fn rename_options(profile: &mut Profile, key: &str, options: Vec<String>) {
    let field = &mut profile.fields[key];
    let old = std::mem::replace(&mut field.options, options);
    if old.len() != field.options.len() {
        return;
    }
    if let Some(FieldDefault::Fixed(text)) = &mut field.default
        && let Some(at) = old.iter().position(|option| option == text)
    {
        *text = field.options[at].clone();
    }
    alias_options(
        &mut profile.option_aliases,
        key,
        &old,
        &profile.fields[key].options,
    );
}

/// Records the options `from` of the field `key` as aliases of the options `to` at the
/// same position, and points its aliases of `from` at `to` (TPL-22). A label that is one
/// of the options `to` needs no alias: the option wins. Lists of different lengths have no
/// positions in common.
fn alias_options(aliases: &mut OptionAliases, key: &str, from: &[String], to: &[String]) {
    if from.len() != to.len() {
        return;
    }
    let entry = aliases.entry(key.to_owned()).or_default();
    for option in entry.values_mut() {
        if let Some(at) = from.iter().position(|old| old == option) {
            *option = to[at].clone();
        }
    }
    entry.extend(from.iter().cloned().zip(to.iter().cloned()));
    entry.retain(|alias, _| !to.contains(alias));
    if entry.is_empty() {
        aliases.shift_remove(key);
    }
}
