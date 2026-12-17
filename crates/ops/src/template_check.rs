//! The check of a variant's Word template after a replace, and the way back: the previous
//! template, fields and settings stay until the user accepts the new template (TPL-23,
//! SPEC §10).

use formwork_core::family::built_in_default;
use formwork_core::message::{self, Language};
use formwork_core::pending::PendingTemplate;
use formwork_core::profile::{ProfileStore, Target};
use formwork_core::{Error, FamilyPackage, Output, ProfileFamily, Warning};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::document::today;
use crate::previews::sample_markdown;
use crate::profiles::{save_with_flush_warning, shown_key, variant_key, variant_template};
use crate::templates::{ReplacedField, TemplateReport, place_name, template_warnings};

/// What checking the Word template of a variant found.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct TemplateCheck {
    /// The problems, in check order: the body start, the styles in another proofing
    /// language (TPL-14, which only informs), a broken SharePoint properties part
    /// (TPL-39), the field places, then what the test
    /// conversion and its reading back found. None: the template works.
    pub problems: Vec<CheckProblem>,
    /// The fields the last replace matched at the same position (TPL-22), to review;
    /// empty once the replace is accepted.
    pub matched: Vec<ReplacedField>,
    /// The sample document a preview draws converts with the template, so a preview can
    /// be rendered. The preview itself is made only on demand.
    pub preview: bool,
    /// The previous template is kept until the replace is accepted or undone.
    pub pending: bool,
}

/// A problem of a [`TemplateCheck`]: a warning with its pitfall ID, and the fix the app
/// offers for it, if any.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CheckProblem {
    /// What is wrong.
    #[serde(flatten)]
    pub warning: Warning,
    /// The fix the app offers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fix: Option<CheckFix>,
}

/// A fix of a [`CheckProblem`] in the app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CheckFix {
    /// Place the field again: the Fields section, on that field.
    Field {
        /// The field key.
        key: String,
    },
    /// Change where the body starts: the General section.
    BodyStart,
    /// Repair the broken SharePoint properties part in the stored template
    /// ([`repair_template`]).
    RepairProperties,
}

/// The pitfall IDs of the test conversion and its reading back that are template problems:
/// a field or the version table not written or not read back, a body start not found.
/// The others (a style added, a sample paragraph's look) only inform.
const PROBLEM_IDS: [&str; 6] = ["TPL-01", "TPL-06", "TPL-07", "TPL-21", "WRD-09", "WRD-11"];

/// What a replace records next to the previous template (`replace.json`).
#[derive(Serialize, Deserialize)]
struct ReplaceRecord {
    /// SHA-256 of the Word template the replace installed: once the variant has another
    /// template (a later bake, an import, an edit by an older Formwork), the replace is no
    /// longer pending.
    template: String,
    #[serde(flatten)]
    report: TemplateReport,
}

/// The record of a replace of the variant `key` that installed its template in `package`.
pub(crate) fn replace_record(
    package: &FamilyPackage,
    key: &str,
    report: &TemplateReport,
) -> Result<Vec<u8>, Error> {
    let template = template_hash(package, key).ok_or_else(|| no_word_template(key))?;
    let record = ReplaceRecord {
        template,
        report: report.clone(),
    };
    Ok(serde_json::to_vec(&record).expect("a replace record serializes to JSON"))
}

/// The SHA-256 of the Word template of the variant `key` of `package`; `None` without one.
fn template_hash(package: &FamilyPackage, key: &str) -> Option<String> {
    let path = package.family.variants.get(key)?.template.as_ref()?;
    Some(format!(
        "{:x}",
        Sha256::digest(package.templates.get(path)?)
    ))
}

fn no_word_template(key: &str) -> Error {
    Error::Profile(format!("the {key} variant has no Word template"))
}

/// The SHA-256 of the Word template of each variant of `package` whose replace waits to
/// be accepted or undone, by language: taken before and after an edit that may re-mark
/// templates, for [`follow_replaces`].
pub(crate) fn pending_hashes(
    store: &ProfileStore,
    package: &FamilyPackage,
) -> Result<Vec<(String, String)>, Error> {
    let langs = store.pending_languages(&package.family.id)?;
    Ok(langs
        .into_iter()
        .filter_map(|lang| Some((lang.clone(), template_hash(package, &lang)?)))
        .collect())
}

