//! Dates of a document: the date formats of fields, reading a date in the forms accepted,
//! writing it in the document's language, and Word's date pictures.

use super::FrontMatter;
use crate::message;
use crate::profile::{Field, Profile};
use crate::{Output, Warning};

/// Date formats contain `d` or `M`; version formats (`x.yz`) do not.
pub fn is_date_format(format: &str) -> bool {
    format.contains(['d', 'M'])
}

/// The date format a field shows its `source` key with, or `None` when it shows no date:
/// its own date `format`, else for the `date` key the document or profile `date_format`.
/// A free-text field ([`is_free_text`]) shows none: its value is shown as written.
pub fn field_date_format<'a>(
    profile: &'a Profile,
    front_matter: &'a FrontMatter,
    field: &'a Field,
    source: &str,
) -> Option<&'a str> {
    match (field.format.as_deref(), source) {
        (Some(format), _) => Some(format).filter(|f| is_date_format(f)),
        (None, "date") => front_matter
            .formwork
            .date_format
            .as_deref()
            .or(profile.options.date_format.as_deref()),
        (None, _) => None,
    }
}

/// A free-text field: its `format` is empty (`format: ""`), so its value is shown exactly
/// as written, never read as a date, even for the `date` key (FMT-07).
pub fn is_free_text(field: &Field) -> bool {
    field.format.as_deref().is_some_and(|f| f.trim().is_empty())
}

pub(super) fn format_date_value(
    value: &str,
    format: &str,
    lang: Option<&str>,
    warnings: &mut Vec<Warning>,
) -> String {
    if value.is_empty() {
        return value.to_string();
    }
    let date = format_date(value, format, lang);
    warnings.extend(date.warnings);
    date.value
}

/// The language month and day names follow: the document's `lang`, else the language of
/// the profile variant when Formwork has names for it (D9). `None` means English.
pub fn date_lang<'a>(document: Option<&'a str>, variant: &'a str) -> Option<&'a str> {
    document.or_else(|| date_names(Some(variant)).map(|_| variant))
}

/// Formats a date with a format such as `dd/MM/yyyy` or `EEEE d MMMM yyyy`, month and day
/// names following the language tag `lang` (FMT-07, TPL-05, D9). The date may be written
/// in any form [`read_date`] accepts, ISO `YYYY-MM-DD` among them.
///
/// A language without names falls back to English, and a date or format that cannot be
/// used gives the date as written; both raise an FMT-07 warning, the second one naming
/// the forms that work ([`date_forms`]).
pub fn format_date(date: &str, format: &str, lang: Option<&str>) -> Output<String> {
    let mut warnings = Vec::new();
    let names = date_names(lang);
    let uses_names = date_parts(format)
        .iter()
        .any(|part| matches!(part, DatePart::Run('M', 3 | 4) | DatePart::Run('E', _)));
    if names.is_none() && uses_names {
        warnings.push(Warning::new(message::fmt_07_no_months(format!("{lang:?}"))));
    }
    let names = names.unwrap_or(&NAMES[0].1);
    let shown =
        read_date(date, format, lang).and_then(|iso| apply_date_format(&iso, format, names, lang));
    let value = match shown {
        Some(shown) => shown,
        None => {
            let forms = date_forms(format, lang).join(", ");
            warnings.push(Warning::new(if is_ambiguous(date, lang) {
                message::fmt_07_ambiguous_date(format!("{date:?}"), forms)
            } else {
                message::fmt_07_bad_date(format!("{date:?}"), format!("{format:?}"), forms)
            }));
            date.to_string()
        }
    };
    Output { value, warnings }
}

