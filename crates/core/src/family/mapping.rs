//! An edited `profile.yaml`: a whole family, or the settings of one variant.

use std::collections::BTreeMap;

use indexmap::IndexMap;
use serde::Deserialize;

use super::yaml::{Unknown, UnknownKeys, merge_unknown_keys, newer_format, read_family};
use super::{
    FORMAT_VERSION, PROFILE_YAML, ProfileFamily, THEME_FORMAT_VERSION, Variant,
    refuse_engine_option,
};
use crate::Error;
use crate::layout::{Layout, PageNumbers};
use crate::profile::{Body, Field, OptionAliases, Options, StyleRole, VersionTable};
use crate::theme::VariantTheme;
use crate::typography::Typography;

/// An edited `profile.yaml`, to save over an installed profile (`formwork profile save`,
/// MCP `save_profile`).
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::large_enum_variant,
    reason = "a mapping is read once per save; boxing the family would change a public type"
)]
pub enum Mapping {
    /// The settings of one variant. Family keys in the file (`id`, `name`, `output_name`…)
    /// are ignored, since a variant mapping changes only that variant.
    Variant(VariantSettings),
    /// A whole family, in format 2.
    Family(ProfileFamily),
}

/// The settings of one variant in an edited mapping, without its template: the installed
/// variant keeps its own, and each part the mapping leaves out (`None`) keeps its installed
/// value, so `typography:` alone changes only the typography, and `layout:` alone only the
/// layout. A part set to null counts as left out, except `version_table`, where null
/// removes the table. Other keys, such as the family keys of a format 1 file, are ignored,
/// and the installed variant keeps the keys this Formwork does not know.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct VariantSettings {
    /// Where the generated body goes in the template.
    pub body: Option<Body>,
    /// Front matter key → place in the template.
    pub fields: Option<IndexMap<String, Field>>,
    /// The version table; `Some(None)` (`version_table: null`) removes it.
    #[serde(default, deserialize_with = "present")]
    pub version_table: Option<Option<VersionTable>>,
    /// Style name overrides.
    pub styles: Option<BTreeMap<StyleRole, String>>,
    /// Tool options.
    pub options: Option<Options>,
    /// Typography rules.
    pub typography: Option<Typography>,
    /// Layout rules.
    pub layout: Option<Layout>,
    /// Page numbers in the footer.
    pub page_numbers: Option<PageNumbers>,
    /// One proofing language across the template's styles.
    pub align_proofing: Option<bool>,
    /// The theme override; `Some(None)` (`theme: null`) removes it, and so does an override
    /// that sets nothing (`theme: {}`, [`VariantTheme::over`]).
    #[serde(default, deserialize_with = "present")]
    pub theme: Option<Option<VariantTheme>>,
    /// The option labels of other languages of the `choice:` fields.
    pub option_aliases: Option<OptionAliases>,
    /// The document properties linked to the fields that show them.
    pub linked_properties: Option<Vec<String>>,
    /// Keys this Formwork does not know, from a whole family read by [`Mapping::from_yaml`]:
    /// each replaces the installed key of that name.
    #[serde(skip)]
    pub unknown: UnknownKeys,
}

/// Reads a key that is present, `null` included, as `Some`: a missing key stays `None`.
fn present<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

impl VariantSettings {
    /// The `installed` variant with these settings: its template, the parts left out and
    /// its unknown keys that these settings do not hold stay as installed.
    pub fn apply(self, installed: &Variant) -> Variant {
        let installed = installed.clone();
        Variant {
            unknown: merge_unknown_keys(installed.unknown, self.unknown),
            template: installed.template,
            original: installed.original,
            body: self.body.or(installed.body),
            fields: self.fields.unwrap_or(installed.fields),
            version_table: self.version_table.unwrap_or(installed.version_table),
            styles: self.styles.unwrap_or(installed.styles),
            options: self.options.unwrap_or(installed.options),
            typography: self.typography.unwrap_or(installed.typography),
            layout: self.layout.unwrap_or(installed.layout),
            page_numbers: self.page_numbers.unwrap_or(installed.page_numbers),
            align_proofing: self.align_proofing.unwrap_or(installed.align_proofing),
            theme: match self.theme {
                Some(Some(edited)) => edited.over(installed.theme),
                Some(None) => None,
                None => installed.theme,
            },
            option_aliases: self.option_aliases.unwrap_or(installed.option_aliases),
            linked_properties: (self.linked_properties).unwrap_or(installed.linked_properties),
        }
    }

