//! Reading and writing `profile.yaml`: the keys this Formwork does not know are kept, a
//! later format is refused, and theme records read and write on their own.

use std::cell::Cell;
use std::fmt;
use std::marker::PhantomData;

use indexmap::IndexMap;
use serde::de::{DeserializeOwned, IgnoredAny, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, de};

use super::{PROFILE_YAML, ProfileFamily, THEME_FORMAT_VERSION, Variant};
use crate::profile::PdfEngine;
use crate::theme::{
    CustomFiles, HtmlSettings, Theme, ThemeFonts, ThemeRecord, ThemeToc, VariantTheme,
    with_theme_records,
};
use crate::warning::Warning;
use crate::{Error, message};

/// The keys of a `profile.yaml` record that this Formwork does not read, with their values,
/// in file order: what a later Formwork added (V4 F0). Loading, editing and saving keep
/// them, and they count in the profile hash. Only the family, the variants and the `theme`
/// records (with the records nested in the family's) keep them; inside the other records
/// this Formwork reads (`body`, `fields`, `options`…), an unknown key is ignored and dropped
/// on save, as before.
pub type UnknownKeys = IndexMap<String, YamlValue>;

/// A YAML value kept as read, to be written back. A value reads back the same, but the
/// writer chooses its form: quotes, flow or block style, and `1.10` becomes `1.1`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum YamlValue {
    /// `null` or `~`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// A whole number.
    Integer(i64),
    /// A whole number too large for [`YamlValue::Integer`].
    Unsigned(u64),
    /// A number with a fraction.
    Float(f64),
    /// A string.
    Text(String),
    /// A sequence.
    List(Vec<YamlValue>),
    /// A mapping with string keys, in file order.
    Map(IndexMap<String, YamlValue>),
}

impl<'de> Deserialize<'de> for YamlValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(YamlValueVisitor)
    }
}

/// Reads any YAML value as a [`YamlValue`].
struct YamlValueVisitor;

