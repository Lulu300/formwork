//! The theme part of an installed profile (SPEC §6.1, V4-D12): new theme profiles, adding,
//! changing and removing the theme, languages without a Word template, and what each
//! profile can produce, the theme files (logo, custom Typst and CSS) and their export.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use formwork_core::archive::MEGABYTE;
use formwork_core::family::{
    FamilyPackage, MAX_THEME_FILES, MAX_UNKNOWN_BYTES, UNDETERMINED, UnknownKeys, Variant,
    primary_subtag, theme_from_yaml, theme_to_yaml, variant_theme_from_yaml, variant_theme_to_yaml,
};
use formwork_core::message::Language;
use formwork_core::profile::{Field, ProfileStore};
use formwork_core::theme::{
    BUILT_IN_THEMES, CustomFiles, Parts, THEME_FOLDER, Theme, ThemeFile, ThemeId, VariantTheme,
};
use formwork_core::{Error, Output, ProfileFamily, message};
use formwork_docx::theme::words::{WordRow, Words};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::files::{ensure_absent, folder_of, read, read_text, write};
use crate::profiles::{
    FamilyInfo, edit_profile, ensure_new, non_blank, save_with_flush_warning,
    saved_with_theme_warnings, variant_key,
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

/// A built-in theme as `theme list` and MCP `list_themes` give it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListedTheme {
    /// The id a profile's theme starts from, e.g. `paper`.
    pub id: &'static str,
    /// Its English name.
    pub name: &'static str,
    /// What it is for, in English.
    pub purpose: &'static str,
}

/// The built-in themes, in catalogue order.
pub fn list_themes() -> Vec<ListedTheme> {
    BUILT_IN_THEMES
        .iter()
        .map(|theme| ListedTheme {
            id: theme.id,
            name: theme.name(Language::En),
            purpose: theme.purpose(Language::En),
        })
        .collect()
}

/// The languages of a comma separated list (`fr, en`), trimmed, as `profile new --lang`
/// and the MCP `lang` of a new theme profile take them.
pub fn split_langs(text: &str) -> Vec<String> {
    text.split(',').map(|lang| lang.trim().to_owned()).collect()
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
    let package = theme_package(id, name, look, info, langs)?;
    check_bounds(&package)?;
    saved_with_theme_warnings(store, package)
}

/// The package [`new_theme_profile`] saves, before its checks: a family with the theme
/// `look` and one theme-only variant per language of `langs` (see there).
pub(crate) fn theme_package(
    id: &str,
    name: &str,
    look: ThemeLook,
    info: &FamilyInfo,
    langs: &[String],
) -> Result<FamilyPackage, Error> {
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
    Ok(FamilyPackage {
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
    })
}

/// A theme record with the files it names and the texts of each language, as a theme YAML
/// file and the folder beside it give them ([`read_theme`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThemeLook {
    /// The theme record.
    pub theme: Theme,
    /// The files it names that were found, by path inside the package (`theme/logo.svg`).
    pub files: BTreeMap<String, Vec<u8>>,
    /// The `texts/<lang>.yaml` files found, by language: each replaces that language's
    /// theme override, keeping its `pdf` unless the file gives one.
    pub texts: BTreeMap<String, VariantTheme>,
}

