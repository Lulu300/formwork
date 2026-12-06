//! The theme part of an installed profile (SPEC §6.1, V4-D12): new theme profiles, adding,
//! changing and removing the theme, languages without a Word template, and what each
//! profile can produce, the theme files (logo, custom Typst and CSS) and their export.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use formwork_core::family::{
    FamilyPackage, MAX_THEME_FILES, MAX_UNKNOWN_BYTES, UNDETERMINED, UnknownKeys, Variant,
    primary_subtag, theme_from_yaml, theme_to_yaml,
};
use formwork_core::profile::{Field, ProfileStore};
use formwork_core::theme::{CustomFiles, Parts, THEME_FOLDER, Theme, ThemeFile, ThemeId};
use formwork_core::{Error, Output, ProfileFamily, message};
use formwork_docx::theme::words::{WordRow, Words};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::files::{ensure_absent, folder_of, read, read_text, write};
use crate::profiles::{
    FamilyInfo, edit_profile, ensure_new, non_blank, saved_with_theme_warnings, variant_key,
};

/// The front matter keys a new theme profile has as fields, without a place: the theme
/// shows those with a value on its cover.
const THEME_FIELDS: [&str; 6] = ["title", "subtitle", "author", "date", "version", "status"];

/// The language of a new theme profile when none is given.
const THEME_LANG: &str = "en";

/// A profile family with what it can produce, as `profile list --json` and MCP
/// `list_profiles` give it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProfileSummary {
    /// The family.
    #[serde(flatten)]
    pub family: ProfileFamily,
    /// What it can produce: `word`, `theme` or `word+theme`.
    pub parts: Parts,
}

/// The 26 theme words of the variant `lang` of `family`, each with its source: the
/// variant's own words, else the built-in ones of its language, else English. `family`
/// is `None` for the built-in words of `lang`; `lang` defaults to the family's default.
pub fn theme_words(family: Option<&ProfileFamily>, lang: Option<&str>) -> Vec<WordRow> {
    let lang = lang
        .or(family.map(|family| family.default_lang.as_str()))
        .unwrap_or(THEME_LANG);
    let own = family
        .and_then(|family| family.variants.get(lang))
        .and_then(|variant| variant.theme.as_ref())
        .map(|theme| theme.words.clone())
        .unwrap_or_default();
    Words::new(&primary_subtag(lang), &own).rows()
}

/// Each family with its [`Parts`].
pub fn profile_summaries(families: Vec<ProfileFamily>) -> Vec<ProfileSummary> {
    families
        .into_iter()
        .map(|family| ProfileSummary {
            parts: family.parts(),
            family,
        })
        .collect()
}

