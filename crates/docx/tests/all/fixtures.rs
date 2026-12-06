//! Checks run on every fixture of `tests/fixtures/`.

use crate::common;

use common::{Fixture, check_fixtures, markdown_round_trip};

/// Every fixture follows the layout of `tests/fixtures/README.md`.
#[test]
fn fixtures_are_well_formed() {
    check_fixtures(well_formed);
}

/// Markdown → model → Markdown keeps the model, and gives `expected.md` when present.
/// Front matter fixtures (`fmt`) are left out: the round trip covers bodies only.
#[test]
fn markdown_round_trip_keeps_the_model() {
    check_fixtures(|fixture| {
        if fixture.category == "fmt" {
            return Ok(());
        }
        markdown_round_trip(fixture)
    });
}

/// Folder name is `<ID>-<slug>` with ID `ABC-01`, the category is the lowercase
/// ID prefix, and `input.md` exists.
fn well_formed(fixture: &Fixture) -> Result<(), String> {
    let mut parts = fixture.name.splitn(3, '-');
    let (prefix, number, slug) = (
        parts.next().unwrap_or_default(),
        parts.next().unwrap_or_default(),
        parts.next().unwrap_or_default(),
    );
    let valid_id = prefix.len() == 3
        && prefix.chars().all(|c| c.is_ascii_uppercase())
        && number.len() == 2
        && number.chars().all(|c| c.is_ascii_digit());
    let valid_slug = !slug.is_empty()
        && slug
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !valid_id || !valid_slug {
        return Err("folder name must be `<ID>-<slug>`, e.g. `INL-02-run-edge-spaces`".into());
    }
    if fixture.category != prefix.to_lowercase() {
        return Err(format!("must sit in category `{}`", prefix.to_lowercase()));
    }
    if !fixture.input().is_file() {
        return Err("missing input.md".into());
    }
    Ok(())
}
