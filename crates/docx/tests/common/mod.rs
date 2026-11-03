//! Fixture harness shared by integration tests. Layout: `tests/fixtures/README.md`.

use std::fs;
use std::path::{Path, PathBuf};

use formwork_docx::{emit_markdown, parse_markdown};

/// One fixture folder: `tests/fixtures/<category>/<ID>-<slug>/`.
pub struct Fixture {
    /// Category folder name, e.g. `inl`.
    pub category: String,
    /// Fixture folder name, e.g. `INL-02-run-edge-spaces`.
    pub name: String,
    /// Path of the fixture folder.
    pub dir: PathBuf,
}

impl Fixture {
    /// The Markdown input of the fixture.
    pub fn input(&self) -> PathBuf {
        self.dir.join("input.md")
    }
}

/// Lists every fixture, sorted by path. An empty corpus gives an empty list.
pub fn fixtures() -> Vec<Fixture> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    let mut fixtures = Vec::new();
    for category in subdirectories(&root) {
        for dir in subdirectories(&category) {
            fixtures.push(Fixture {
                category: file_name(&category),
                name: file_name(&dir),
                dir,
            });
        }
    }
    fixtures
}

/// Runs `check` on every fixture and panics with the list of failures.
pub fn check_fixtures(check: impl Fn(&Fixture) -> Result<(), String>) {
    let failures: Vec<String> = fixtures()
        .iter()
        .filter_map(|fixture| {
            check(fixture)
                .err()
                .map(|error| format!("{}/{}: {error}", fixture.category, fixture.name))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Markdown body → model → Markdown body → model: both models must be equal, and
/// the emitted Markdown must match `expected.md` when the fixture has one.
/// Bodies only: fixtures checked here have no front matter.
// `expect` would fail in `fixtures.rs`, the test binary that uses it.
#[allow(dead_code, reason = "unused by the docx_round_trip test binary")]
pub fn markdown_round_trip(fixture: &Fixture) -> Result<(), String> {
    let source = fs::read_to_string(fixture.input()).map_err(|error| error.to_string())?;
    let first = parse_markdown(&source).value;
    let emitted = emit_markdown(&first).value;
    let second = parse_markdown(&emitted).value;
    if first != second {
        return Err(format!(
            "model changed after the round trip\nemitted:\n{emitted}\nbefore: {first:#?}\nafter: {second:#?}"
        ));
    }
    let expected_path = fixture.dir.join("expected.md");
    if expected_path.exists() {
        let expected = fs::read_to_string(&expected_path).map_err(|error| error.to_string())?;
        if emitted != expected {
            return Err(format!(
                "emitted Markdown differs from expected.md\nemitted:\n{emitted}\nexpected:\n{expected}"
            ));
        }
    }
    Ok(())
}

/// Sorted subfolders of `dir`; none when `dir` does not exist.
fn subdirectories(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .map(|entry| entry.expect("readable fixture folder").path())
        .filter(|path| path.is_dir())
        .collect();
    dirs.sort();
    dirs
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .expect("folder name")
        .to_string_lossy()
        .into_owned()
}