/// Creates a profile with the theme part `look` and no Word template (`profile new
/// --theme`, MCP `save_profile` with `theme`), so format 3, with one language per `langs`
/// (primary subtags), else `info.lang`, else `en`. Each language has the fields title,
/// subtitle, author, date, version and status. An installed profile with the same id
/// fails with [`Error::ProfileExists`] unless `force` is set; a tag that is not a language
/// code with [`Error::Usage`], as do files of `look` that cannot serve their setting or
/// go past the bounds of a package. Returns the saved family, with SMP-04 for the theme
/// settings this Formwork does not know and SMP-16 for the files the theme names that
/// `look` lacks.
pub fn new_theme_profile(
    store: &ProfileStore,
    id: &str,
    name: &str,
    look: ThemeLook,
    info: &FamilyInfo,
    langs: &[String],
    force: bool,
) -> Result<Output<ProfileFamily>, Error> {
    ensure_new(store, id, force)?;
    check_look(&look)?;
    let mut keys = Vec::new();
    let asked = match langs {
        [] => vec![info.lang.clone().unwrap_or_else(|| THEME_LANG.to_owned())],
        langs => langs.to_vec(),
    };
    for lang in asked {
        let key = primary_subtag(&lang);
        if key == UNDETERMINED {
            return Err(Error::Usage(message::usage_invalid_lang(lang)));
        }
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    let fields: IndexMap<String, Field> = THEME_FIELDS
        .iter()
        .map(|key| ((*key).to_owned(), Field::default()))
        .collect();
    let variants = keys
        .iter()
        .map(|key| (key.clone(), Variant::theme_only(fields.clone())))
        .collect();
    let package = FamilyPackage {
        family: ProfileFamily {
            id: id.to_owned(),
            name: name.to_owned(),
            organization: non_blank(&info.organization),
            kind: non_blank(&info.kind),
            output_name: None,
            default_lang: keys[0].clone(),
            modified: None,
            theme: Some(look.theme),
            unknown: UnknownKeys::new(),
            variants,
        },
        templates: Default::default(),
        previews: Default::default(),
        theme_files: look.files,
        unknown_files: Default::default(),
        warnings: Vec::new(),
    };
    check_bounds(&package)?;
    saved_with_theme_warnings(store, package)
}

/// A theme record with the files it names, as a theme YAML file and the folder beside it
/// give them ([`read_theme`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThemeLook {
    /// The theme record.
    pub theme: Theme,
    /// The files it names that were found, by path inside the package (`theme/logo.svg`).
    pub files: BTreeMap<String, Vec<u8>>,
}

impl From<Theme> for ThemeLook {
    /// A record without files: those it names stay as installed.
    fn from(theme: Theme) -> Self {
        Self {
            theme,
            files: BTreeMap::new(),
        }
    }
}

/// The name of the theme record [`export_theme`] writes, which `profile theme set --look`
/// reads back.
pub const THEME_RECORD: &str = "theme.yaml";

/// Reads a theme record from a YAML file, as `profile show` prints the value of `theme:`
/// (`profile theme set --look`, MCP `save_profile` with a path), with the files it names
/// (`logo: theme/logo.svg`) read from beside it (`<folder>/theme/logo.svg`) when they
/// exist: a file it names that is not there stays as installed. A file that leads out of
/// that folder, through a link, fails with [`Error::Usage`].
pub fn read_theme(path: &Path) -> Result<ThemeLook, Error> {
    let theme = theme_from_yaml(&read_text(path)?)?;
    let folder = folder_of(path);
    let root = folder.canonicalize()?;
    let mut files = BTreeMap::new();
    for file in theme.files() {
        let candidate = folder.join(file.as_str());
        let Ok(found) = candidate.canonicalize() else {
            continue;
        };
        if !found.starts_with(&root) {
            return Err(Error::Usage(message::usage_theme_file_outside(
                file.as_str(),
                folder.display(),
            )));
        }
        if found.is_file() {
            // A file past the bound would be dropped at the next load: refuse it unread.
            if found.metadata()?.len() > MAX_UNKNOWN_BYTES {
                return Err(too_large());
            }
            files.insert(file.as_str().to_owned(), read(&found)?);
        }
    }
    Ok(ThemeLook { theme, files })
}

/// The error for theme files past the bound of a package (PRF-07).
fn too_large() -> Error {
    Error::Usage(message::usage_theme_files_too_large(
        MAX_UNKNOWN_BYTES / (1024 * 1024),
    ))
}

/// Fails with [`Error::Usage`] when a file `look` brings cannot serve its setting: a logo
/// that is not an SVG, PNG or JPEG picture, or a custom Typst file that is not UTF-8.
fn check_look(look: &ThemeLook) -> Result<(), Error> {
    let custom = look.theme.custom.as_ref();
    if let Some(logo) = &look.theme.logo
        && let Some(data) = look.files.get(logo.as_str())
        && formwork_docx::theme::theme_logo(logo.as_str(), data)
            .value
            .is_none()
    {
        return Err(Error::Usage(message::usage_theme_logo(logo.as_str())));
    }
    if let Some(typst) = custom.and_then(|custom| custom.typst.as_ref())
        && let Some(data) = look.files.get(typst.as_str())
        && std::str::from_utf8(data).is_err()
    {
        return Err(Error::Usage(message::usage_theme_not_utf8(typst.as_str())));
    }
    Ok(())
}

