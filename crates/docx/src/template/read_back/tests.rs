//! Tests of reading field values back from Word.

use formwork_core::{Warning, message};

use super::list::{Item, Origin, fold, lenient, most_parts, split_known, split_list};
use super::{in_plain_mode, read_dates};

#[test]
fn wrd_09_plain_mode_warns_what_it_leaves_out_or_guesses() {
    let cases = [
        message::wrd_11_bad_date("date", "\"soon\"", "dd/MM/yyyy"),
        message::wrd_11_no_option("access", "choice:Access"),
        message::wrd_11_several_options("access", "choice:Access"),
        message::wrd_11_several_values("release", "version"),
        message::wrd_11_conflict("client", "client", "\"A\"", "\"B\""),
        message::wrd_11_split("tags", "tags", "\"Paris, France\"", 2),
        message::wrd_11_history_row(2),
        message::wrd_11_history_date(2, "\"soon\"", "MM/yyyy"),
    ];
    for text in cases {
        let plain = in_plain_mode(Warning::new(text.clone())).expect("a warning");
        assert_eq!(plain.id, "WRD-09", "{}", text.key());
        // The same arguments, so none is lost on the way.
        let names = [
            "field", "key", "target", "value", "format", "kept", "other", "text", "count", "row",
        ];
        for name in names {
            assert_eq!(plain.text.arg(name), text.arg(name), "{}", text.key());
        }
    }
    // A value read is what plain mode is for, so it warns nothing.
    let read = message::wrd_11_set("status", "status", "\"Final\"");
    assert_eq!(in_plain_mode(Warning::new(read)), None);
    let added = message::wrd_11_history_added("\"1.1\"");
    assert_eq!(in_plain_mode(Warning::new(added)), None);
}

#[test]
fn fmt_06_lists_split_with_their_separator() {
    let split = |value, separator| split_list(value, lenient(separator));
    let and = split("Alexandre Martin and Paul Durand", " and ");
    assert_eq!(and, ["Alexandre Martin", "Paul Durand"]);
    let comma = split("Jean Dupont,Marie Martin ,  Paul Durand", ", ");
    assert_eq!(comma, ["Jean Dupont", "Marie Martin", "Paul Durand"]);
    let slash = split("Jean Dupont / Marie Martin", " / ");
    assert_eq!(slash, ["Jean Dupont", "Marie Martin"]);
}

#[test]
fn tpl_41_a_date_holding_the_separator_stays_whole() {
    let dates = |value| read_dates(value, ", ", "MMMM d, yyyy", Some("en"));
    let two = dates("December 3, 2026, January 4, 2027");
    assert_eq!(two.unwrap(), ["2026-12-03", "2027-01-04"]);
    assert_eq!(dates("December 3, 2026, soon"), None);
}

/// The items of `value` split at `, `, those not in `held` or `offered` marked `?`.
fn cut(value: &str, held: &[&str], offered: &[&str]) -> Vec<String> {
    let origins = [(offered, Origin::Offered), (held, Origin::Held)];
    let known = origins
        .into_iter()
        .flat_map(|(values, origin)| values.iter().map(move |v| (fold(v), origin)))
        .collect();
    let shown = |item: Item| item.text + if item.known { "" } else { "?" };
    let items = split_known(value, ", ", &known);
    items.into_iter().map(shown).collect()
}

#[test]
fn tpl_41_the_longest_known_values_win_in_any_order() {
    // Every order of the options gives the same items.
    for options in [
        ["A", "B, C", "A, B, C"],
        ["A, B, C", "A", "B, C"],
        ["B, C", "A, B, C", "A"],
    ] {
        assert_eq!(cut("A, B, C, D", &[], &options), ["A, B, C", "D?"]);
        assert_eq!(cut("B, C, A", &[], &options), ["B, C", "A"]);
    }
    // Known values that overlap: the cut that leaves nothing unknown.
    assert_eq!(cut("A, B, C", &[], &["A, B", "A", "B, C"]), ["A", "B, C"]);
    // Two values the document held apart are not the option that joins them.
    assert_eq!(cut("A, B, C", &["A", "B"], &["A, B"]), ["A", "B", "C?"]);
    // Case and spaces do not count, and the text stays as typed.
    assert_eq!(cut("a,  b, C", &["A, B"], &[]), ["a,  b", "C?"]);
    assert_eq!(cut("A, , B, ", &["A, B"], &[]), ["A?", "B?"]);
}

#[test]
fn tpl_41_only_runs_as_long_as_a_known_value_are_tried() {
    let long = "Paris, a long value of many letters, France";
    let known = [long, "Lyon"].map(|value| (fold(value), Origin::Offered));
    let known = known.into_iter().collect();
    assert_eq!(most_parts(&known, ", "), 3);
    // One per line: the letters and commas of a value do not count.
    assert_eq!(most_parts(&known, "\n"), 1);
    assert_eq!(most_parts(&[].into(), "\n"), 1);
}

#[test]
fn tpl_41_lists_of_values_without_commas_split_as_before() {
    const WORDS: [&str; 7] = ["Lyon", "1,5", "a b", "", " Nice ", "Lyon", "É,"];
    const KNOWN: [&str; 4] = ["Lyon", "1,5", "Paris, France", "Nice, Lyon, Oslo"];
    for list in 0..7_usize.pow(4) {
        let values = [1, 7, 49, 343].map(|power| WORDS[list / power % 7]);
        let text = values.join(", ");
        let items = cut(&text, &KNOWN[..2], &KNOWN[2..]);
        let items: Vec<&str> = items.iter().map(|i| i.trim_end_matches('?')).collect();
        assert_eq!(items, split_list(&text, ", "), "{text:?}");
    }
}