    /// Whether the mapping sets no part at all.
    pub(super) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The keys a file of variant settings can set, in order, as serde reads them: a new
    /// setting is named wherever they are listed.
    pub(super) fn keys() -> &'static [&'static str] {
        let mut keys: &'static [&'static str] = &[];
        // The reader stops once it has the keys, so the error is expected.
        let _ = Self::deserialize(StructKeys(&mut keys));
        keys
    }
}

/// A deserializer that only records the keys of the struct asked of it.
struct StructKeys<'k>(&'k mut &'static [&'static str]);

impl<'de> serde::Deserializer<'de> for StructKeys<'_> {
    type Error = serde::de::value::Error;

    fn deserialize_any<V: serde::de::Visitor<'de>>(self, _: V) -> Result<V::Value, Self::Error> {
        Err(serde::de::Error::custom("not a struct"))
    }

    fn deserialize_struct<V: serde::de::Visitor<'de>>(
        self,
        _: &'static str,
        fields: &'static [&'static str],
        _: V,
    ) -> Result<V::Value, Self::Error> {
        *self.0 = fields;
        Err(serde::de::Error::custom("keys recorded"))
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf
        option unit unit_struct newtype_struct seq tuple tuple_struct map enum identifier
        ignored_any
    }
}

/// Every part of `variant`, as when a whole family is saved. A theme override it leaves
/// out keeps the installed one, as its unknown keys do.
impl From<Variant> for VariantSettings {
    fn from(variant: Variant) -> Self {
        Self {
            body: variant.body,
            fields: Some(variant.fields),
            version_table: Some(variant.version_table),
            styles: Some(variant.styles),
            options: Some(variant.options),
            typography: Some(variant.typography),
            layout: Some(variant.layout),
            page_numbers: Some(variant.page_numbers),
            align_proofing: Some(variant.align_proofing),
            theme: variant.theme.map(Some),
            option_aliases: Some(variant.option_aliases),
            linked_properties: Some(variant.linked_properties),
            unknown: variant.unknown,
        }
    }
}

impl Mapping {
    /// Reads an edited `profile.yaml`: a family when it has `format_version: 2` or `3`, or
    /// `variants`, as `formwork profile show` prints it, with the keys this Formwork does
    /// not know, else the settings of one variant ([`Mapping::Variant`]), of which there
    /// must be at least one. JSON is YAML, so MCP mappings are read here too. A later
    /// format fails with [`Error::Unsupported`] (PRF-06).
    pub fn from_yaml(yaml: &str) -> Result<Self, Error> {
        /// What tells the two forms apart.
        #[derive(Deserialize)]
        struct Shape {
            #[serde(default)]
            format_version: Option<u32>,
            #[serde(default)]
            variants: Option<serde::de::IgnoredAny>,
        }
        let parse_error = |e: serde_saphyr::Error| Error::Profile(format!("{PROFILE_YAML}: {e}"));
        let shape: Shape = serde_saphyr::from_str(yaml).map_err(parse_error)?;
        match shape.format_version {
            Some(version) if version > THEME_FORMAT_VERSION => Err(newer_format(version)),
            Some(FORMAT_VERSION | THEME_FORMAT_VERSION) => Self::family(yaml),
            _ if shape.variants.is_some() => Self::family(yaml),
            _ => {
                /// The unknown keys of the theme override.
                #[derive(Deserialize)]
                struct Override {
                    #[serde(default)]
                    theme: Option<Unknown<VariantTheme>>,
                }
                let mut settings: VariantSettings =
                    serde_saphyr::from_str(yaml).map_err(parse_error)?;
                if settings.is_empty() {
                    return Err(Error::Profile(format!(
                        "{PROFILE_YAML} sets nothing: give a whole profile with `variants`, \
                         or variant settings ({})",
                        VariantSettings::keys().join(", ")
                    )));
                }
                let unknown = serde_saphyr::from_str::<Override>(yaml).map_err(parse_error)?;
                if let (Some(Some(theme)), Some(unknown)) = (&mut settings.theme, unknown.theme) {
                    theme.unknown = unknown.keys;
                }
                if let Some(options) = &settings.options {
                    refuse_engine_option(options, None)?;
                }
                Ok(Self::Variant(settings))
            }
        }
    }

    /// A whole family read from an edited `profile.yaml`; an option that asks for the theme
    /// PDF or ONLYOFFICE is refused, as new input.
    pub(super) fn family(yaml: &str) -> Result<Self, Error> {
        let family = read_family(yaml.as_bytes(), serde_saphyr::from_slice(yaml.as_bytes()))
            .map_err(|e| Error::Profile(format!("{PROFILE_YAML}: {e}")))?;
        for (lang, variant) in &family.variants {
            refuse_engine_option(&variant.options, Some(lang))?;
        }
        Ok(Self::Family(family))
    }
}