/// Reads a date as people write it to ISO `YYYY-MM-DD` (FMT-07): ISO, the display `format`
/// of its field, or a form usual in the language `lang` (the document `lang`, else the
/// variant language; `None` is English): `03/12/2026`, `3/12/2026`, `03.12.2026`,
/// `3 décembre 2026` and `1er décembre 2026` in French; `3 December 2026`,
/// `December 3, 2026`, `December 3 2026` and `3 Dec 2026` in English; `03.12.2026` and
/// `3. Dezember 2026` in German; `3 de diciembre de 2026` in Spanish; `d MMMM yyyy` in
/// every language with month names. English reads a numeric date only when day and
/// month cannot be swapped: `15/01/2026` is the 15th of January, `03/12/2026` could be
/// either day. `None` when `text` is none of these or not a real date, such as
/// `31/02/2026`.
pub fn read_date(text: &str, format: &str, lang: Option<&str>) -> Option<String> {
    let text = match lang.map(primary_subtag) {
        Some(primary) if primary.eq_ignore_ascii_case("fr") => first_of_month(text),
        _ => text.to_owned(),
    };
    input_formats(format, lang)
        .into_iter()
        .find_map(|form| parse_date(&text, form, lang))
        .or_else(|| unambiguous_numeric(&text, lang))
}

/// An English `dd/MM/yyyy` date whose day is above 12, so that it cannot be read the
/// other way round, as ISO.
fn unambiguous_numeric(date: &str, lang: Option<&str>) -> Option<String> {
    let english = lang.map_or("en", primary_subtag).eq_ignore_ascii_case("en");
    if !english || parse_date(date, "MM/dd/yyyy", lang).is_some() {
        return None;
    }
    parse_date(date, "dd/MM/yyyy", lang)
}

/// `text` with the French ordinal `1er` (the first of the month) written `1`.
fn first_of_month(text: &str) -> String {
    text.split_whitespace()
        .map(|word| if word == "1er" { "1" } else { word })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether `date` is an English numeric date that reads with day and month either way,
/// both 12 or less.
fn is_ambiguous(date: &str, lang: Option<&str>) -> bool {
    lang.map_or("en", primary_subtag).eq_ignore_ascii_case("en")
        && ["dd/MM/yyyy", "MM/dd/yyyy"]
            .iter()
            .all(|form| parse_date(date, form, lang).is_some())
}

/// The forms [`read_date`] accepts for a field shown as `format`, each written with the
/// same day, e.g. `2026-12-31`, `31/12/2026`, `31 décembre 2026`; for messages and help.
pub fn date_forms(format: &str, lang: Option<&str>) -> Vec<String> {
    /// A day whose day and month cannot be swapped.
    const EXAMPLE: &str = "2026-12-31";
    let names = date_names(lang).unwrap_or(&NAMES[0].1);
    let mut forms: Vec<String> = Vec::new();
    for form in input_formats(format, lang) {
        if let Some(example) = apply_date_format(EXAMPLE, form, names, lang)
            && !forms.contains(&example)
        {
            forms.push(example);
        }
    }
    forms
}

/// The formats [`read_date`] tries, in order: ISO, the field `format`, then the usual
/// forms of the language `lang`.
fn input_formats<'a>(format: &'a str, lang: Option<&str>) -> Vec<&'a str> {
    let usual: &[&str] = match lang.map_or("en", primary_subtag) {
        primary if primary.eq_ignore_ascii_case("fr") => {
            &["dd/MM/yyyy", "dd.MM.yyyy", "d MMMM yyyy"]
        }
        primary if primary.eq_ignore_ascii_case("en") => {
            &["d MMMM yyyy", "MMMM d, yyyy", "MMMM d yyyy", "d MMM yyyy"]
        }
        primary if primary.eq_ignore_ascii_case("de") => {
            &["dd.MM.yyyy", "d. MMMM yyyy", "d MMMM yyyy"]
        }
        primary if primary.eq_ignore_ascii_case("es") => &["d 'de' MMMM 'de' yyyy", "d MMMM yyyy"],
        _ if date_names(lang).is_some() => &["d MMMM yyyy"],
        _ => &[],
    };
    let mut formats = vec!["yyyy-MM-dd", format.trim()];
    formats.extend(usual);
    formats
}

/// The primary subtag of a language tag: `fr` for `fr-FR`.
fn primary_subtag(tag: &str) -> &str {
    tag.split(['-', '_']).next().unwrap_or("")
}