/// Makes a replace that waits follow its variant's template when an edit re-marked it
/// (TPL-29), so that fixing a lost field after a replace keeps the way back (TPL-23).
/// `before` and `after` come from [`pending_hashes`], taken around the edit.
pub(crate) fn follow_replaces(
    store: &ProfileStore,
    id: &str,
    before: &[(String, String)],
    after: &[(String, String)],
) -> Result<(), Error> {
    for (lang, old) in before {
        let Some((_, new)) = after.iter().find(|(l, _)| l == lang) else {
            continue;
        };
        let Some(pending) = store.pending(id, lang)? else {
            continue;
        };
        let Ok(mut record) = serde_json::from_slice::<ReplaceRecord>(&pending.record) else {
            continue;
        };
        if new != old && record.template == *old {
            record.template.clone_from(new);
            let bytes = serde_json::to_vec(&record).expect("a replace record serializes to JSON");
            store.keep_previous(id, lang, &bytes)?;
        }
    }
    Ok(())
}

/// The replace of the variant `key` of the installed `package` that waits to be accepted
/// or undone, with its report. A pending state whose variant no longer has the template
/// that replace installed is stale: it is dropped and `None` comes back, so that going
/// back never puts an old variant over another one.
fn live_pending(
    store: &ProfileStore,
    package: &FamilyPackage,
    key: &str,
) -> Result<Option<(PendingTemplate, TemplateReport)>, Error> {
    let id = &package.family.id;
    let Some(pending) = store.pending(id, key)? else {
        return Ok(None);
    };
    let record = serde_json::from_slice::<ReplaceRecord>(&pending.record).ok();
    match record {
        Some(record) if Some(&record.template) == template_hash(package, key).as_ref() => {
            Ok(Some((pending, record.report)))
        }
        _ => {
            store.drop_pending(id, key)?;
            Ok(None)
        }
    }
}

/// Repairs the broken SharePoint properties part (TPL-39) in the stored Word template of a
/// variant of the installed profile `id` (`lang`, else the default variant), the repair
/// each output gets; every other part stays as it is. A template that needs no repair is
/// not written. A replace that waits stays pending. Returns whether the template changed.
pub fn repair_template(store: &ProfileStore, id: &str, lang: Option<&str>) -> Result<bool, Error> {
    let mut package = store.load(id)?;
    let key = variant_key(&package.family, lang)?;
    let (profile, template) = variant_template(&package, &key)?;
    let Some(repaired) = formwork_docx::repaired_properties(&template)? else {
        return Ok(false);
    };
    let waiting = pending_hashes(store, &package)?;
    let path = profile.template.expect("a variant with a template");
    package.templates.insert(path, repaired);
    let after = pending_hashes(store, &package)?;
    store.save(&package)?;
    follow_replaces(store, id, &waiting, &after)?;
    Ok(true)
}

/// Checks the Word template of a variant of the installed profile `id` (`lang`, else the
/// default variant), as a replace does ([`check_variant`]); while a replace of it is
/// pending, with the fields it matched (`formwork profile template check`, MCP
/// `check_template`).
pub fn check_template(
    store: &ProfileStore,
    id: &str,
    lang: Option<&str>,
) -> Result<TemplateCheck, Error> {
    let package = store.load(id)?;
    let key = variant_key(&package.family, lang)?;
    let pending = live_pending(store, &package, &key)?;
    let mut check = check_variant(&package, &key, pending.as_ref().map(|(_, report)| report))?;
    check.pending = pending.is_some();
    Ok(check)
}

