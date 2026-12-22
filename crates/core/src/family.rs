//! Profile format 2: a profile is a family of language variants (SPEC §6.1, V3 D4, D5).
//!
//! The family holds the id, name, organization, kind, output name pattern, default
//! language and theme; each variant holds its own Word template and settings. The engines
//! never see a family: they convert with one variant merged with the family data, a
//! [`ProfilePackage`]. A language without a Word template has the theme only (V4-D12),
//! which makes the file format 3.

use std::collections::BTreeMap;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::archive::MEGABYTE;
use crate::layout::{Layout, PageNumbers};
use crate::profile::{
    Body, BodyStart, Field, OptionAliases, Options, PdfEngine, Profile, StyleRole, VersionTable,
    is_false,
};
use crate::theme::{Parts, Theme, VariantTheme, WORD_KEYS};
use crate::typography::Typography;
use crate::warning::{Output, Warning};
use crate::{Error, message};

mod hash;
mod mapping;
mod package;
mod previews;
mod read;
mod template;
mod yaml;

pub use mapping::{Mapping, VariantSettings};
pub use package::{FamilyPackage, VariantPackage, built_in_default, original_path};
pub use previews::{PreviewRecord, Previews, VariantPreviews};
pub use read::{PackageSummary, PreviewSummary};
pub use template::{primary_subtag, proofing_tag, template_lang};
pub use yaml::{
    UnknownKeys, YamlValue, merge_unknown_keys, needs_later_formwork, theme_from_yaml,
    theme_to_yaml, variant_theme_from_yaml, variant_theme_to_yaml,
};

/// The `format_version` of a `profile.yaml` whose every language has a Word template, so
/// that Formwork 3.x and 4.0 read it. A file without it is format 1, as written by
/// Formwork 2.0.0: one template, no variants.
pub const FORMAT_VERSION: u32 = 2;
/// The format of a profile with a language without a Word template, which only the theme
/// serves (V4-D12): only Formwork 4.1 or later reads it. The latest format this Formwork
/// reads.
pub const THEME_FORMAT_VERSION: u32 = 3;
/// The body location of a language without a Word template: never used, as only a Word
/// document has a body location.
const THEME_ONLY_BODY: Body = Body {
    start: BodyStart::ReplaceAll,
};

/// Language of a variant whose template states none (BCP 47 "undetermined").
pub const UNDETERMINED: &str = "und";

/// Name of the settings file inside a package.
pub const PROFILE_YAML: &str = "profile.yaml";
/// Folder of the preview images inside a package, one subfolder per variant.
const PREVIEWS: &str = "previews";
/// Folder of the templates inside a package.
const TEMPLATES: &str = "templates";
/// Folder of the original templates inside a package: the user's files as given, kept
/// next to the marked copies in `templates/` (4.1, PRF-10, PRF-11).
const ORIGINALS: &str = "originals";
/// Most bytes of one known package entry (`profile.yaml`, a template, a preview image):
/// more than any real template, and a bound on what a malformed package can make Formwork
/// read.
pub const MAX_ENTRY_BYTES: u64 = 100 * MEGABYTE;
/// Most bytes of all the package entries this Formwork does not know and of the theme
/// files, together (PRF-07).
pub const MAX_UNKNOWN_BYTES: u64 = 64 * MEGABYTE;
/// Share of [`MAX_UNKNOWN_BYTES`] past which a save warns (PRF-10): 80 %.
const NEAR_LIMIT_BYTES: u64 = MAX_UNKNOWN_BYTES / 5 * 4;
/// Most entries under `theme/` a package keeps (PRF-07).
pub const MAX_THEME_FILES: usize = 256;
/// Name of the preview record of a variant, next to its images.
pub const PREVIEW_RECORD: &str = "previews.yaml";
/// Most pages of a sample document kept as preview images (D11).
pub const PREVIEW_PAGES: usize = 4;
/// The first bytes of every PNG file.
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// A profile family, as stored in `profile.yaml` (format 2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfileFamily {
    /// Unique id, e.g. `corp`.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Organization the profile belongs to, e.g. `ACME` (D4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organization: Option<String>,
    /// Kind of document, e.g. `Report` (D4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Output file name pattern, e.g. `{title}-V{version}`, shared by every variant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_name: Option<String>,
    /// Key of the variant used when no language is asked for, or when the family lacks it.
    pub default_lang: String,
    /// When the family was last saved, in UTC (`2026-11-15T10:03:00Z`), set by
    /// [`crate::ProfileStore::save`]. Files saved before Formwork 3.0.0 have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modified: Option<String>,
    /// The theme part: one look for every language (V4-D12). `None` for a profile with
    /// Word templates only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<Theme>,
    /// Family keys this Formwork does not know, kept as read and written before the
    /// variants (PRF-06).
    #[serde(flatten, skip_deserializing)]
    pub unknown: UnknownKeys,
    /// The variants, keyed by language code (`fr`, `en`…), in `profile.yaml` order.
    pub variants: IndexMap<String, Variant>,
}

