//! A new Word template for a variant, given or copied from another language (TPL-36): installed
//! with the fields found, matched, lost and new reported.

use std::path::Path;

use formwork_core::profile::{ProfileStore, Target};
use formwork_core::{Error, FamilyPackage, Output, Profile, Warning, message};
use serde::{Deserialize, Serialize};

use crate::files::read;
use crate::marking::{
    has_marks, mark_variant, marks_as_text, original_of, remark_variant, set_original,
};
use crate::profiles::{
    save_with_flush_warning, shown_key, template_path, variant_key, variant_template,
};
use crate::template_check::{TemplateCheck, check_variant, replace_record};
use crate::templates::fixed_texts::variant_texts;
use crate::templates::follow::follow_template;
use crate::templates::{TemplateReport, suggestions};

/// What [`replace_template`] did: the report on the fields, and the check of the new
/// template (TPL-23).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Replaced {
    /// What became of the fields.
    #[serde(flatten)]
    pub report: TemplateReport,
    /// What checking the new template found; `pending` unless it was a dry run.
    pub check: TemplateCheck,
}

/// A field of a [`TemplateReport`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReplacedField {
    /// The field key.
    pub key: String,
    /// Its target in the new template; for a lost field, the target it keeps.
    pub target: Target,
    /// Its target in the old template, when a `text:…#n` occurrence moved or the field was
    /// matched at the same position.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moved_from: Option<Target>,
}

/// Gives a variant of the installed profile `id` (`lang`, else the default variant) the
/// template `file`, reports what became of its fields and checks the new template
/// (TPL-23).
///
/// A field whose target the new template has is found; a `text:…#n` whose occurrence
/// moved gets the new one, found by its surrounding text (WRD-11). A field whose target is
/// gone but whose place is at the same position in the new template takes that place,
/// with a TPL-22 warning ([`follow_template`]). Any other field whose target is gone
/// becomes disabled and keeps its target, with a TPL-20 warning. The fields the new
/// template suggests are listed as new. The template gets the styles it lacks (TPL-15). A
/// new template that lacks where the profile's `body.start` puts the body gives a TPL-21
/// warning, also with `dry_run`, and the profile keeps its body start. The new file becomes
/// the variant's original and its copy is marked, unless it holds marks of its own
/// (TPL-28); the report lists the fields marked. The variant loses
/// its preview images, which show the old template. A language that has the theme only
/// gets its first Word template ([`add_word_template`]).
///
/// The new template is checked as it will be installed ([`check_variant`]) before anything
/// is saved, also with `dry_run`. Unless `dry_run`, the profile as it was is then kept
/// until [`accept_template`] or [`restore_template`]; a second replace before either keeps
/// the first previous state.
/// With `dry_run`, nothing is saved and the report alone tells the matched and lost
/// fields. Returns the report and the check with the warnings of inspecting and
/// installing the new template, and PRF-05 for previews that cannot be read.
///
/// [`accept_template`]: crate::accept_template
/// [`restore_template`]: crate::restore_template
pub fn replace_template(
    store: &ProfileStore,
    id: &str,
    lang: Option<&str>,
    file: &Path,
    dry_run: bool,
) -> Result<Output<Replaced>, Error> {
    let package = store.load(id)?;
    let key = variant_key(&package.family, lang)?;
    let new = read(file)?;
    let path = template_path(&key, file);
    let staged = if package.family.variants[&key].template.is_none() {
        add_word_template(package, &key, new, path, dry_run)?
    } else {
        let (profile, old) = variant_template(&package, &key)?;
        let change = TemplateChange {
            key: &key,
            profile,
            old: &old,
            new,
            path,
            given: true,
            followed: None,
        };
        install_template(package, change, dry_run)?
    };
    finish_replace(store, id, &key, staged, dry_run)
}

/// Checks the new template of the variant `key` of `staged` (TPL-23) and, unless
/// `dry_run`, saves it and keeps the profile as it was until it is accepted or restored.
fn finish_replace(
    store: &ProfileStore,
    id: &str,
    key: &str,
    staged: Staged,
    dry_run: bool,
) -> Result<Output<Replaced>, Error> {
    let Staged {
        package,
        report: Output {
            value: report,
            mut warnings,
        },
    } = staged;
    let mut check = check_variant(&package, key, Some(&report))?;
    if !dry_run {
        store.keep_previous(id, key, &replace_record(&package, key, &report)?)?;
        warnings.extend(save_with_flush_warning(store, &package)?.warnings);
        check.pending = true;
    }
    Ok(Output {
        value: Replaced { report, check },
        warnings,
    })
}