/// Month and weekday names of one language, as written in dates.
struct DateNames {
    /// `MMMM`: January first.
    months: [&'static str; 12],
    /// `MMM`: January first.
    short_months: [&'static str; 12],
    /// `EEEE`: Monday first.
    weekdays: [&'static str; 7],
    /// `EEE`: Monday first.
    short_weekdays: [&'static str; 7],
}

/// The names of each language Formwork writes dates in, by primary subtag; English first.
const NAMES: [(&str, DateNames); 7] = [
    (
        "en",
        DateNames {
            months: [
                "January",
                "February",
                "March",
                "April",
                "May",
                "June",
                "July",
                "August",
                "September",
                "October",
                "November",
                "December",
            ],
            short_months: [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ],
            weekdays: [
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "Friday",
                "Saturday",
                "Sunday",
            ],
            short_weekdays: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
        },
    ),
    (
        "fr",
        DateNames {
            months: [
                "janvier",
                "février",
                "mars",
                "avril",
                "mai",
                "juin",
                "juillet",
                "août",
                "septembre",
                "octobre",
                "novembre",
                "décembre",
            ],
            short_months: [
                "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.",
                "nov.", "déc.",
            ],
            weekdays: [
                "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche",
            ],
            short_weekdays: ["lun.", "mar.", "mer.", "jeu.", "ven.", "sam.", "dim."],
        },
    ),
    (
        "de",
        DateNames {
            months: [
                "Januar",
                "Februar",
                "März",
                "April",
                "Mai",
                "Juni",
                "Juli",
                "August",
                "September",
                "Oktober",
                "November",
                "Dezember",
            ],
            short_months: [
                "Jan.", "Feb.", "März", "Apr.", "Mai", "Juni", "Juli", "Aug.", "Sept.", "Okt.",
                "Nov.", "Dez.",
            ],
            weekdays: [
                "Montag",
                "Dienstag",
                "Mittwoch",
                "Donnerstag",
                "Freitag",
                "Samstag",
                "Sonntag",
            ],
            short_weekdays: ["Mo.", "Di.", "Mi.", "Do.", "Fr.", "Sa.", "So."],
        },
    ),
    (
        "es",
        DateNames {
            months: [
                "enero",
                "febrero",
                "marzo",
                "abril",
                "mayo",
                "junio",
                "julio",
                "agosto",
                "septiembre",
                "octubre",
                "noviembre",
                "diciembre",
            ],
            short_months: [
                "ene.", "feb.", "mar.", "abr.", "may.", "jun.", "jul.", "ago.", "sept.", "oct.",
                "nov.", "dic.",
            ],
            weekdays: [
                "lunes",
                "martes",
                "miércoles",
                "jueves",
                "viernes",
                "sábado",
                "domingo",
            ],
            short_weekdays: ["lun.", "mar.", "mié.", "jue.", "vie.", "sáb.", "dom."],
        },
    ),
    (
        "it",
        DateNames {
            months: [
                "gennaio",
                "febbraio",
                "marzo",
                "aprile",
                "maggio",
                "giugno",
                "luglio",
                "agosto",
                "settembre",
                "ottobre",
                "novembre",
                "dicembre",
            ],
            short_months: [
                "gen", "feb", "mar", "apr", "mag", "giu", "lug", "ago", "set", "ott", "nov", "dic",
            ],
            weekdays: [
                "lunedì",
                "martedì",
                "mercoledì",
                "giovedì",
                "venerdì",
                "sabato",
                "domenica",
            ],
            short_weekdays: ["lun", "mar", "mer", "gio", "ven", "sab", "dom"],
        },
    ),
    (
        "nl",
        DateNames {
            months: [
                "januari",
                "februari",
                "maart",
                "april",
                "mei",
                "juni",
                "juli",
                "augustus",
                "september",
                "oktober",
                "november",
                "december",
            ],
            short_months: [
                "jan.", "feb.", "mrt.", "apr.", "mei", "jun.", "jul.", "aug.", "sep.", "okt.",
                "nov.", "dec.",
            ],
            weekdays: [
                "maandag",
                "dinsdag",
                "woensdag",
                "donderdag",
                "vrijdag",
                "zaterdag",
                "zondag",
            ],
            short_weekdays: ["ma", "di", "wo", "do", "vr", "za", "zo"],
        },
    ),
    (
        "pt",
        DateNames {
            months: [
                "janeiro",
                "fevereiro",
                "março",
                "abril",
                "maio",
                "junho",
                "julho",
                "agosto",
                "setembro",
                "outubro",
                "novembro",
                "dezembro",
            ],
            short_months: [
                "jan.", "fev.", "mar.", "abr.", "mai.", "jun.", "jul.", "ago.", "set.", "out.",
                "nov.", "dez.",
            ],
            weekdays: [
                "segunda-feira",
                "terça-feira",
                "quarta-feira",
                "quinta-feira",
                "sexta-feira",
                "sábado",
                "domingo",
            ],
            short_weekdays: ["seg.", "ter.", "qua.", "qui.", "sex.", "sáb.", "dom."],
        },
    ),
];

/// Month and day names for a language tag such as `fr-FR`; `None` when Formwork has no
/// names for it. A missing tag means English.
fn date_names(lang: Option<&str>) -> Option<&'static DateNames> {
    let primary = lang.map_or("en", primary_subtag);
    NAMES
        .iter()
        .find(|(code, _)| code.eq_ignore_ascii_case(primary))
        .map(|(_, names)| names)
}

/// Formats an ISO `YYYY-MM-DD` date with `d`, `dd`, `M`, `MM`, `MMM`, `MMMM`, `yy`, `yyyy`,
/// `EEE` and `EEEE` ([`date_parts`]). Other characters are copied. `None` when the date is
/// not a real ISO date or the format has an unsupported letter run.
///
/// In French, a one-letter day of the 1st shown with a month name is `1er`, as French Word
/// writes it (`1er septembre 2026`); `dd` and numeric dates keep the digits.
fn apply_date_format(
    iso: &str,
    format: &str,
    names: &DateNames,
    lang: Option<&str>,
) -> Option<String> {
    let mut parts = iso.split('-');
    let year: u32 = parts.next()?.parse().ok().filter(|_| iso.len() == 10)?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;
    let weekday = weekday(year, month, day)?;
    let month_index = month as usize - 1;
    let parts = date_parts(format);
    let french = lang.is_some_and(|tag| primary_subtag(tag).eq_ignore_ascii_case("fr"));
    let ordinal = french && day == 1 && parts.contains(&DatePart::Run('M', 4));

    let mut out = String::new();
    for part in parts {
        match part {
            DatePart::Literal(c) => out.push(c),
            DatePart::Run('d', 1) if ordinal => out.push_str("1er"),
            DatePart::Run('d', 1) => out.push_str(&day.to_string()),
            DatePart::Run('d', 2) => out.push_str(&format!("{day:02}")),
            DatePart::Run('M', 1) => out.push_str(&month.to_string()),
            DatePart::Run('M', 2) => out.push_str(&format!("{month:02}")),
            DatePart::Run('M', 3) => out.push_str(names.short_months[month_index]),
            DatePart::Run('M', 4) => out.push_str(names.months[month_index]),
            DatePart::Run('y', 2) => out.push_str(&format!("{:02}", year % 100)),
            DatePart::Run('y', 4) => out.push_str(&format!("{year:04}")),
            DatePart::Run('E', 1..=3) => out.push_str(names.short_weekdays[weekday]),
            DatePart::Run('E', 4) => out.push_str(names.weekdays[weekday]),
            DatePart::Run(..) => return None,
        }
    }
    Some(out)
}

/// Reads a date shown with a format such as `EEEE d MMMM yyyy` back to ISO `YYYY-MM-DD`,
/// as [`format_date`] wrote it (SPEC §8, WRD-11).
///
/// Names follow `lang` (English when it has none), then every other language Formwork
/// writes, and ignore case. A space matches any whitespace, and a day or month may have
/// one digit. A weekday must be the weekday of the date: it is checked, never trusted.
/// A format without a day (`MM/yy`, `MMMM yyyy`) reads as the first of the month, one
/// without a month as January. `None` when `text` does not fit the format, has no year
/// or is not a real date.
pub fn parse_date(text: &str, format: &str, lang: Option<&str>) -> Option<String> {
    let first = date_names(lang).unwrap_or(&NAMES[0].1);
    std::iter::once(first)
        .chain(NAMES.iter().map(|(_, names)| names))
        .find_map(|names| parse_with(text, format, names))
}

/// [`parse_date`] with the names of one language.
fn parse_with(text: &str, format: &str, names: &DateNames) -> Option<String> {
    let mut rest = text.trim();
    let (mut year, mut month, mut day, mut weekday_read) = (None, None, None, None);
    for part in date_parts(format.trim()) {
        match part {
            DatePart::Literal(c) if c.is_whitespace() => rest = rest.trim_start(),
            DatePart::Literal(c) => rest = rest.strip_prefix(c)?,
            DatePart::Run('d', 1 | 2) => day = Some(digits(&mut rest, 1, 2)?),
            DatePart::Run('M', 1 | 2) => month = Some(digits(&mut rest, 1, 2)?),
            DatePart::Run('M', 3) => month = Some(name(&mut rest, &names.short_months)? + 1),
            DatePart::Run('M', 4) => month = Some(name(&mut rest, &names.months)? + 1),
            DatePart::Run('E', 1..=3) => {
                weekday_read = Some(name(&mut rest, &names.short_weekdays)?);
            }
            DatePart::Run('E', 4) => weekday_read = Some(name(&mut rest, &names.weekdays)?),
            DatePart::Run('y', 2) => year = Some(2000 + digits(&mut rest, 2, 2)?),
            DatePart::Run('y', 4) => year = Some(digits(&mut rest, 4, 4)?),
            DatePart::Run(..) => return None,
        }
    }
    // A format without a day (`MM/yy`) or a month shows their first one.
    let (year, month, day) = (year?, month.unwrap_or(1), day.unwrap_or(1));
    let weekday = weekday(year, month, day)?;
    let weekday_fits = weekday_read.is_none_or(|read| read as usize == weekday);
    (rest.is_empty() && weekday_fits).then(|| format!("{year:04}-{month:02}-{day:02}"))
}

/// The weekday of a date, Monday = 0; `None` when the date does not exist.
fn weekday(year: u32, month: u32, day: u32) -> Option<usize> {
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days_in_month = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    if !(1..=days_in_month).contains(&day) {
        return None;
    }
    // Days since 1970-01-01, a Thursday (Howard Hinnant's `days_from_civil`).
    let (month, day) = (i64::from(month), i64::from(day));
    let year = i64::from(year) - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let shifted_month = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    usize::try_from((days + 3).rem_euclid(7)).ok()
}

/// Takes the longest of `names` that starts `rest`, ignoring case, and returns its index.
fn name(rest: &mut &str, names: &[&str]) -> Option<u32> {
    let (index, len) = names
        .iter()
        .enumerate()
        .filter_map(|(i, name)| {
            let len = rest
                .char_indices()
                .nth(name.chars().count())
                .map_or(rest.len(), |(at, _)| at);
            (rest[..len].to_lowercase() == name.to_lowercase()).then_some((i, len))
        })
        .max_by_key(|&(_, len)| len)?;
    *rest = &rest[len..];
    u32::try_from(index).ok()
}

/// One piece of a date format: a run of a format letter such as `MMMM`, or another character.
#[derive(Clone, Copy, PartialEq)]
enum DatePart {
    Run(char, usize),
    Literal(char),
}

/// The LDML date format of a Word date picker format (`w:dateFormat`), as a field takes it
/// from a template's date control (TPL-05): `ddd` and `dddd` (weekday names) become `EEE`
/// and `EEEE`, `y` and `yy` become `yy`, a longer year `yyyy`; `d`, `M`, `MMM`, `MMMM` and
/// literal text are the same in both. `M/d/yyyy` stays `M/d/yyyy`, `dddd d MMMM yyyy`
/// gives `EEEE d MMMM yyyy`. Formwork writes no times: Word's time letters (`H`, `h`,
/// `m`, `s`) are kept as text, with a warning (FMT-07).
pub fn word_to_ldml(format: &str) -> Output<String> {
    let value = write_date_format(date_parts(format).into_iter().map(|part| match part {
        DatePart::Run('y', 1 | 2) => DatePart::Run('y', 2),
        DatePart::Run('y', _) => DatePart::Run('y', 4),
        other => other,
    }));
    // Text between single quotes is literal: every other piece is outside them.
    let shows_time = format
        .split('\'')
        .step_by(2)
        .any(|unquoted| unquoted.contains(['H', 'h', 'm', 's']));
    let warnings = shows_time
        .then(|| Warning::new(message::fmt_07_time(format!("{format:?}"))))
        .into_iter()
        .collect();
    Output { value, warnings }
}

/// The Word date picker format (`w:dateFormat`) of an LDML date format, the reverse of
/// [`word_to_ldml`]: `EEEE` gives `dddd`, a shorter weekday `ddd`.
pub fn ldml_to_word(format: &str) -> String {
    write_date_format(date_parts(format).into_iter().map(|part| match part {
        DatePart::Run('E', 4..) => DatePart::Run('d', 4),
        DatePart::Run('E', _) => DatePart::Run('d', 3),
        other => other,
    }))
}

/// A date format written from its pieces: letter text between single quotes, so that it
/// reads back as the same pieces.
fn write_date_format(parts: impl Iterator<Item = DatePart>) -> String {
    let mut out = String::new();
    let mut quoted = String::new();
    let flush = |out: &mut String, quoted: &mut String| {
        if !quoted.is_empty() {
            out.push_str(&format!("'{quoted}'"));
            quoted.clear();
        }
    };
    for part in parts {
        match part {
            DatePart::Literal(c) if c.is_alphabetic() => quoted.push(c),
            DatePart::Literal(c) => {
                flush(&mut out, &mut quoted);
                out.push(c);
            }
            DatePart::Run(letter, len) => {
                flush(&mut out, &mut quoted);
                out.extend(std::iter::repeat_n(letter, len));
            }
        }
    }
    flush(&mut out, &mut quoted);
    out
}

/// The pieces of a date format, in order. Format letters are `d`, `M`, `y` and `E`; text
/// between single quotes is literal, as in `d 'de' MMMM`. Word's weekday letters `ddd`
/// and `dddd`, which LDML lacks, read as `EEE` and `EEEE`, so a format copied from a Word
/// date control works too.
fn date_parts(format: &str) -> Vec<DatePart> {
    let mut parts = Vec::new();
    let mut chars = format.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\'' {
            parts.extend(
                chars
                    .by_ref()
                    .take_while(|&c| c != '\'')
                    .map(DatePart::Literal),
            );
            continue;
        }
        if !matches!(c, 'd' | 'M' | 'y' | 'E') {
            parts.push(DatePart::Literal(c));
            continue;
        }
        let mut run = 1;
        while chars.next_if_eq(&c).is_some() {
            run += 1;
        }
        parts.push(match (c, run) {
            ('d', 3) => DatePart::Run('E', 3),
            ('d', 4..) => DatePart::Run('E', 4),
            _ => DatePart::Run(c, run),
        });
    }
    parts
}

/// Takes `min` to `max` ASCII digits from the start of `rest`, as a number.
fn digits(rest: &mut &str, min: usize, max: usize) -> Option<u32> {
    let len = rest
        .bytes()
        .take(max)
        .take_while(u8::is_ascii_digit)
        .count();
    let number = rest[..len].parse().ok().filter(|_| len >= min)?;
    *rest = &rest[len..];
    Some(number)
}

#[cfg(test)]
mod tests;
