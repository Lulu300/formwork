#!/usr/bin/env bash
# Writes the documents the DOCX validity checks open (SPEC §15): every fixture in
# tests/fixtures/, converted with the built-in default profile (CLI of the cargo profile
# below, release by default, throwaway
# FORMWORK_HOME), plus the synthetic test templates and the documents made from them, the
# documents with page numbers in the footer (crates/docx/examples/page_numbers.rs), the
# template with every Word content control and a document made from it
# (crates/docx/examples/controls.rs), the synthetic template of the marking cases, plain
# and marked, and a document made from it (crates/docx/examples/marks.rs), and the
# torture corpus (tests/fixtures/torture/) converted with both of its profiles by its test
# (crates/cli/tests/all/torture.rs), which leaves out the known LibreOffice and schema failures.
#
# Usage: scripts/convert-fixtures.sh <folder>
# Environment: FORMWORK_CARGO_PROFILE (default `release`; CI sets `dev` to reuse the debug
# build its tests already made).
# Writes `<name>.docx` files into <folder>. A conversion that fails is named on stderr
# (`FAIL <name>: …`), and the script then exits with 1.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
folder=${1:?usage: scripts/convert-fixtures.sh <folder>}
mkdir -p "$folder"
FORMWORK_HOME=$(mktemp -d -t formwork-XXXX)
export FORMWORK_HOME
trap 'rm -rf "$FORMWORK_HOME"' EXIT

profile=${FORMWORK_CARGO_PROFILE:-release}
# The `dev` profile builds into target/debug.
formwork="$root/target/$([[ $profile == dev ]] && echo debug || echo "$profile")/formwork"
echo "Building the $profile CLI and the templates example..."
cargo build --quiet --profile "$profile" -p formwork --manifest-path "$root/Cargo.toml"
cargo run --quiet -p formwork-ops --example templates --manifest-path "$root/Cargo.toml" -- "$folder"
cargo run --quiet -p formwork-docx --example page_numbers --manifest-path "$root/Cargo.toml" -- "$folder"
cargo run --quiet -p formwork-docx --example controls --manifest-path "$root/Cargo.toml" -- "$folder"
cargo run --quiet -p formwork-docx --example marks --manifest-path "$root/Cargo.toml" -- "$folder"

failures=0
echo "Converting the torture corpus..."
if ! FORMWORK_TORTURE_DOCX="$folder" cargo test --quiet -p formwork --test all torture:: \
    --manifest-path "$root/Cargo.toml" >"$folder/torture.log" 2>&1; then
    echo "FAIL torture corpus: see the test output below" >&2
    cat "$folder/torture.log" >&2
    failures=$((failures + 1))
fi
rm -f "$folder/torture.log"
for input in "$root"/tests/fixtures/*/*/input.md; do
    name=$(basename "$(dirname "$input")")
    status=0
    # Fixtures have no front matter; the default profile requires a title.
    "$formwork" convert "$input" -o "$folder/$name.docx" --set "title=$name" >/dev/null 2>&1 || status=$?
    # Exit 2 is a conversion with warnings, which fixtures are written to trigger.
    if [[ $status -ne 0 && $status -ne 2 ]]; then
        echo "FAIL $name: formwork convert exited with $status" >&2
        failures=$((failures + 1))
    fi
done
[[ $failures -eq 0 ]]