/// A new template for the variant `key` of a package, with the variant's settings to save
/// with it.
pub(super) struct TemplateChange<'a> {
    pub(super) key: &'a str,
    /// The variant's settings: its fields take their places in the new template.
    pub(super) profile: Profile,
    /// The variant's current template.
    pub(super) old: &'a [u8],
    /// The new template.
    pub(super) new: Vec<u8>,
    /// Its file name inside the package.
    pub(super) path: String,
    /// `new` is a file the user gave, not a template Formwork made: it becomes the
    /// variant's original and its copy is marked. A bake leaves both as they are.
    pub(super) given: bool,
    /// What became of the fields when `profile` already follows `new` (a template copy);
    /// `None`: they follow it here ([`follow_template`]).
    pub(super) followed: Option<TemplateReport>,
}

/// A package with a new template, not saved yet, and what became of the fields.
pub(super) struct Staged {
    pub(super) package: FamilyPackage,
    pub(super) report: Output<TemplateReport>,
}

/// The replace-template path shared by [`replace_template`] and [`bake_template`](super::bake::bake_template): what
/// became of the fields, and the package with the new template, its missing styles added
/// (TPL-15), lost fields disabled (TPL-20) and previews dropped. The warnings of
/// installing it come only unless `dry_run`.
pub(super) fn install_template(
    mut package: FamilyPackage,
    change: TemplateChange,
    dry_run: bool,
) -> Result<Staged, Error> {
    let TemplateChange {
        key,
        mut profile,
        old,
        new,
        path,
        given,
        followed,
    } = change;
    let Output {
        value: proposal,
        warnings: inspected,
    } = formwork_docx::inspect(&new)?;
    let mut report = match followed {
        Some(report) => report,
        None => follow_template(&mut profile, old, &new, &proposal)?,
    };
    let mut warnings = std::mem::take(&mut package.warnings);
    warnings.extend(inspected);
    // The profile keeps its body start: the user decides how to fix it (TPL-21).
    warnings.extend(formwork_docx::missing_body_start(
        &new,
        &profile,
        &shown_key(key),
    )?);
    report.new = suggestions(&new, proposal, &profile)?;
    let styled = formwork_docx::add_missing_styles(&new, &profile)?;
    if !dry_run {
        warnings.extend(report.warnings());
        warnings.extend(styled.warnings);
    }
    let new_marked = has_marks(&new)?;
    package.templates.insert(path.clone(), styled.value);
    // The images show the old template.
    package.previews.remove(key);
    package.family.set_profile(
        key,
        Profile {
            template: Some(path.clone()),
            ..profile
        },
    );
    if given {
        set_original(&mut package, key, &path, new);
        if !new_marked {
            let marked = mark_variant(&mut package, key)?;
            report.marked = marked.value.keys;
            warnings.extend(marked.warnings);
        }
        warnings.extend(package.size_warning());
    }
    Ok(Staged {
        package,
        report: Output {
            value: report,
            warnings,
        },
    })
}

/// Gives the language `key` of `package`, which has the theme only, its first Word
/// template `new`, stored under `path`, as [`replace_template`] does (`profile template
/// replace`, MCP `replace_template`). The template's body location, version table and
/// styles are those `profile new` inspects; each field of the language that the template
/// has a place for under its key takes that place and its format (found), and the others
/// become disabled with a TPL-20 warning, keeping their settings (`disabled`, also in a
/// dry run). The template's other fields are new. A template that lacks where the body
/// starts gives a TPL-21 warning. The theme and the theme override stay; once every
/// language has a Word template, the profile is format 2 again.
fn add_word_template(
    mut package: FamilyPackage,
    key: &str,
    new: Vec<u8>,
    path: String,
    dry_run: bool,
) -> Result<Staged, Error> {
    let profile = package
        .family
        .profile(key)
        .ok_or_else(|| Error::Profile(format!("profile has no {key} variant")))?;
    let Output {
        value: proposal,
        warnings: inspected,
    } = formwork_docx::inspect(&new)?;
    let mut warnings = std::mem::take(&mut package.warnings);
    warnings.extend(inspected);
    let mut report = TemplateReport::default();
    let mut fields = profile.fields.clone();
    for (name, field) in &mut fields {
        let proposed = proposal.fields.get(name);
        match proposed.and_then(|f| f.target.clone()) {
            Some(target) => {
                field.target = Some(target.clone());
                // The format the template's place shows, as `profile new` reads it.
                if field.format.is_none() {
                    field.format = proposed.and_then(|f| f.format.clone());
                }
                report.found.push(ReplacedField {
                    key: name.clone(),
                    target,
                    moved_from: None,
                });
            }
            None if !field.disabled => {
                field.disabled = true;
                report.disabled.push(name.clone());
            }
            None => {}
        }
    }
    let placed = Profile {
        template: Some(path.clone()),
        body: proposal.body.clone(),
        version_table: proposal.version_table.clone(),
        styles: proposal.styles.clone(),
        fields,
        ..profile
    };
    warnings.extend(formwork_docx::missing_body_start(
        &new,
        &placed,
        &shown_key(key),
    )?);
    report.new = suggestions(&new, proposal, &placed)?;
    let styled = formwork_docx::add_missing_styles(&new, &placed)?;
    if !dry_run {
        warnings.extend(
            report
                .disabled
                .iter()
                .map(|key| Warning::new(message::tpl_20_no_place(key))),
        );
        warnings.extend(styled.warnings);
    }
    let new_marked = has_marks(&new)?;
    package.templates.insert(path.clone(), styled.value);
    package.previews.remove(key);
    package.family.set_profile(key, placed);
    set_original(&mut package, key, &path, new);
    if !new_marked {
        let marked = mark_variant(&mut package, key)?;
        report.marked = marked.value.keys;
        warnings.extend(marked.warnings);
    }
    warnings.extend(package.size_warning());
    Ok(Staged {
        package,
        report: Output {
            value: report,
            warnings,
        },
    })
}