impl<'de> Visitor<'de> for YamlValueVisitor {
    type Value = YamlValue;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a YAML value")
    }

    fn visit_unit<E: de::Error>(self) -> Result<YamlValue, E> {
        Ok(YamlValue::Null)
    }

    fn visit_none<E: de::Error>(self) -> Result<YamlValue, E> {
        Ok(YamlValue::Null)
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<YamlValue, D::Error> {
        YamlValue::deserialize(deserializer)
    }

    fn visit_bool<E: de::Error>(self, value: bool) -> Result<YamlValue, E> {
        Ok(YamlValue::Bool(value))
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<YamlValue, E> {
        Ok(YamlValue::Integer(value))
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<YamlValue, E> {
        Ok(i64::try_from(value).map_or(YamlValue::Unsigned(value), YamlValue::Integer))
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<YamlValue, E> {
        Ok(YamlValue::Float(value))
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<YamlValue, E> {
        Ok(YamlValue::Text(value.to_owned()))
    }

    fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<YamlValue, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element()? {
            items.push(item);
        }
        Ok(YamlValue::List(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<YamlValue, A::Error> {
        let mut entries = IndexMap::new();
        while let Some((key, value)) = map.next_entry()? {
            entries.insert(key, value);
        }
        Ok(YamlValue::Map(entries))
    }
}

/// The `installed` unknown keys, each replaced by the `edited` one of the same name, then
/// the other `edited` keys: an edit made by a Formwork that does not know them, or that
/// leaves them out, never removes them.
pub fn merge_unknown_keys(installed: UnknownKeys, edited: UnknownKeys) -> UnknownKeys {
    let mut keys = installed;
    keys.extend(edited);
    keys
}

/// Reads the `format_version` of a `profile.yaml`, before the rest.
#[derive(Deserialize)]
pub(super) struct Format {
    #[serde(default)]
    pub(super) format_version: Option<u32>,
}

/// Reads a family `theme` record on its own, as `formwork profile show` prints the value
/// of `theme:`, with the keys this Formwork does not know (SMP-04). JSON is YAML too.
pub fn theme_from_yaml(yaml: &str) -> Result<Theme, Error> {
    let parse_error = |e: serde_saphyr::Error| Error::Profile(format!("theme: {e}"));
    let mut theme: Theme = serde_saphyr::from_str(yaml).map_err(parse_error)?;
    serde_saphyr::from_str::<ThemeUnknown>(yaml)
        .map_err(parse_error)?
        .keep_in(&mut theme);
    Ok(theme)
}

/// A family `theme` record as YAML, as [`theme_from_yaml`] reads it back, unknown keys
/// last.
pub fn theme_to_yaml(theme: &Theme) -> Result<String, Error> {
    serde_saphyr::to_string(theme).map_err(|e| Error::Profile(format!("theme: {e}")))
}

/// A language's `theme` override on its own, as `formwork profile theme export` writes it
/// to `texts/<lang>.yaml`, with the keys this Formwork does not know (SMP-04). A file with
/// no setting, such as one of comments only, is an empty override.
pub fn variant_theme_from_yaml(yaml: &str) -> Result<VariantTheme, Error> {
    let parse_error = |e: serde_saphyr::Error| Error::Profile(format!("theme texts: {e}"));
    if yaml.lines().all(|line| {
        let line = line.trim();
        line.is_empty() || line.starts_with('#')
    }) {
        return Ok(VariantTheme::default());
    }
    let mut theme: VariantTheme = serde_saphyr::from_str(yaml).map_err(parse_error)?;
    theme.unknown = serde_saphyr::from_str::<Unknown<VariantTheme>>(yaml)
        .map_err(parse_error)?
        .keys;
    Ok(theme)
}

/// A language's `theme` override as YAML, as [`variant_theme_from_yaml`] reads it back,
/// unknown keys last.
pub fn variant_theme_to_yaml(theme: &VariantTheme) -> Result<String, Error> {
    serde_saphyr::to_string(theme).map_err(|e| Error::Profile(format!("theme texts: {e}")))
}

/// Leaves unset each variant option `pdf_engine` a profile cannot hold, with a PRF-09
/// warning each: the theme, which Formwork 3.x and 4.0 saved as `typst` from an edited
/// mapping and 4.0 refuses there, or ONLYOFFICE, which 4.9 refuses, in a file written by
/// hand. The next save drops it.
pub(super) fn drop_engine_options(family: &mut ProfileFamily) -> Vec<Warning> {
    let mut warnings = Vec::new();
    for (lang, variant) in &mut family.variants {
        let text = match variant.options.pdf_engine {
            Some(PdfEngine::Theme) => message::prf_09_theme_engine(&family.id, lang),
            Some(PdfEngine::Onlyoffice) => message::prf_09_onlyoffice_engine(&family.id, lang),
            _ => continue,
        };
        variant.options.pdf_engine = None;
        warnings.push(Warning::new(text));
    }
    warnings
}

/// What a `profile.yaml` holds besides what [`ProfileFamily`] reads: its `format_version`
/// and the keys this Formwork does not know, on the family, on each variant and in their
/// `theme` records. One pass reads them all.
pub(super) type Extras = Unknown<ProfileFamily, FamilyExtras>;

/// The keys of a family that hold more keys to keep, and its `format_version`.
#[derive(Default)]
pub(super) struct FamilyExtras {
    pub(super) format_version: Option<u32>,
    theme: Option<ThemeUnknown>,
    variants: IndexMap<String, VariantExtras>,
}

impl Nested for FamilyExtras {
    fn read<'de, A: MapAccess<'de>>(&mut self, key: &str, map: &mut A) -> Result<bool, A::Error> {
        match key {
            "format_version" => self.format_version = map.next_value()?,
            "theme" => self.theme = map.next_value()?,
            "variants" => self.variants = map.next_value()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}

/// The unknown keys of a variant and of its `theme` override.
type VariantExtras = Unknown<Variant, VariantThemeExtras>;

/// The `theme` override of a variant, which holds more keys to keep.
#[derive(Default)]
pub(super) struct VariantThemeExtras(Option<Unknown<VariantTheme>>);

impl Nested for VariantThemeExtras {
    fn read<'de, A: MapAccess<'de>>(&mut self, key: &str, map: &mut A) -> Result<bool, A::Error> {
        if key != "theme" {
            return Ok(false);
        }
        self.0 = map.next_value()?;
        Ok(true)
    }
}

/// Reads a format 2 or 3 `profile.yaml`, with the keys this Formwork does not know
/// (`extras`, read from the same text) on the family, on each variant and in their `theme`
/// records. A mapping the family cannot be read from fails with the error of that reading,
/// before any error of `extras`.
pub(super) fn read_family(
    yaml: &[u8],
    extras: Result<Extras, serde_saphyr::Error>,
) -> Result<ProfileFamily, serde_saphyr::Error> {
    let mut family: ProfileFamily = serde_saphyr::from_slice(yaml)?;
    let extras = extras?;
    family.unknown = extras.keys;
    let FamilyExtras {
        theme, variants, ..
    } = extras.nested;
    if let (Some(theme), Some(unknown)) = (family.theme.as_mut(), theme) {
        unknown.keep_in(theme);
    }
    for (lang, extra) in variants {
        let Some(variant) = family.variants.get_mut(&lang) else {
            continue;
        };
        variant.unknown = extra.keys;
        if let (Some(theme), Some(unknown)) = (variant.theme.as_mut(), extra.nested.0) {
            theme.unknown = unknown.keys;
        }
    }
    Ok(family)
}

/// Makes `ThemeUnknown` from the list of the records nested in the family `theme` record.
macro_rules! theme_unknown {
    ($($field:ident: $record:ty),*) => {
        /// The keys of a family `theme` mapping this Formwork does not know: its own, and
        /// those of the records nested in it (SMP-04).
        #[derive(Deserialize)]
        struct ThemeUnknown {
            #[serde(flatten)]
            keys: Unknown<Theme>,
            $(#[serde(default)]
            $field: Option<Unknown<$record>>,)*
        }

        impl ThemeUnknown {
            /// Puts the keys into `theme`, read from the same mapping.
            fn keep_in(self, theme: &mut Theme) {
                theme.unknown = self.keys.keys;
                $(if let (Some(record), Some(unknown)) = (theme.$field.as_mut(), self.$field) {
                    *record.unknown_mut() = unknown.keys;
                })*
            }
        }
    };
}

with_theme_records!(theme_unknown);

/// The keys of a YAML mapping that the derived `Deserialize` of `T` does not read, with
/// their values. `format_version` is never one: Formwork writes it apart from the family.
/// `nested` reads in the same pass the keys that hold more keys to keep.
pub(super) struct Unknown<T, N = ()> {
    pub(super) keys: UnknownKeys,
    pub(super) nested: N,
    record: PhantomData<T>,
}

/// Reads the keys of a mapping that [`Unknown`] leaves to its caller.
trait Nested {
    /// Reads the value of `key` from `map` and returns true, or returns false and leaves
    /// the value when `key` is not one of its own.
    fn read<'de, A: MapAccess<'de>>(&mut self, key: &str, map: &mut A) -> Result<bool, A::Error>;
}

impl Nested for () {
    fn read<'de, A: MapAccess<'de>>(&mut self, _: &str, _: &mut A) -> Result<bool, A::Error> {
        Ok(false)
    }
}

impl<'de, T: DeserializeOwned, N: Nested + Default> Deserialize<'de> for Unknown<T, N> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        /// Sorts the keys of the mapping into nested, known and unknown.
        struct UnknownVisitor<N>(&'static [&'static str], PhantomData<N>);

        impl<'de, N: Nested + Default> Visitor<'de> for UnknownVisitor<N> {
            type Value = (UnknownKeys, N);

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a mapping")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut keys = UnknownKeys::new();
                let mut nested = N::default();
                while let Some(key) = map.next_key::<String>()? {
                    if nested.read(&key, &mut map)? {
                        continue;
                    }
                    if key == "format_version" || self.0.contains(&key.as_str()) {
                        map.next_value::<IgnoredAny>()?;
                    } else {
                        keys.insert(key, map.next_value()?);
                    }
                }
                Ok((keys, nested))
            }
        }
        let visitor = UnknownVisitor(known_keys::<T>(), PhantomData);
        let (keys, nested) = deserializer.deserialize_map(visitor)?;
        Ok(Self {
            keys,
            nested,
            record: PhantomData,
        })
    }
}

/// The keys the derived `Deserialize` of the struct `T` reads. Serde names them when it
/// asks for a struct, so the list can never drift from the fields.
pub(super) fn known_keys<T: DeserializeOwned>() -> &'static [&'static str] {
    /// A deserializer that only records the field names it is asked for.
    struct FieldNames<'a>(&'a Cell<&'static [&'static str]>);

    impl<'de> Deserializer<'de> for FieldNames<'_> {
        type Error = de::value::Error;

        fn deserialize_struct<V: Visitor<'de>>(
            self,
            _name: &'static str,
            fields: &'static [&'static str],
            _visitor: V,
        ) -> Result<V::Value, Self::Error> {
            self.0.set(fields);
            Err(de::Error::custom("field names only"))
        }

        fn deserialize_any<V: Visitor<'de>>(self, _visitor: V) -> Result<V::Value, Self::Error> {
            Err(de::Error::custom("not a struct"))
        }

        serde::forward_to_deserialize_any! {
            bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes
            byte_buf option unit unit_struct newtype_struct seq tuple tuple_struct map enum
            identifier ignored_any
        }
    }
    let names = Cell::new(&[][..]);
    // The error is expected: only the names matter.
    let _ = T::deserialize(FieldNames(&names));
    names.get()
}

/// Whether `error` says that a profile needs a later Formwork: its format is newer than
/// [`THEME_FORMAT_VERSION`] (PRF-06).
pub fn needs_later_formwork(error: &Error) -> bool {
    matches!(error, Error::Unsupported(text) if text.key() == message::unsupported_newer_format(0, 0).key())
}

/// The error for a `profile.yaml` of a later format than this Formwork reads (PRF-06).
pub(super) fn newer_format(version: u32) -> Error {
    Error::Unsupported(message::unsupported_newer_format(
        version,
        THEME_FORMAT_VERSION,
    ))
}

/// `profile.yaml` for `family`, in its format ([`ProfileFamily::format_version`]).
pub(super) fn yaml_of(family: &ProfileFamily) -> Result<String, Error> {
    family.check()?;
    let body = serde_saphyr::to_string(family)
        .map_err(|e| Error::Profile(format!("{PROFILE_YAML}: {e}")))?;
    Ok(format!(
        "format_version: {}\n{body}",
        family.format_version()
    ))
}