impl From<Theme> for ThemeLook {
    /// A record without files or texts: those stay as installed.
    fn from(theme: Theme) -> Self {
        Self {
            theme,
            ..Self::default()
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
/// that folder, through a link, fails with [`Error::Usage`]. The `texts/<lang>.yaml`
/// files beside it, when there are some, give the texts of each language (4.2).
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
    let texts = read_texts(&folder.join(TEXTS_FOLDER))?;
    Ok(ThemeLook {
        theme,
        files,
        texts,
    })
}

/// The folder beside a theme record that holds the texts of each language.
const TEXTS_FOLDER: &str = "texts";

/// The `<lang>.yaml` files of `folder`, by language; none when it does not exist.
fn read_texts(folder: &Path) -> Result<BTreeMap<String, VariantTheme>, Error> {
    let mut texts = BTreeMap::new();
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Ok(texts);
    };
    for entry in entries {
        let path = entry?.path();
        let lang = path.file_stem().and_then(|stem| stem.to_str());
        if let (Some(lang), Some("yaml")) = (lang, path.extension().and_then(|e| e.to_str())) {
            texts.insert(
                lang.to_owned(),
                variant_theme_from_yaml(&read_text(&path)?)?,
            );
        }
    }
    Ok(texts)
}

/// The error for theme files past the bound of a package (PRF-07).
fn too_large() -> Error {
    Error::Usage(message::usage_theme_files_too_large(
        MAX_UNKNOWN_BYTES / MEGABYTE,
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
    if let ThemeEdit::Set {
        look: Some(look), ..
    } = &edit
        && let Some(lang) = look
            .texts
            .keys()
            .find(|l| !family.variants.contains_key(*l))
    {
        return Err(Error::Usage(message::usage_theme_texts_lang(
            &family.id, lang,
        )));
    }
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
            // A texts file replaces its language's override but keeps that language's PDF choice.
            for (lang, mut texts) in look.texts {
                let variant = family.variants.get_mut(&lang).expect("checked above");
                let installed = variant.theme.take();
                texts.pdf = texts.pdf.or(installed.as_ref().and_then(|own| own.pdf));
                variant.theme = texts.over(installed);
            }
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
        texts: BTreeMap::new(),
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
/// custom files of its own, then `texts/<lang>.yaml` for each language ([`texts_file`]).
/// `profile theme set <id> --look <folder>/theme.yaml` reads it back. A profile without a theme fails with [`Error::Usage`], an existing file with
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
    let mut texts = Vec::new();
    let languages: BTreeMap<_, _> = package.family.variants.iter().collect();
    for (lang, variant) in languages {
        let path = folder.join(TEXTS_FOLDER).join(format!("{lang}.yaml"));
        let text = texts_file(id, lang, &theme, variant.theme.as_ref())?;
        texts.push((path, text.into_bytes()));
    }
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
    written.extend(texts);
    for (path, _) in &written {
        ensure_absent(path, force)?;
    }
    for (path, data) in &written {
        write(path, data)?;
    }
    Ok(written.into_iter().map(|(path, _)| path).collect())
}

/// Links or unlinks the typography of the theme outputs of the language `lang` (else the
/// default one) of the installed profile `id` (`profile typography link|unlink`). Unlinked
/// (`unlink: true`), the language's theme override gets a copy of the variant's typography
/// and the theme outputs follow that copy from then on; linked, the override drops it and
/// they follow the variant's typography again. A profile without a theme fails with
/// [`Error::Usage`]. Returns the saved family, as [`set_theme`] does.
pub fn set_typography_link(
    store: &ProfileStore,
    id: &str,
    lang: Option<&str>,
    unlink: bool,
) -> Result<Output<ProfileFamily>, Error> {
    let mut package = store.load(id)?;
    if package.family.theme.is_none() {
        return Err(Error::Usage(message::usage_no_theme(id)));
    }
    let key = variant_key(&package.family, lang)?;
    let variant = package
        .family
        .variants
        .get_mut(&key)
        .expect("the key names a variant");
    let mut own = variant.theme.take().unwrap_or_default();
    if !unlink {
        own.typography = None;
    } else if own.typography.is_none() {
        own.typography = Some(variant.typography.clone());
    }
    variant.theme = own.over(None);
    saved_with_theme_warnings(store, package)
}

/// The `texts/<lang>.yaml` of the profile `id` in the language `lang`, to edit: the
/// override `own` without its `pdf`, each text the family `theme` gives that the override
/// does not as a comment, and all the words, those the override changes as values and the
/// others as comments with their built-in word.
fn texts_file(
    id: &str,
    lang: &str,
    theme: &Theme,
    own: Option<&VariantTheme>,
) -> Result<String, Error> {
    let own = own.cloned().unwrap_or_default();
    let mut text = format!(
        "# Texts and words of the {lang} language of profile {id}.\n\
         # `formwork profile theme set {id} --look theme.yaml` reads this file back and\n\
         # replaces this language's texts and words with it. Uncomment a line to change it.\n"
    );
    let rest = VariantTheme {
        words: IndexMap::new(),
        pdf: None,
        ..own.clone()
    };
    if rest != VariantTheme::default() {
        text += &variant_theme_to_yaml(&rest)?;
    }
    for (key, inherited, own) in [
        ("header", &theme.header, &own.header),
        ("footer", &theme.footer, &own.footer),
        ("notice", &theme.notice, &own.notice),
        ("cover_note", &theme.cover_note, &own.cover_note),
        ("closing", &theme.closing, &own.closing),
    ] {
        if let (Some(value), None) = (inherited, own) {
            text += &format!("# {key}: {} (from {THEME_RECORD})\n", one_line(value));
        }
    }
    // The words last, so the commented ones stay under `words:` when uncommented.
    let indent = if own.words.is_empty() {
        text += "# words:\n";
        "#   "
    } else {
        let words = VariantTheme {
            words: own.words.clone(),
            ..VariantTheme::default()
        };
        text += &variant_theme_to_yaml(&words)?;
        "  # "
    };
    for row in Words::new(&primary_subtag(lang), &IndexMap::new()).rows() {
        if !own.words.contains_key(row.key) {
            text += &format!("{indent}{}: {}\n", row.key, one_line(&row.text));
        }
    }
    Ok(text)
}

/// `text` on one line, to put in a YAML comment.
fn one_line(text: &str) -> String {
    text.replace('\n', " ")
}

/// The theme override of a language added as a copy of another, as the app makes it: the
/// texts and words are those of the source's language, so the new one has none of its own
/// and follows the family (SMP-19 names the words it lacks). `None` when nothing is left.
pub(crate) fn without_texts(theme: VariantTheme) -> Option<VariantTheme> {
    VariantTheme {
        header: None,
        footer: None,
        notice: None,
        cover_note: None,
        closing: None,
        words: IndexMap::new(),
        ..theme
    }
    .over(None)
}

/// Adds the language `lang` without a Word template to the installed profile `id`
/// (`profile variant add --no-template`, MCP `add_variant` with `no_template`): a copy of
/// the variant `copy_from`, else of the default one, with its fields, options, typography
/// and the settings of its theme override but its texts and words, and none of the Word settings (template, body location, version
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
        theme: source.theme.and_then(without_texts),
        unknown: source.unknown,
        ..Variant::theme_only(source.fields)
    };
    package.family.variants.insert(key, variant);
    let saved = save_with_flush_warning(store, &package)?;
    Ok(Output {
        value: saved.value,
        warnings: [package.warnings, saved.warnings].concat(),
    })
}