/// Checks the Word template of the variant `key` of `package`, without Word or
/// LibreOffice: where the body starts (TPL-21); the styles a conversion leaves in another
/// proofing language (TPL-14); a SharePoint properties part an ONLYOFFICE save broke,
/// which each output gets repaired (TPL-39); the place of each field (TPL-20), and the
/// fields `report` disabled for want of one; then a test conversion of the sample
/// document a preview draws, which fills every field and the version table, and the
/// result read back and compared with it (TPL-23). One problem per field at most.
pub(crate) fn check_variant(
    package: &FamilyPackage,
    key: &str,
    report: Option<&TemplateReport>,
) -> Result<TemplateCheck, Error> {
    let variant = package.resolve(Some(key))?.value;
    let template = variant.word_template()?;
    let profile = &variant.profile;
    let mut check = TemplateCheck {
        matched: report.map(|r| r.matched.clone()).unwrap_or_default(),
        ..TemplateCheck::default()
    };
    let missing_start = formwork_docx::missing_body_start(template, profile, &shown_key(key))?;
    check.add(missing_start.clone().into_iter());
    // Styles in another proofing language and undeclared binding prefixes: only inform,
    // the template works in Word (TPL-14, TPL-30).
    for warning in template_warnings(template, profile, key)? {
        check.problems.push(CheckProblem { warning, fix: None });
    }
    // A SharePoint properties part an ONLYOFFICE save broke: each output gets it repaired,
    // and the test conversion's TPL-39 is not listed again (TPL-39).
    if let Some(warning) = formwork_docx::broken_properties_warning(template)? {
        let fix = Some(CheckFix::RepairProperties);
        check.problems.push(CheckProblem { warning, fix });
    }

    let targeted: Vec<(&String, &Target)> = (profile.fields.iter())
        .filter_map(|(key, field)| Some((key, field.target.as_ref()?)))
        .collect();
    let targets: Vec<Target> = targeted.iter().map(|(_, t)| (*t).clone()).collect();
    let filled: Vec<Target> = (profile.fields.values())
        .filter(|field| !field.disabled)
        .filter_map(|field| field.target.clone())
        .collect();
    let found = formwork_docx::match_targets(template, template, &targets, &filled)?;
    let lost = (targeted.iter().zip(found))
        .filter(|(_, found)| found.is_none())
        .map(|((key, target), _)| Warning::new(message::tpl_20_no_target(key, place_name(target))));
    check.add(lost);
    let no_place = (report.iter().flat_map(|r| &r.disabled))
        .filter(|key| (profile.fields.get(*key)).is_some_and(|f| f.disabled && f.target.is_none()))
        .map(|key| Warning::new(message::tpl_20_no_place(key)));
    check.add(no_place);

    // The conversion would fail for the body start already reported.
    if missing_start.is_some() {
        return Ok(check);
    }
    let markdown = sample_markdown(profile, key, &today())?;
    let work = tempfile::Builder::new().prefix("formwork-").tempdir()?;
    let docx = match formwork_docx::markdown_to_docx(
        &markdown,
        work.path(),
        &variant,
        &[],
        true,
        None,
        &crate::diagram::NoRenderer,
    ) {
        Ok(docx) => docx,
        Err(error) => {
            check.add([Warning::new(message::tpl_23_conversion(error))].into_iter());
            return Ok(check);
        }
    };
    check.preview = true;
    check.add(docx.warnings.into_iter());
    let read = formwork_docx::docx_to_markdown(&docx.value, profile, &work.path().join("a.md"))
        .map_err(|error| Warning::new(message::tpl_23_conversion(error)));
    match read {
        Ok(read) => {
            check.add(read.warnings.into_iter());
            check.add(read_back_difference(&markdown, &read.value.markdown).into_iter());
        }
        Err(warning) => check.add([warning].into_iter()),
    }
    Ok(check)
}

impl TemplateCheck {
    /// The check with every problem in `language`.
    pub fn in_language(mut self, language: Language) -> Self {
        for problem in &mut self.problems {
            problem.warning = problem.warning.clone().in_language(language);
        }
        self
    }

    /// Adds the template problems among `warnings`, each with its fix, leaving out a
    /// second problem of a field already listed.
    fn add(&mut self, warnings: impl Iterator<Item = Warning>) {
        for warning in warnings.filter(|w| PROBLEM_IDS.contains(&w.id) || is_check_id(w.id)) {
            let fix = fix_of(&warning);
            let listed = |problem: &CheckProblem| problem.fix.is_some() && problem.fix == fix;
            if matches!(fix, Some(CheckFix::Field { .. })) && self.problems.iter().any(listed) {
                continue;
            }
            self.problems.push(CheckProblem { warning, fix });
        }
    }
}

/// The IDs the check itself reports: a field without a place, a failed test.
fn is_check_id(id: &str) -> bool {
    matches!(id, "TPL-20" | "TPL-23")
}

/// The fix the app offers for `warning`: place its field again, or change where the body
/// starts.
fn fix_of(warning: &Warning) -> Option<CheckFix> {
    if matches!(warning.id, "TPL-21" | "WRD-09") {
        return Some(CheckFix::BodyStart);
    }
    let key = warning.text.arg("key").or(warning.text.arg("field"))?;
    Some(CheckFix::Field {
        key: key.to_owned(),
    })
}

/// The TPL-23 warning of the first line where `output`, the test document read back,
/// differs from `input`; `None` when they are the same, line endings aside.
fn read_back_difference(input: &str, output: &str) -> Option<Warning> {
    let lines = |text: &str| -> Vec<String> {
        text.lines()
            .map(|line| line.trim_end().to_owned())
            .collect()
    };
    let (input, output) = (lines(input.trim_end()), lines(output.trim_end()));
    let at = (0..input.len().max(output.len())).find(|&n| input.get(n) != output.get(n))?;
    let quoted = |line: Option<&String>| format!("{:?}", line.map_or("", String::as_str));
    Some(Warning::new(message::tpl_23_read_back(
        at + 1,
        quoted(input.get(at)),
        quoted(output.get(at)),
    )))
}

/// The languages of the installed profile `id` whose new template is not accepted yet
/// (TPL-23). Stale pending states are dropped on the way ([`live_pending`]).
pub fn pending_templates(store: &ProfileStore, id: &str) -> Result<Vec<String>, Error> {
    let langs = store.pending_languages(id)?;
    if langs.is_empty() {
        return Ok(langs);
    }
    let package = store.load(id)?;
    let mut live = Vec::new();
    for lang in langs {
        if live_pending(store, &package, &lang)?.is_some() {
            live.push(lang);
        }
    }
    Ok(live)
}