/// Fails with [`Error::Usage`] when the theme files and unknown entries of `package` go
/// past what a load keeps ([`MAX_UNKNOWN_BYTES`], [`MAX_THEME_FILES`]): the next load would
/// drop some (PRF-07).
fn check_bounds(package: &FamilyPackage) -> Result<(), Error> {
    let bytes: u64 = package
        .theme_files
        .values()
        .chain(package.unknown_files.values())
        .map(|data| data.len() as u64)
        .sum();
    if bytes > MAX_UNKNOWN_BYTES || package.theme_files.len() > MAX_THEME_FILES {
        return Err(too_large());
    }
    Ok(())
}

/// A change to the theme part of a profile.
#[derive(Debug, Clone, PartialEq)]
pub enum ThemeEdit {
    /// Add the theme part or change it: `look` replaces the whole record and the files it
    /// gives, else the installed one stays, else the part starts empty; `base` then sets
    /// the built-in theme it starts from.
    Set {
        /// The built-in theme the part starts from.
        base: Option<ThemeId>,
        /// A whole theme record, with the files it names.
        look: Option<Box<ThemeLook>>,
    },
    /// Remove the theme part, its files and every language's override.
    Remove,
}

impl ThemeEdit {
    /// The theme part this edit leaves on a profile whose installed theme is `installed`
    /// (none for a new profile), with the files it brings; `None` for [`ThemeEdit::Remove`].
    /// The one rule of MCP `save_profile` and `profile theme set`, whether they create the
    /// profile or edit it (WP-60 N8).
    pub fn into_theme(self, installed: Option<&Theme>) -> Option<ThemeLook> {
        let ThemeEdit::Set { base, look } = self else {
            return None;
        };
        let mut look = look
            .map(|look| *look)
            .unwrap_or_else(|| installed.cloned().unwrap_or_default().into());
        if base.is_some() {
            look.theme.base = base;
        }
        Some(look)
    }
}

/// Adds the theme part to the installed profile `id`, or changes it (`profile theme set`,
/// MCP `save_profile` with `theme`), as [`ThemeEdit::Set`] says. Returns the saved family,
/// with SMP-04 for the theme settings this Formwork does not know, SMP-16 for the files
/// the theme names that the profile lacks, and PRF-05 for previews that cannot be read.
pub fn set_theme(
    store: &ProfileStore,
    id: &str,
    base: Option<ThemeId>,
    look: Option<ThemeLook>,
) -> Result<Output<ProfileFamily>, Error> {
    let look = look.map(Box::new);
    edit_profile(store, id, None, None, Some(ThemeEdit::Set { base, look }))
}

/// Removes the theme part of the installed profile `id`, with its files and the theme
/// override of each language (`profile theme remove`, MCP `save_profile` with `theme:
/// null`). A language without a Word template needs the theme: [`Error::Usage`] names
/// them. Returns the saved family, with PRF-05 for previews that cannot be read.
pub fn remove_theme(store: &ProfileStore, id: &str) -> Result<Output<ProfileFamily>, Error> {
    edit_profile(store, id, None, None, Some(ThemeEdit::Remove))
}