/// One language variant of a family: its Word template and how to fill it, and what its
/// theme output changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Variant {
    /// Path of the Word template inside the package, e.g. `templates/fr.docx`. `None` for
    /// a language with the theme only, which makes the file format 3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
    /// Path inside the package of the template as the user gave it, e.g.
    /// `originals/fr.docx`, kept next to the marked copy in `template` (4.1, D2). A key
    /// of its own, which Formwork 4.0 keeps as an unknown key and its file as an unknown
    /// entry. `None` for a variant that was never marked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original: Option<String>,
    /// Where the generated body goes in the template; set exactly when `template` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<Body>,
    /// Front matter key → place in the template, in `profile.yaml` order.
    #[serde(default)]
    pub fields: IndexMap<String, Field>,
    /// The template's version table, if it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version_table: Option<VersionTable>,
    /// Style name overrides; roles not listed use their default name.
    #[serde(default)]
    pub styles: BTreeMap<StyleRole, String>,
    /// Tool options for every document of this variant.
    #[serde(default)]
    pub options: Options,
    /// Typography rules set for this variant; unset rules follow its language (V3).
    #[serde(default, skip_serializing_if = "Typography::is_unset")]
    pub typography: Typography,
    /// Layout rules set for this variant; unset rules leave the template as it is (V4).
    #[serde(default, skip_serializing_if = "Layout::is_unset")]
    pub layout: Layout,
    /// Page numbers in the footer; unset settings leave the template as it is (4.1). A key
    /// of its own, which Formwork 4.0 keeps as an unknown key.
    #[serde(default, skip_serializing_if = "PageNumbers::is_unset")]
    pub page_numbers: PageNumbers,
    /// One proofing language: every style of the template in another language takes the
    /// document's, except code styles and styles that are not proofed (TPL-14). Off when
    /// absent; a key of its own, which Formwork 4.3 and older keep as an unknown key.
    #[serde(default, skip_serializing_if = "is_false")]
    pub align_proofing: bool,
    /// What this language changes in the family's theme: its header and footer, and
    /// whether its PDF comes from the theme. Only in a family with a theme.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<VariantTheme>,
    /// The option labels of other languages of the `choice:` fields (TPL-22).
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub option_aliases: OptionAliases,
    /// The document properties linked to the fields that show them (TPL-40). A key of its
    /// own, which Formwork 4.9 and older keep as an unknown key and convert without.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub linked_properties: Vec<String>,
    /// Variant keys this Formwork does not know, kept as read and written last (PRF-06).
    #[serde(flatten, skip_deserializing)]
    pub unknown: UnknownKeys,
}

impl Variant {
    /// A language without a Word template, which only the theme serves: these fields and
    /// every other setting unset.
    pub fn theme_only(fields: IndexMap<String, Field>) -> Self {
        Self {
            template: None,
            original: None,
            body: None,
            fields,
            version_table: None,
            styles: BTreeMap::new(),
            options: Options::default(),
            typography: Typography::default(),
            layout: Layout::default(),
            page_numbers: PageNumbers::default(),
            align_proofing: false,
            theme: None,
            option_aliases: OptionAliases::new(),
            linked_properties: Vec::new(),
            unknown: UnknownKeys::new(),
        }
    }
}

impl ProfileFamily {
    /// A family with one variant `lang`: the profile settings, with its id, name and
    /// output name pattern as the family's.
    pub fn single(profile: Profile, lang: String) -> Self {
        let mut family = Self {
            id: profile.id.clone(),
            name: String::new(),
            organization: None,
            kind: None,
            output_name: None,
            default_lang: lang.clone(),
            modified: None,
            theme: None,
            unknown: UnknownKeys::new(),
            variants: IndexMap::new(),
        };
        family.set_profile(&lang, profile);
        family
    }

    /// The key of the variant for the language tag `lang`, compared by primary subtag:
    /// `fr-FR` finds `fr`.
    pub fn variant_for(&self, lang: &str) -> Option<&str> {
        let wanted = primary_subtag(lang);
        self.variants
            .keys()
            .find(|key| primary_subtag(key) == wanted)
            .map(String::as_str)
    }

