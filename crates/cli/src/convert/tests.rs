//! Tests of the `--set` values.

use super::*;

#[test]
fn tpl_41_a_repeated_set_gives_one_value_per_line_only_for_several_values() {
    let pair = |key: &str, value: &str| (key.to_owned(), value.to_owned());
    let several = ["related".to_owned()];
    let values = explicit_values(
        vec![
            pair("related", "Plan"),
            pair("title", "Spec"),
            pair("related", "Budget"),
        ],
        &several,
    )
    .unwrap();
    assert_eq!(values["related"], "Plan\nBudget");
    assert_eq!(values["title"], "Spec");
    // A key holding one value given twice is refused, not joined or replaced.
    let refused = explicit_values(vec![pair("date", "A"), pair("date", "B")], &several);
    let error = refused.unwrap_err();
    assert!(matches!(error, Error::Usage(_)), "{error}");
    assert_eq!(error.text().arg("key"), Some("date"));
}
