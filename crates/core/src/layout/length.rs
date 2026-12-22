//! The measures of the layout rules, lengths and line spacing, as written in
//! `profile.yaml`.

use serde::{Deserialize, Deserializer, Serialize};

/// Twips in a centimetre, as Word rounds them.
const TWIPS_PER_CM: f64 = 1440.0 / 2.54;

/// A line spacing from 1 to 3 times single spacing, with at most two decimals (`1.15`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "f64", into = "f64")]
pub struct LineSpacing(u16);

/// A length in a profile: a number with at most two decimals and a unit, `cm`, `mm`, `pt`
/// or `in` (`1.25cm`, `6pt`). It is written back as read, without trailing zeros.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Length {
    /// The number, in hundredths of `unit`.
    pub(super) hundredths: u32,
    /// The unit it was written in.
    unit: LengthUnit,
}

/// The unit of a [`Length`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LengthUnit {
    Cm,
    Mm,
    Pt,
    In,
}

impl LineSpacing {
    /// The spacing as `w:line` with `w:lineRule="auto"`: 240 is single spacing.
    pub fn line(self) -> u32 {
        (u32::from(self.0) * 240).div_ceil(100)
    }
}

impl TryFrom<f64> for LineSpacing {
    type Error = String;

    fn try_from(spacing: f64) -> Result<Self, Self::Error> {
        let hundredths = (spacing * 100.0).round();
        if !(1.0..=3.0).contains(&spacing) {
            Err(format!("line_spacing: {spacing} is not between 1 and 3"))
        } else if (spacing * 100.0 - hundredths).abs() > 1e-6 {
            Err(format!(
                "line_spacing: {spacing} has more than two decimals"
            ))
        } else {
            Ok(Self(hundredths as u16))
        }
    }
}

impl From<LineSpacing> for f64 {
    fn from(spacing: LineSpacing) -> Self {
        f64::from(spacing.0) / 100.0
    }
}

impl Length {
    /// A length of `twips`, in centimetres rounded to hundredths, as a report shows it.
    pub fn from_twips(twips: u32) -> Self {
        Self {
            hundredths: (f64::from(twips) * 100.0 / TWIPS_PER_CM).round() as u32,
            unit: LengthUnit::Cm,
        }
    }

    /// The length in twips, rounded.
    pub fn twips(self) -> u32 {
        let per_unit = match self.unit {
            LengthUnit::Cm => TWIPS_PER_CM,
            LengthUnit::Mm => TWIPS_PER_CM / 10.0,
            LengthUnit::Pt => 20.0,
            LengthUnit::In => 1440.0,
        };
        (f64::from(self.hundredths) * per_unit / 100.0).round() as u32
    }

    /// Reads `text` as a length of at most `max`; an error names `key`, the rule it belongs
    /// to.
    fn parse(key: &str, text: &str, max: Length) -> Result<Self, String> {
        let invalid = || format!("{key}: `{text}` is not a length such as 1.25cm, 12pt or 0.5in");
        let trimmed = text.trim();
        let split = trimmed
            .find(|c: char| c.is_ascii_alphabetic())
            .ok_or_else(invalid)?;
        let (number, unit) = trimmed.split_at(split);
        let unit = match unit {
            "cm" => LengthUnit::Cm,
            "mm" => LengthUnit::Mm,
            "pt" => LengthUnit::Pt,
            "in" => LengthUnit::In,
            _ => return Err(invalid()),
        };
        let (whole, decimals) = number
            .trim_end()
            .split_once('.')
            .unwrap_or((number.trim_end(), ""));
        let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
        if whole.is_empty() || !digits(whole) || !digits(decimals) || decimals.len() > 2 {
            return Err(invalid());
        }
        let whole: u32 = whole.parse().map_err(|_| invalid())?;
        let decimals: u32 = format!("{decimals:0<2}").parse().map_err(|_| invalid())?;
        let length = Self {
            hundredths: whole
                .checked_mul(100)
                .and_then(|value| value.checked_add(decimals))
                .ok_or_else(invalid)?,
            unit,
        };
        if length.twips() > max.twips() {
            return Err(format!("{key}: {length} is not between 0 and {max}"));
        }
        Ok(length)
    }

    /// `whole` centimetres.
    const fn cm(whole: u32) -> Self {
        Self {
            hundredths: whole * 100,
            unit: LengthUnit::Cm,
        }
    }
}

impl std::fmt::Display for Length {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let unit = match self.unit {
            LengthUnit::Cm => "cm",
            LengthUnit::Mm => "mm",
            LengthUnit::Pt => "pt",
            LengthUnit::In => "in",
        };
        let (whole, decimals) = (self.hundredths / 100, self.hundredths % 100);
        match decimals {
            0 => write!(f, "{whole}{unit}"),
            _ if decimals % 10 == 0 => write!(f, "{whole}.{}{unit}", decimals / 10),
            _ => write!(f, "{whole}.{decimals:02}{unit}"),
        }
    }
}

impl Serialize for Length {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// Reads `body.first_line_indent`.
pub(super) fn first_line_indent<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Length>, D::Error> {
    length(deserializer, "first_line_indent", Length::cm(5))
}

/// Reads `tables.cell_padding.horizontal`.
pub(super) fn cell_padding_horizontal<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Length>, D::Error> {
    length(deserializer, "cell_padding.horizontal", Length::cm(2))
}

/// Reads `tables.cell_padding.vertical`.
pub(super) fn cell_padding_vertical<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Length>, D::Error> {
    length(deserializer, "cell_padding.vertical", Length::cm(2))
}

/// Reads the length of the rule `key`, at most `max`, failing with an error that names it.
/// A bare `0` needs no unit.
pub(super) fn length<'de, D: Deserializer<'de>>(
    deserializer: D,
    key: &str,
    max: Length,
) -> Result<Option<Length>, D::Error> {
    Option::<String>::deserialize(deserializer)?
        .map(|text| match text.trim() {
            "0" => Ok(Length::cm(0)),
            _ => Length::parse(key, &text, max),
        })
        .transpose()
        .map_err(serde::de::Error::custom)
}