/// Gives the variant `lang` of the installed profile `id` (else the default one) the Word
/// template of the language `from` (SPEC §10, "Copying a template from another language",
/// TPL-36): `profile template copy`, MCP `copy_template`. It is a replace with the source's
/// marked copy: a field whose key the source marks takes that mark's place, the others are
/// matched at the same position (TPL-22) or lost (TPL-20), and the version table follows
/// the copy. The variant keeps its other settings, gets the source's original as its own
/// (the source's template when it has none), and its marks then take its labels, date
/// formats and list items (TPL-29). The report, the check and the pending state are a
/// replace's ([`replace_template`]); `dry_run` saves nothing. A TPL-36 warning says how
/// many fixed texts are the same as in `from`. A source or a variant without a Word
/// template, or a source that is the variant, fails with [`Error::Usage`].
pub fn copy_template(
    store: &ProfileStore,
    id: &str,
    from: &str,
    lang: Option<&str>,
    dry_run: bool,
) -> Result<Output<Replaced>, Error> {
    let package = store.load(id)?;
    let key = variant_key(&package.family, lang)?;
    let source = variant_key(&package.family, Some(from))?;
    if source == key {
        return Err(Error::Usage(message::usage_copy_same(&key)));
    }
    for lang in [&source, &key] {
        if package.family.variants[lang].template.is_none() {
            return Err(Error::Usage(message::usage_copy_no_template(id, lang)));
        }
    }
    let (mut profile, old) = variant_template(&package, &key)?;
    let (mut source_profile, new) = variant_template(&package, &source)?;
    let original = original_of(&package, &source).unwrap_or(&new).to_vec();
    let source_path = source_profile.template.clone().expect("checked above");
    let path = template_path(&key, Path::new(&source_path));
    // The places are paired in both templates without their marks; a field the source
    // marks under its key starts from the text of that mark, which is then found.
    let (unmarked, source_marks) = marks_as_text(&mut source_profile, &new)?;
    let (old_unmarked, own_marks) = marks_as_text(&mut profile, &old)?;
    for marked in source_marks.keys() {
        if let Some(field) = profile.fields.get_mut(marked) {
            field.target = source_profile.fields[marked].target.clone();
        }
    }
    let proposal = formwork_docx::inspect(&new)?.value;
    let mut report = follow_template(&mut profile, &old_unmarked, &unmarked, &proposal)?;
    // A lost field keeps its own mark (TPL-20).
    for lost in &mut report.lost {
        if let Some(mark) = own_marks.get(&lost.key) {
            lost.target = mark.clone();
            profile.fields[&lost.key].target = Some(mark.clone());
        }
    }
    let marked = !source_marks.is_empty();
    let change = TemplateChange {
        key: &key,
        profile,
        old: &old,
        new,
        path: path.clone(),
        given: false,
        followed: Some(report),
    };
    let mut staged = install_template(package, change, dry_run)?;
    let package = &mut staged.package;
    set_original(package, &key, &path, original);
    let warnings = &mut staged.report.warnings;
    if marked {
        // The marks of the copy take the variant's labels, formats and lists (TPL-29).
        warnings.extend(remark_variant(package, &key)?.warnings);
        let (profile, template) = variant_template(package, &key)?;
        let report = &mut staged.report.value;
        for field in report.found.iter_mut().chain(&mut report.matched) {
            if let Some(target) = &profile.fields[&field.key].target {
                field.target = target.clone();
            }
        }
        // The marks the fields now use are no new places.
        let proposal = formwork_docx::inspect(&template)?.value;
        report.new = suggestions(&template, proposal, &profile)?;
    }
    warnings.extend(package.size_warning());
    let source_texts = variant_texts(package, &source)?;
    let same = variant_texts(package, &key)?
        .into_iter()
        .filter(|text| {
            source_texts
                .iter()
                .any(|s| s.id == text.id && s.text == text.text)
        })
        .count();
    if same > 0 {
        warnings.push(Warning::new(message::tpl_36_untranslated(
            same,
            shown_key(&key),
            shown_key(&source),
        )));
    }
    finish_replace(store, id, &key, staged, dry_run)
}