/// Applies `edit` to `package` in memory, as [`ThemeEdit`] says, refusing with
/// [`Error::Usage`] files that cannot serve their setting or go past the bounds of a
/// package. A new record keeps the
/// installed theme files it still names or that no setting named (files a custom Typst
/// may read), and drops those an installed setting named that the new record no longer
/// does, such as a replaced logo.
pub(crate) fn apply_theme(package: &mut FamilyPackage, edit: ThemeEdit) -> Result<(), Error> {
    let family = &mut package.family;
    if edit == ThemeEdit::Remove {
        let theme_only: Vec<&str> = family
            .variants
            .iter()
            .filter(|(_, variant)| variant.template.is_none())
            .map(|(lang, _)| lang.as_str())
            .collect();
        if !theme_only.is_empty() {
            return Err(Error::Usage(message::usage_theme_needs_templates(
                &family.id,
                theme_only.join(", "),
            )));
        }
    }
    let installed = family.theme.take();
    let look = edit.into_theme(installed.as_ref());
    let named = |theme: Option<&Theme>| -> Vec<String> {
        theme.map_or_else(Vec::new, |theme| {
            theme
                .files()
                .iter()
                .map(|f| f.as_str().to_owned())
                .collect()
        })
    };
    let still_named = named(look.as_ref().map(|look| &look.theme));
    for file in named(installed.as_ref()) {
        if !still_named.contains(&file) {
            package.theme_files.remove(&file);
        }
    }
    match look {
        Some(look) => {
            check_look(&look)?;
            package.theme_files.extend(look.files);
            family.theme = Some(look.theme);
            check_bounds(package)?;
        }
        None => {
            package.theme_files.clear();
            for variant in family.variants.values_mut() {
                variant.theme = None;
            }
        }
    }
    Ok(())
}

/// A file of the theme part that [`set_theme_file`] sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeSlot {
    /// The logo: an SVG, PNG or JPEG picture, as `theme/logo.<ext>`.
    Logo,
    /// The custom Typst, as `theme/custom.typ`.
    Typst,
    /// The custom CSS, as `theme/custom.css`.
    Css,
}

/// Puts the file `source` into the theme part of the installed profile `id` as its logo,
/// custom Typst or custom CSS (`slot`), replacing the one it had; `None` removes that
/// setting and its file (the app's logo drop zone and its Advanced section). A logo that
/// is not an SVG, PNG or JPEG picture fails with [`Error::Usage`], as does a profile
/// without a theme. Returns the saved family, as [`set_theme`] does.
pub fn set_theme_file(
    store: &ProfileStore,
    id: &str,
    slot: ThemeSlot,
    source: Option<&Path>,
) -> Result<Output<ProfileFamily>, Error> {
    let mut package = store.load(id)?;
    let Some(mut theme) = package.family.theme.clone() else {
        return Err(Error::Usage(message::usage_no_theme(id)));
    };
    let file = match source {
        Some(source) => {
            let data = read(source)?;
            let name = match slot {
                ThemeSlot::Logo => {
                    let picture = formwork_docx::theme::theme_logo("logo", &data);
                    let ext = picture
                        .value
                        .map(|picture| picture.ext)
                        .ok_or_else(|| Error::Usage(message::usage_theme_logo(source.display())))?;
                    format!("logo.{ext}")
                }
                ThemeSlot::Typst => "custom.typ".to_owned(),
                ThemeSlot::Css => "custom.css".to_owned(),
            };
            let path = format!("{THEME_FOLDER}/{name}");
            let file: ThemeFile = path.clone().try_into().map_err(Error::Profile)?;
            Some((file, data))
        }
        None => None,
    };
    let named = file.as_ref().map(|(file, _)| file.clone());
    let mut custom = theme.custom.clone().unwrap_or_default();
    match slot {
        ThemeSlot::Logo => theme.logo = named,
        ThemeSlot::Typst => custom.typst = named,
        ThemeSlot::Css => custom.css = named,
    }
    theme.custom = (custom != CustomFiles::default()).then_some(custom);
    let look = ThemeLook {
        theme,
        files: file
            .map(|(file, data)| (file.as_str().to_owned(), data))
            .into_iter()
            .collect(),
    };
    let edit = ThemeEdit::Set {
        base: None,
        look: Some(Box::new(look)),
    };
    apply_theme(&mut package, edit)?;
    saved_with_theme_warnings(store, package)
}