    /// The key of the variant for the language tag `lang`, else of the default one: a
    /// `lang` the family lacks falls back to the default with a PRF-03 warning naming both
    /// languages ([`FamilyPackage::resolve`]).
    fn chosen_key(&self, lang: Option<&str>) -> Output<String> {
        let mut warnings = Vec::new();
        let key = match lang.map(|lang| (lang, self.variant_for(lang))) {
            Some((_, Some(key))) => key,
            Some((lang, None)) => {
                warnings.push(Warning::new(message::prf_03_missing_lang(
                    &self.id,
                    lang,
                    &self.default_lang,
                )));
                &self.default_lang
            }
            None => &self.default_lang,
        };
        Output {
            value: key.to_owned(),
            warnings,
        }
    }

    /// The variant `lang` (a key of `variants`) merged with the family data; `None` when
    /// the family has no such variant.
    pub fn profile(&self, lang: &str) -> Option<Profile> {
        let variant = self.variants.get(lang)?.clone();
        Some(Profile {
            id: self.id.clone(),
            name: self.name.clone(),
            template: variant.template,
            output_name: self.output_name.clone(),
            body: variant.body.unwrap_or(THEME_ONLY_BODY),
            fields: variant.fields,
            version_table: variant.version_table,
            styles: variant.styles,
            options: variant.options,
            typography: variant.typography,
            layout: variant.layout,
            page_numbers: variant.page_numbers,
            align_proofing: variant.align_proofing,
            option_aliases: variant.option_aliases,
            linked_properties: variant.linked_properties,
        })
    }

    /// The option aliases the variant `lang` converts with (TPL-22): its own, then, for each
    /// checkbox field that another variant has with as many options, that variant's
    /// options and aliases, each naming the option at the same position. A value in any
    /// language then checks the same box. A label that is one of the variant's own
    /// options is no alias: the option wins. Aliases name the boxes of Word templates: a
    /// language without one has none, and gives none to the others.
    pub fn shared_aliases(&self, lang: &str) -> OptionAliases {
        let Some(variant) = self.variants.get(lang).filter(|v| v.template.is_some()) else {
            return OptionAliases::default();
        };
        let same = |a: &str, b: &str| a.trim().to_lowercase() == b.trim().to_lowercase();
        let mut aliases = variant.option_aliases.clone();
        for (key, field) in &variant.fields {
            let own = &field.options;
            if own.is_empty() {
                continue;
            }
            let entry = aliases.entry(key.clone()).or_default();
            let others = self.variants.iter().filter(|(l, _)| *l != lang);
            for (_, other) in others.filter(|(_, other)| other.template.is_some()) {
                let Some(theirs) = other.fields.get(key).map(|f| &f.options) else {
                    continue;
                };
                if theirs.len() != own.len() {
                    continue;
                }
                let labels = theirs.iter().cloned().zip(own.iter().cloned());
                let their_aliases = other.option_aliases.get(key).into_iter().flatten();
                let named = their_aliases.filter_map(|(alias, option)| {
                    let at = theirs.iter().position(|o| o == option)?;
                    Some((alias.clone(), own[at].clone()))
                });
                for (alias, option) in labels.chain(named) {
                    entry.entry(alias).or_insert(option);
                }
            }
            entry.retain(|alias, _| !own.iter().any(|option| same(option, alias)));
        }
        aliases.retain(|_, entry| !entry.is_empty());
        aliases
    }

    /// The default variant merged with the family data.
    pub fn default_profile(&self) -> Result<Profile, Error> {
        self.profile(&self.default_lang)
            .ok_or_else(|| self.no_default())
    }

    /// Stores an edited profile as the variant `lang`, adding it when missing. The family
    /// takes its name and output name pattern; the id, the variant's theme override, its original and
    /// the unknown keys stay. A language without a Word template keeps no body location.
    pub fn set_profile(&mut self, lang: &str, profile: Profile) {
        let Profile {
            name,
            template,
            output_name,
            body,
            fields,
            version_table,
            styles,
            options,
            typography,
            layout,
            page_numbers,
            align_proofing,
            option_aliases,
            linked_properties,
            ..
        } = profile;
        self.name = name;
        self.output_name = output_name;
        let (theme, original, unknown) = self
            .variants
            .get(lang)
            .map(|v| (v.theme.clone(), v.original.clone(), v.unknown.clone()))
            .unwrap_or_default();
        let body = template.is_some().then_some(body);
        self.variants.insert(
            lang.to_owned(),
            Variant {
                template,
                original,
                body,
                fields,
                version_table,
                styles,
                options,
                typography,
                layout,
                page_numbers,
                align_proofing,
                theme,
                option_aliases,
                linked_properties,
                unknown,
            },
        );
    }

    /// What the family can produce: Word documents when a language has a Word template,
    /// theme outputs when it has a theme.
    pub fn parts(&self) -> Parts {
        let word = self.variants.values().any(|v| v.template.is_some());
        Parts::of(word, self.theme.is_some())
    }

