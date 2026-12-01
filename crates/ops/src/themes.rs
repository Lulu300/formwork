//! The theme part of an installed profile (SPEC §6.1, V4-D12): new theme profiles, adding,
//! changing and removing the theme, languages without a Word template, and what each
//! profile can produce. Rendering a theme comes with the theme engine.

use std::path::{Path, PathBuf};

use formwork_core::family::{
    FamilyPackage, UNDETERMINED, UnknownKeys, Variant, primary_subtag, theme_from_yaml,
};
use formwork_core::profile::{Field, ProfileStore};
use formwork_core::theme::{Parts, Theme, ThemeId};
use formwork_core::{Error, Output, ProfileFamily, message};
use indexmap::IndexMap;
use serde::Serialize;

use crate::files::{ensure_absent, read_text};
use crate::profiles::{FamilyInfo, edit_profile, ensure_new, non_blank, variant_key};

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

/// Creates a profile with the theme part `theme` and no Word template (`profile new
/// --theme`, MCP `save_profile` with `theme`), so format 3, with one language per `langs`
/// (primary subtags), else `info.lang`, else `en`. Each language has the fields title,
/// subtitle, author, date, version and status. An installed profile with the same id
/// fails with [`Error::ProfileExists`] unless `force` is set; a tag that is not a language
/// code with [`Error::Usage`]. Returns the saved family.
pub fn new_theme_profile(
    store: &ProfileStore,
    id: &str,
    name: &str,
    theme: Theme,
    info: &FamilyInfo,
    langs: &[String],
    force: bool,
) -> Result<ProfileFamily, Error> {
    ensure_new(store, id, force)?;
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
            theme: Some(theme),
            unknown: UnknownKeys::new(),
            variants,
        },
        templates: Default::default(),
        previews: Default::default(),
        unknown_files: Default::default(),
        warnings: Vec::new(),
    };
    store.save(&package)
}

/// Reads a theme record from a YAML file, as `profile show` prints the value of `theme:`
/// (`profile theme set --look`).
pub fn read_theme(path: &Path) -> Result<Theme, Error> {
    theme_from_yaml(&read_text(path)?)
}

/// A change to the theme part of a profile.
#[derive(Debug, Clone, PartialEq)]
pub enum ThemeEdit {
    /// Add the theme part or change it: `look` replaces the whole record, else the
    /// installed one stays, else the part starts empty; `base` then sets the built-in theme
    /// it starts from.
    Set {
        /// The built-in theme the part starts from.
        base: Option<ThemeId>,
        /// A whole theme record.
        look: Option<Box<Theme>>,
    },
    /// Remove the theme part and every language's override.
    Remove,
}

/// Adds the theme part to the installed profile `id`, or changes it (`profile theme set`,
/// MCP `save_profile` with `theme`), as [`ThemeEdit::Set`] says. Returns the saved family,
/// with SMP-04 for the theme settings this Formwork does not know and PRF-05 for previews
/// that cannot be read.
pub fn set_theme(
    store: &ProfileStore,
    id: &str,
    base: Option<ThemeId>,
    look: Option<Theme>,
) -> Result<Output<ProfileFamily>, Error> {
    let look = look.map(Box::new);
    edit_profile(store, id, None, None, Some(ThemeEdit::Set { base, look }))
}

/// Removes the theme part of the installed profile `id`, with the theme override of each
/// language (`profile theme remove`, MCP `save_profile` with `theme: null`). A language
/// without a Word template needs the theme: [`Error::Usage`] names them. Returns the saved
/// family, with PRF-05 for previews that cannot be read.
pub fn remove_theme(store: &ProfileStore, id: &str) -> Result<Output<ProfileFamily>, Error> {
    edit_profile(store, id, None, None, Some(ThemeEdit::Remove))
}

/// Applies `edit` to `package` in memory, as [`ThemeEdit`] says.
pub(crate) fn apply_theme(package: &mut FamilyPackage, edit: ThemeEdit) -> Result<(), Error> {
    let family = &mut package.family;
    match edit {
        ThemeEdit::Set { base, look } => {
            let mut theme = look
                .map(|look| *look)
                .or_else(|| family.theme.clone())
                .unwrap_or_default();
            if base.is_some() {
                theme.base = base;
            }
            family.theme = Some(theme);
        }
        ThemeEdit::Remove => {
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
            family.theme = None;
            for variant in family.variants.values_mut() {
                variant.theme = None;
            }
        }
    }
    Ok(())
}

/// The starter files [`export_theme`] writes, theme API 1.
const STARTER_FILES: [&str; 2] = ["custom.typ", "custom.css"];

/// Writes starter `custom.typ` and `custom.css` files for the theme of the installed
/// profile `id` into `folder` (`profile theme export`, theme API 1), and returns their
/// paths. A profile without a theme fails with [`Error::Usage`], an existing file with
/// [`Error::OutputExists`] unless `force` is set. The starter files come with the theme
/// engine: for now the export then fails with [`Error::Unsupported`].
pub fn export_theme(
    store: &ProfileStore,
    id: &str,
    folder: &Path,
    force: bool,
) -> Result<Vec<PathBuf>, Error> {
    let package = store.load(id)?;
    if package.family.theme.is_none() {
        return Err(Error::Usage(message::usage_no_theme(id)));
    }
    for name in STARTER_FILES {
        ensure_absent(&folder.join(name), force)?;
    }
    // The theme engine writes the starter files here.
    Err(Error::Unsupported(message::unsupported_theme_engine()))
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