/// Accepts the new template of a variant of the installed profile `id` (`lang`, else the
/// default variant): its previous template, fields and settings are deleted. Without a
/// pending replace, fails with [`Error::Usage`].
pub fn accept_template(store: &ProfileStore, id: &str, lang: Option<&str>) -> Result<(), Error> {
    let (package, key, _) = pending_variant(store, id, lang)?;
    store.drop_pending(&package.family.id, &key)
}

/// Goes back to the template, fields and settings a variant of the installed profile `id`
/// (`lang`, else the default variant) had before the replace still pending (TPL-23), and
/// returns the profile. When nothing else changed since, the package file is put back
/// byte for byte, or the built-in profile comes back when it was not installed; else only
/// that variant goes back, with its template, original and previews. Without a pending replace,
/// fails with [`Error::Usage`].
pub fn restore_template(
    store: &ProfileStore,
    id: &str,
    lang: Option<&str>,
) -> Result<Output<ProfileFamily>, Error> {
    let (mut restored, key, pending) = pending_variant(store, id, lang)?;
    let previous = match &pending.previous {
        Some(bytes) => FamilyPackage::from_bytes(bytes)?,
        None => built_in_default()?,
    };
    let variant =
        previous.family.variants.get(&key).ok_or_else(|| {
            Error::Profile(format!("the previous {id} profile has no {key} variant"))
        })?;
    if let Some(path) = &variant.template {
        let template = previous.templates.get(path);
        let template = template.ok_or_else(|| Error::Profile(format!("package has no {path}")))?;
        restored.templates.insert(path.clone(), template.clone());
    }
    // The original goes back with its template (D2).
    let current = restored
        .family
        .variants
        .get(&key)
        .and_then(|v| v.original.clone());
    if let Some(path) = current {
        restored.unknown_files.remove(&path);
    }
    if let Some(path) = &variant.original
        && let Some(original) = previous.unknown_files.get(path)
    {
        restored
            .unknown_files
            .insert(path.clone(), original.clone());
    }
    restored
        .family
        .variants
        .insert(key.clone(), variant.clone());
    match previous.previews.get(&key) {
        Some(previews) => restored.previews.insert(key.clone(), previews.clone()),
        None => restored.previews.remove(&key),
    };
    let flushed = if same_package(&restored, &previous) {
        match &pending.previous {
            Some(bytes) => store.install_file(id, bytes)?,
            None => store.remove(id)?,
        }
        Vec::new()
    } else {
        save_with_flush_warning(store, &restored)?.warnings
    };
    store.drop_pending(id, &key)?;
    let package = store.load(id)?;
    Ok(Output {
        value: package.family,
        warnings: [package.warnings, flushed].concat(),
    })
}

/// The installed profile `id`, the key of its variant for `lang` (else the default one)
/// and the replace of it that is pending; an [`Error::Usage`] when none is.
fn pending_variant(
    store: &ProfileStore,
    id: &str,
    lang: Option<&str>,
) -> Result<(FamilyPackage, String, PendingTemplate), Error> {
    let package = store.load(id)?;
    let key = variant_key(&package.family, lang)?;
    match live_pending(store, &package, &key)? {
        Some((pending, _)) => Ok((package, key, pending)),
        None => Err(Error::Usage(message::usage_no_pending(id, shown_key(&key)))),
    }
}

/// Whether two packages hold the same profile: its family apart from `modified`, the
/// templates its variants use, its previews and its other files.
fn same_package(a: &FamilyPackage, b: &FamilyPackage) -> bool {
    let normal = |package: &FamilyPackage| {
        let mut package = package.clone();
        package.family.modified = None;
        package.warnings.clear();
        let used: Vec<String> = (package.family.variants.values())
            .filter_map(|variant| variant.template.clone())
            .collect();
        package.templates.retain(|path, _| used.contains(path));
        package
    };
    normal(a) == normal(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tpl_23_the_built_in_template_checks_clean() {
        let check = check_variant(&built_in_default().unwrap(), "en", None).unwrap();
        assert!(check.problems.is_empty(), "{:?}", check.problems);
        assert!(check.preview);
    }

    #[test]
    fn tpl_23_the_first_line_that_comes_back_otherwise_is_named() {
        assert_eq!(read_back_difference("a\r\nb\n", "a\nb  \n\n"), None);
        let warning = read_back_difference("a\nBody\nc\n", "a\n").unwrap();
        assert_eq!(
            warning.message,
            r#"the test document does not come back the same from the Word file: line 2 reads "" instead of "Body""#
        );
    }
}