/// The starter files [`export_theme`] writes when the profile has none of its own, theme
/// API 1: their path inside the package and their text.
const STARTER_FILES: [(&str, &str); 2] = [
    ("theme/custom.typ", include_str!("starter/custom.typ")),
    ("theme/custom.css", include_str!("starter/custom.css")),
];

/// Writes the theme part of the installed profile `id` into `folder` (`profile theme
/// export`, theme API 1), and returns the paths written: [`THEME_RECORD`], the record
/// with its `custom` files set, then its files under `theme/`: those of the profile, and
/// the commented starters `theme/custom.typ` and `theme/custom.css` for a profile without
/// custom files of its own. `profile theme set <id> --look <folder>/theme.yaml` reads it
/// back. A profile without a theme fails with [`Error::Usage`], an existing file with
/// [`Error::OutputExists`] unless `force` is set, before anything is written.
pub fn export_theme(
    store: &ProfileStore,
    id: &str,
    folder: &Path,
    force: bool,
) -> Result<Vec<PathBuf>, Error> {
    let package = store.load(id)?;
    let Some(mut theme) = package.family.theme.clone() else {
        return Err(Error::Usage(message::usage_no_theme(id)));
    };
    let mut files = package.theme_files.clone();
    let mut custom = theme.custom.clone().unwrap_or_default();
    for (slot, (path, text)) in [&mut custom.typst, &mut custom.css]
        .into_iter()
        .zip(STARTER_FILES)
    {
        let named = slot.get_or_insert_with(|| {
            path.to_owned()
                .try_into()
                .expect("a starter path is a theme file")
        });
        if !files.contains_key(named.as_str()) {
            files.insert(
                named.as_str().to_owned(),
                text.replace("{id}", id).into_bytes(),
            );
        }
    }
    theme.custom = Some(custom);
    let record = theme_to_yaml(&theme)?;
    let mut written = vec![(folder.join(THEME_RECORD), record.into_bytes())];
    written.extend(
        files
            .into_iter()
            .map(|(path, data)| (folder.join(path), data)),
    );
    for (path, _) in &written {
        ensure_absent(path, force)?;
    }
    for (path, data) in &written {
        write(path, data)?;
    }
    Ok(written.into_iter().map(|(path, _)| path).collect())
}

/// Adds the language `lang` without a Word template to the installed profile `id`
/// (`profile variant add --no-template`, MCP `add_variant` with `no_template`): a copy of
/// the variant `copy_from`, else of the default one, with its fields, options, typography
/// and theme override, and none of the Word settings (template, body location, version
/// table, styles, layout). The profile needs a theme ([`Error::Usage`]); it becomes format
/// 3. `lang` is reduced to its primary subtag; a language the profile has already, or
/// that is not a language code, fails with [`Error::Usage`]. Returns the saved family,
/// with PRF-05 for previews that cannot be read.
pub fn add_theme_variant(
    store: &ProfileStore,
    id: &str,
    lang: &str,
    copy_from: Option<&str>,
) -> Result<Output<ProfileFamily>, Error> {
    let key = primary_subtag(lang);
    if key == UNDETERMINED {
        return Err(Error::Usage(message::usage_invalid_lang(lang)));
    }
    let mut package = store.load(id)?;
    if package.family.theme.is_none() {
        return Err(Error::Usage(message::usage_no_theme(id)));
    }
    if package.family.variant_for(&key).is_some() {
        return Err(Error::Usage(message::usage_variant_exists(id, &key)));
    }
    let from = variant_key(&package.family, copy_from)?;
    let source = package.family.variants[&from].clone();
    let variant = Variant {
        options: source.options,
        typography: source.typography,
        theme: source.theme,
        unknown: source.unknown,
        ..Variant::theme_only(source.fields)
    };
    package.family.variants.insert(key, variant);
    Ok(Output {
        value: store.save(&package)?,
        warnings: package.warnings,
    })
}