    /// What the variant `lang` (a key of `variants`) can produce; `None` when the family
    /// has no such variant.
    pub fn variant_parts(&self, lang: &str) -> Option<Parts> {
        let variant = self.variants.get(lang)?;
        Some(Parts::of(variant.template.is_some(), self.theme.is_some()))
    }

    /// The format of this family's `profile.yaml` (SPEC §6.1): [`FORMAT_VERSION`] while
    /// every language has a Word template, so that Formwork 3.x and 4.0 read it and use
    /// the Word part, else [`THEME_FORMAT_VERSION`].
    pub fn format_version(&self) -> u32 {
        if self.variants.values().all(|v| v.template.is_some()) {
            FORMAT_VERSION
        } else {
            THEME_FORMAT_VERSION
        }
    }

    /// One SMP-04 warning per theme setting this Formwork does not know, in the family's
    /// theme and in each variant's override: they are kept, but have no effect.
    pub fn theme_warnings(&self) -> Vec<Warning> {
        let family = self.theme.iter().flat_map(Theme::unknown_keys);
        let variants = self
            .variants
            .values()
            .filter_map(|variant| variant.theme.as_ref())
            .flat_map(|theme| {
                let words = theme
                    .words
                    .keys()
                    .filter(|key| !WORD_KEYS.contains(&key.as_str()))
                    .map(|key| format!("words.{key}"));
                theme.unknown.keys().cloned().chain(words)
            });
        family
            .chain(variants)
            .map(|key| Warning::new(message::smp_04_unknown_key(&self.id, &key)))
            .collect()
    }

    /// Fails unless the family has a variant, its default language names one, and each
    /// variant can produce something: a Word template with its body location, or the
    /// family's theme. A theme override needs that theme, and the theme PDF default lives
    /// under the variant's `theme`, never in `options.pdf_engine`, which 4.0 refuses; nor
    /// does `options.pdf_engine` name ONLYOFFICE, which 4.9 refuses. So every profile file
    /// Formwork writes reads in 4.9.
    fn check(&self) -> Result<(), Error> {
        if self.variants.is_empty() {
            return Err(Error::Profile(format!(
                "profile {} has no variant",
                self.id
            )));
        }
        if !self.variants.contains_key(&self.default_lang) {
            return Err(self.no_default());
        }
        let has_theme = self.theme.is_some();
        for (lang, variant) in &self.variants {
            let problem = match variant {
                Variant { template: None, .. } if !has_theme => {
                    "has no Word template, and the profile has no theme"
                }
                Variant {
                    template: Some(_),
                    body: None,
                    ..
                } => "has a Word template but no body location (body.start)",
                Variant { theme: Some(_), .. } if !has_theme => {
                    "has a theme override, but the profile has no theme"
                }
                _ => match engine_option_problem(&variant.options) {
                    Some(problem) => problem,
                    None => continue,
                },
            };
            return Err(Error::Profile(format!(
                "variant {lang} of profile {} {problem}",
                self.id
            )));
        }
        Ok(())
    }

    fn no_default(&self) -> Error {
        Error::Profile(format!(
            "profile {} has no variant {:?}, its default_lang",
            self.id, self.default_lang
        ))
    }
}

/// Why `options` cannot hold their `pdf_engine`, if they cannot: the theme PDF
/// (`pdf_engine: theme`, or `typst` as 3.x and 4.0 spelled it), which Formwork 4.0 refuses
/// in a profile and whose default is `theme: { pdf: default }`; or ONLYOFFICE, which
/// Formwork 4.9 refuses and which the conversion chooses instead.
fn engine_option_problem(options: &Options) -> Option<&'static str> {
    match options.pdf_engine? {
        PdfEngine::Theme => Some(
            "cannot ask for the theme in options.pdf_engine (typst or theme); set \
             `theme: { pdf: default }` on the variant instead",
        ),
        PdfEngine::Onlyoffice => Some(
            "cannot set options.pdf_engine to onlyoffice, which Formwork 4.9 cannot read in a \
             profile; choose ONLYOFFICE for the conversion instead (`--pdf-engine onlyoffice`, \
             MCP `pdf_engine` or the app's Settings)",
        ),
        PdfEngine::Auto | PdfEngine::Word | PdfEngine::Libreoffice => None,
    }
}

/// Fails when `options` hold a `pdf_engine` a profile cannot ([`engine_option_problem`]).
/// `lang` names the variant.
fn refuse_engine_option(options: &Options, lang: Option<&str>) -> Result<(), Error> {
    let Some(problem) = engine_option_problem(options) else {
        return Ok(());
    };
    let variant = lang.map_or_else(
        || "the variant".to_owned(),
        |lang| format!("the {lang} variant"),
    );
    Err(Error::Profile(format!("{variant} {problem}")))
}

#[cfg(test)]
mod tests;
